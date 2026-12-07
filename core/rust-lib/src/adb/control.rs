//! Controls with read-back (v0.284.0).
//!
//! The popup's switches show what the PHONE reports, not what was last
//! clicked: one `adb shell` call prints every value as `key=value` lines
//! ([`STATE_SCRIPT`]), [`parse_state`] turns them into [`ControlState`], and
//! every mutation is followed by a fresh read. ADBOSS never read anything
//! back, so its toggles always started "off".
//!
//! Every command form lives in ONE audited place ([`control_commands`]);
//! values are numbers (clamped) or fixed words, never free text — nothing a
//! caller passes can reach the device shell unchecked.

use serde::Serialize;

use super::{shell, valid_serial, T_FAST, T_SLOW};

/// Prints one `key=value` line per control. `2>/dev/null` keeps a missing
/// command (old Android) from scrambling the output; a missing value parses
/// as "unknown".
pub const STATE_SCRIPT: &str = "\
echo wifi=$(settings get global wifi_on 2>/dev/null);\
echo bluetooth=$(settings get global bluetooth_on 2>/dev/null);\
echo data=$(settings get global mobile_data 2>/dev/null);\
echo airplane=$(settings get global airplane_mode_on 2>/dev/null);\
echo zen=$(settings get global zen_mode 2>/dev/null);\
echo brightness=$(settings get system screen_brightness 2>/dev/null);\
echo brightness_mode=$(settings get system screen_brightness_mode 2>/dev/null);\
echo timeout=$(settings get system screen_off_timeout 2>/dev/null);\
echo auto_rotate=$(settings get system accelerometer_rotation 2>/dev/null);\
echo user_rotation=$(settings get system user_rotation 2>/dev/null);\
echo night=$(cmd uimode night 2>/dev/null);\
echo font_scale=$(settings get system font_scale 2>/dev/null);\
echo stay_on=$(settings get global stay_on_while_plugged_in 2>/dev/null);\
echo layout=$(getprop debug.layout);\
echo overdraw=$(getprop debug.hwui.overdraw);\
echo touches=$(settings get system show_touches 2>/dev/null);\
echo pointer=$(settings get system pointer_location 2>/dev/null);\
echo anim=$(settings get global window_animation_scale 2>/dev/null);\
echo vol_media=$(media volume --stream 3 --get 2>/dev/null | grep -o 'volume is [0-9]*');\
echo vol_ring=$(media volume --stream 2 --get 2>/dev/null | grep -o 'volume is [0-9]*');\
echo vol_alarm=$(media volume --stream 4 --get 2>/dev/null | grep -o 'volume is [0-9]*');\
echo battery_sim=$(dumpsys battery | grep -c 'UPDATES STOPPED');\
echo idle=$(dumpsys deviceidle get deep 2>/dev/null)";

/// Everything the Control view shows. `None` = the phone didn't say.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ControlState {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub data: Option<bool>,
    pub airplane: Option<bool>,
    pub dnd: Option<bool>,
    pub brightness: Option<i64>,
    pub auto_brightness: Option<bool>,
    /// Milliseconds.
    pub timeout_ms: Option<i64>,
    /// 0 = automatic, 1..=4 = fixed at 0°/90°/180°/270°.
    pub rotation: Option<i64>,
    pub dark: Option<bool>,
    /// Percent (100 = normal).
    pub font_scale: Option<i64>,
    pub stay_awake: Option<bool>,
    pub layout_bounds: Option<bool>,
    pub overdraw: Option<bool>,
    pub show_touches: Option<bool>,
    pub pointer_location: Option<bool>,
    /// Percent of normal speed (0 = off, 50, 100).
    pub animations: Option<i64>,
    pub volume_media: Option<i64>,
    pub volume_ring: Option<i64>,
    pub volume_alarm: Option<i64>,
    /// `dumpsys battery set/unplug` is in effect (the phone says
    /// "UPDATES STOPPED" until `reset`).
    pub battery_simulated: bool,
    /// Deep doze state (`ACTIVE`, `IDLE`, …), empty when unknown.
    pub idle_state: String,
}

fn flag(v: &str) -> Option<bool> {
    match v.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn int(v: &str) -> Option<i64> {
    v.trim().parse().ok()
}

/// Pure: the [`STATE_SCRIPT`] output → state.
pub fn parse_state(out: &str) -> ControlState {
    let mut s = ControlState::default();
    let mut auto_rotate = None;
    let mut user_rotation = None;
    for line in out.lines() {
        let Some((k, v)) = line.trim().split_once('=') else { continue };
        let v = v.trim();
        match k {
            "wifi" => s.wifi = flag(v),
            "bluetooth" => s.bluetooth = flag(v),
            "data" => s.data = flag(v),
            "airplane" => s.airplane = flag(v),
            "zen" => s.dnd = int(v).map(|z| z != 0),
            "brightness" => s.brightness = int(v),
            "brightness_mode" => s.auto_brightness = flag(v),
            "timeout" => s.timeout_ms = int(v),
            "auto_rotate" => auto_rotate = flag(v),
            "user_rotation" => user_rotation = int(v),
            // `cmd uimode night` prints "Night mode: yes|no|auto".
            "night" => {
                let l = v.to_ascii_lowercase();
                s.dark = if l.ends_with("yes") {
                    Some(true)
                } else if l.ends_with("no") || l.ends_with("auto") {
                    Some(false)
                } else {
                    None
                }
            }
            "font_scale" => {
                s.font_scale = v.parse::<f64>().ok().map(|f| (f * 100.0).round() as i64)
            }
            // Any non-zero mask (AC=1, USB=2, wireless=4) keeps it awake.
            "stay_on" => s.stay_awake = int(v).map(|n| n != 0),
            "layout" => s.layout_bounds = Some(v == "true"),
            "overdraw" => s.overdraw = Some(v == "show"),
            "touches" => s.show_touches = flag(v),
            "pointer" => s.pointer_location = flag(v),
            "anim" => {
                // "null" = never set = the default 1.0.
                s.animations = if v == "null" || v.is_empty() {
                    Some(100)
                } else {
                    v.parse::<f64>().ok().map(|f| (f * 100.0).round() as i64)
                }
            }
            "vol_media" => s.volume_media = v.strip_prefix("volume is ").and_then(int),
            "vol_ring" => s.volume_ring = v.strip_prefix("volume is ").and_then(int),
            "vol_alarm" => s.volume_alarm = v.strip_prefix("volume is ").and_then(int),
            "battery_sim" => s.battery_simulated = int(v).is_some_and(|n| n > 0),
            "idle" => s.idle_state = v.to_string(),
            _ => {}
        }
    }
    s.rotation = match auto_rotate {
        Some(true) => Some(0),
        Some(false) => Some(user_rotation.unwrap_or(0).clamp(0, 3) + 1),
        None => None,
    };
    s
}

/// Read every control in one round trip.
pub fn read_state(serial: &str) -> Result<ControlState, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    Ok(parse_state(&shell(serial, STATE_SCRIPT, T_SLOW)?))
}

/// Re-applies the current debug properties to running apps (the
/// SYSPROPS_TRANSACTION Android Studio sends after `setprop debug.*`).
const POKE_APPS: &str = "service call activity 1599295570";

const DEMO_ON: &[&str] = &[
    "settings put global sysui_demo_allowed 1",
    "am broadcast -a com.android.systemui.demo -e command enter",
    "am broadcast -a com.android.systemui.demo -e command clock -e hhmm 1200",
    "am broadcast -a com.android.systemui.demo -e command battery -e level 100 -e plugged false",
    "am broadcast -a com.android.systemui.demo -e command network -e wifi show -e level 4",
    "am broadcast -a com.android.systemui.demo -e command network -e mobile show -e datatype none -e level 4",
    "am broadcast -a com.android.systemui.demo -e command notifications -e visible false",
];

/// Pure: control name + value → shell command(s). Values are clamped; the
/// names are a closed list. This IS the command inventory (pinned by tests).
pub fn control_commands(what: &str, value: i64) -> Result<Vec<String>, String> {
    let on = value != 0;
    let en = |c: &str| format!("svc {c} {}", if on { "enable" } else { "disable" });
    let put = |ns: &str, k: &str, v: String| format!("settings put {ns} {k} {v}");
    let vol = |stream: u8| vec![format!("media volume --stream {stream} --set {} --show", value.clamp(0, 15))];
    Ok(match what {
        "wifi" => vec![en("wifi")],
        "bluetooth" => vec![en("bluetooth")],
        "data" => vec![en("data")],
        "airplane" => vec![
            put("global", "airplane_mode_on", i64::from(on).to_string()),
            format!("am broadcast -a android.intent.action.AIRPLANE_MODE --ez state {on}"),
        ],
        "dnd" => vec![put("global", "zen_mode", if on { "2" } else { "0" }.into())],
        "brightness" => vec![
            put("system", "screen_brightness_mode", "0".into()),
            put("system", "screen_brightness", value.clamp(0, 255).to_string()),
        ],
        "auto_brightness" => vec![put("system", "screen_brightness_mode", i64::from(on).to_string())],
        "volume_media" => vol(3),
        "volume_ring" => vol(2),
        "volume_alarm" => vol(4),
        "timeout" => vec![put("system", "screen_off_timeout", value.clamp(10_000, 1_800_000).to_string())],
        "rotation" => match value {
            0 => vec![put("system", "accelerometer_rotation", "1".into())],
            1..=4 => vec![
                put("system", "accelerometer_rotation", "0".into()),
                put("system", "user_rotation", (value - 1).to_string()),
            ],
            _ => return Err("rotation must be 0..=4".into()),
        },
        "dark" => vec![format!("cmd uimode night {}", if on { "yes" } else { "no" })],
        "font_scale" => {
            let pct = value.clamp(80, 200);
            vec![put("system", "font_scale", format!("{}.{:02}", pct / 100, pct % 100))]
        }
        "stay_awake" => vec![put("global", "stay_on_while_plugged_in", if on { "7" } else { "0" }.into())],
        "layout_bounds" => vec![format!("setprop debug.layout {on}"), POKE_APPS.into()],
        "overdraw" => vec![
            format!("setprop debug.hwui.overdraw {}", if on { "show" } else { "false" }),
            POKE_APPS.into(),
        ],
        "show_touches" => vec![put("system", "show_touches", i64::from(on).to_string())],
        "pointer_location" => vec![put("system", "pointer_location", i64::from(on).to_string())],
        "animations" => {
            let f = match value {
                0 => "0",
                50 => "0.5",
                100 => "1",
                _ => return Err("animations must be 0, 50 or 100".into()),
            };
            ["window_animation_scale", "transition_animation_scale", "animator_duration_scale"]
                .iter()
                .map(|k| put("global", k, f.into()))
                .collect()
        }
        "demo" => {
            if on {
                DEMO_ON.iter().map(|s| s.to_string()).collect()
            } else {
                vec!["am broadcast -a com.android.systemui.demo -e command exit".into()]
            }
        }
        "battery_level" => vec![format!("dumpsys battery set level {}", value.clamp(0, 100))],
        "battery_charging" => vec![
            format!("dumpsys battery set ac {}", i64::from(on)),
            format!("dumpsys battery set status {}", if on { 2 } else { 3 }),
        ],
        "battery_unplug" => vec!["dumpsys battery unplug".into()],
        "doze" => {
            if on {
                vec!["dumpsys battery unplug".into(), "dumpsys deviceidle force-idle".into()]
            } else {
                vec!["dumpsys deviceidle unforce".into(), "dumpsys battery reset".into()]
            }
        }
        // Undo every simulation at once (the "reset all" button).
        "simulation_reset" => vec![
            "dumpsys deviceidle unforce".into(),
            "dumpsys battery reset".into(),
            "am broadcast -a com.android.systemui.demo -e command exit".into(),
        ],
        "screen_wake" => vec!["input keyevent KEYCODE_WAKEUP".into()],
        "screen_sleep" => vec!["input keyevent KEYCODE_SLEEP".into()],
        "screen_lock" => vec!["input keyevent KEYCODE_POWER".into()],
        "notifications" => vec![format!(
            "cmd statusbar {}",
            if on { "expand-notifications" } else { "collapse" }
        )],
        "quick_settings" => vec!["cmd statusbar expand-settings".into()],
        other => return Err(format!("unknown control: {other}")),
    })
}

/// Apply, then read back. A control the phone refuses (e.g. `svc data` on a
/// phone without SIM) shows its real state afterwards instead of a lie.
pub fn set_and_read(serial: &str, what: &str, value: i64) -> Result<ControlState, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    for c in control_commands(what, value)? {
        shell(serial, &c, T_FAST)?;
    }
    read_state(serial)
}

/// `reboot` / `reboot bootloader` / `reboot recovery`.
pub fn reboot_args(mode: &str) -> Result<Vec<&'static str>, String> {
    Ok(match mode {
        "system" => vec!["reboot"],
        "bootloader" => vec!["reboot", "bootloader"],
        "recovery" => vec!["reboot", "recovery"],
        other => return Err(format!("unknown reboot mode: {other}")),
    })
}

pub fn reboot(serial: &str, mode: &str) -> Result<(), String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    let mut args = vec!["-s", serial];
    args.extend(reboot_args(mode)?);
    // adb returns as soon as the phone accepted; a dropped link afterwards is
    // the reboot itself, not an error.
    let _ = super::run(&args, T_FAST);
    Ok(())
}

/// A link the phone may open: http(s), market:, intent schemes the user
/// types — ASCII, no whitespace or control characters, bounded length.
pub fn valid_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else { return false };
    !rest.is_empty()
        && url.len() <= 2048
        && !scheme.is_empty()
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && url.chars().all(|c| c.is_ascii_graphic())
}

/// `am start -a VIEW -d '<url>'` — the URL is single-quoted (the only
/// character that needs care inside, `'`, is closed and reopened).
pub fn open_url_command(url: &str) -> Result<String, String> {
    if !valid_url(url) {
        return Err("invalid link".into());
    }
    Ok(format!(
        "am start -a android.intent.action.VIEW -d {}",
        super::sh_quote(url)
    ))
}

pub fn open_url(serial: &str, url: &str) -> Result<String, String> {
    if !valid_serial(serial) {
        return Err("invalid serial".into());
    }
    let out = shell(serial, &open_url_command(url)?, T_FAST)?;
    if out.contains("Error:") {
        return Err(out.trim().to_string());
    }
    Ok(out.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATE_OUT: &str = "wifi=1\nbluetooth=0\ndata=1\nairplane=0\nzen=1\n\
brightness=128\nbrightness_mode=0\ntimeout=60000\nauto_rotate=0\nuser_rotation=1\n\
night=Night mode: yes\nfont_scale=1.15\nstay_on=3\nlayout=true\noverdraw=\n\
touches=1\npointer=0\nanim=0.5\nvol_media=volume is 7\nvol_ring=volume is 5\n\
vol_alarm=\nbattery_sim=1\nidle=IDLE\n";

    #[test]
    fn parses_every_control() {
        let s = parse_state(STATE_OUT);
        assert_eq!(s.wifi, Some(true));
        assert_eq!(s.bluetooth, Some(false));
        assert_eq!(s.dnd, Some(true));
        assert_eq!(s.brightness, Some(128));
        assert_eq!(s.auto_brightness, Some(false));
        assert_eq!(s.timeout_ms, Some(60_000));
        assert_eq!(s.rotation, Some(2), "fixed at 90°");
        assert_eq!(s.dark, Some(true));
        assert_eq!(s.font_scale, Some(115));
        assert_eq!(s.stay_awake, Some(true));
        assert_eq!(s.layout_bounds, Some(true));
        assert_eq!(s.overdraw, Some(false));
        assert_eq!(s.show_touches, Some(true));
        assert_eq!(s.pointer_location, Some(false));
        assert_eq!(s.animations, Some(50));
        assert_eq!(s.volume_media, Some(7));
        assert_eq!(s.volume_ring, Some(5));
        assert_eq!(s.volume_alarm, None, "missing stays unknown, never 0");
        assert!(s.battery_simulated);
        assert_eq!(s.idle_state, "IDLE");
    }

    #[test]
    fn unknown_values_stay_unknown() {
        let s = parse_state("wifi=null\nauto_rotate=\nnight=\nanim=null\n");
        assert_eq!(s.wifi, None);
        assert_eq!(s.rotation, None);
        assert_eq!(s.dark, None);
        assert_eq!(s.animations, Some(100), "an unset scale is the default 1.0");
        assert!(!s.battery_simulated);
    }

    #[test]
    fn auto_rotation_wins_over_the_stored_angle() {
        assert_eq!(parse_state("auto_rotate=1\nuser_rotation=3\n").rotation, Some(0));
    }

    #[test]
    fn command_inventory() {
        assert_eq!(control_commands("data", 1).unwrap(), vec!["svc data enable"]);
        assert_eq!(
            control_commands("rotation", 3).unwrap(),
            vec![
                "settings put system accelerometer_rotation 0",
                "settings put system user_rotation 2"
            ]
        );
        assert_eq!(control_commands("font_scale", 115).unwrap(), vec!["settings put system font_scale 1.15"]);
        assert_eq!(control_commands("font_scale", 90).unwrap(), vec!["settings put system font_scale 0.90"]);
        assert_eq!(control_commands("dark", 0).unwrap(), vec!["cmd uimode night no"]);
        assert_eq!(control_commands("animations", 0).unwrap().len(), 3);
        assert!(control_commands("animations", 33).is_err());
        assert!(control_commands("rotation", 9).is_err());
        assert!(control_commands("rm -rf", 1).is_err());
        assert_eq!(control_commands("timeout", 1).unwrap(), vec!["settings put system screen_off_timeout 10000"]);
        assert_eq!(control_commands("volume_alarm", 99).unwrap(), vec!["media volume --stream 4 --set 15 --show"]);
        assert!(control_commands("layout_bounds", 1).unwrap().iter().any(|c| c == POKE_APPS));
        assert_eq!(control_commands("demo", 0).unwrap().len(), 1);
        assert!(control_commands("demo", 1).unwrap()[0].contains("sysui_demo_allowed 1"));
    }

    #[test]
    fn reset_undoes_every_simulation() {
        let c = control_commands("simulation_reset", 0).unwrap().join(";");
        assert!(c.contains("battery reset") && c.contains("unforce") && c.contains("command exit"));
    }

    #[test]
    fn reboot_modes_are_a_closed_list() {
        assert_eq!(reboot_args("recovery").unwrap(), vec!["reboot", "recovery"]);
        assert!(reboot_args("fastboot; rm").is_err());
    }

    #[test]
    fn links_are_quoted_and_checked() {
        assert_eq!(
            open_url_command("https://example.com/a?b=1&c=2").unwrap(),
            "am start -a android.intent.action.VIEW -d 'https://example.com/a?b=1&c=2'"
        );
        assert_eq!(
            open_url_command("https://x.test/it's").unwrap(),
            "am start -a android.intent.action.VIEW -d 'https://x.test/it'\\''s'"
        );
        for bad in ["", "no-scheme", "https://a b", "https://a\nb", "ht tp://x", ":x"] {
            assert!(open_url_command(bad).is_err(), "{bad:?}");
        }
        assert!(valid_url("market://details?id=com.x"));
    }
}
