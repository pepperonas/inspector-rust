//! Paired phones IR remembers, and keeping them connected.
//!
//! A wirelessly debugged phone gets a new port every time Wireless debugging
//! is switched on, so an `ip:port` is worth nothing tomorrow. What stays is
//! the mDNS name (`adb-<serial>-<rand>`, the "guid" `adb pair` prints); we
//! remember that and look it up in `adb mdns services` to find today's port.
//!
//! adb's own mDNS auto-connect already brings a paired phone up most of the
//! time. The reconnect tick only steps in when it did not, and it never
//! spawns adb unless there is at least one remembered phone.

use serde::{Deserialize, Serialize};
use std::time::Duration;

use super::pair::{parse_mdns, MdnsService, ServiceKind};
use super::{run, AdbDevice};

pub const KEY_DEVICES: &str = "adb.devices";
pub const KEY_AUTO_RECONNECT: &str = "adb.auto_reconnect";
pub const KEY_SELECTED: &str = "adb.selected";
/// Seconds between reconnect checks.
pub const RECONNECT_EVERY: Duration = Duration::from_secs(15);
/// Keep at most this many phones.
pub const MAX_REMEMBERED: usize = 20;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Remembered {
    /// mDNS name, e.g. `adb-RFCX10L7PVN-plyKTn`.
    pub guid: String,
    pub model: String,
    /// The name the user gave it (empty = show the model).
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub last_seen_ms: u64,
}

/// The hardware serial inside a guid (`adb-RFCX10L7PVN-plyKTn` → `RFCX10L7PVN`).
pub fn hw_serial(guid: &str) -> Option<&str> {
    let rest = guid.strip_prefix("adb-")?;
    let (serial, _) = rest.rsplit_once('-')?;
    (!serial.is_empty()).then_some(serial)
}

pub fn parse_remembered(json: Option<&str>) -> Vec<Remembered> {
    json.and_then(|s| serde_json::from_str::<Vec<Remembered>>(s).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|r| super::valid_serial(&r.guid))
        .collect()
}

/// Insert or refresh. The same phone paired again gets a NEW random suffix
/// in its guid, so a match on the hardware serial replaces the old entry
/// (and keeps the user's name for it). Newest first, capped.
pub fn remember(list: &[Remembered], entry: Remembered) -> Vec<Remembered> {
    let same = |r: &Remembered| {
        r.guid == entry.guid || (hw_serial(&r.guid).is_some() && hw_serial(&r.guid) == hw_serial(&entry.guid))
    };
    let kept_name = list.iter().find(|r| same(r)).map(|r| r.name.clone()).unwrap_or_default();
    let mut out = vec![Remembered {
        name: if entry.name.is_empty() { kept_name } else { entry.name.clone() },
        ..entry.clone()
    }];
    out.extend(list.iter().filter(|r| !same(r)).cloned());
    out.truncate(MAX_REMEMBERED);
    out
}

pub fn forget(list: &[Remembered], guid: &str) -> Vec<Remembered> {
    list.iter().filter(|r| r.guid != guid).cloned().collect()
}

pub fn rename(list: &[Remembered], guid: &str, name: &str) -> Vec<Remembered> {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    list.iter()
        .map(|r| if r.guid == guid { Remembered { name: name.clone(), ..r.clone() } } else { r.clone() })
        .collect()
}

/// A device as the panel shows it: one row per phone, even when adb lists
/// it twice (once as `ip:port`, once under its mDNS name).
pub fn dedup_devices(devices: &[AdbDevice], services: &[MdnsService]) -> Vec<AdbDevice> {
    let listed = |name: &str| {
        devices
            .iter()
            .any(|d| d.serial == name || d.serial.starts_with(&format!("{name}.")))
    };
    devices
        .iter()
        .filter(|d| {
            if !d.serial.contains(':') || d.serial.contains("._adb-tls-") {
                return true;
            }
            // An ip:port device whose address belongs to a connect service
            // that adb ALSO lists under its mDNS name is the same phone.
            !services.iter().any(|s| {
                s.kind == ServiceKind::Connect && s.addr == d.serial && listed(&s.name)
            })
        })
        .cloned()
        .collect()
}

/// Which connect services of remembered phones need an `adb connect`:
/// advertised now, but adb has the phone neither under its mDNS name nor
/// under that address. Returns `(guid, addr)` — the name that matched is the
/// one checked afterwards. An address advertised under more than one name is
/// skipped: one phone has one name.
pub fn reconnect_targets(
    remembered: &[Remembered],
    services: &[MdnsService],
    devices: &[AdbDevice],
) -> Vec<(String, String)> {
    let connect: Vec<&MdnsService> = services.iter().filter(|s| s.kind == ServiceKind::Connect).collect();
    connect
        .iter()
        .filter(|s| remembered.iter().any(|r| r.guid == s.name))
        .filter(|s| !connect.iter().any(|o| o.addr == s.addr && o.name != s.name))
        .filter(|s| {
            !devices.iter().any(|d| {
                d.state == "device"
                    && (d.serial == s.addr || d.serial.starts_with(&format!("{}.", s.name)))
            })
        })
        .map(|s| (s.name.clone(), s.addr.clone()))
        .collect()
}

/// mDNS is unauthenticated: anything in the Wi-Fi can advertise a remembered
/// phone's name. After a reconnect the device must report the hardware serial
/// inside that name, or it is disconnected again. ⚠️ This catches mix-ups,
/// not an attacker — the serial is part of the advertised name, so a fake
/// device can repeat it. That is why reconnecting is off unless switched on.
pub fn serial_matches(guid: &str, serialno: &str) -> bool {
    hw_serial(guid).is_some_and(|want| want == serialno.trim())
}

/// One reconnect pass against the real adb. Returns the addresses connected.
pub fn reconnect_tick(remembered: &[Remembered]) -> Vec<String> {
    if remembered.is_empty() {
        return vec![];
    }
    let Ok(out) = run(&["mdns", "services"], Duration::from_secs(5)) else {
        return vec![];
    };
    let services = parse_mdns(&out);
    let devices = super::list_devices().unwrap_or_default();
    let mut done = vec![];
    for (guid, addr) in reconnect_targets(remembered, &services, &devices) {
        let connected = run(&["connect", &addr], Duration::from_secs(8))
            .map(|o| o.contains("connected"))
            .unwrap_or(false);
        if !connected {
            continue;
        }
        let serialno = // `get-serialno` answers with the address for Wi-Fi connections;
        // the property is the hardware serial.
        run(&["-s", &addr, "shell", "getprop ro.serialno"], Duration::from_secs(5)).unwrap_or_default();
        if serial_matches(&guid, &serialno) {
            done.push(addr);
        } else {
            tracing::warn!("adb: {addr} claimed to be a remembered phone but reports another serial — disconnected");
            let _ = run(&["disconnect", &addr], Duration::from_secs(5));
        }
    }
    done
}

/// Current mDNS services (empty on any failure).
pub fn mdns_services() -> Vec<MdnsService> {
    run(&["mdns", "services"], Duration::from_secs(5))
        .map(|o| parse_mdns(&o))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::parse_devices;

    fn rem(guid: &str, name: &str) -> Remembered {
        Remembered { guid: guid.into(), model: "SM S928B".into(), name: name.into(), last_seen_ms: 1 }
    }

    #[test]
    fn an_address_with_two_names_is_skipped() {
        let svc = parse_mdns(
            "List of discovered mdns services\n\
adb-SER-x\t_adb-tls-connect._tcp\t192.168.1.20:40001\n\
adb-EVIL-y\t_adb-tls-connect._tcp\t192.168.1.20:40001\n",
        );
        assert!(reconnect_targets(&[rem("adb-SER-x", "")], &svc, &[]).is_empty());
    }

    #[test]
    fn a_reconnected_device_must_report_the_serial_in_its_name() {
        assert!(serial_matches("adb-RFCX10L7PVN-plyKTn", "RFCX10L7PVN\n"));
        assert!(!serial_matches("adb-RFCX10L7PVN-plyKTn", "R5CT000"));
        assert!(!serial_matches("adb-RFCX10L7PVN-plyKTn", ""));
        assert!(!serial_matches("not-a-guid", "not-a-guid"));
    }

    #[test]
    fn hw_serial_is_the_middle_part() {
        assert_eq!(hw_serial("adb-RFCX10L7PVN-plyKTn"), Some("RFCX10L7PVN"));
        assert_eq!(hw_serial("adb-A-B-C-xyz"), Some("A-B-C"));
        assert_eq!(hw_serial("ir-abc"), None);
        assert_eq!(hw_serial("adb--x"), None);
    }

    #[test]
    fn re_pairing_replaces_by_serial_and_keeps_the_name() {
        let list = vec![rem("adb-SER-old", "Martins S24"), rem("adb-OTHER-1", "")];
        let out = remember(&list, rem("adb-SER-new", ""));
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].guid, "adb-SER-new");
        assert_eq!(out[0].name, "Martins S24");
        assert_eq!(out[1].guid, "adb-OTHER-1");
    }

    #[test]
    fn list_is_capped_and_rename_forget_work() {
        let mut list = vec![];
        for i in 0..30 {
            list = remember(&list, rem(&format!("adb-S{i}-x"), ""));
        }
        assert_eq!(list.len(), MAX_REMEMBERED);
        assert_eq!(list[0].guid, "adb-S29-x");
        let r = rename(&list, "adb-S29-x", "  Tablet\u{7}  ");
        assert_eq!(r[0].name, "Tablet");
        assert_eq!(forget(&r, "adb-S29-x").len(), MAX_REMEMBERED - 1);
    }

    #[test]
    fn stored_json_is_read_defensively() {
        assert!(parse_remembered(None).is_empty());
        assert!(parse_remembered(Some("garbage")).is_empty());
        let ok = parse_remembered(Some(r#"[{"guid":"adb-S-x","model":"M"},{"guid":"a;b","model":"M"}]"#));
        assert_eq!(ok.len(), 1, "an unsafe guid is dropped");
        assert_eq!(ok[0].name, "");
    }

    const DEVS: &str = "List of devices attached\n\
192.168.178.28:33169   device product:e3qxeea model:SM_S928B device:e3q transport_id:9\n\
adb-RFCX10L7PVN-plyKTn._adb-tls-connect._tcp device product:e3qxeea model:SM_S928B device:e3q transport_id:10\n\
emulator-5554          device product:sdk model:sdk_gphone64_arm64 device:emu64a transport_id:1\n";

    #[test]
    fn the_same_phone_listed_twice_shows_once() {
        let devs = parse_devices(DEVS);
        let svc = parse_mdns("List of discovered mdns services\nadb-RFCX10L7PVN-plyKTn\t_adb-tls-connect._tcp\t192.168.178.28:33169\n");
        let out = dedup_devices(&devs, &svc);
        let serials: Vec<&str> = out.iter().map(|d| d.serial.as_str()).collect();
        assert_eq!(serials, vec!["adb-RFCX10L7PVN-plyKTn._adb-tls-connect._tcp", "emulator-5554"]);
        // Without mDNS information nothing is dropped.
        assert_eq!(dedup_devices(&devs, &[]).len(), 3);
    }

    #[test]
    fn reconnects_only_remembered_phones_that_are_not_up() {
        let svc = parse_mdns(
            "List of discovered mdns services\n\
adb-SER-x\t_adb-tls-connect._tcp\t192.168.1.20:40001\n\
adb-STRANGER-y\t_adb-tls-connect._tcp\t192.168.1.30:40002\n\
adb-UP-z\t_adb-tls-connect._tcp\t192.168.1.40:40003\n",
        );
        let devs = parse_devices("List of devices attached\nadb-UP-z._adb-tls-connect._tcp device model:A\n");
        let remembered = vec![rem("adb-SER-x", ""), rem("adb-UP-z", "")];
        assert_eq!(
            reconnect_targets(&remembered, &svc, &devs),
            vec![("adb-SER-x".to_string(), "192.168.1.20:40001".to_string())]
        );
        assert!(reconnect_targets(&[], &svc, &devs).is_empty());
    }
}
