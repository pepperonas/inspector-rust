//! Network & ports of the Android-Werkbank (v0.288.0): the phone's
//! addresses, `adb forward` (Mac port → phone) and `adb reverse` (phone port
//! → Mac), plus the DevTools sockets of Chrome and WebViews.

use std::time::Duration;

use serde::Serialize;

use super::{run, valid_serial};

pub const ERR_BAD_SPEC: &str = "adb.ports.bad_spec";
const T: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Address {
    pub iface: String,
    /// "inet" | "inet6"
    pub family: String,
    pub addr: String,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rule {
    pub local: String,
    pub remote: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetInfo {
    pub addresses: Vec<Address>,
    pub forwards: Vec<Rule>,
    pub reverses: Vec<Rule>,
    pub devtools: Vec<String>,
}

/// `ip -o addr show` → addresses, loopback left out.
pub fn parse_addresses(out: &str) -> Vec<Address> {
    let mut v = Vec::new();
    for line in out.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        // "45: wlan0 inet 192.168.178.28/24 brd … scope global …"
        if t.len() < 4 || !(t[2] == "inet" || t[2] == "inet6") || t[1] == "lo" {
            continue;
        }
        let scope = t.iter().position(|x| *x == "scope").and_then(|i| t.get(i + 1)).unwrap_or(&"").to_string();
        v.push(Address { iface: t[1].into(), family: t[2].into(), addr: t[3].into(), scope });
    }
    v
}

/// `adb forward --list` (all devices: `serial local remote`) → this phone's.
pub fn parse_forwards(out: &str, serial: &str) -> Vec<Rule> {
    out.lines()
        .filter_map(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            (t.len() == 3 && t[0] == serial).then(|| Rule { local: t[1].into(), remote: t[2].into() })
        })
        .collect()
}

/// `adb -s S reverse --list` (`transport remote-on-phone local-on-mac`).
/// Returned as local = the phone's port, remote = the Mac's.
pub fn parse_reverses(out: &str) -> Vec<Rule> {
    out.lines()
        .filter_map(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            (t.len() == 3).then(|| Rule { local: t[1].into(), remote: t[2].into() })
        })
        .collect()
}

/// DevTools sockets from `/proc/net/unix` (`@chrome_devtools_remote`,
/// `@webview_devtools_remote_<pid>`, …), without the `@`, unique, sorted.
pub fn parse_devtools(out: &str) -> Vec<String> {
    let mut v: Vec<String> = out
        .split_whitespace()
        .filter_map(|w| w.strip_prefix('@'))
        .filter(|w| w.contains("devtools_remote"))
        .map(str::to_string)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// `tcp:<1..65535>` (or `tcp:0` = any free port, Mac side only).
pub fn valid_tcp(spec: &str, allow_zero: bool) -> bool {
    spec.strip_prefix("tcp:")
        .and_then(|p| p.parse::<u32>().ok())
        .is_some_and(|n| n <= 65535 && (n > 0 || allow_zero))
}

/// The phone side of a forward: a TCP port or an abstract socket name.
pub fn valid_phone_spec(spec: &str) -> bool {
    valid_tcp(spec, false)
        || spec.strip_prefix("localabstract:").is_some_and(|n| {
            !n.is_empty() && n.len() <= 108 && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        })
}

fn adb(serial: &str, args: &[&str]) -> Result<String, String> {
    if !valid_serial(serial) {
        return Err("adb.bad_serial".into());
    }
    let mut a = vec!["-s", serial];
    a.extend_from_slice(args);
    run(&a, T)
}

pub fn info(serial: &str) -> Result<NetInfo, String> {
    let addrs = adb(serial, &["shell", "ip -o addr show"]).unwrap_or_default();
    let fwd = run(&["forward", "--list"], T).unwrap_or_default();
    let rev = adb(serial, &["reverse", "--list"]).unwrap_or_default();
    let unix = adb(serial, &["shell", "grep -o '@[A-Za-z0-9_.-]*devtools_remote[A-Za-z0-9_]*' /proc/net/unix"]).unwrap_or_default();
    Ok(NetInfo {
        addresses: parse_addresses(&addrs),
        forwards: parse_forwards(&fwd, serial),
        reverses: parse_reverses(&rev),
        devtools: parse_devtools(&unix),
    })
}

/// Mac `local` → phone `remote`. Returns the Mac port (adb prints it for `tcp:0`).
pub fn add_forward(serial: &str, local: &str, remote: &str) -> Result<String, String> {
    if !valid_tcp(local, true) || !valid_phone_spec(remote) {
        return Err(ERR_BAD_SPEC.into());
    }
    let out = adb(serial, &["forward", local, remote])?;
    Ok(match out.trim().parse::<u32>() {
        Ok(n) => format!("tcp:{n}"),
        Err(_) => local.to_string(),
    })
}

/// Phone `phone` → Mac `mac` (both TCP).
pub fn add_reverse(serial: &str, phone: &str, mac: &str) -> Result<(), String> {
    if !valid_tcp(phone, false) || !valid_tcp(mac, false) {
        return Err(ERR_BAD_SPEC.into());
    }
    adb(serial, &["reverse", phone, mac]).map(|_| ())
}

pub fn remove(serial: &str, reverse: bool, local: &str) -> Result<(), String> {
    if !valid_tcp(local, false) {
        return Err(ERR_BAD_SPEC.into());
    }
    adb(serial, &[if reverse { "reverse" } else { "forward" }, "--remove", local]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_from_real_output() {
        let out = "1: lo    inet 127.0.0.1/8 scope host lo\\       valid_lft forever preferred_lft forever
2: dummy0    inet6 fe80::cc31:ecff:fee9:c363/64 scope link \\       valid_lft forever preferred_lft forever
45: wlan0    inet 192.168.178.28/24 brd 192.168.178.255 scope global dynamic wlan0\\       valid_lft 860802sec preferred_lft 860802sec
";
        let a = parse_addresses(out);
        assert_eq!(a.len(), 2);
        assert_eq!(a[1], Address { iface: "wlan0".into(), family: "inet".into(), addr: "192.168.178.28/24".into(), scope: "global".into() });
        assert_eq!(a[0].scope, "link");
    }

    #[test]
    fn rules_and_sockets() {
        let fwd = "R5CX tcp:9222 localabstract:chrome_devtools_remote\nOTHER tcp:1 tcp:2\n";
        assert_eq!(parse_forwards(fwd, "R5CX"), vec![Rule { local: "tcp:9222".into(), remote: "localabstract:chrome_devtools_remote".into() }]);
        assert_eq!(parse_reverses("UsbFfs tcp:8081 tcp:8081\n").len(), 1);
        assert_eq!(
            parse_devtools("@chrome_devtools_remote\n@webview_devtools_remote_4711\n@chrome_devtools_remote\n"),
            vec!["chrome_devtools_remote", "webview_devtools_remote_4711"]
        );
    }

    #[test]
    fn specs_are_checked() {
        assert!(valid_tcp("tcp:9222", false));
        assert!(valid_tcp("tcp:0", true) && !valid_tcp("tcp:0", false));
        for bad in ["tcp:70000", "tcp:-1", "udp:1", "tcp:1;id", "9222"] {
            assert!(!valid_tcp(bad, true), "{bad}");
        }
        assert!(valid_phone_spec("localabstract:chrome_devtools_remote"));
        for bad in ["localabstract:", "localabstract:a b", "localfilesystem:/x", "localabstract:$(id)"] {
            assert!(!valid_phone_spec(bad), "{bad}");
        }
    }
}
