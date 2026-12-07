//! Mirroring through scrcpy (v0.284.0).
//!
//! scrcpy is third-party software the user installs (`brew install scrcpy`);
//! without it only mirroring is missing. Options are a closed struct turned
//! into argv by the pure [`build_args`] — nothing free-form reaches the
//! command line except a validated package name. Options the installed
//! version doesn't know are dropped there (and greyed out in the UI via
//! [`MirrorInfo::version`]).

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use serde::{Deserialize, Serialize};

use super::{adb_path, valid_package, valid_serial};

/// Settings key for the remembered options (JSON).
pub const SETTING: &str = "adb.mirror";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct MirrorOptions {
    /// Phone screen goes dark while mirroring (saves battery, stays private).
    pub screen_off: bool,
    pub stay_awake: bool,
    /// Forward the phone's sound (scrcpy 2.0+, Android 11+).
    pub audio: bool,
    /// Longest side in pixels, 0 = native.
    pub max_size: u32,
    /// Record what is mirrored into ~/Downloads.
    pub record: bool,
    /// "screen" | "camera" (scrcpy 2.2+, Android 12+).
    pub source: String,
    /// Mirror only this app on its own virtual display (scrcpy 3.0+).
    pub app: Option<String>,
    /// Keyboard and mouse as real HID devices (better typing, scrcpy 2.4+).
    pub hid: bool,
}

impl Default for MirrorOptions {
    fn default() -> Self {
        Self {
            screen_off: false,
            stay_awake: true,
            audio: true,
            max_size: 0,
            record: false,
            source: "screen".into(),
            app: None,
            hid: false,
        }
    }
}

/// `scrcpy --version` → (major, minor).
pub fn parse_version(out: &str) -> Option<(u32, u32)> {
    let line = out.lines().find(|l| l.trim_start().starts_with("scrcpy "))?;
    let v = line.split_whitespace().nth(1)?;
    let mut it = v.split('.').map(|n| n.trim_start_matches('v').parse::<u32>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0)))
}

fn at_least(v: (u32, u32), major: u32, minor: u32) -> bool {
    v >= (major, minor)
}

/// Pure: options → argv (after `scrcpy`). Unknown-to-this-version options
/// are left out rather than making scrcpy refuse to start.
pub fn build_args(serial: &str, o: &MirrorOptions, version: (u32, u32), record_to: Option<&str>) -> Result<Vec<String>, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    let mut a = vec![format!("--serial={serial}"), format!("--window-title=Android · {serial}")];
    let camera = o.source == "camera" && at_least(version, 2, 2);
    if camera {
        a.push("--video-source=camera".into());
    } else if let Some(app) = &o.app {
        if !valid_package(app) {
            return Err("invalid package".into());
        }
        if at_least(version, 3, 0) {
            a.push("--new-display".into());
            a.push(format!("--start-app={app}"));
        }
    }
    // Turning the screen off makes no sense for the camera or a separate display.
    if o.screen_off && !camera && o.app.is_none() {
        a.push("--turn-screen-off".into());
    }
    if o.stay_awake && !camera {
        a.push("--stay-awake".into());
    }
    if !o.audio && at_least(version, 2, 0) {
        a.push("--no-audio".into());
    }
    if o.max_size > 0 {
        a.push(format!("--max-size={}", o.max_size.clamp(320, 4096)));
    }
    if o.hid && at_least(version, 2, 4) && !camera {
        a.push("--keyboard=uhid".into());
        a.push("--mouse=uhid".into());
    }
    if let Some(path) = record_to {
        a.push(format!("--record={path}"));
    }
    Ok(a)
}

pub fn scrcpy_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("PATH") {
        if let Some(p) = std::env::split_paths(&path).map(|d| d.join("scrcpy")).find(|p| p.is_file()) {
            return Some(p);
        }
    }
    ["/opt/homebrew/bin/scrcpy", "/usr/local/bin/scrcpy", "/usr/bin/scrcpy"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct MirrorInfo {
    pub installed: bool,
    /// "3.3" when known.
    pub version: Option<String>,
    pub running: bool,
    pub options: Option<MirrorOptions>,
}

#[derive(Default)]
pub struct MirrorState {
    pub child: parking_lot::Mutex<Option<Child>>,
    version: parking_lot::Mutex<Option<(u32, u32)>>,
}

impl MirrorState {
    fn version(&self, bin: &std::path::Path) -> (u32, u32) {
        let mut v = self.version.lock();
        if let Some(v) = *v {
            return v;
        }
        let out = Command::new(bin)
            .arg("--version")
            .stdin(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        // Unknown = assume the oldest still-common release.
        let got = parse_version(&out).unwrap_or((2, 0));
        *v = Some(got);
        got
    }

    pub fn running(&self) -> bool {
        let mut g = self.child.lock();
        match g.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                *g = None;
                false
            }
            None => false,
        }
    }

    pub fn info(&self) -> MirrorInfo {
        let bin = scrcpy_path();
        let version = bin.as_deref().map(|b| self.version(b));
        MirrorInfo {
            installed: bin.is_some(),
            version: version.map(|(a, b)| format!("{a}.{b}")),
            running: self.running(),
            options: None,
        }
    }

    pub fn start(&self, serial: &str, o: &MirrorOptions) -> Result<Option<PathBuf>, String> {
        let bin = scrcpy_path().ok_or("adb.mirror.not_installed")?;
        let adb = adb_path().ok_or(super::ERR_NO_ADB)?;
        self.stop();
        let record = if o.record {
            let dir = dirs::download_dir().ok_or("no Downloads dir")?;
            let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
            Some(dir.join(format!("android-mirror-{ts}.mp4")))
        } else {
            None
        };
        let args = build_args(serial, o, self.version(&bin), record.as_deref().and_then(|p| p.to_str()))?;
        let child = Command::new(&bin)
            .args(&args)
            // scrcpy uses this adb, not a second copy with its own server.
            .env("ADB", &adb)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("scrcpy: {e}"))?;
        *self.child.lock() = Some(child);
        Ok(record)
    }

    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_line() {
        assert_eq!(parse_version("scrcpy 3.3.1 <https://github.com/Genymobile/scrcpy>\n"), Some((3, 3)));
        assert_eq!(parse_version("scrcpy 2.4\n"), Some((2, 4)));
        assert_eq!(parse_version("nope"), None);
    }

    #[test]
    fn defaults_mirror_the_screen_with_sound() {
        let a = build_args("R5CX", &MirrorOptions::default(), (3, 3), None).unwrap();
        assert_eq!(a, vec!["--serial=R5CX", "--window-title=Android · R5CX", "--stay-awake"]);
    }

    #[test]
    fn options_map_to_flags() {
        let o = MirrorOptions {
            screen_off: true,
            audio: false,
            max_size: 1600,
            hid: true,
            ..Default::default()
        };
        let a = build_args("x", &o, (3, 3), Some("/tmp/r.mp4")).unwrap();
        for f in ["--turn-screen-off", "--no-audio", "--max-size=1600", "--keyboard=uhid", "--record=/tmp/r.mp4"] {
            assert!(a.iter().any(|x| x == f), "{f} missing in {a:?}");
        }
    }

    #[test]
    fn one_app_needs_scrcpy_3_and_a_clean_name() {
        let o = MirrorOptions { app: Some("org.mozilla.firefox".into()), screen_off: true, ..Default::default() };
        let a = build_args("x", &o, (3, 0), None).unwrap();
        assert!(a.contains(&"--new-display".to_string()));
        assert!(a.contains(&"--start-app=org.mozilla.firefox".to_string()));
        assert!(!a.contains(&"--turn-screen-off".to_string()), "a separate display keeps the phone usable");
        assert!(!build_args("x", &o, (2, 7), None).unwrap().contains(&"--new-display".to_string()));
        let bad = MirrorOptions { app: Some("a;reboot".into()), ..Default::default() };
        assert!(build_args("x", &bad, (3, 3), None).is_err());
    }

    #[test]
    fn camera_drops_screen_only_flags() {
        let o = MirrorOptions { source: "camera".into(), screen_off: true, hid: true, ..Default::default() };
        let a = build_args("x", &o, (3, 3), None).unwrap();
        assert!(a.contains(&"--video-source=camera".to_string()));
        assert!(!a.iter().any(|f| f == "--turn-screen-off" || f == "--stay-awake" || f.starts_with("--keyboard")));
    }

    #[test]
    fn bad_serial_is_refused() {
        assert!(build_args("x;rm", &MirrorOptions::default(), (3, 3), None).is_err());
    }
}
