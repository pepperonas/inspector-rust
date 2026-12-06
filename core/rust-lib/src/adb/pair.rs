//! Wireless pairing (Android 11+), the way Android Studio does it.
//!
//! **QR:** IR makes up a service name (`ir-xxxxxx`) and a password and shows
//! the QR `WIFI:T:ADB;S:<name>;P:<password>;;`. The phone scans it under
//! Developer options → Wireless debugging → "Pair device with QR code" and
//! then advertises `_adb-tls-pairing._tcp` under exactly that name. We see it
//! in `adb mdns services`, run `adb pair <ip:port> <password>`, and connect.
//!
//! **Code (fallback):** the phone's "Pair device with pairing code" dialog
//! advertises a pairing service under its own name (`adb-<serial>-<rand>`)
//! and shows a six-digit code + port. We find the service (or take the
//! typed `ip:port`) and pair with the code.
//!
//! After pairing, adb's own mDNS auto-connect usually brings the device up as
//! `adb-<serial>-<rand>._adb-tls-connect._tcp`; if it does not within a few
//! seconds we connect to the advertised connect service ourselves.
//!
//! Everything that talks to adb goes through [`AdbExec`], so the whole flow is
//! a deterministic, tested state machine; [`RealAdb`] is the thin shell.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::{parse_devices, run, valid_ip_port, AdbDevice};

pub const PAIRING_TYPE: &str = "_adb-tls-pairing._tcp";
pub const CONNECT_TYPE: &str = "_adb-tls-connect._tcp";

/// Sentinels the frontend turns into sentences.
pub const ERR_WRONG_CODE: &str = "adb.pair.wrong_code";
pub const ERR_TIMEOUT: &str = "adb.pair.timeout";
pub const ERR_CANCELLED: &str = "adb.pair.cancelled";
pub const ERR_NO_SERVICE: &str = "adb.pair.no_service";
pub const ERR_AMBIGUOUS: &str = "adb.pair.ambiguous";
pub const ERR_BAD_CODE: &str = "adb.pair.bad_code";
pub const ERR_NOT_CONNECTED: &str = "adb.pair.not_connected";
pub const ERR_BUSY: &str = "adb.pair.busy";

/// How often we look at mDNS while waiting for the phone.
pub const POLL_MS: u64 = 700;
/// How long the QR stays valid (the user still has to find the menu).
pub const QR_TIMEOUT_MS: u64 = 180_000;
/// How long we look for the phone's code-pairing service.
pub const CODE_FIND_MS: u64 = 20_000;
/// How long we wait for the device to come up after a successful pair.
pub const CONNECT_WAIT_MS: u64 = 15_000;
/// When to stop waiting for adb's auto-connect and connect ourselves.
pub const SELF_CONNECT_AFTER_MS: u64 = 3_000;

// ── mDNS ────────────────────────────────────────────────────────────────────

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ServiceKind {
    Pairing,
    Connect,
    Other,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct MdnsService {
    pub name: String,
    pub kind: ServiceKind,
    /// `ip:port` (IPv4) or `[v6]:port`, verbatim from adb.
    pub addr: String,
}

impl MdnsService {
    pub fn ip(&self) -> &str {
        host_of(&self.addr)
    }
    pub fn port(&self) -> Option<u16> {
        self.addr.rsplit_once(':').and_then(|(_, p)| p.parse().ok())
    }
}

fn host_of(addr: &str) -> &str {
    match addr.rsplit_once(':') {
        Some((h, _)) => h.trim_start_matches('[').trim_end_matches(']'),
        None => addr,
    }
}

/// Parse `adb mdns services`. Lines are `name<TAB>type<TAB>addr`; adb has
/// also printed them space-separated, so both are accepted. The header and
/// anything that does not look like a service is skipped.
pub fn parse_mdns(out: &str) -> Vec<MdnsService> {
    let mut found = Vec::new();
    for line in out.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("List of") || line.starts_with('*') {
            continue;
        }
        let parts: Vec<&str> = if line.contains('\t') {
            line.split('\t').map(str::trim).filter(|s| !s.is_empty()).collect()
        } else {
            line.split_whitespace().collect()
        };
        if parts.len() < 3 {
            continue;
        }
        let (name, ty, addr) = (parts[0], parts[1], parts[parts.len() - 1]);
        let kind = if ty.starts_with(PAIRING_TYPE) {
            ServiceKind::Pairing
        } else if ty.starts_with(CONNECT_TYPE) {
            ServiceKind::Connect
        } else if ty.starts_with("_adb") {
            ServiceKind::Other
        } else {
            continue;
        };
        if !addr.contains(':') {
            continue;
        }
        found.push(MdnsService {
            name: name.to_string(),
            kind,
            addr: addr.to_string(),
        });
    }
    found
}

/// True when `adb mdns check` reports a running discovery daemon.
pub fn mdns_available(check_out: &str) -> bool {
    check_out.contains("daemon version")
}

// ── QR ──────────────────────────────────────────────────────────────────────

/// Letters and digits without look-alikes (no 0/O, 1/l/I) — the password is
/// never typed, but it may be read out from the screen when something fails.
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

pub fn random_token(len: usize, rng: &mut impl rand::RngCore) -> String {
    (0..len)
        .map(|_| {
            // Rejection sampling keeps every letter equally likely.
            loop {
                let b = (rng.next_u32() & 0xff) as usize;
                if b < 256 - 256 % ALPHABET.len() {
                    return ALPHABET[b % ALPHABET.len()] as char;
                }
            }
        })
        .collect()
}

#[derive(Serialize, Clone, Debug)]
pub struct QrCredentials {
    pub name: String,
    pub password: String,
    pub payload: String,
}

pub fn new_credentials(rng: &mut impl rand::RngCore) -> QrCredentials {
    let name = format!("ir-{}", random_token(6, rng));
    let password = random_token(10, rng);
    let payload = qr_payload(&name, &password);
    QrCredentials {
        name,
        password,
        payload,
    }
}

/// The text Android's QR scanner expects (same as Android Studio). Our name
/// and password only use [`ALPHABET`], so nothing needs escaping.
pub fn qr_payload(name: &str, password: &str) -> String {
    format!("WIFI:T:ADB;S:{name};P:{password};;")
}

// ── pair output ─────────────────────────────────────────────────────────────

#[derive(Debug, PartialEq, Eq)]
pub enum PairOutcome {
    Paired { guid: Option<String> },
    WrongCode,
    Failed(String),
}

/// `Successfully paired to 192.168.1.5:37495 [guid=adb-R5CT…-AbCdEf]`
/// or `Failed: Wrong password or connection was dropped.`
pub fn parse_pair_output(out: &str) -> PairOutcome {
    let text = out.trim();
    if text.contains("Successfully paired") {
        let guid = text
            .split_once("guid=")
            .map(|(_, rest)| rest.trim_end_matches(']').split(']').next().unwrap_or("").trim())
            .filter(|g| !g.is_empty())
            .map(str::to_string);
        return PairOutcome::Paired { guid };
    }
    let lower = text.to_lowercase();
    if lower.contains("wrong password") || lower.contains("wrong pairing code") {
        return PairOutcome::WrongCode;
    }
    PairOutcome::Failed(if text.is_empty() {
        "adb pair gave no answer".into()
    } else {
        text.lines().last().unwrap_or(text).to_string()
    })
}

/// A six-digit pairing code (what the phone shows).
pub fn valid_code(code: &str) -> bool {
    code.len() == 6 && code.chars().all(|c| c.is_ascii_digit())
}

/// What the user typed next to the code: `ip:port`, a bare port, or nothing.
#[derive(Debug, PartialEq, Eq)]
pub enum CodeTarget {
    Auto,
    Port(u16),
    Addr(String),
}

pub fn parse_code_target(s: &str) -> Result<CodeTarget, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(CodeTarget::Auto);
    }
    if let Ok(p) = s.trim_start_matches(':').parse::<u16>() {
        if p > 0 {
            return Ok(CodeTarget::Port(p));
        }
    }
    if s.contains(':') && valid_ip_port(s) {
        return Ok(CodeTarget::Addr(s.to_string()));
    }
    Err("adb.pair.bad_target".into())
}

// ── the flow ────────────────────────────────────────────────────────────────

/// Everything the flow needs from the outside world.
pub trait AdbExec {
    fn mdns_services(&mut self) -> Result<String, String>;
    fn pair(&mut self, addr: &str, secret: &str) -> Result<String, String>;
    fn connect(&mut self, addr: &str) -> Result<String, String>;
    fn devices(&mut self) -> Result<String, String>;
    fn now_ms(&mut self) -> u64;
    fn sleep_ms(&mut self, ms: u64);
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Waiting,
    Pairing,
    Connecting,
    Done,
    Failed,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Progress {
    pub phase: Phase,
    /// Sentinel or adb's own text when `phase == Failed`.
    pub error: Option<String>,
    pub device: Option<AdbDevice>,
    /// The mDNS name the device answers to (stable across port changes).
    pub guid: Option<String>,
}

impl Progress {
    fn at(phase: Phase) -> Self {
        Progress {
            phase,
            error: None,
            device: None,
            guid: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Paired {
    pub device: AdbDevice,
    pub guid: Option<String>,
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::SeqCst) {
        Err(ERR_CANCELLED.into())
    } else {
        Ok(())
    }
}

fn services(exec: &mut dyn AdbExec) -> Vec<MdnsService> {
    exec.mdns_services().map(|o| parse_mdns(&o)).unwrap_or_default()
}

/// QR flow: wait for our pairing service, pair, connect.
pub fn run_qr(
    exec: &mut dyn AdbExec,
    name: &str,
    password: &str,
    cancel: &AtomicBool,
    timeout_ms: u64,
    on: &mut dyn FnMut(Progress),
) -> Result<Paired, String> {
    on(Progress::at(Phase::Waiting));
    let deadline = exec.now_ms() + timeout_ms;
    let addr = loop {
        check_cancel(cancel)?;
        if let Some(s) = services(exec)
            .into_iter()
            .find(|s| s.kind == ServiceKind::Pairing && s.name == name)
        {
            break s.addr;
        }
        if exec.now_ms() >= deadline {
            return Err(ERR_TIMEOUT.into());
        }
        exec.sleep_ms(POLL_MS);
    };
    pair_and_connect(exec, &addr, password, cancel, on)
}

/// Code flow: find the phone's pairing service (or use the typed address).
pub fn run_code(
    exec: &mut dyn AdbExec,
    code: &str,
    target: CodeTarget,
    cancel: &AtomicBool,
    on: &mut dyn FnMut(Progress),
) -> Result<Paired, String> {
    if !valid_code(code) {
        return Err(ERR_BAD_CODE.into());
    }
    on(Progress::at(Phase::Waiting));
    let addr = match target {
        CodeTarget::Addr(a) => a,
        other => {
            let deadline = exec.now_ms() + CODE_FIND_MS;
            loop {
                check_cancel(cancel)?;
                let pairing: Vec<MdnsService> = services(exec)
                    .into_iter()
                    .filter(|s| s.kind == ServiceKind::Pairing)
                    .filter(|s| match other {
                        CodeTarget::Port(p) => s.port() == Some(p),
                        _ => true,
                    })
                    .collect();
                match pairing.len() {
                    1 => break pairing[0].addr.clone(),
                    0 => {}
                    _ => return Err(ERR_AMBIGUOUS.into()),
                }
                if exec.now_ms() >= deadline {
                    return Err(ERR_NO_SERVICE.into());
                }
                exec.sleep_ms(POLL_MS);
            }
        }
    };
    pair_and_connect(exec, &addr, code, cancel, on)
}

fn pair_and_connect(
    exec: &mut dyn AdbExec,
    addr: &str,
    secret: &str,
    cancel: &AtomicBool,
    on: &mut dyn FnMut(Progress),
) -> Result<Paired, String> {
    check_cancel(cancel)?;
    on(Progress::at(Phase::Pairing));
    let guid = match parse_pair_output(&exec.pair(addr, secret).unwrap_or_else(|e| e)) {
        PairOutcome::Paired { guid } => guid,
        PairOutcome::WrongCode => return Err(ERR_WRONG_CODE.into()),
        PairOutcome::Failed(msg) => return Err(msg),
    };
    let mut p = Progress::at(Phase::Connecting);
    p.guid = guid.clone();
    on(p);
    let device = wait_connected(exec, host_of(addr), guid.as_deref(), cancel)?;
    Ok(Paired { device, guid })
}

/// Find the device among `adb devices` that belongs to this pairing: an mDNS
/// serial starting with the guid, or an `ip:port` serial on the phone's IP.
pub fn device_for(devices: &[AdbDevice], ip: &str, guid: Option<&str>) -> Option<AdbDevice> {
    let online = || devices.iter().filter(|d| d.state == "device");
    if let Some(g) = guid {
        if let Some(d) = online().find(|d| d.serial == g || d.serial.starts_with(&format!("{g}."))) {
            return Some(d.clone());
        }
    }
    online().find(|d| host_of(&d.serial) == ip && d.serial.contains(':')).cloned()
}

fn wait_connected(
    exec: &mut dyn AdbExec,
    ip: &str,
    guid: Option<&str>,
    cancel: &AtomicBool,
) -> Result<AdbDevice, String> {
    let start = exec.now_ms();
    let mut self_connected = false;
    loop {
        check_cancel(cancel)?;
        let devs = exec.devices().map(|o| parse_devices(&o)).unwrap_or_default();
        if let Some(d) = device_for(&devs, ip, guid) {
            return Ok(d);
        }
        let waited = exec.now_ms().saturating_sub(start);
        if !self_connected && waited >= SELF_CONNECT_AFTER_MS {
            // adb did not connect on its own — find the connect service on
            // the same phone (by guid, else by IP) and connect to it.
            let svc = services(exec).into_iter().find(|s| {
                s.kind == ServiceKind::Connect
                    && (guid.is_some_and(|g| s.name == g) || s.ip() == ip)
            });
            if let Some(s) = svc {
                let _ = exec.connect(&s.addr);
                self_connected = true;
            }
        }
        if waited >= CONNECT_WAIT_MS {
            return Err(ERR_NOT_CONNECTED.into());
        }
        exec.sleep_ms(POLL_MS);
    }
}

// ── the real adb ────────────────────────────────────────────────────────────

pub struct RealAdb;

impl AdbExec for RealAdb {
    fn mdns_services(&mut self) -> Result<String, String> {
        run(&["mdns", "services"], Duration::from_secs(5))
    }
    fn pair(&mut self, addr: &str, secret: &str) -> Result<String, String> {
        run(&["pair", addr, secret], Duration::from_secs(20))
    }
    fn connect(&mut self, addr: &str) -> Result<String, String> {
        run(&["connect", addr], Duration::from_secs(10))
    }
    fn devices(&mut self) -> Result<String, String> {
        run(&["devices", "-l"], Duration::from_secs(5))
    }
    fn now_ms(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
    fn sleep_ms(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// `adb mdns check` — whether wireless discovery can work at all.
pub fn mdns_check() -> bool {
    run(&["mdns", "check"], Duration::from_secs(5))
        .map(|o| mdns_available(&o))
        .unwrap_or(false)
}

/// One pairing at a time (Tauri-managed).
#[derive(Default)]
pub struct AdbPairState {
    pub running: AtomicBool,
    pub cancel: std::sync::Arc<AtomicBool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// The output of `adb mdns services` on the maintainer's Mac with an S24
    /// in the same WLAN (addresses from the RFC-1918 home range).
    const REAL_MDNS: &str = "List of discovered mdns services\n\
adb-RFCX10L7PVN-plyKTn\t_adb-tls-connect._tcp\t192.168.178.28:33169\n";

    #[test]
    fn parses_real_mdns_output() {
        let s = parse_mdns(REAL_MDNS);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].name, "adb-RFCX10L7PVN-plyKTn");
        assert_eq!(s[0].kind, ServiceKind::Connect);
        assert_eq!(s[0].ip(), "192.168.178.28");
        assert_eq!(s[0].port(), Some(33169));
    }

    #[test]
    fn parses_pairing_space_separated_and_ipv6_and_skips_noise() {
        let out = "List of discovered mdns services\n\
ir-abc234 _adb-tls-pairing._tcp. 192.168.1.20:41023\n\
\n\
* daemon started successfully\n\
printer _ipp._tcp 192.168.1.9:631\n\
adb-X-y\t_adb-tls-connect._tcp\t[fe80::1]:5555\n\
broken line\n";
        let s = parse_mdns(out);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].kind, ServiceKind::Pairing);
        assert_eq!(s[0].name, "ir-abc234");
        assert_eq!(s[1].ip(), "fe80::1");
        assert_eq!(s[1].port(), Some(5555));
    }

    #[test]
    fn mdns_check_recognises_the_daemon() {
        assert!(mdns_available("mdns daemon version [Openscreen discovery 0.0.0]\n"));
        assert!(!mdns_available("ERROR: mdns daemon unavailable"));
    }

    #[test]
    fn credentials_use_the_safe_alphabet_and_build_the_android_payload() {
        let mut rng = rand::rngs::mock::StepRng::new(7, 977);
        let c = new_credentials(&mut rng);
        assert!(c.name.starts_with("ir-") && c.name.len() == 9);
        assert_eq!(c.password.len(), 10);
        for ch in c.name[3..].chars().chain(c.password.chars()) {
            assert!(ALPHABET.contains(&(ch as u8)), "{ch}");
        }
        assert_eq!(
            c.payload,
            format!("WIFI:T:ADB;S:{};P:{};;", c.name, c.password)
        );
        // Two real draws differ.
        let mut r = rand::thread_rng();
        assert_ne!(new_credentials(&mut r).password, new_credentials(&mut r).password);
    }

    #[test]
    fn pair_output_is_classified() {
        assert_eq!(
            parse_pair_output("Successfully paired to 192.168.178.28:37495 [guid=adb-RFCX10L7PVN-plyKTn]\n"),
            PairOutcome::Paired { guid: Some("adb-RFCX10L7PVN-plyKTn".into()) }
        );
        assert_eq!(
            parse_pair_output("Successfully paired to 10.0.0.2:1234"),
            PairOutcome::Paired { guid: None }
        );
        assert_eq!(
            parse_pair_output("Failed: Wrong password or connection was dropped.\n"),
            PairOutcome::WrongCode
        );
        assert_eq!(
            parse_pair_output("error: protocol fault (couldn't read status message): Undefined error: 0"),
            PairOutcome::Failed("error: protocol fault (couldn't read status message): Undefined error: 0".into())
        );
    }

    #[test]
    fn code_and_target_validation() {
        assert!(valid_code("250909"));
        for bad in ["25090", "2509099", "25a909", "", "25 909"] {
            assert!(!valid_code(bad), "{bad}");
        }
        assert_eq!(parse_code_target(""), Ok(CodeTarget::Auto));
        assert_eq!(parse_code_target(":37495"), Ok(CodeTarget::Port(37495)));
        assert_eq!(parse_code_target("37495"), Ok(CodeTarget::Port(37495)));
        assert_eq!(
            parse_code_target("192.168.178.28:37495"),
            Ok(CodeTarget::Addr("192.168.178.28:37495".into()))
        );
        assert!(parse_code_target("evil; rm").is_err());
        assert!(parse_code_target("192.168.178.28").is_err());
    }

    // ── flow ──

    struct Fake {
        now: u64,
        /// One entry per mdns call; the last one repeats.
        mdns: VecDeque<String>,
        pair_out: String,
        paired_with: Vec<(String, String)>,
        connects: Vec<String>,
        /// devices output; becomes `after_connect` once `connect` ran or
        /// `auto_after` mdns-polls passed.
        devices_before: String,
        devices_after: String,
        auto_connect: bool,
        connected: bool,
        cancel_at: Option<u64>,
        cancel: std::sync::Arc<AtomicBool>,
    }

    impl Fake {
        fn new() -> Self {
            Fake {
                now: 0,
                mdns: VecDeque::new(),
                pair_out: "Successfully paired to 192.168.1.20:41023 [guid=adb-SER-Ab12]".into(),
                paired_with: vec![],
                connects: vec![],
                devices_before: "List of devices attached\n".into(),
                devices_after: "List of devices attached\nadb-SER-Ab12._adb-tls-connect._tcp device product:p model:SM_S928B device:e3q transport_id:3\n".into(),
                auto_connect: true,
                connected: false,
                cancel_at: None,
                cancel: Default::default(),
            }
        }
    }

    impl AdbExec for Fake {
        fn mdns_services(&mut self) -> Result<String, String> {
            Ok(if self.mdns.len() > 1 {
                self.mdns.pop_front().unwrap()
            } else {
                self.mdns.front().cloned().unwrap_or_default()
            })
        }
        fn pair(&mut self, addr: &str, secret: &str) -> Result<String, String> {
            self.paired_with.push((addr.into(), secret.into()));
            if self.auto_connect {
                self.connected = true;
            }
            Ok(self.pair_out.clone())
        }
        fn connect(&mut self, addr: &str) -> Result<String, String> {
            self.connects.push(addr.into());
            self.connected = true;
            Ok(format!("connected to {addr}"))
        }
        fn devices(&mut self) -> Result<String, String> {
            Ok(if self.connected { self.devices_after.clone() } else { self.devices_before.clone() })
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn sleep_ms(&mut self, ms: u64) {
            self.now += ms;
            if self.cancel_at.is_some_and(|t| self.now >= t) {
                self.cancel.store(true, Ordering::SeqCst);
            }
        }
    }

    fn pairing_line(name: &str) -> String {
        format!("List of discovered mdns services\n{name}\t_adb-tls-pairing._tcp\t192.168.1.20:41023\n")
    }

    #[test]
    fn qr_flow_waits_for_our_service_then_pairs_and_finds_the_device() {
        let mut f = Fake::new();
        f.mdns = VecDeque::from(vec![
            "List of discovered mdns services\n".into(),
            pairing_line("someone-else"),
            pairing_line("ir-abc234"),
        ]);
        let mut phases = vec![];
        let cancel = f.cancel.clone();
        let r = run_qr(&mut f, "ir-abc234", "pw", &cancel, QR_TIMEOUT_MS, &mut |p| phases.push(p.phase)).unwrap();
        assert_eq!(f.paired_with, vec![("192.168.1.20:41023".to_string(), "pw".to_string())]);
        assert_eq!(r.guid.as_deref(), Some("adb-SER-Ab12"));
        assert_eq!(r.device.model, "SM S928B");
        assert_eq!(phases, vec![Phase::Waiting, Phase::Pairing, Phase::Connecting]);
        assert!(f.connects.is_empty(), "adb connected on its own");
    }

    #[test]
    fn qr_flow_times_out_and_can_be_cancelled() {
        let mut f = Fake::new();
        f.mdns = VecDeque::from(vec![pairing_line("someone-else")]);
        let cancel = f.cancel.clone();
        let e = run_qr(&mut f, "ir-abc234", "pw", &cancel, 5_000, &mut |_| {}).unwrap_err();
        assert_eq!(e, ERR_TIMEOUT);
        assert!(f.paired_with.is_empty());

        let mut f = Fake::new();
        f.mdns = VecDeque::from(vec![pairing_line("someone-else")]);
        f.cancel_at = Some(2_000);
        let cancel = f.cancel.clone();
        let e = run_qr(&mut f, "ir-abc234", "pw", &cancel, QR_TIMEOUT_MS, &mut |_| {}).unwrap_err();
        assert_eq!(e, ERR_CANCELLED);
        assert!(f.now < QR_TIMEOUT_MS);
    }

    #[test]
    fn wrong_code_is_named() {
        let mut f = Fake::new();
        f.mdns = VecDeque::from(vec![pairing_line("adb-SER-Ab12")]);
        f.pair_out = "Failed: Wrong password or connection was dropped.".into();
        let cancel = f.cancel.clone();
        let e = run_code(&mut f, "250909", CodeTarget::Auto, &cancel, &mut |_| {}).unwrap_err();
        assert_eq!(e, ERR_WRONG_CODE);
    }

    #[test]
    fn code_flow_needs_six_digits_and_refuses_two_phones() {
        let mut f = Fake::new();
        let cancel = f.cancel.clone();
        assert_eq!(run_code(&mut f, "12", CodeTarget::Auto, &cancel, &mut |_| {}).unwrap_err(), ERR_BAD_CODE);

        let two = "List of discovered mdns services\n\
a\t_adb-tls-pairing._tcp\t192.168.1.20:41023\n\
b\t_adb-tls-pairing._tcp\t192.168.1.21:39000\n";
        let mut f = Fake::new();
        f.mdns = VecDeque::from(vec![two.to_string()]);
        let cancel = f.cancel.clone();
        assert_eq!(run_code(&mut f, "250909", CodeTarget::Auto, &cancel, &mut |_| {}).unwrap_err(), ERR_AMBIGUOUS);

        // The port the phone shows picks one.
        let mut f = Fake::new();
        f.mdns = VecDeque::from(vec![two.to_string()]);
        f.pair_out = "Successfully paired to 192.168.1.21:39000 [guid=adb-SER-Ab12]".into();
        let cancel = f.cancel.clone();
        run_code(&mut f, "250909", CodeTarget::Port(39000), &cancel, &mut |_| {}).unwrap();
        assert_eq!(f.paired_with[0].0, "192.168.1.21:39000");
    }

    #[test]
    fn code_flow_with_an_address_skips_discovery() {
        let mut f = Fake::new();
        let cancel = f.cancel.clone();
        run_code(&mut f, "250909", CodeTarget::Addr("192.168.1.20:41023".into()), &cancel, &mut |_| {}).unwrap();
        assert_eq!(f.paired_with[0], ("192.168.1.20:41023".to_string(), "250909".to_string()));
    }

    #[test]
    fn code_flow_without_any_service_says_so() {
        let mut f = Fake::new();
        f.mdns = VecDeque::from(vec!["List of discovered mdns services\n".to_string()]);
        let cancel = f.cancel.clone();
        assert_eq!(run_code(&mut f, "250909", CodeTarget::Auto, &cancel, &mut |_| {}).unwrap_err(), ERR_NO_SERVICE);
    }

    #[test]
    fn connects_itself_when_adb_does_not() {
        let mut f = Fake::new();
        f.auto_connect = false;
        f.mdns = VecDeque::from(vec![
            pairing_line("ir-abc234"),
            "List of discovered mdns services\nadb-SER-Ab12\t_adb-tls-connect._tcp\t192.168.1.20:37001\n".into(),
        ]);
        let cancel = f.cancel.clone();
        run_qr(&mut f, "ir-abc234", "pw", &cancel, QR_TIMEOUT_MS, &mut |_| {}).unwrap();
        assert_eq!(f.connects, vec!["192.168.1.20:37001".to_string()]);
    }

    #[test]
    fn a_device_that_never_comes_up_is_reported() {
        let mut f = Fake::new();
        f.auto_connect = false;
        f.mdns = VecDeque::from(vec![pairing_line("ir-abc234")]);
        let cancel = f.cancel.clone();
        let e = run_qr(&mut f, "ir-abc234", "pw", &cancel, QR_TIMEOUT_MS, &mut |_| {}).unwrap_err();
        assert_eq!(e, ERR_NOT_CONNECTED);
    }

    #[test]
    fn device_for_matches_guid_or_ip_and_ignores_offline() {
        let devs = parse_devices(
            "List of devices attached\n\
192.168.1.20:33169 device model:A\n\
adb-SER-Ab12._adb-tls-connect._tcp offline model:B\n\
emulator-5554 device model:C\n",
        );
        // guid device offline → falls back to the IP device
        assert_eq!(device_for(&devs, "192.168.1.20", Some("adb-SER-Ab12")).unwrap().serial, "192.168.1.20:33169");
        assert!(device_for(&devs, "10.0.0.9", Some("adb-OTHER")).is_none());
        // the emulator is never picked
        assert!(device_for(&devs, "emulator-5554", None).is_none());
    }
}
