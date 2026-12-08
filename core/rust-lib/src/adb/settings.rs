//! Settings browser of the Android-Werkbank (v0.288.0): `settings list|get|
//! put|delete` in the system, secure and global namespaces. Values reach
//! the shell only quoted; after a change the value is read back, so the
//! window shows what the phone actually stored.

use std::time::Duration;

use serde::Serialize;

use super::{run, sh_quote, valid_serial};

pub const NAMESPACES: [&str; 3] = ["system", "secure", "global"];
pub const ERR_BAD_KEY: &str = "adb.settings.bad_key";
pub const ERR_BAD_VALUE: &str = "adb.settings.bad_value";
pub const ERR_NOT_STORED: &str = "adb.settings.not_stored";

const T: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Setting {
    pub key: String,
    pub value: String,
}

/// `settings list` → key/value, split at the FIRST `=` (values often
/// contain `=` or `:`). Lines without `=` belong to the value above
/// (a multi-line value).
pub fn parse_list(out: &str) -> Vec<Setting> {
    let mut v: Vec<Setting> = Vec::new();
    for line in out.lines() {
        match line.split_once('=') {
            Some((k, val)) if valid_key(k) => v.push(Setting { key: k.into(), value: val.into() }),
            _ => {
                if let Some(last) = v.last_mut() {
                    last.value.push('\n');
                    last.value.push_str(line);
                }
            }
        }
    }
    v.sort_by_key(|s| s.key.to_lowercase());
    v
}

pub fn valid_ns(ns: &str) -> bool {
    NAMESPACES.contains(&ns)
}

/// Setting names: letters, digits and `_ . - :` (what Android uses).
pub fn valid_key(k: &str) -> bool {
    !k.is_empty()
        && k.len() <= 256
        && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ':'))
}

/// One line, bounded; anything else is quoted, so `;`, `$(…)` stay literal.
pub fn valid_value(v: &str) -> bool {
    v.len() <= 4096 && !v.contains(['\0', '\n', '\r'])
}

/// `settings get` prints `null` for a missing key.
pub fn parse_get(out: &str) -> Option<String> {
    let v = out.trim_end_matches(['\n', '\r']);
    (v != "null").then(|| v.to_string())
}

fn sh(serial: &str, cmd: &str) -> Result<String, String> {
    if !valid_serial(serial) {
        return Err("adb.bad_serial".into());
    }
    run(&["-s", serial, "shell", cmd], T)
}

fn check(ns: &str, key: &str) -> Result<(), String> {
    if !valid_ns(ns) || !valid_key(key) {
        return Err(ERR_BAD_KEY.into());
    }
    Ok(())
}

pub fn list(serial: &str, ns: &str) -> Result<Vec<Setting>, String> {
    if !valid_ns(ns) {
        return Err(ERR_BAD_KEY.into());
    }
    Ok(parse_list(&sh(serial, &format!("settings list {ns}"))?))
}

pub fn get(serial: &str, ns: &str, key: &str) -> Result<Option<String>, String> {
    check(ns, key)?;
    Ok(parse_get(&sh(serial, &format!("settings get {ns} {key}"))?))
}

/// Set and read back; the phone's answer is returned. Android refuses some
/// keys silently (protected settings) — that shows up as a different value.
pub fn put(serial: &str, ns: &str, key: &str, value: &str) -> Result<Option<String>, String> {
    check(ns, key)?;
    if !valid_value(value) {
        return Err(ERR_BAD_VALUE.into());
    }
    let out = sh(serial, &format!("settings put {ns} {key} {} 2>&1", sh_quote(value)))?;
    if out.to_lowercase().contains("exception") || out.to_lowercase().contains("permission") {
        return Err(format!("{ERR_NOT_STORED}:{}", out.lines().next().unwrap_or("").trim()));
    }
    get(serial, ns, key)
}

pub fn delete(serial: &str, ns: &str, key: &str) -> Result<Option<String>, String> {
    check(ns, key)?;
    sh(serial, &format!("settings delete {ns} {key}"))?;
    get(serial, ns, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_splits_at_the_first_equals_and_keeps_multiline_values() {
        let out = "b_key=1\nA_key=x=y:z\nmulti=one\nsecond line\nempty=\n";
        let v = parse_list(out);
        assert_eq!(
            v,
            vec![
                Setting { key: "A_key".into(), value: "x=y:z".into() },
                Setting { key: "b_key".into(), value: "1".into() },
                Setting { key: "empty".into(), value: "".into() },
                Setting { key: "multi".into(), value: "one\nsecond line".into() },
            ]
        );
    }

    #[test]
    fn keys_values_and_namespaces_are_checked() {
        assert!(valid_key("Phenotype_boot_count"));
        assert!(valid_key("lock_screen.owner_info:1"));
        for bad in ["", "a b", "a;rm", "a$(id)", "a'b"] {
            assert!(!valid_key(bad), "{bad}");
        }
        assert!(valid_value("x; rm -rf / $(id)"));
        assert!(!valid_value("a\nb"));
        assert!(valid_ns("global") && !valid_ns("system;id"));
        assert_eq!(check("secure", "a b").unwrap_err(), ERR_BAD_KEY);
    }

    #[test]
    fn missing_reads_as_none() {
        assert_eq!(parse_get("null\n"), None);
        assert_eq!(parse_get("0\n").as_deref(), Some("0"));
        assert_eq!(parse_get("\n").as_deref(), Some(""));
    }

    /// Read-only: `IR_ADB_SERIAL=<serial> cargo test -p inspector-rust-core --lib settings_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn settings_live() {
        let serial = std::env::var("IR_ADB_SERIAL").expect("IR_ADB_SERIAL");
        for ns in NAMESPACES {
            let l = list(&serial, ns).unwrap();
            println!("{ns}: {} settings", l.len());
            assert!(l.len() > 50);
        }
        println!("airplane: {:?}", get(&serial, "global", "airplane_mode_on").unwrap());
    }
}
