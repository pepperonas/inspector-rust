//! Search-bar timers and alarms (`timer 12 min`, `alarm 7:30`).
//!
//! Every timer is a row in the `timers` table with its due time as wall-clock
//! milliseconds, so it survives a restart of the app. One scheduler thread
//! (`ir-timers`) fires whatever is due. It never sleeps longer than
//! [`MAX_WAIT_MS`] and compares against the WALL clock each time: a monotonic
//! sleep does not count the time the Mac spends asleep, so a timer that slept
//! through the night used to ring hours late.
//!
//! A timer that came due while the app was not running (or the Mac slept past
//! it) fires as soon as the app sees it; if it is more than [`MISSED_AFTER_MS`]
//! late its label says when it should have rung.
//!
//! Firing: the alarm style (`timer.alarm_style`) picks the loud overlay
//! (`alarm.rs`, default) or the legacy OS notification + sound + `timer-fired`
//! banner.

use parking_lot::{Condvar, Mutex};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Manager};

use crate::db::DbHandle;

/// Stable identity of a timer; the frontend round-trips it when cancelling.
pub type TimerId = u64;

/// The scheduler checks the wall clock at least this often while a timer is
/// pending, so a Mac waking from sleep rings an overdue timer within seconds.
pub const MAX_WAIT_MS: u64 = 5_000;
/// A timer this late is announced as missed ("should have rung at …").
pub const MISSED_AFTER_MS: i64 = 60_000;
/// After app start, give the windows a moment before overdue timers ring.
const START_DELAY: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub id: TimerId,
    pub label: String,
    pub fires_at_ms: i64,
}

/// Frontend snapshot (footer count).
#[derive(Clone, Debug, Serialize)]
pub struct TimerView {
    pub id: TimerId,
    pub label: String,
    pub remaining_secs: i64,
    pub fires_at_ms: i64,
}

#[derive(Default)]
struct Inner {
    timers: Vec<Pending>,
    db: Option<DbHandle>,
}

/// Tauri-managed singleton.
#[derive(Default)]
pub struct TimerRegistry {
    inner: Mutex<Inner>,
    wake: Condvar,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static SCHEDULER: AtomicBool = AtomicBool::new(false);

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ── Storage ──────────────────────────────────────────────────────────────

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS timers (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            label       TEXT NOT NULL,
            fires_at_ms INTEGER NOT NULL,
            created_ms  INTEGER NOT NULL
        );",
    )
}

fn db_insert(conn: &Connection, label: &str, fires_at_ms: i64, now: i64) -> rusqlite::Result<TimerId> {
    conn.execute(
        "INSERT INTO timers (label, fires_at_ms, created_ms) VALUES (?1, ?2, ?3)",
        params![label, fires_at_ms, now],
    )?;
    Ok(conn.last_insert_rowid() as TimerId)
}

fn db_delete(conn: &Connection, id: TimerId) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM timers WHERE id = ?1", params![id as i64])?;
    Ok(())
}

fn db_load(conn: &Connection) -> rusqlite::Result<Vec<Pending>> {
    let mut stmt = conn.prepare("SELECT id, label, fires_at_ms FROM timers ORDER BY fires_at_ms, id")?;
    let rows = stmt.query_map([], |r| {
        Ok(Pending {
            id: r.get::<_, i64>(0)? as TimerId,
            label: r.get(1)?,
            fires_at_ms: r.get(2)?,
        })
    })?;
    rows.collect()
}

// ── Pure rules ───────────────────────────────────────────────────────────

/// How long the scheduler may wait: until the next timer, at most
/// [`MAX_WAIT_MS`]; `None` = nothing pending, wait until woken.
pub fn wait_ms(timers: &[Pending], now: i64) -> Option<u64> {
    let next = timers.iter().map(|t| t.fires_at_ms).min()?;
    Some(((next - now).max(0) as u64).min(MAX_WAIT_MS))
}

/// Remove and return every timer due at `now`, earliest first.
pub fn split_due(timers: &mut Vec<Pending>, now: i64) -> Vec<Pending> {
    let (mut due, rest): (Vec<_>, Vec<_>) = timers.drain(..).partition(|t| t.fires_at_ms <= now);
    *timers = rest;
    due.sort_by_key(|t| (t.fires_at_ms, t.id));
    due
}

pub fn is_missed(fires_at_ms: i64, now: i64) -> bool {
    now - fires_at_ms > MISSED_AFTER_MS
}

// ── Registry ─────────────────────────────────────────────────────────────

/// Connect the registry to the database and load the timers stored there.
pub fn attach_db(reg: &TimerRegistry, db: DbHandle) {
    let loaded = db_load(&db.lock()).unwrap_or_else(|e| {
        tracing::warn!("timers: could not load stored timers: {e}");
        Vec::new()
    });
    let mut g = reg.inner.lock();
    for p in loaded {
        if !g.timers.iter().any(|t| t.id == p.id) {
            g.timers.push(p);
        }
    }
    g.db = Some(db);
    drop(g);
    reg.wake.notify_all();
}

/// Add a timer due `seconds` from now. Returns its id.
pub fn start(reg: &TimerRegistry, seconds: u64, label: String) -> Result<TimerId, String> {
    start_at(reg, now_ms().saturating_add((seconds as i64).saturating_mul(1000)), label)
}

/// Add a timer due at the wall-clock time `fires_at_ms`.
pub fn start_at(reg: &TimerRegistry, fires_at_ms: i64, label: String) -> Result<TimerId, String> {
    let mut g = reg.inner.lock();
    let id = match &g.db {
        Some(db) => db_insert(&db.lock(), &label, fires_at_ms, now_ms())
            .map_err(|e| format!("could not store the timer: {e}"))?,
        None => NEXT_ID.fetch_add(1, Ordering::Relaxed),
    };
    g.timers.push(Pending { id, label, fires_at_ms });
    drop(g);
    reg.wake.notify_all();
    Ok(id)
}

/// Cancel a pending timer. `false` if the id is unknown (already fired).
pub fn cancel(reg: &TimerRegistry, id: TimerId) -> bool {
    let mut g = reg.inner.lock();
    let before = g.timers.len();
    g.timers.retain(|t| t.id != id);
    let removed = g.timers.len() != before;
    if removed {
        if let Some(db) = &g.db {
            if let Err(e) = db_delete(&db.lock(), id) {
                tracing::warn!("timers: could not delete timer {id}: {e}");
            }
        }
    }
    drop(g);
    reg.wake.notify_all();
    removed
}

pub fn list(reg: &TimerRegistry) -> Vec<TimerView> {
    list_at(reg, now_ms())
}

fn list_at(reg: &TimerRegistry, now: i64) -> Vec<TimerView> {
    let mut out: Vec<TimerView> = reg
        .inner
        .lock()
        .timers
        .iter()
        .map(|t| TimerView {
            id: t.id,
            label: t.label.clone(),
            remaining_secs: ((t.fires_at_ms - now).max(0) + 999) / 1000,
            fires_at_ms: t.fires_at_ms,
        })
        .collect();
    out.sort_by_key(|t| (t.fires_at_ms, t.id));
    out
}

/// Take every timer due at `now` out of the registry and the database.
pub fn take_due(reg: &TimerRegistry, now: i64) -> Vec<Pending> {
    let mut g = reg.inner.lock();
    let due = split_due(&mut g.timers, now);
    if let Some(db) = &g.db {
        let conn = db.lock();
        for p in &due {
            if let Err(e) = db_delete(&conn, p.id) {
                tracing::warn!("timers: could not delete fired timer {}: {e}", p.id);
            }
        }
    }
    due
}

/// Start the scheduler thread (once).
pub fn start_scheduler(app: AppHandle) {
    if SCHEDULER.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new().name("ir-timers".into()).spawn(move || {
        std::thread::sleep(START_DELAY);
        loop {
            let Some(reg) = app.try_state::<TimerRegistry>() else {
                std::thread::sleep(Duration::from_secs(1));
                continue;
            };
            let now = now_ms();
            let due = take_due(&reg, now);
            if !due.is_empty() {
                for p in due {
                    fire(&app, p, now);
                }
                let _ = app.emit("timers-changed", ());
                continue;
            }
            let mut g = reg.inner.lock();
            // Re-check under the lock: a timer added between `take_due` and
            // here must not be slept past.
            match wait_ms(&g.timers, now_ms()) {
                Some(0) => {}
                Some(ms) => {
                    reg.wake.wait_for(&mut g, Duration::from_millis(ms));
                }
                None => reg.wake.wait(&mut g),
            }
        }
    });
    if let Err(e) = spawned {
        SCHEDULER.store(false, Ordering::SeqCst);
        tracing::error!("timers: could not start the scheduler: {e}");
    }
}

fn clock_label(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|t| t.format("%H:%M").to_string())
        .unwrap_or_default()
}

fn fire(app: &AppHandle, p: Pending, now: i64) {
    let label = if is_missed(p.fires_at_ms, now) {
        crate::i18n::tf(
            "timer.missed",
            &[("label", &p.label), ("time", &clock_label(p.fires_at_ms))],
        )
    } else {
        p.label
    };
    tracing::info!("timers: timer {} fired", p.id);

    // Alarm style (default = the loud dismiss-to-stop overlay; legacy = the OS
    // notification). Read from settings, defaulting to "overlay".
    let style = app
        .try_state::<DbHandle>()
        .map(|db| {
            crate::settings::get_or(&db, "timer.alarm_style", "overlay")
                .unwrap_or_else(|_| "overlay".to_string())
        })
        .unwrap_or_else(|| "overlay".to_string());

    if style == "notification" {
        notify_visual(&label);
        notify_audio();
        let _ = app.emit("timer-fired", serde_json::json!({ "id": p.id, "label": label }));
    } else {
        crate::alarm::start(app, label);
    }
}

#[cfg(target_os = "macos")]
fn notify_visual(label: &str) {
    // `display notification` via osascript shows a native macOS
    // notification (top-right corner, with sound effect if the
    // system has one). Works regardless of whether our popup is
    // open. Sanitise the label so a quote in the user's input
    // can't break the AppleScript string literal.
    let safe_label = label.replace('"', "'").replace('\\', "/");
    let body = crate::i18n::tf("timer.notif_body", &[("label", &safe_label)]).replace('"', "'");
    let subtitle = crate::i18n::t("timer.notif_subtitle").replace('"', "'");
    let script = format!(
        r#"display notification "{body}" with title "Inspector Rust" subtitle "{subtitle}""#
    );
    let _ = std::process::Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(&script)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(target_os = "linux")]
fn notify_visual(label: &str) {
    // libnotify's `notify-send` is present on essentially every desktop Linux
    // and shows a real OS notification regardless of whether our popup is open.
    let subtitle = crate::i18n::t("timer.notif_subtitle");
    let body = crate::i18n::tf("timer.notif_body", &[("label", label)]);
    let _ = std::process::Command::new("notify-send")
        .arg("--app-name=Inspector Rust")
        .arg(&subtitle)
        .arg(&body)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(target_os = "windows")]
fn notify_visual(label: &str) {
    // Best-effort WinRT toast via PowerShell — no extra crate / plugin needed.
    // Sanitise the label so it can't break out of the string literal.
    // (Windows runtime-unverified.)
    let safe = label.replace('\'', " ").replace(['\r', '\n'], " ");
    let body = crate::i18n::tf("timer.notif_body", &[("label", &safe)])
        .replace('\'', " ")
        .replace(['\r', '\n'], " ");
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] > $null; \
         $t=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
         $x=$t.GetElementsByTagName('text'); \
         $x.Item(0).AppendChild($t.CreateTextNode('Inspector Rust')) > $null; \
         $x.Item(1).AppendChild($t.CreateTextNode('{body}')) > $null; \
         $toast=[Windows.UI.Notifications.ToastNotification]::new($t); \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Inspector Rust').Show($toast)"
    );
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn notify_visual(_label: &str) {
    // No native notification surface; the `timer-fired` event + popup banner
    // remain the fallback.
}

#[cfg(target_os = "macos")]
fn notify_audio() {
    // `afplay` is the standard macOS CLI sound player; the Glass
    // sound is a default in /System/Library/Sounds, always present.
    // `spawn` (not `status`) so we don't block — afplay can take
    // ~500 ms to finish playing and we want the worker to exit
    // immediately.
    let _ = std::process::Command::new("/usr/bin/afplay")
        .arg("/System/Library/Sounds/Glass.aiff")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(target_os = "linux")]
fn notify_audio() {
    // Best-effort: the freedesktop "complete" sound via the theme player, then
    // a direct paplay of the standard ogg as a fallback. Either may be absent;
    // both are spawned non-blocking and failures are ignored.
    if std::process::Command::new("canberra-gtk-play")
        .args(["-i", "complete"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_err()
    {
        let _ = std::process::Command::new("paplay")
            .arg("/usr/share/sounds/freedesktop/stereo/complete.oga")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

#[cfg(target_os = "windows")]
fn notify_audio() {
    // Play the system "Asterisk" sound via PowerShell — no crate needed.
    // (Windows runtime-unverified.)
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "[System.Media.SystemSounds]::Asterisk.Play()",
        ])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn notify_audio() {
    // No portable audio path on other platforms.
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn p(id: TimerId, at: i64) -> Pending {
        Pending { id, label: format!("t{id}"), fires_at_ms: at }
    }

    fn mem_db() -> DbHandle {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        Arc::new(parking_lot::Mutex::new(conn))
    }

    #[test]
    fn nothing_pending_means_wait_until_woken() {
        assert_eq!(wait_ms(&[], 1_000), None);
    }

    #[test]
    fn the_wait_is_capped_so_a_wake_from_sleep_is_noticed() {
        // Ten hours ahead: still re-check the wall clock every few seconds.
        assert_eq!(wait_ms(&[p(1, 36_000_000)], 0), Some(MAX_WAIT_MS));
        assert_eq!(wait_ms(&[p(1, 1_200)], 1_000), Some(200));
        assert_eq!(wait_ms(&[p(1, 900), p(2, 50_000)], 1_000), Some(0));
    }

    #[test]
    fn split_due_takes_only_what_is_due_earliest_first() {
        let mut v = vec![p(3, 500), p(1, 2_000), p(2, 100)];
        let due = split_due(&mut v, 500);
        assert_eq!(due.iter().map(|t| t.id).collect::<Vec<_>>(), vec![2, 3]);
        assert_eq!(v, vec![p(1, 2_000)]);
    }

    #[test]
    fn missed_only_beyond_a_minute() {
        assert!(!is_missed(0, MISSED_AFTER_MS));
        assert!(is_missed(0, MISSED_AFTER_MS + 1));
    }

    #[test]
    fn timers_survive_a_restart() {
        let db = mem_db();
        let reg = TimerRegistry::default();
        attach_db(&reg, db.clone());
        let a = start_at(&reg, 10_000, "Tee".into()).unwrap();
        let b = start_at(&reg, 20_000, "Zahnarzt".into()).unwrap();
        assert!(cancel(&reg, a));

        // A fresh registry on the same database = the next app start.
        let reg2 = TimerRegistry::default();
        attach_db(&reg2, db);
        let v = list_at(&reg2, 0);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].id, b);
        assert_eq!(v[0].label, "Zahnarzt");
        assert_eq!(v[0].fires_at_ms, 20_000);
    }

    #[test]
    fn a_fired_timer_is_gone_from_the_database() {
        let db = mem_db();
        let reg = TimerRegistry::default();
        attach_db(&reg, db.clone());
        start_at(&reg, 1_000, "a".into()).unwrap();
        start_at(&reg, 9_000, "b".into()).unwrap();
        let due = take_due(&reg, 5_000);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].label, "a");
        assert_eq!(db_load(&db.lock()).unwrap().len(), 1);
        assert!(take_due(&reg, 5_000).is_empty());
    }

    #[test]
    fn an_overdue_stored_timer_is_due_right_after_start() {
        // Due while the app was not running: fires at the first check.
        let db = mem_db();
        db_insert(&db.lock(), "verschlafen", 1_000, 0).unwrap();
        let reg = TimerRegistry::default();
        attach_db(&reg, db);
        let due = take_due(&reg, 3_600_000);
        assert_eq!(due.len(), 1);
        assert!(is_missed(due[0].fires_at_ms, 3_600_000));
    }

    #[test]
    fn cancel_of_an_unknown_id_is_false() {
        let reg = TimerRegistry::default();
        assert!(!cancel(&reg, 12345));
    }

    #[test]
    fn remaining_seconds_round_up_and_never_go_negative() {
        let reg = TimerRegistry::default();
        start_at(&reg, 1_500, "x".into()).unwrap();
        start_at(&reg, 100, "y".into()).unwrap();
        let v = list_at(&reg, 1_000);
        assert_eq!(v[0].remaining_secs, 0);
        assert_eq!(v[1].remaining_secs, 1);
    }
}
