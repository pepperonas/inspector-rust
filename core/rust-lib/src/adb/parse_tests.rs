//! Edge cases of the adb parsers, validators and command forms — the shapes
//! real phones print that the main test module does not cover.

use super::*;

#[test]
fn battery_with_unknown_codes_keeps_them_verbatim() {
    let (level, status, health, temp, volt) =
        parse_battery("  level: 57\n  status: 9\n  health: 8\n  temperature: 315\n  voltage: 4123\n");
    assert_eq!(level, Some(57));
    assert_eq!(status, "9");
    assert_eq!(health, "8");
    assert_eq!(temp, Some(31.5));
    assert_eq!(volt, Some(4123));
}

#[test]
fn battery_without_fields_is_empty_not_zero() {
    let (level, status, health, temp, volt) = parse_battery("Current Battery Service state:\n  AC powered: false\n");
    assert_eq!((level, temp, volt), (None, None, None));
    assert!(status.is_empty() && health.is_empty());
}

#[test]
fn battery_full_and_overheat_have_names() {
    let (_, status, health, _, _) = parse_battery("status: 5\nhealth: 3\n");
    // Codes, not text: the frontend translates them.
    assert_eq!(status, "full");
    assert_eq!(health, "overheat");
}

#[test]
fn meminfo_prefers_available_over_free() {
    let (total, used) = parse_meminfo("MemTotal:       11000000 kB\nMemFree:          500000 kB\nMemAvailable:    4000000 kB\n");
    assert_eq!(total, 11_000_000);
    assert_eq!(used, 7_000_000);
}

#[test]
fn meminfo_without_available_uses_free() {
    let (total, used) = parse_meminfo("MemTotal: 1000 kB\nMemFree: 250 kB\n");
    assert_eq!((total, used), (1000, 750));
}

#[test]
fn meminfo_garbage_is_zero_and_never_underflows() {
    assert_eq!(parse_meminfo(""), (0, 0));
    assert_eq!(parse_meminfo("MemTotal: 10 kB\nMemAvailable: 99 kB\n"), (10, 0));
}

#[test]
fn df_finds_data_by_mount_point_column() {
    let out = "Filesystem     1K-blocks     Used Available Use% Mounted on\n\
/dev/block/dm-48 229132176 81234567 147897609  36% /data\n";
    assert_eq!(parse_df(out), (229_132_176, 81_234_567));
}

#[test]
fn df_without_data_row_is_zero() {
    assert_eq!(parse_df("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/root 100 50 50 50% /\n"), (0, 0));
}

#[test]
fn wm_size_prefers_the_override() {
    assert_eq!(parse_wm_size("Physical size: 1440x3120\nOverride size: 1080x2340\n"), "1080x2340");
    assert_eq!(parse_wm_size("Physical size: 1440x3120\n"), "1440x3120");
    assert_eq!(parse_wm_size(""), "");
}

#[test]
fn network_ignores_an_unknown_ssid_and_takes_the_first_ipv4() {
    let wifi = "mWifiInfo SSID: <unknown ssid>, BSSID: x\nSSID: \"Heimnetz\", RSSI: -61, Link speed\n";
    let ip = "3: wlan0: <UP>\n    inet 192.168.178.28/24 brd 192.168.178.255 scope global wlan0\n    inet6 fe80::1/64 scope link\n";
    assert_eq!(parse_network(wifi, ip), ("Heimnetz".to_string(), "192.168.178.28".to_string(), Some(-61)));
}

#[test]
fn network_rssi_reads_the_other_spellings_and_ignores_positive_values() {
    assert_eq!(parse_network("mRssi=-70", "").2, Some(-70));
    assert_eq!(parse_network("rssi=127", "").2, None);
    assert_eq!(parse_network("", ""), (String::new(), String::new(), None));
}

#[test]
fn volume_get_reads_the_number_only() {
    assert_eq!(parse_volume_get("[v] stream:3 volume is 9 in range [0..15]"), Some(9));
    assert_eq!(parse_volume_get("volume is  in range"), None);
    assert_eq!(parse_volume_get("nothing"), None);
}

#[test]
fn control_values_are_clamped() {
    assert_eq!(control_commands("brightness", 999).unwrap()[1], "settings put system screen_brightness 255");
    assert_eq!(control_commands("brightness", -5).unwrap()[1], "settings put system screen_brightness 0");
    assert_eq!(control_commands("volume_media", 40).unwrap()[0], "media volume --stream 3 --set 15 --show");
    assert_eq!(control_commands("volume_ring", -1).unwrap()[0], "media volume --stream 2 --set 0 --show");
    assert_eq!(control_commands("volume_alarm", 7).unwrap()[0], "media volume --stream 4 --set 7 --show");
}

#[test]
fn toggles_read_any_nonzero_value_as_on() {
    assert_eq!(control_commands("wifi", 42).unwrap(), vec!["svc wifi enable".to_string()]);
    assert_eq!(control_commands("bluetooth", 0).unwrap(), vec!["svc bluetooth disable".to_string()]);
    assert_eq!(control_commands("dnd", 1).unwrap(), vec!["settings put global zen_mode 2".to_string()]);
}

#[test]
fn airplane_off_writes_both_halves() {
    let c = control_commands("airplane", 0).unwrap();
    assert_eq!(c[0], "settings put global airplane_mode_on 0");
    assert!(c[1].ends_with("--ez state false"));
}

#[test]
fn unknown_control_is_refused() {
    assert!(control_commands("reboot", 1).is_err());
    assert!(control_commands("", 1).is_err());
}

#[test]
fn app_actions_refuse_unknown_actions_and_bad_packages() {
    assert!(app_action_command("format", "com.a").is_err());
    assert!(app_action_command("launch", "com.a b").is_err());
    assert_eq!(app_action_command("disable", "com.a").unwrap().as_deref(), Some("pm disable-user --user 0 com.a"));
    assert_eq!(app_action_command("enable", "com.a").unwrap().as_deref(), Some("pm enable com.a"));
}

#[test]
fn package_names_have_a_length_limit() {
    assert!(valid_package(&"a".repeat(256)));
    assert!(!valid_package(&"a".repeat(257)));
}

#[test]
fn keycodes_have_a_length_limit_and_no_lower_case() {
    assert!(valid_keycode(&"A".repeat(32)));
    assert!(!valid_keycode(&"A".repeat(33)));
    assert!(!valid_keycode("KEYCODE_home"));
}

#[test]
fn serials_accept_mdns_names_up_to_64_chars() {
    assert!(valid_serial("adb-RFCX10L7PVN-plyKTn._adb-tls-connect._tcp"));
    assert!(!valid_serial(&"a".repeat(65)));
    assert!(!valid_serial("a/b"));
}

#[test]
fn ip_port_rejects_out_of_range_parts() {
    assert!(valid_ip_port("10.0.0.1"));
    assert!(valid_ip_port("10.0.0.1:65535"));
    assert!(!valid_ip_port("10.0.0.1:0"));
    assert!(!valid_ip_port("10.0.0.1:65536"));
    assert!(!valid_ip_port("10.0.0.256"));
    assert!(!valid_ip_port("10.0.0"));
    assert!(!valid_ip_port("10..0.1"));
}

#[test]
fn input_text_refuses_empty_and_control_characters() {
    assert!(escape_input_text("").is_err());
    assert!(escape_input_text("a\tb").is_err());
    assert!(escape_input_text("a\nb").is_err());
    assert_eq!(escape_input_text("a b c").unwrap(), "a%sb%sc");
}

#[test]
fn devices_list_skips_the_daemon_banner_and_blank_lines() {
    let d = parse_devices("List of devices attached\n* daemon started successfully\n\nR5CT unauthorized usb:1-1 transport_id:2\n");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].state, "unauthorized");
    assert_eq!(d[0].model, "unknown");
    assert!(!d[0].wifi);
}

#[test]
fn an_mdns_serial_counts_as_wireless() {
    let d = parse_devices("List of devices attached\nadb-X-y._adb-tls-connect._tcp device model:Pixel_8\n");
    assert!(d[0].wifi);
    assert_eq!(d[0].model, "Pixel 8");
}

// ── pairing + remembered phones ─────────────────────────────────────────────

use super::devices::{dedup_devices, forget, hw_serial, parse_remembered, remember, rename, Remembered};
use super::pair::{parse_code_target, parse_mdns, parse_pair_output, qr_payload, random_token, CodeTarget, PairOutcome, ServiceKind};

fn rem(guid: &str) -> Remembered {
    Remembered { guid: guid.into(), model: "M".into(), name: String::new(), last_seen_ms: 0 }
}

#[test]
fn qr_payload_has_the_android_shape() {
    assert_eq!(qr_payload("ir-abcdef", "pw12345678"), "WIFI:T:ADB;S:ir-abcdef;P:pw12345678;;");
}

#[test]
fn random_tokens_have_the_asked_length_and_differ() {
    let mut r = rand::thread_rng();
    let a = random_token(32, &mut r);
    let b = random_token(32, &mut r);
    assert_eq!(a.len(), 32);
    assert_ne!(a, b);
    assert!(a.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
    assert!(!a.contains(['0', '1', 'l', 'o', 'i']));
}

#[test]
fn mdns_other_adb_services_are_kept_as_other() {
    let s = parse_mdns("List of discovered mdns services\nx\t_adb._tcp\t10.0.0.2:5555\n");
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].kind, ServiceKind::Other);
}

#[test]
fn mdns_lines_without_an_address_are_skipped() {
    assert!(parse_mdns("List of discovered mdns services\nx\t_adb-tls-connect._tcp\tnoport\n").is_empty());
}

#[test]
fn pair_output_without_text_is_a_named_failure() {
    assert!(matches!(parse_pair_output("   "), PairOutcome::Failed(m) if m.contains("no answer")));
}

#[test]
fn pair_output_takes_the_last_line_of_a_long_error() {
    assert_eq!(
        parse_pair_output("trying...\nerror: unable to connect"),
        PairOutcome::Failed("error: unable to connect".into())
    );
}

#[test]
fn code_target_rejects_port_zero() {
    assert!(parse_code_target("0").is_err());
    assert_eq!(parse_code_target("  :5555 "), Ok(CodeTarget::Port(5555)));
}

#[test]
fn hw_serial_needs_the_adb_prefix_and_a_suffix() {
    assert_eq!(hw_serial("adb-ABC"), None);
    assert_eq!(hw_serial("ABC-x"), None);
}

#[test]
fn remember_moves_a_known_phone_to_the_front() {
    let list = vec![rem("adb-A-1"), rem("adb-B-1")];
    let out = remember(&list, rem("adb-B-1"));
    assert_eq!(out.iter().map(|r| r.guid.as_str()).collect::<Vec<_>>(), ["adb-B-1", "adb-A-1"]);
}

#[test]
fn forget_and_rename_of_an_unknown_phone_change_nothing() {
    let list = vec![rem("adb-A-1")];
    assert_eq!(forget(&list, "adb-Z-9"), list);
    assert_eq!(rename(&list, "adb-Z-9", "x"), list);
}

#[test]
fn rename_cuts_long_names() {
    let out = rename(&[rem("adb-A-1")], "adb-A-1", &"n".repeat(100));
    assert_eq!(out[0].name.chars().count(), 40);
}

#[test]
fn remembered_json_that_is_not_a_list_is_empty() {
    assert!(parse_remembered(Some(r#"{"guid":"adb-A-1","model":"M"}"#)).is_empty());
}

#[test]
fn usb_devices_are_never_deduped_away() {
    let devs = parse_devices("List of devices attached\nR5CT device model:A\n");
    let svc = parse_mdns("List of discovered mdns services\nadb-R5CT-x\t_adb-tls-connect._tcp\t10.0.0.2:5555\n");
    assert_eq!(dedup_devices(&devs, &svc).len(), 1);
}
