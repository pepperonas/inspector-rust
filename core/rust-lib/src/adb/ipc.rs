//! IPC for wireless pairing and remembered phones.
//!
//! Every command that spawns adb is async + `spawn_blocking`; pairing itself
//! runs on its own thread and reports through the `adb-pair-progress` event,
//! because the user may need minutes to find the menu on the phone.

use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};

use super::devices::{self, Remembered, KEY_AUTO_RECONNECT, KEY_DEVICES, KEY_SELECTED};
use super::pair::{self, AdbPairState, CodeTarget, Paired, Phase, Progress};
use crate::db::DbHandle;
use crate::settings;

pub const EVENT_PAIR: &str = "adb-pair-progress";
pub const EVENT_DEVICES: &str = "adb-devices-changed";

fn remembered(db: &DbHandle) -> Vec<Remembered> {
    devices::parse_remembered(settings::get(db, KEY_DEVICES).ok().flatten().as_deref())
}

fn save_remembered(db: &DbHandle, list: &[Remembered]) -> Result<(), String> {
    let json = serde_json::to_string(list).map_err(|e| e.to_string())?;
    settings::set(db, KEY_DEVICES, &json).map_err(|e| e.to_string())?;
    wake_reconnect();
    Ok(())
}

/// Reconnecting is OFF unless the user switched it on: mDNS names can be
/// claimed by any device in the Wi-Fi (adb's own auto-connect is unaffected).
pub fn auto_reconnect(db: &DbHandle) -> bool {
    settings::get(db, KEY_AUTO_RECONNECT).ok().flatten().as_deref() == Some("1")
}

#[derive(serde::Serialize)]
pub struct AdbOverview {
    pub found: bool,
    /// One row per phone (a phone listed under its address AND its mDNS
    /// name shows once).
    pub devices: Vec<super::AdbDevice>,
    pub remembered: Vec<Remembered>,
    pub selected: Option<String>,
    pub recording: bool,
    pub pairing: bool,
}

#[tauri::command]
pub async fn adb_overview(
    db: State<'_, DbHandle>,
    rec: State<'_, super::AdbRecordState>,
    pairing: State<'_, AdbPairState>,
) -> Result<AdbOverview, String> {
    let recording = super::record_active(&rec);
    let pairing = pairing.running.load(Ordering::SeqCst);
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let found = super::adb_path().is_some();
        let devices = if found {
            let raw = super::list_devices().unwrap_or_default();
            if raw.iter().any(|d| d.wifi) {
                devices::dedup_devices(&raw, &devices::mdns_services())
            } else {
                raw
            }
        } else {
            vec![]
        };
        Ok(AdbOverview {
            found,
            devices,
            remembered: remembered(&db),
            selected: settings::get(&db, KEY_SELECTED).ok().flatten(),
            recording,
            pairing,
        })
    })
    .await
    .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub fn adb_select(db: State<'_, DbHandle>, serial: String) -> Result<(), String> {
    if !super::valid_serial(&serial) {
        return Err("invalid serial".into());
    }
    settings::set(&db, KEY_SELECTED, &serial).map_err(|e| e.to_string())
}

/// Start the QR flow; returns what the QR must encode.
#[tauri::command]
pub fn adb_pair_qr_start(
    app: AppHandle,
    state: State<'_, AdbPairState>,
) -> Result<pair::QrCredentials, String> {
    let creds = pair::new_credentials(&mut rand::thread_rng());
    let (name, password) = (creds.name.clone(), creds.password.clone());
    spawn_pairing(&app, &state, move |exec, cancel, on| {
        pair::run_qr(exec, &name, &password, cancel, pair::QR_TIMEOUT_MS, on)
    })?;
    Ok(creds)
}

/// Code fallback: six digits + optionally `ip:port` or the port the phone shows.
#[tauri::command]
pub fn adb_pair_code(
    app: AppHandle,
    state: State<'_, AdbPairState>,
    code: String,
    target: String,
) -> Result<(), String> {
    let code = code.trim().to_string();
    if !pair::valid_code(&code) {
        return Err(pair::ERR_BAD_CODE.into());
    }
    let target = pair::parse_code_target(&target)?;
    spawn_pairing(&app, &state, move |exec, cancel, on| {
        pair::run_code(exec, &code, target_clone(&target), cancel, on)
    })
}

fn target_clone(t: &CodeTarget) -> CodeTarget {
    match t {
        CodeTarget::Auto => CodeTarget::Auto,
        CodeTarget::Port(p) => CodeTarget::Port(*p),
        CodeTarget::Addr(a) => CodeTarget::Addr(a.clone()),
    }
}

#[tauri::command]
pub fn adb_pair_cancel(state: State<'_, AdbPairState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn adb_mdns_ok() -> bool {
    pair::mdns_check()
}

fn spawn_pairing<F>(app: &AppHandle, state: &AdbPairState, flow: F) -> Result<(), String>
where
    F: FnOnce(
            &mut dyn pair::AdbExec,
            &std::sync::atomic::AtomicBool,
            &mut dyn FnMut(Progress),
        ) -> Result<Paired, String>
        + Send
        + 'static,
{
    if super::adb_path().is_none() {
        return Err(super::ERR_NO_ADB.into());
    }
    if state.running.swap(true, Ordering::SeqCst) {
        // A new start replaces the running attempt (a fresh QR was asked for).
        state.cancel.store(true, Ordering::SeqCst);
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if !state.running.load(Ordering::SeqCst) {
                break;
            }
        }
        if state.running.swap(true, Ordering::SeqCst) {
            return Err(pair::ERR_BUSY.into());
        }
    }
    // The old attempt (if any) has stopped, so the flag can be reset and
    // handed to this one; `adb_pair_cancel` sets it.
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let app = app.clone();
    std::thread::Builder::new()
        .name("ir-adb-pair".into())
        .spawn(move || {
            let emit_app = app.clone();
            let mut on = move |p: Progress| {
                let _ = emit_app.emit(EVENT_PAIR, &p);
            };
            let result = flow(&mut pair::RealAdb, &cancel, &mut on);
            let progress = match result {
                Ok(paired) => {
                    finish(&app, &paired);
                    Progress {
                        phase: Phase::Done,
                        error: None,
                        device: Some(paired.device),
                        guid: paired.guid,
                    }
                }
                Err(e) => Progress {
                    phase: Phase::Failed,
                    error: Some(e),
                    device: None,
                    guid: None,
                },
            };
            if let Some(st) = app.try_state::<AdbPairState>() {
                st.running.store(false, Ordering::SeqCst);
            }
            let _ = app.emit(EVENT_PAIR, &progress);
            let _ = app.emit(EVENT_DEVICES, ());
        })
        .map_err(|e| {
            state.running.store(false, Ordering::SeqCst);
            e.to_string()
        })?;
    Ok(())
}

/// Remember the phone and select it.
fn finish(app: &AppHandle, paired: &Paired) {
    let Some(db) = app.try_state::<DbHandle>() else { return };
    let guid = paired.guid.clone().or_else(|| {
        paired
            .device
            .serial
            .split_once("._adb-tls-connect.")
            .map(|(g, _)| g.to_string())
    });
    if let Some(guid) = guid {
        let entry = Remembered {
            guid,
            model: paired.device.model.clone(),
            name: String::new(),
            last_seen_ms: now_ms(),
        };
        let list = devices::remember(&remembered(&db), entry);
        if let Err(e) = save_remembered(&db, &list) {
            tracing::warn!("adb: could not remember the paired phone: {e}");
        }
    }
    let _ = settings::set(&db, KEY_SELECTED, &paired.device.serial);
    tracing::info!("adb: paired {}", paired.device.model);
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[tauri::command]
pub fn adb_forget(app: AppHandle, db: State<'_, DbHandle>, guid: String) -> Result<Vec<Remembered>, String> {
    let list = devices::forget(&remembered(&db), &guid);
    save_remembered(&db, &list)?;
    let _ = app.emit(EVENT_DEVICES, ());
    Ok(list)
}

#[tauri::command]
pub fn adb_rename(db: State<'_, DbHandle>, guid: String, name: String) -> Result<Vec<Remembered>, String> {
    let list = devices::rename(&remembered(&db), &guid, &name);
    save_remembered(&db, &list)?;
    Ok(list)
}

static RECONNECT_WAKER: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<()>>> =
    std::sync::OnceLock::new();

fn wake_reconnect() {
    if let Some(tx) = RECONNECT_WAKER.get() {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(());
        }
    }
}

#[tauri::command]
pub fn get_adb_auto_reconnect(db: State<'_, DbHandle>) -> bool {
    auto_reconnect(&db)
}

#[tauri::command]
pub fn set_adb_auto_reconnect(db: State<'_, DbHandle>, enabled: bool) -> Result<(), String> {
    settings::set(&db, KEY_AUTO_RECONNECT, if enabled { "1" } else { "0" })
        .map_err(|e| e.to_string())?;
    wake_reconnect();
    Ok(())
}

/// Background thread: every 15 s, reconnect remembered phones adb has lost.
/// Parks with zero wakeups / DB locks when no phones are remembered or
/// auto-reconnect is disabled; woken by `save_remembered` / `set_adb_auto_reconnect`.
pub fn start_reconnect(app: AppHandle) {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = RECONNECT_WAKER.set(std::sync::Mutex::new(tx));
    let _ = std::thread::Builder::new()
        .name("ir-adb-reconnect".into())
        .spawn(move || {
            let _ = rx.recv_timeout(std::time::Duration::from_secs(20));
            loop {
                let mut should_poll = false;
                if let Some(db) = app.try_state::<DbHandle>() {
                    let list = remembered(&db);
                    let enabled = !list.is_empty() && auto_reconnect(&db);
                    should_poll = enabled;
                    let busy = app
                        .try_state::<AdbPairState>()
                        .is_some_and(|s| s.running.load(Ordering::SeqCst));
                    if enabled && !busy && super::adb_path().is_some() {
                        let done = devices::reconnect_tick(&list);
                        if !done.is_empty() {
                            tracing::info!("adb: reconnected {} phone(s)", done.len());
                            let _ = app.emit(EVENT_DEVICES, ());
                        }
                    }
                }
                if should_poll {
                    let _ = rx.recv_timeout(devices::RECONNECT_EVERY);
                    while rx.try_recv().is_ok() {}
                } else if rx.recv().is_err() {
                    break;
                } else {
                    while rx.try_recv().is_ok() {}
                }
            }
        });
}
