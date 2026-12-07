//! Apps beyond start/stop (v0.284.0): version + install date, runtime
//! permissions, background restriction, APK backup with every split, and
//! installing `.apk` / `.apks` / `.apkm` / folders of splits.
//!
//! Two ADBOSS mistakes are deliberately not repeated: its permission dialog
//! re-sent grant OR revoke for EVERY listed permission on Apply (so one
//! unticked box silently revoked everything else), and its APK export pulled
//! only `base.apk` (a split app came out uninstallable). Here one click
//! changes exactly one permission, and a backup pulls every `pm path` entry.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use super::{run, shell, valid_package, valid_serial, T_FAST, T_SLOW};

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct AppDetail {
    pub version: String,
    /// "2026-11-03 14:22:10" as the phone prints it.
    pub installed: String,
    pub updated: String,
}

/// Pure: `dumpsys package packages` → package → version/dates.
pub fn parse_package_dump(out: &str) -> BTreeMap<String, AppDetail> {
    let mut map = BTreeMap::new();
    let mut cur: Option<String> = None;
    for line in out.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Package [") {
            cur = rest.split(']').next().map(|s| s.to_string());
            if let Some(p) = &cur {
                map.entry(p.clone()).or_insert_with(AppDetail::default);
            }
            continue;
        }
        let Some(p) = &cur else { continue };
        let entry = map.get_mut(p).expect("inserted above");
        if let Some(v) = t.strip_prefix("versionName=") {
            if entry.version.is_empty() {
                entry.version = v.to_string();
            }
        } else if let Some(v) = t.strip_prefix("firstInstallTime=") {
            entry.installed = v.to_string();
        } else if let Some(v) = t.strip_prefix("lastUpdateTime=") {
            entry.updated = v.to_string();
        }
    }
    map
}

pub fn package_details(serial: &str) -> Result<BTreeMap<String, AppDetail>, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    Ok(parse_package_dump(&shell(serial, "dumpsys package packages", Duration::from_secs(40))?))
}

/// `pm list packages -d` → disabled package names.
pub fn disabled_packages(serial: &str) -> Result<Vec<String>, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    Ok(shell(serial, "pm list packages -d", T_SLOW)?
        .lines()
        .filter_map(|l| l.trim().strip_prefix("package:"))
        .map(|s| s.to_string())
        .collect())
}

/// Permission names share the package charset (`android.permission.CAMERA`).
pub fn valid_permission(p: &str) -> bool {
    valid_package(p)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Permission {
    pub name: String,
    pub granted: bool,
    /// Runtime permissions can be granted/revoked; install-time ones can't.
    pub runtime: bool,
}

/// Pure: `dumpsys package <pkg>` → runtime + install permissions with their
/// grant state (the per-user "runtime permissions:" block wins when a name
/// shows up twice).
pub fn parse_permissions(out: &str) -> Vec<Permission> {
    let mut by_name: BTreeMap<String, Permission> = BTreeMap::new();
    let mut section: Option<bool> = None; // Some(runtime?)
    let mut indent = 0usize;
    for line in out.lines() {
        let t = line.trim();
        let lead = line.len() - line.trim_start().len();
        if t == "install permissions:" {
            section = Some(false);
            indent = lead;
            continue;
        }
        if t == "runtime permissions:" {
            section = Some(true);
            indent = lead;
            continue;
        }
        let Some(runtime) = section else { continue };
        if t.is_empty() || lead <= indent {
            section = None;
            continue;
        }
        let Some((name, rest)) = t.split_once(':') else { continue };
        if !valid_permission(name) || !rest.contains("granted=") {
            continue;
        }
        let granted = rest.contains("granted=true");
        let prev = by_name.get(name).map(|p| p.runtime).unwrap_or(false);
        if runtime || !prev {
            by_name.insert(name.to_string(), Permission { name: name.to_string(), granted, runtime });
        }
    }
    let mut v: Vec<Permission> = by_name.into_values().collect();
    v.sort_by(|a, b| b.runtime.cmp(&a.runtime).then(a.name.cmp(&b.name)));
    v
}

pub fn permissions(serial: &str, pkg: &str) -> Result<Vec<Permission>, String> {
    if !valid_serial(serial) || !valid_package(pkg) {
        return Err("invalid package".into());
    }
    Ok(parse_permissions(&shell(serial, &format!("dumpsys package {pkg}"), T_SLOW)?))
}

/// Exactly ONE permission changes per call.
pub fn permission_command(pkg: &str, perm: &str, grant: bool) -> Result<String, String> {
    if !valid_package(pkg) || !valid_permission(perm) {
        return Err("invalid permission".into());
    }
    Ok(format!("pm {} {pkg} {perm}", if grant { "grant" } else { "revoke" }))
}

pub fn set_permission(serial: &str, pkg: &str, perm: &str, grant: bool) -> Result<Vec<Permission>, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    let out = shell(serial, &permission_command(pkg, perm, grant)?, T_FAST)?;
    if out.contains("Exception") || out.contains("Error") {
        return Err(out.lines().find(|l| l.contains("Exception") || l.contains("Error")).unwrap_or("").trim().to_string());
    }
    permissions(serial, pkg)
}

/// Extra per-app actions (the ones `app_action` doesn't own).
pub fn extra_command(action: &str, pkg: &str) -> Result<String, String> {
    if !valid_package(pkg) {
        return Err("invalid package name".into());
    }
    Ok(match action {
        "info" => format!(
            "am start -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:{pkg}"
        ),
        "restrict_bg" => format!("cmd appops set {pkg} RUN_ANY_IN_BACKGROUND ignore"),
        "allow_bg" => format!("cmd appops set {pkg} RUN_ANY_IN_BACKGROUND allow"),
        "uninstall_keep" => format!("cmd package uninstall -k {pkg}"),
        other => return Err(format!("unknown app action: {other}")),
    })
}

pub fn extra_action(serial: &str, action: &str, pkg: &str) -> Result<String, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    Ok(shell(serial, &extra_command(action, pkg)?, T_SLOW)?.trim().to_string())
}

/// `cmd appops get <pkg> RUN_ANY_IN_BACKGROUND` → restricted?
pub fn parse_bg_restricted(out: &str) -> Option<bool> {
    let v = out.split(':').nth(1)?.trim().split([' ', ';']).next()?.to_string();
    match v.as_str() {
        "ignore" | "deny" => Some(true),
        "allow" | "default" => Some(false),
        _ => None,
    }
}

pub fn bg_restricted(serial: &str, pkg: &str) -> Result<Option<bool>, String> {
    if !valid_serial(serial) || !valid_package(pkg) {
        return Err("invalid package".into());
    }
    Ok(parse_bg_restricted(&shell(
        serial,
        &format!("cmd appops get {pkg} RUN_ANY_IN_BACKGROUND"),
        T_FAST,
    )?))
}

// ── APK backup ──────────────────────────────────────────────────────────────

/// Pure: `pm path <pkg>` → every APK on the phone (base + splits).
pub fn parse_pm_path(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.trim().strip_prefix("package:"))
        .filter(|p| p.starts_with('/') && p.ends_with(".apk") && !p.contains(['\'', '\n']))
        .map(|s| s.to_string())
        .collect()
}

/// Pull every APK of `pkg` into Downloads. One file → `<pkg>.apk`; a split
/// app → a folder `<pkg>/` with all parts (installable via `install-multiple`
/// or by dropping the folder back on the popup).
pub fn backup_apk(serial: &str, pkg: &str) -> Result<PathBuf, String> {
    if !valid_serial(serial) || !valid_package(pkg) {
        return Err("invalid package".into());
    }
    let paths = parse_pm_path(&shell(serial, &format!("pm path {pkg}"), T_FAST)?);
    if paths.is_empty() {
        return Err("adb.apk.not_found".into());
    }
    let downloads = dirs::download_dir().ok_or("no Downloads dir")?;
    let pull = |remote: &str, local: &Path| {
        run(&["-s", serial, "pull", remote, &local.to_string_lossy()], Duration::from_secs(300)).map(|_| ())
    };
    if paths.len() == 1 {
        let dest = free_path(&downloads, pkg, Some("apk"));
        pull(&paths[0], &dest)?;
        return Ok(dest);
    }
    let dir = free_path(&downloads, pkg, None);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for p in &paths {
        let name = p.rsplit('/').next().unwrap_or("part.apk");
        pull(p, &dir.join(name))?;
    }
    Ok(dir)
}

/// `name.ext`, `name 2.ext`, … — never overwrite.
pub fn free_path(dir: &Path, stem: &str, ext: Option<&str>) -> PathBuf {
    let make = |n: u32| {
        let base = if n == 1 { stem.to_string() } else { format!("{stem} {n}") };
        dir.join(match ext {
            Some(e) => format!("{base}.{e}"),
            None => base,
        })
    };
    (1..).map(make).find(|p| !p.exists()).expect("unbounded")
}

// ── Install ─────────────────────────────────────────────────────────────────

/// How a dropped thing is installed.
#[derive(Debug, PartialEq)]
pub enum InstallPlan {
    Single(PathBuf),
    Multiple(Vec<PathBuf>),
    /// `.apks` / `.apkm` / `.xapk` bundle: unzip, then install its APKs.
    Bundle(PathBuf),
}

/// Pure: inputs → plan. Several `.apk` files or a folder = one split app.
pub fn install_plan(inputs: &[PathBuf], is_dir: impl Fn(&Path) -> bool, list_dir: impl Fn(&Path) -> Vec<PathBuf>) -> Result<InstallPlan, String> {
    let ext = |p: &Path| p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    match inputs {
        [] => Err("nothing to install".into()),
        [one] if is_dir(one) => {
            let mut apks: Vec<PathBuf> = list_dir(one).into_iter().filter(|p| ext(p) == "apk").collect();
            apks.sort();
            match apks.len() {
                0 => Err("adb.install.no_apk".into()),
                1 => Ok(InstallPlan::Single(apks.remove(0))),
                _ => Ok(InstallPlan::Multiple(apks)),
            }
        }
        [one] => match ext(one).as_str() {
            "apk" => Ok(InstallPlan::Single(one.clone())),
            "apks" | "apkm" | "xapk" => Ok(InstallPlan::Bundle(one.clone())),
            _ => Err("adb.install.no_apk".into()),
        },
        many => {
            if many.iter().all(|p| ext(p) == "apk") {
                Ok(InstallPlan::Multiple(many.to_vec()))
            } else {
                Err("adb.install.no_apk".into())
            }
        }
    }
}

/// Pure: adb's install output → Ok, or the `INSTALL_FAILED_*` code (the
/// frontend translates the common ones) / the raw last line.
pub fn parse_install_result(out: &str) -> Result<(), String> {
    if out.lines().any(|l| l.trim() == "Success") {
        return Ok(());
    }
    if let Some(i) = out.find("INSTALL_") {
        let code: String = out[i..].chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
        return Err(format!("adb.install.failed:{code}"));
    }
    Err(out.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("install failed").trim().to_string())
}

fn unzip_bundle(bundle: &Path, into: &Path) -> Result<Vec<PathBuf>, String> {
    let ok = std::process::Command::new("unzip")
        .args(["-o", "-q"])
        .arg(bundle)
        .arg("-d")
        .arg(into)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
        || std::process::Command::new("tar")
            .arg("-xf")
            .arg(bundle)
            .arg("-C")
            .arg(into)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    if !ok {
        return Err("adb.install.bundle".into());
    }
    let mut apks: Vec<PathBuf> = std::fs::read_dir(into)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("apk")))
        .collect();
    apks.sort();
    if apks.is_empty() {
        return Err("adb.install.no_apk".into());
    }
    Ok(apks)
}

pub fn install(serial: &str, inputs: &[PathBuf]) -> Result<(), String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    let plan = install_plan(
        inputs,
        |p| p.is_dir(),
        |p| std::fs::read_dir(p).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default(),
    )?;
    let timeout = Duration::from_secs(300);
    let multi = |files: &[PathBuf]| {
        let mut args: Vec<String> = vec!["-s".into(), serial.into(), "install-multiple".into(), "-r".into()];
        args.extend(files.iter().map(|p| p.to_string_lossy().into_owned()));
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        run(&refs, timeout)
    };
    let out = match plan {
        InstallPlan::Single(p) => run(&["-s", serial, "install", "-r", &p.to_string_lossy()], timeout),
        InstallPlan::Multiple(files) => multi(&files),
        InstallPlan::Bundle(b) => {
            let tmp = std::env::temp_dir().join(format!("ir-apks-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
            let res = unzip_bundle(&b, &tmp).and_then(|apks| multi(&apks));
            let _ = std::fs::remove_dir_all(&tmp);
            res
        }
    };
    // adb puts the failure reason on stderr, which `run` returns as Err.
    match out {
        Ok(o) => parse_install_result(&o),
        Err(e) => parse_install_result(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUMP: &str = "\
Packages:
  Package [com.whatsapp] (1a2b):
    userId=10230
    versionCode=242 minSdk=21 targetSdk=34
    versionName=2.24.18.80
    firstInstallTime=2024-03-01 10:00:01
    lastUpdateTime=2026-11-20 08:12:44
  Package [org.mozilla.firefox] (3c4d):
    versionName=133.0
    firstInstallTime=2025-01-02 12:00:00
";

    #[test]
    fn package_dump_gives_versions_and_dates() {
        let m = parse_package_dump(DUMP);
        assert_eq!(m["com.whatsapp"].version, "2.24.18.80");
        assert_eq!(m["com.whatsapp"].installed, "2024-03-01 10:00:01");
        assert_eq!(m["com.whatsapp"].updated, "2026-11-20 08:12:44");
        assert_eq!(m["org.mozilla.firefox"].version, "133.0");
        assert_eq!(m["org.mozilla.firefox"].updated, "");
    }

    const PERMS: &str = "\
Packages:
  Package [com.x] (1):
    requested permissions:
      android.permission.CAMERA
    install permissions:
      android.permission.INTERNET: granted=true
      android.permission.CAMERA: granted=false
    User 0: ceDataInode=1 installed=true
      runtime permissions:
        android.permission.CAMERA: granted=true, flags=[ USER_SET ]
        android.permission.RECORD_AUDIO: granted=false, flags=[ USER_SET ]
      disabledComponents:
";

    #[test]
    fn permissions_runtime_first_and_runtime_state_wins() {
        let p = parse_permissions(PERMS);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0], Permission { name: "android.permission.CAMERA".into(), granted: true, runtime: true });
        assert_eq!(p[1].name, "android.permission.RECORD_AUDIO");
        assert!(!p[1].granted && p[1].runtime);
        assert_eq!(p[2], Permission { name: "android.permission.INTERNET".into(), granted: true, runtime: false });
    }

    #[test]
    fn one_click_changes_one_permission() {
        assert_eq!(
            permission_command("com.x", "android.permission.CAMERA", false).unwrap(),
            "pm revoke com.x android.permission.CAMERA"
        );
        assert!(permission_command("com.x", "a; reboot", true).is_err());
    }

    #[test]
    fn background_state() {
        assert_eq!(parse_bg_restricted("RUN_ANY_IN_BACKGROUND: ignore"), Some(true));
        assert_eq!(parse_bg_restricted("RUN_ANY_IN_BACKGROUND: allow; time=+1h"), Some(false));
        assert_eq!(parse_bg_restricted("No operations."), None);
    }

    #[test]
    fn pm_path_keeps_every_split() {
        let out = "package:/data/app/~~a/com.x-1/base.apk\npackage:/data/app/~~a/com.x-1/split_config.arm64_v8a.apk\npackage:/data/app/~~a/com.x-1/split_config.de.apk\n";
        assert_eq!(parse_pm_path(out).len(), 3);
        assert!(parse_pm_path("package:relative.apk\n").is_empty());
    }

    #[test]
    fn install_plans() {
        let no_dir = |_: &Path| false;
        let none = |_: &Path| Vec::new();
        let p = |s: &str| PathBuf::from(s);
        assert_eq!(install_plan(&[p("a.APK")], no_dir, none).unwrap(), InstallPlan::Single(p("a.APK")));
        assert_eq!(install_plan(&[p("a.apkm")], no_dir, none).unwrap(), InstallPlan::Bundle(p("a.apkm")));
        assert_eq!(
            install_plan(&[p("base.apk"), p("split.apk")], no_dir, none).unwrap(),
            InstallPlan::Multiple(vec![p("base.apk"), p("split.apk")])
        );
        assert!(install_plan(&[p("a.zip")], no_dir, none).is_err());
        assert!(install_plan(&[p("a.apk"), p("b.txt")], no_dir, none).is_err());
        let dir = |q: &Path| q == Path::new("app");
        let list = |_: &Path| vec![p("app/split.apk"), p("app/readme.txt"), p("app/base.apk")];
        assert_eq!(
            install_plan(&[p("app")], dir, list).unwrap(),
            InstallPlan::Multiple(vec![p("app/base.apk"), p("app/split.apk")])
        );
    }

    #[test]
    fn install_results() {
        assert!(parse_install_result("Performing Streamed Install\nSuccess\n").is_ok());
        assert_eq!(
            parse_install_result("adb: failed to install x.apk: Failure [INSTALL_FAILED_VERSION_DOWNGRADE: Downgrade detected]").unwrap_err(),
            "adb.install.failed:INSTALL_FAILED_VERSION_DOWNGRADE"
        );
        assert_eq!(parse_install_result("boom\n").unwrap_err(), "boom");
    }

    #[test]
    fn free_path_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("ir-free-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("com.x.apk"), b"").unwrap();
        assert_eq!(free_path(&dir, "com.x", Some("apk")), dir.join("com.x 2.apk"));
        assert_eq!(free_path(&dir, "com.y", None), dir.join("com.y"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
