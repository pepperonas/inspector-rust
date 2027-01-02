use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::auto_expand;
use crate::backup::{self, BackupImportResult};
use crate::cleaner;
use crate::clipboard_watcher::WatcherState;
use crate::cutout_ml;
use crate::db::{self, DbHandle};
#[cfg(target_os = "linux")]
use crate::desktop_shortcuts;
use crate::expander;
use crate::gestures;
use crate::hotkey::{self, ExpanderShortcutState};
use crate::keepalive;
use crate::meme;
use crate::models::ClipEntry;
use crate::notes::{self, Note};
use crate::ocr;
use crate::paste;
use crate::recolor;
use crate::region_picker;
use crate::screen_recording;
use crate::seed;
use crate::settings;
use crate::snippets::{self, ImportResult, Snippet};
use crate::ui_state::UiState;

fn map_err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ── Clipboard history ────────────────────────────────────────────────────────

#[tauri::command]
pub async fn get_history(
    db: State<'_, DbHandle>,
    limit: usize,
    offset: usize,
) -> Result<Vec<ClipEntry>, String> {
    // Slim list: omits the (multi-MB) image blobs the list view never renders.
    // The PreviewPanel fetches a selected image's data on demand via `get_clip`.
    // Off the main thread: it decrypts up to `limit` rows on every popup open.
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || db::list_slim(&db, limit, offset).map_err(map_err))
        .await
        .map_err(map_err)?
}

/// Fetch a single history entry **with its full payload** (including the image
/// blob the slim list omits). Used by the preview when an image clip is
/// selected.
/// The app's version (tauri.conf.json `version`). A CUSTOM command on purpose:
/// custom commands are not ACL-governed, whereas the plugin route
/// (`@tauri-apps/api/app` → `plugin:app|version`) depends on the capability's
/// `core:app:default` set actually granting it — the same set-vs-explicit trap
/// that silently broke `listen` (see CLAUDE.md, "Tauri events"). The footer's
/// version chip swallowed that rejection and simply never appeared.
#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn get_clip(db: State<'_, DbHandle>, id: i64) -> Result<Option<ClipEntry>, String> {
    // Off the main thread: an image clip is several MB to decrypt and serialise.
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || db::get(&db, id).map_err(map_err))
        .await
        .map_err(map_err)?
}

#[tauri::command]
pub async fn search_history(
    db: State<'_, DbHandle>,
    query: String,
    limit: usize,
) -> Result<Vec<ClipEntry>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Search across ALL stored history rows (not just the top 1,000) in
        // batched chunks, decrypting outside `db.lock()`, matching multi-word
        // tokens against both `content_text` and `note`.
        let raw_q = query.trim();
        if raw_q.is_empty() {
            return db::list_slim(&db, limit.min(1000), 0).map_err(map_err);
        }
        let tokens: Vec<String> = raw_q
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .collect();
        let mut out = Vec::with_capacity(limit.min(200));
        let mut offset = 0usize;
        const BATCH: usize = 1000;
        while out.len() < limit {
            let page = db::list_slim(&db, BATCH, offset).map_err(map_err)?;
            let count = page.len();
            for entry in page {
                let text_l = entry.content_text.to_lowercase();
                let note_l = entry.note.as_deref().unwrap_or("").to_lowercase();
                if tokens.iter().all(|tok| text_l.contains(tok) || note_l.contains(tok)) {
                    out.push(entry);
                    if out.len() >= limit {
                        break;
                    }
                }
            }
            if count < BATCH {
                break;
            }
            offset += BATCH;
        }
        Ok(out)
    })
    .await
    .map_err(map_err)?
}

/// Settings key controlling whether HTML / RTF clipboard entries get
/// downgraded to plain text on paste. Defaults to `true` — most users
/// want to drop the source app's styling when pasting elsewhere.
const KEY_PLAIN_TEXT_ONLY: &str = "paste.plain_text_only";

/// Settings key for the history list's lineage rails — the git-graph-style
/// coloured paths that connect a derived copy (plain text / a text transform)
/// to the clip it was made from. Defaults to `true`; purely decorative, so it
/// can be switched off without changing any behaviour.
const KEY_LINEAGE_HIGHLIGHT: &str = "history.lineage_highlight";

/// When false (the default), the OCR pipeline persists only the
/// recognised text to history — the source PNG is captured for the
/// recognition step and then discarded. When true, the PNG is also
/// upserted as a history entry (the pre-v0.26.3 behaviour, opt-in via
/// Settings → Capture → "Keep OCR source image in history").
const KEY_OCR_SAVE_SOURCE: &str = "ocr.save_source_image";

/// Persisted list of key-name strings (e.g. `["i", "r"]`) that the
/// user must press simultaneously to release the input lock. Default
/// is `["i", "r"]` — hold `i`, press `r`. Stored as a JSON array.
const KEY_INPUT_LOCK_CHORD: &str = "input_lock.unlock_keys";

/// Sentinel error string the frontend recognises and presents as the
/// "Accessibility access required" toast. Kept stable so the JS side
/// can switch on it without parsing localized text.
const ERR_NO_ACCESSIBILITY: &str = "ax.permission_denied";

/// Same shape as `ERR_NO_ACCESSIBILITY` but for the **Screen Recording**
/// TCC policy — required by the OCR pipeline because `screencapture -i`
/// is attributed to Inspector Rust and macOS denies the capture without the
/// permission. Without this signal the OCR shortcut would silently
/// fail and the user would have no way to figure out why.
const ERR_NO_SCREEN_RECORDING: &str = "screen.permission_denied";

/// Bail-out helper: returns `Err(ERR_NO_ACCESSIBILITY)` when
/// `accessibility_granted()` is false, so paste IPCs short-circuit
/// before reaching enigo. Without this guard, paste actions on an
/// untrusted process would just silently no-op (because we now pass
/// `open_prompt_to_get_permissions = false` to enigo) — the user
/// wouldn't know why nothing happened. With this guard, the frontend
/// gets a structured error and can show a helpful toast.
fn require_accessibility() -> Result<(), String> {
    if expander::accessibility_granted() {
        Ok(())
    } else {
        Err(ERR_NO_ACCESSIBILITY.to_string())
    }
}

/// Default behaviour: respects the `paste.plain_text_only` setting. For
/// HTML / RTF entries with the setting on, pastes the plain-text
/// preview (`content_text`) instead of the formatted payload.
/// Image / Files entries are unaffected — they're always pasted as-is.
#[tauri::command]
pub fn paste_entry(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    id: i64,
) -> Result<(), String> {
    require_accessibility()?;
    let entry = db::get(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "entry not found".to_string())?;

    let plain_only = settings::get_bool(&db, KEY_PLAIN_TEXT_ONLY, true).unwrap_or(true);

    hotkey::hide_popup(&app);
    if plain_only
        && matches!(
            entry.content_type,
            crate::models::ContentType::Html | crate::models::ContentType::Rtf
        )
    {
        // Mark + write the plain-text downgrade so the watcher skips
        // capturing this back as a duplicate Text clip.
        watcher.mark_self_write(crate::models::ContentType::Text, &entry.content_text);
        paste::paste_text(&entry.content_text).map_err(map_err)?;
    } else {
        watcher.mark_self_write(entry.content_type, &entry.content_data);
        paste::paste_entry(&entry).map_err(map_err)?;
    }
    // Pasting is a *use* — bump recency so the entry floats back to the top of
    // the history, and tell the frontend so the list reorders right away
    // instead of only on the next popup open (v0.93.1).
    db::touch(&db, id).map_err(map_err)?;
    let _ = app.emit("clipboard-changed", ());
    Ok(())
}

/// Read the current value of `paste.plain_text_only` (default `true`).
#[tauri::command]
pub fn get_paste_plain_text_only(db: State<'_, DbHandle>) -> Result<bool, String> {
    settings::get_bool(&db, KEY_PLAIN_TEXT_ONLY, true).map_err(map_err)
}

/// Whether the history list draws the git-graph lineage rails that connect a
/// derived copy (plain text / a text transform) to the clip it came from
/// (v0.93.1, default on).
#[tauri::command]
pub fn get_lineage_highlight(db: State<'_, DbHandle>) -> Result<bool, String> {
    settings::get_bool(&db, KEY_LINEAGE_HIGHLIGHT, true).map_err(map_err)
}

/// Persist a new value for `history.lineage_highlight`.
#[tauri::command]
pub fn set_lineage_highlight(db: State<'_, DbHandle>, value: bool) -> Result<(), String> {
    settings::set(
        &db,
        KEY_LINEAGE_HIGHLIGHT,
        if value { "true" } else { "false" },
    )
    .map_err(map_err)
}

/// Persist a new value for `paste.plain_text_only`.
#[tauri::command]
pub fn set_paste_plain_text_only(db: State<'_, DbHandle>, value: bool) -> Result<(), String> {
    settings::set(
        &db,
        KEY_PLAIN_TEXT_ONLY,
        if value { "true" } else { "false" },
    )
    .map_err(map_err)
}

/// Read the current value of `ocr.save_source_image` (default `false` —
/// OCR persists only the recognised text to history). When `true`, the
/// source PNG is also upserted as a history entry.
#[tauri::command]
pub fn get_ocr_save_source_image(db: State<'_, DbHandle>) -> Result<bool, String> {
    settings::get_bool(&db, KEY_OCR_SAVE_SOURCE, false).map_err(map_err)
}

/// Persist a new value for `ocr.save_source_image`.
#[tauri::command]
pub fn set_ocr_save_source_image(db: State<'_, DbHandle>, value: bool) -> Result<(), String> {
    settings::set(
        &db,
        KEY_OCR_SAVE_SOURCE,
        if value { "true" } else { "false" },
    )
    .map_err(map_err)
}

/// Read the persisted unlock chord for the input lock. Returns the
/// default (`["i", "r"]`) if nothing is stored or the stored JSON is
/// malformed.
#[tauri::command]
pub fn get_input_lock_chord(db: State<'_, DbHandle>) -> Result<Vec<String>, String> {
    let default = vec!["i".to_string(), "r".to_string()];
    let raw = match settings::get(&db, KEY_INPUT_LOCK_CHORD) {
        Ok(Some(s)) => s,
        _ => return Ok(default),
    };
    match serde_json::from_str::<Vec<String>>(&raw) {
        Ok(v) if !v.is_empty() => Ok(v),
        _ => Ok(default),
    }
}

/// Persist a new unlock chord. Rejects empty / all-unparseable
/// chords so the user can never lock themselves out by saving an
/// unusable chord.
#[tauri::command]
pub fn set_input_lock_chord(db: State<'_, DbHandle>, keys: Vec<String>) -> Result<(), String> {
    if keys.is_empty() {
        return Err("chord cannot be empty".into());
    }
    let any_valid = keys
        .iter()
        .any(|k| crate::input_lock::key_from_str(k).is_some());
    if !any_valid {
        return Err("chord contains no recognised keys".into());
    }
    let json = serde_json::to_string(&keys).map_err(|e| format!("serialise chord: {e}"))?;
    settings::set(&db, KEY_INPUT_LOCK_CHORD, &json).map_err(map_err)
}

/// Activate the input lock. Reads the persisted unlock chord from
/// settings and hands it to `input_lock::start_input_lock`.
#[tauri::command]
pub fn start_input_lock(db: State<'_, DbHandle>, app: AppHandle) -> Result<(), String> {
    let chord = get_input_lock_chord(db)?;
    // Hide the popup so the user isn't visually staring at an open
    // window that can no longer accept clicks.
    hotkey::hide_popup(&app);
    crate::input_lock::start_input_lock(chord)
}

// ── Timer (search-bar `timer N s|min|h`) ──────────────────────────────

#[tauri::command]
pub fn start_timer(
    app: AppHandle,
    state: State<'_, crate::timer::TimerRegistry>,
    seconds: u64,
    label: String,
) -> Result<u64, String> {
    let id = crate::timer::start(state.inner(), seconds, label)?;
    let _ = app.emit("timers-changed", ());
    Ok(id)
}

/// Timer/alarm due at a wall-clock time (`alarm 24.12. 18:00`).
#[tauri::command]
pub fn start_timer_at(
    app: AppHandle,
    state: State<'_, crate::timer::TimerRegistry>,
    fires_at_ms: i64,
    label: String,
) -> Result<u64, String> {
    let id = crate::timer::start_at(state.inner(), fires_at_ms, label)?;
    let _ = app.emit("timers-changed", ());
    Ok(id)
}

#[tauri::command]
pub fn cancel_timer(
    app: AppHandle,
    state: State<'_, crate::timer::TimerRegistry>,
    id: u64,
) -> bool {
    let ok = crate::timer::cancel(state.inner(), id);
    if ok {
        let _ = app.emit("timers-changed", ());
    }
    ok
}

#[tauri::command]
pub fn list_timers(state: State<'_, crate::timer::TimerRegistry>) -> Vec<crate::timer::TimerView> {
    crate::timer::list(state.inner())
}

// ── Timer/alarm style + the overlay alarm ─────────────────────────────────

const KEY_ALARM_STYLE: &str = "timer.alarm_style";

/// Which alarm a fired timer shows: `"overlay"` (default — the loud
/// dismiss-to-stop overlay) or `"notification"` (the legacy OS notification).
#[tauri::command]
pub fn get_alarm_style(db: State<'_, DbHandle>) -> Result<String, String> {
    crate::settings::get_or(&db, KEY_ALARM_STYLE, "overlay").map_err(map_err)
}

#[tauri::command]
pub fn set_alarm_style(db: State<'_, DbHandle>, style: String) -> Result<(), String> {
    let v = if style == "notification" {
        "notification"
    } else {
        "overlay"
    };
    crate::settings::set(&db, KEY_ALARM_STYLE, v).map_err(map_err)
}

/// The fired-timer label for the alarm overlay UI (`None` if no alarm active).
#[tauri::command]
pub fn alarm_overlay_label(app: AppHandle) -> Option<String> {
    crate::alarm::current_label(&app)
}

/// Silence + dismiss the active alarm (the overlay's Stop button).
#[tauri::command]
pub fn stop_alarm(app: AppHandle) {
    crate::alarm::stop(&app);
}

// ── Timesheet / time tracking ─────────────────────────────────────────────

/// `track on` — start a tracking session + the focus/idle loop.
#[tauri::command]
pub fn track_start(
    app: AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, crate::tracking::TrackerState>,
    label: Option<String>,
) -> Result<i64, String> {
    crate::tracking::start(&app, &db, &state, label)
}

/// `track off` — end the active session (closes the open interval).
#[tauri::command]
pub fn track_stop(
    app: AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, crate::tracking::TrackerState>,
) -> Result<(), String> {
    crate::tracking::stop(&app, &db, &state)
}

#[tauri::command]
pub fn track_status(
    state: State<'_, crate::tracking::TrackerState>,
) -> crate::tracking::TrackStatus {
    crate::tracking::status(&state)
}

/// Manually pause / resume recording without ending the session (distinct from
/// the automatic idle pause). Pausing closes the open interval immediately.
#[tauri::command]
pub fn track_set_paused(
    app: AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, crate::tracking::TrackerState>,
    paused: bool,
) -> Result<(), String> {
    crate::tracking::set_manual_paused(&app, &db, &state, paused)
}

/// Day report (`"YYYY-MM-DD"`, local): events + totals + breakdowns.
#[tauri::command]
pub async fn track_get_day(
    db: State<'_, DbHandle>,
    date: String,
) -> Result<crate::tracking::DayReport, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::tracking::day_report(&db, &date))
        .await
        .map_err(map_err)?
}

// ── Consolidated slots ───────────────────────────────────────────────────────

/// Slot consolidation settings, persisted under `track.slot.*`. Kept separate
/// from `TimesheetConfig` because these tune the *derived* view, not the
/// recording — changing them never touches stored data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotConfig {
    pub bridge_gap_s: i64,
    pub noise_s: i64,
    pub min_break_s: i64,
    pub min_slot_s: i64,
    pub grid_min: i64,
    pub neighbour_gap_s: i64,
    /// `inspector project name` → `bcsbook shortcut`, one `name=shortcut` per
    /// line. Only projects listed here can be exported for booking.
    pub project_map: String,
    /// Master toggle for the private-app filter (default on).
    pub private_filter: bool,
    /// Apps/hosts excluded from slots + exports (one pattern per line, matched
    /// case-insensitively against app name / host / url). Seeded with a curated
    /// default set on first run; removing an entry "releases" that app.
    pub private_apps: String,
}

impl From<&SlotConfig> for crate::tracking::slots::SlotParams {
    fn from(c: &SlotConfig) -> Self {
        Self {
            bridge_gap_s: c.bridge_gap_s,
            noise_s: c.noise_s,
            min_break_s: c.min_break_s,
            min_slot_s: c.min_slot_s,
            grid_min: c.grid_min,
            neighbour_gap_s: c.neighbour_gap_s,
        }
    }
}

/// Parse the `name=shortcut` mapping. Blank lines and `#` comments are ignored;
/// later entries win. Pure — unit-tested.
pub fn parse_project_map(raw: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() || v.is_empty() {
            continue;
        }
        if let Some(slot) = out.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(k)) {
            slot.1 = v.to_string();
        } else {
            out.push((k.to_string(), v.to_string()));
        }
    }
    out
}

fn slot_config(db: &DbHandle) -> SlotConfig {
    let g = |k: &str, d: &str| crate::settings::get_or(db, k, d).unwrap_or_else(|_| d.to_string());
    let n = |k: &str, d: i64| g(k, &d.to_string()).parse().unwrap_or(d);
    SlotConfig {
        bridge_gap_s: n("track.slot.bridge_gap_s", 300),
        noise_s: n("track.slot.noise_s", 90),
        min_break_s: n("track.slot.min_break_s", 300),
        min_slot_s: n("track.slot.min_slot_s", 900),
        grid_min: n("track.slot.grid_min", 15),
        neighbour_gap_s: n("track.slot.neighbour_gap_s", 600),
        project_map: g("track.slot.project_map", ""),
        private_filter: g("track.private_filter", "1") != "0",
        private_apps: g("track.private_apps", ""),
    }
}

#[tauri::command]
pub fn get_slot_config(db: State<'_, DbHandle>) -> SlotConfig {
    slot_config(&db)
}

#[tauri::command]
pub fn set_slot_config(db: State<'_, DbHandle>, config: SlotConfig) -> Result<(), String> {
    let s = |k: &str, v: String| crate::settings::set(&db, k, &v).map_err(map_err);
    // Clamped so a hand-edited value can neither disable the consolidation
    // silently nor make every event its own slot again.
    s(
        "track.slot.bridge_gap_s",
        config.bridge_gap_s.clamp(0, 3600).to_string(),
    )?;
    s(
        "track.slot.noise_s",
        config.noise_s.clamp(0, 900).to_string(),
    )?;
    s(
        "track.slot.min_break_s",
        config.min_break_s.clamp(60, 7200).to_string(),
    )?;
    s(
        "track.slot.min_slot_s",
        config.min_slot_s.clamp(60, 14400).to_string(),
    )?;
    s(
        "track.slot.grid_min",
        config.grid_min.clamp(0, 60).to_string(),
    )?;
    s(
        "track.slot.neighbour_gap_s",
        config.neighbour_gap_s.clamp(0, 3600).to_string(),
    )?;
    s("track.slot.project_map", config.project_map.clone())?;
    s(
        "track.private_filter",
        if config.private_filter {
            "1".into()
        } else {
            "0".into()
        },
    )?;
    s("track.private_apps", config.private_apps.clone())?;
    Ok(())
}

/// Consolidated, bookable slots for a local day. Read-only and recomputed on
/// every call — the raw events are never modified.
#[tauri::command]
pub fn track_slots(
    db: State<'_, DbHandle>,
    date: String,
) -> Result<Vec<crate::tracking::slots::Slot>, String> {
    let cfg = slot_config(&db);
    let names: Vec<String> = parse_project_map(&cfg.project_map)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    crate::tracking::day_slots(&db, &date, &(&cfg).into(), &names)
}

/// Same for an inclusive local-day range, one entry per day.
#[tauri::command]
pub fn track_slots_range(
    db: State<'_, DbHandle>,
    from: String,
    to: String,
) -> Result<Vec<(String, Vec<crate::tracking::slots::Slot>)>, String> {
    let cfg = slot_config(&db);
    let names: Vec<String> = parse_project_map(&cfg.project_map)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    crate::tracking::range_slots(&db, &from, &to, &(&cfg).into(), &names)
}

/// Preview what a push to bcsbook would send: the mapped rows plus the
/// projects still missing a shortcut. Touches nothing.
#[tauri::command]
pub fn track_bcsbook_preview(
    db: State<'_, DbHandle>,
    date: String,
) -> Result<(Vec<crate::tracking::bcsbook::BcsRow>, Vec<String>), String> {
    let cfg = slot_config(&db);
    let map = parse_project_map(&cfg.project_map);
    let names: Vec<String> = map.iter().map(|(k, _)| k.clone()).collect();
    let slots = crate::tracking::day_slots(&db, &date, &(&cfg).into(), &names)?;
    Ok(crate::tracking::bcsbook::slots_to_rows(&slots, &map))
}

/// Hand the day's consolidated slots to bcsbook for review and booking.
///
/// bcsbook's save endpoint replaces the whole day, so this reads the day first
/// and merges: with `replace = false` (the default) only slots that don't
/// collide with an existing entry are added, leaving git-derived rows,
/// presence rows and manual corrections intact.
#[tauri::command]
pub async fn track_push_bcsbook(
    db: State<'_, DbHandle>,
    date: String,
    base_url: Option<String>,
    replace: bool,
) -> Result<crate::tracking::bcsbook::PushResult, String> {
    // Two HTTP round trips with 10 s timeouts each.
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || track_push_bcsbook_blocking(&db, date, base_url, replace))
        .await
        .map_err(|e| format!("bcsbook task: {e}"))?
}

fn track_push_bcsbook_blocking(
    db_ref: &DbHandle,
    date: String,
    base_url: Option<String>,
    replace: bool,
) -> Result<crate::tracking::bcsbook::PushResult, String> {
    let db: DbHandle = db_ref.clone(); // owned, so the body's `&db` stays a single borrow
    use crate::tracking::bcsbook as bb;
    let base = base_url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| {
            crate::settings::get_or(&db, "track.slot.bcsbook_url", "http://127.0.0.1:4747")
                .unwrap_or_else(|_| "http://127.0.0.1:4747".to_string())
        });
    let cfg = slot_config(&db);
    let map = parse_project_map(&cfg.project_map);
    let names: Vec<String> = map.iter().map(|(k, _)| k.clone()).collect();
    let slots = crate::tracking::day_slots(&db, &date, &(&cfg).into(), &names)?;
    let (rows, unmapped) = bb::slots_to_rows(&slots, &map);
    if rows.is_empty() {
        return Ok(bb::PushResult {
            written: 0,
            added: 0,
            skipped: 0,
            unmapped,
            base_url: base,
        });
    }
    let existing = bb::fetch_day(&base, &date)?;
    let (merged, added, skipped) = bb::merge_rows(&existing, &rows, replace);
    bb::save_day(&base, &date, &merged)?;
    Ok(bb::PushResult {
        written: merged.len(),
        added,
        skipped,
        unmapped,
        base_url: base,
    })
}

/// Range/week report over the inclusive local-day range `[from, to]`.
#[tauri::command]
pub fn track_get_range(
    db: State<'_, DbHandle>,
    from: String,
    to: String,
) -> Result<crate::tracking::RangeReport, String> {
    crate::tracking::range_report(&db, &from, &to)
}

#[tauri::command]
pub fn track_update_event(
    db: State<'_, DbHandle>,
    id: i64,
    patch: crate::tracking::db::EventPatch,
) -> Result<(), String> {
    crate::tracking::db::update_event(&db, id, &patch).map_err(map_err)
}

/// The still-growing (live) event must never be deleted/merged: the run loop's
/// heartbeat keeps writing to that id, so removing the row silently stops
/// persisting all further time in the current focus span (unbounded data loss).
const ERR_LIVE_EVENT: &str =
    "This entry is still being recorded — switch apps or stop tracking first.";

#[tauri::command]
pub fn track_delete_event(
    db: State<'_, DbHandle>,
    tracker: State<'_, crate::tracking::TrackerState>,
    id: i64,
) -> Result<(), String> {
    if crate::tracking::live_event_id(&tracker) == Some(id) {
        return Err(ERR_LIVE_EVENT.into());
    }
    crate::tracking::db::delete_event(&db, id).map_err(map_err)
}

#[tauri::command]
pub fn track_merge_events(
    db: State<'_, DbHandle>,
    tracker: State<'_, crate::tracking::TrackerState>,
    ids: Vec<i64>,
) -> Result<Option<i64>, String> {
    if let Some(live) = crate::tracking::live_event_id(&tracker) {
        if ids.contains(&live) {
            return Err(ERR_LIVE_EVENT.into());
        }
    }
    crate::tracking::db::merge_events(&db, &ids).map_err(map_err)
}

#[tauri::command]
pub fn track_set_category(
    db: State<'_, DbHandle>,
    app_name: String,
    category: String,
) -> Result<(), String> {
    crate::tracking::db::set_category(&db, &app_name, &category).map_err(map_err)
}

/// All app→category rules, as `[appName, category]` pairs.
#[tauri::command]
pub fn track_category_rules(db: State<'_, DbHandle>) -> Result<Vec<(String, String)>, String> {
    crate::tracking::db::list_category_rules(&db).map_err(map_err)
}

#[tauri::command]
pub fn track_delete_category_rule(db: State<'_, DbHandle>, app_name: String) -> Result<(), String> {
    crate::tracking::db::delete_category_rule(&db, &app_name).map_err(map_err)
}

/// Distinct category names ever used — for assign autocomplete.
#[tauri::command]
pub fn track_distinct_categories(db: State<'_, DbHandle>) -> Result<Vec<String>, String> {
    crate::tracking::db::distinct_categories(&db).map_err(map_err)
}

/// Assign a project to the given events (empty string clears). Returns rows.
#[tauri::command]
pub fn track_set_project(
    db: State<'_, DbHandle>,
    ids: Vec<i64>,
    project: String,
) -> Result<usize, String> {
    crate::tracking::db::set_project_for_events(&db, &ids, Some(project.as_str())).map_err(map_err)
}

/// Distinct project names ever used — for assign autocomplete.
#[tauri::command]
pub fn track_distinct_projects(db: State<'_, DbHandle>) -> Result<Vec<String>, String> {
    crate::tracking::db::distinct_projects(&db).map_err(map_err)
}

/// Wipe all timesheet data. **Stops tracking first** (2026-08-16): the wipe
/// deletes `track_sessions`, and with foreign keys ON a still-running session
/// whose row just vanished makes every later `open_event` fail — silently,
/// because the run loop swallows the error while `status()` keeps reporting
/// `active: true`. The user would see a green REC LED recording nothing for
/// the rest of the day. Same class as the `prune_before` regression; every
/// other timesheet mutation already guards on `TrackerState`.
#[tauri::command]
pub fn track_clear_all(
    app: AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, crate::tracking::TrackerState>,
) -> Result<(), String> {
    // Ignore "wasn't running" — the point is that it is not running after.
    let _ = crate::tracking::stop(&app, &db, &state);
    crate::tracking::db::clear_all(&db).map_err(map_err)
}

/// Manually add a completed time entry (start/end in unix ms). Attaches to the
/// active session if tracking, else a "Manual entries" container.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn track_add_event(
    db: State<'_, DbHandle>,
    app_name: String,
    category: Option<String>,
    project: Option<String>,
    window_title: Option<String>,
    started_at: i64,
    ended_at: i64,
) -> Result<i64, String> {
    if ended_at <= started_at {
        return Err("end must be after start".into());
    }
    let now = chrono::Utc::now().timestamp_millis();
    let sid = crate::tracking::db::manual_session_id(&db, now).map_err(map_err)?;
    let ev = crate::tracking::db::NewEvent {
        session_id: sid,
        app_name,
        app_id: None,
        window_title: window_title.filter(|s| !s.is_empty()),
        url: None,
        host: None,
        category: category.filter(|s| !s.is_empty()),
        project: project.filter(|s| !s.is_empty()),
        source: "manual".to_string(),
        is_idle: false,
        started_at,
    };
    crate::tracking::db::insert_event(&db, &ev, ended_at).map_err(map_err)
}

/// Tidy a day: delete idle spans + sub-`min_seconds` fragments. Returns count.
#[tauri::command]
pub fn track_cleanup_day(
    db: State<'_, DbHandle>,
    tracker: State<'_, crate::tracking::TrackerState>,
    date: String,
    min_seconds: i64,
) -> Result<usize, String> {
    let (from, to) = crate::tracking::day_bounds(&date)?;
    // The live event is excluded — a cleanup while idle-paused (or right after
    // a focus switch) would otherwise delete the row the heartbeat writes to.
    let live = crate::tracking::live_event_id(&tracker);
    crate::tracking::db::cleanup_day(&db, from, to, min_seconds.max(0), live).map_err(map_err)
}

/// Tidy a whole date range (`from`..=`to`, local "YYYY-MM-DD" days): the same
/// idle + sub-`min_seconds` sweep as `track_cleanup_day`, in one call — so a
/// week (or month) of noise doesn't need per-day clicking.
#[tauri::command]
pub fn track_cleanup_range(
    db: State<'_, DbHandle>,
    tracker: State<'_, crate::tracking::TrackerState>,
    from: String,
    to: String,
    min_seconds: i64,
) -> Result<usize, String> {
    let (start, _) = crate::tracking::day_bounds(&from)?;
    let (_, end) = crate::tracking::day_bounds(&to)?;
    if end <= start {
        return Err("range end before start".into());
    }
    let live = crate::tracking::live_event_id(&tracker);
    crate::tracking::db::cleanup_day(&db, start, end, min_seconds.max(0), live).map_err(map_err)
}

/// Timesheet settings (Settings → Timesheet).
#[derive(serde::Serialize, serde::Deserialize)]
pub struct TimesheetConfig {
    idle_seconds: i64,
    retention_days: i64,
    claude_watcher: bool,
    denylist: String,
    daily_goal_minutes: i64,
}

#[tauri::command]
pub fn get_timesheet_config(db: State<'_, DbHandle>) -> TimesheetConfig {
    let g = |k: &str, d: &str| crate::settings::get_or(&db, k, d).unwrap_or_else(|_| d.to_string());
    TimesheetConfig {
        idle_seconds: g("track.idle_seconds", "300").parse().unwrap_or(300),
        retention_days: g("track.retention_days", "0").parse().unwrap_or(0),
        claude_watcher: g("track.claude_watcher", "1") != "0",
        denylist: g("track.denylist", ""),
        daily_goal_minutes: g("track.daily_goal_minutes", "0").parse().unwrap_or(0),
    }
}

#[tauri::command]
pub fn set_timesheet_config(
    db: State<'_, DbHandle>,
    config: TimesheetConfig,
) -> Result<(), String> {
    let s = |k: &str, v: &str| crate::settings::set(&db, k, v).map_err(map_err);
    s(
        "track.idle_seconds",
        &config.idle_seconds.max(10).to_string(),
    )?;
    s(
        "track.retention_days",
        &config.retention_days.max(0).to_string(),
    )?;
    s(
        "track.claude_watcher",
        if config.claude_watcher { "1" } else { "0" },
    )?;
    s("track.denylist", &config.denylist)?;
    s(
        "track.daily_goal_minutes",
        &config.daily_goal_minutes.max(0).to_string(),
    )?;
    Ok(())
}

/// Project-grouped export over the inclusive local-day range `[from, to]`
/// (`"YYYY-MM-DD"`) as `csv` or printable `html` → `~/Downloads`, revealed.
/// Lists, per project, when + how long + on what (billable: active, non-Claude,
/// project-tagged). Returns the written path.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn track_export_projects(
    db: State<'_, DbHandle>,
    format: String,
    from: String,
    to: String,
    project: Option<String>,
    detail: Option<String>,
) -> Result<String, String> {
    let (from_ms, _) = crate::tracking::day_bounds(&from)?;
    let (_, to_ms) = crate::tracking::day_bounds(&to)?;
    if to_ms <= from_ms {
        return Err("range end before start".into());
    }
    let events = crate::tracking::db::events_in_range(&db, from_ms, to_ms).map_err(map_err)?;
    let now = chrono::Utc::now().timestamp_millis();
    let detail = crate::tracking::export::Detail::parse(detail.as_deref().unwrap_or("full"));
    let proj = project.as_deref().filter(|p| !p.is_empty());
    let (content, ext) = if format == "html" {
        (
            crate::tracking::export::project_html(&events, from_ms, to_ms, now, detail, proj),
            "html",
        )
    } else {
        (
            crate::tracking::export::project_csv(&events, now, detail, proj),
            "csv",
        )
    };
    // Filename: include a sanitized project slug when scoped to one client.
    let slug = proj
        .map(|p| {
            let s: String = p
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '-' })
                .collect();
            format!("-{}", s.trim_matches('-'))
        })
        .unwrap_or_default();
    let dir = dirs::download_dir().ok_or_else(|| "no Downloads folder".to_string())?;
    let path = dir.join(format!("timesheet-projects{slug}-{from}_{to}.{ext}"));
    std::fs::write(&path, content).map_err(|e| format!("write export: {e}"))?;
    reveal_in_file_manager(&path);
    Ok(path.display().to_string())
}

/// Loopback-bridge connection info for the browser extension's options page.
#[derive(serde::Serialize)]
pub struct BridgeInfo {
    port: u16,
    token: String,
}

#[tauri::command]
pub fn track_bridge_info(db: State<'_, DbHandle>) -> BridgeInfo {
    BridgeInfo {
        port: crate::tracking::bridge::bridge_port(&db),
        token: crate::tracking::bridge::bridge_token(&db),
    }
}

/// Generate a fresh bridge token (invalidates the old one — re-enter it in the
/// extension). Returns the new token.
#[tauri::command]
pub fn track_bridge_regenerate(db: State<'_, DbHandle>) -> String {
    crate::tracking::bridge::regenerate_token(&db)
}

/// Write the browser extension to `~/Downloads/inspector-rust-timesheet-extension/`
/// and reveal it (Chrome can't be auto-installed; the user loads it unpacked).
/// Returns the folder path.
#[tauri::command]
pub fn track_export_extension() -> Result<String, String> {
    let dir = crate::tracking::extension::write_to_downloads()?;
    reveal_in_file_manager(&dir);
    Ok(dir.display().to_string())
}

/// Export the events in `[from, to)` (unix ms) to `~/Downloads` as `csv` or a
/// self-contained `html` report; reveals the file. Returns the written path.
#[tauri::command]
pub async fn track_export(
    app: AppHandle,
    db: State<'_, DbHandle>,
    format: String,
    from: i64,
    to: i64,
) -> Result<String, String> {
    use chrono::TimeZone;
    // Private apps (Spotify, WhatsApp, …) are filtered out of the export too,
    // exactly like the Slots view — the raw DB is untouched.
    let private = crate::tracking::load_private_patterns(&db);
    let raw = crate::tracking::db::events_in_range(&db, from, to).map_err(map_err)?;
    let events = crate::tracking::strip_private(raw, &private);
    let now = chrono::Utc::now().timestamp_millis();
    // Consolidated slots for the same range, so the CSV/HTML carry the bookable
    // blocks next to the raw events. Local-day range for `range_slots`.
    let to_date = |ms: i64| {
        chrono::Local
            .timestamp_millis_opt(ms)
            .single()
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default()
    };
    let cfg = slot_config(&db);
    let names: Vec<String> = parse_project_map(&cfg.project_map)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    // Per-project, overlap-corrected consolidation (robust to parallel Claude
    // sessions, unlike the timeline slots which need one focus at a time).
    let project_days = crate::tracking::range_project_totals(
        &db,
        &to_date(from),
        &to_date(to - 1),
        &(&cfg).into(),
        &names,
    )
    .unwrap_or_default();
    // ⚠️ `pdf` rendert dasselbe HTML durch WebKit — deshalb ist dieser Befehl
    // `async`: ein synchroner liefe AUF dem Hauptthread und wartete auf sich selbst.
    let (content, ext) = match format.as_str() {
        "html" | "pdf" => {
            let tokens =
                crate::tracking::db::claude_tokens_by_project(&db, from, to).unwrap_or_default();
            let doc = crate::tracking::export::html(&events, &tokens, from, to, now, &project_days);
            (doc, if format == "pdf" { "pdf" } else { "html" })
        }
        "csv" => (
            crate::tracking::export::csv(&events, now, &project_days),
            "csv",
        ),
        other => return Err(format!("Unbekanntes Format: {other}")),
    };
    let dir = dirs::download_dir().ok_or_else(|| "no Downloads folder".to_string())?;
    let stamp = chrono::Local
        .timestamp_millis_opt(from)
        .single()
        .map(|d| d.format("%Y%m%d").to_string())
        .unwrap_or_else(|| from.to_string());
    let path = dir.join(format!("timesheet-{stamp}.{ext}"));
    write_report(&app, content, &path)?;
    reveal_in_file_manager(&path);
    Ok(path.display().to_string())
}

// ── App launcher (Spotlight-like) ─────────────────────────────────────

/// Return the cached app index. Frontend fuzzy-matches against this
/// list in the popup search bar; one shot at popup-mount, no polling.
#[tauri::command]
pub fn list_apps(
    state: State<'_, crate::app_launcher::AppIndex>,
) -> Vec<crate::app_launcher::AppEntry> {
    state.inner().apps.lock().clone()
}

/// Re-scan installed apps. Called from Settings → Apps → Refresh.
/// Returns the new count so the UI can confirm the rescan ran.
#[tauri::command]
pub async fn refresh_apps(state: State<'_, crate::app_launcher::AppIndex>) -> Result<usize, String> {
    // A directory walk (macOS icon lookups, Start-Menu recursion): off the main thread.
    let fresh = tauri::async_runtime::spawn_blocking(crate::app_launcher::scan)
        .await
        .map_err(|e| format!("app scan: {e}"))?;
    let n = fresh.len();
    *state.inner().apps.lock() = fresh;
    // Drop cached icons too — a fresh scan may have replaced apps at
    // the same path with a new version (Sparkle/MAS update).
    state.inner().icons.lock().clear();
    Ok(n)
}

/// Launch the app at `path` via `/usr/bin/open` (macOS Launch Services).
/// If the app is already running, this activates the existing instance
/// instead of spawning a duplicate.
#[tauri::command]
pub async fn launch_app(path: String) -> Result<(), String> {
    // `open` waits for LaunchServices (up to ~0.5 s on a cold launch).
    tauri::async_runtime::spawn_blocking(move || launch_app_blocking(path))
        .await
        .map_err(|e| format!("launch task: {e}"))?
}

fn launch_app_blocking(path: String) -> Result<(), String> {
    crate::app_launcher::launch(std::path::Path::new(&path)).map_err(map_err)
}

/// Lazy icon fetch. First call per `path` shells out to sips
/// (~50 ms); subsequent calls hit the in-memory LRU cache.
#[tauri::command]
pub async fn get_app_icon(app: AppHandle, path: String) -> Result<String, String> {
    // `plutil` + `sips` per uncached icon — off the main thread (it froze typing
    // whenever the app-launcher row switched to a new app).
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::app_launcher::AppIndex>();
        get_app_icon_blocking(state, path)
    })
    .await
    .map_err(|e| format!("icon task: {e}"))?
}

fn get_app_icon_blocking(
    state: State<'_, crate::app_launcher::AppIndex>,
    path: String,
) -> Result<String, String> {
    {
        let cache = state.inner().icons.lock();
        if let Some(cached) = cache.get(&path) {
            return Ok(cached.clone());
        }
    }
    let b64 = crate::app_launcher::icon_png_base64(std::path::Path::new(&path)).map_err(map_err)?;
    state.inner().icons.lock().insert(path, b64.clone());
    Ok(b64)
}

// ── Bruno (Brutto-Netto-Rechner) ──────────────────────────────────────

#[tauri::command]
pub fn bruno_get_defaults(db: State<'_, DbHandle>) -> Result<crate::bruno::BrunoDefaults, String> {
    crate::bruno::get_defaults(&db).map_err(map_err)
}

#[tauri::command]
pub fn bruno_set_defaults(
    app: AppHandle,
    db: State<'_, DbHandle>,
    defaults: crate::bruno::BrunoDefaults,
) -> Result<(), String> {
    crate::bruno::set_defaults(&db, &defaults).map_err(map_err)?;
    // Let the popup re-fetch — otherwise the running App.tsx keeps
    // using stale defaults until next app launch.
    let _ = app.emit("bruno-defaults-changed", ());
    Ok(())
}

// ── Faker (fake-data generator) ───────────────────────────────────────

/// The generator catalogue with a live sample per row (fetched once at mount).
/// Samples use the persisted default locale.
#[tauri::command]
pub fn faker_catalog(db: State<'_, DbHandle>) -> Result<Vec<crate::faker::CatalogEntry>, String> {
    let default = crate::faker::get_defaults(&db).map_err(map_err)?.locale();
    Ok(crate::faker::catalog(default))
}

/// Generate all requested values in one call (deterministic for a given seed).
#[tauri::command]
pub fn faker_generate(
    db: State<'_, DbHandle>,
    req: crate::faker::GenRequest,
) -> Result<crate::faker::GenResult, String> {
    let default = crate::faker::get_defaults(&db).map_err(map_err)?.locale();
    crate::faker::generate(&req, default)
}

/// The selectable locales (code + label) for the Settings default picker.
#[tauri::command]
pub fn faker_locales() -> Vec<crate::faker::LocaleOption> {
    crate::faker::locales()
}

// ── Figlet (ASCII-art banner generator) ───────────────────────────────

/// All font metadata (name/category/popular/pinned) for the gallery — fetched
/// once at mount. Never the font bytes.
#[tauri::command]
pub fn figlet_fonts(db: State<'_, DbHandle>) -> Result<Vec<crate::figlet::FontMeta>, String> {
    let pinned = crate::figlet::get_defaults(&db).map_err(map_err)?.pinned;
    Ok(crate::figlet::fonts_meta(&pinned))
}

/// Render the big preview / copy payload for one font.
#[tauri::command]
pub fn figlet_render(
    text: String,
    font: String,
    opts: crate::figlet::RenderOpts,
) -> crate::figlet::Banner {
    crate::figlet::render(&text, &font, &opts)
}

/// Compact samples of the user's text for a window of fonts (the gallery rows).
#[tauri::command]
pub fn figlet_gallery(
    text: String,
    fonts: Vec<String>,
    max_lines: usize,
    max_cols: usize,
) -> Vec<crate::figlet::FigletSample> {
    crate::figlet::gallery(
        &text,
        &fonts,
        max_lines.clamp(1, 12),
        max_cols.clamp(8, 200),
    )
}

#[tauri::command]
pub fn figlet_get_defaults(
    db: State<'_, DbHandle>,
) -> Result<crate::figlet::FigletDefaults, String> {
    crate::figlet::get_defaults(&db).map_err(map_err)
}

#[tauri::command]
pub fn figlet_set_defaults(
    app: AppHandle,
    db: State<'_, DbHandle>,
    defaults: crate::figlet::FigletDefaults,
) -> Result<(), String> {
    crate::figlet::set_defaults(&db, &defaults).map_err(map_err)?;
    let _ = app.emit("figlet-defaults-changed", ());
    Ok(())
}

#[tauri::command]
pub fn faker_get_defaults(db: State<'_, DbHandle>) -> Result<crate::faker::FakerDefaults, String> {
    crate::faker::get_defaults(&db).map_err(map_err)
}

#[tauri::command]
pub fn faker_set_defaults(
    app: AppHandle,
    db: State<'_, DbHandle>,
    defaults: crate::faker::FakerDefaults,
) -> Result<(), String> {
    crate::faker::set_defaults(&db, &defaults).map_err(map_err)?;
    let _ = app.emit("faker-defaults-changed", ());
    Ok(())
}

/// Paste generated text into the previously-focused app. When `save_history`
/// (the Faker setting), the text is also stored as a history clip; otherwise
/// it's a pure paste (self-write-marked so the watcher never captures it) —
/// so bulk test data doesn't flood the 1 000-entry history unless the user
/// opts in. Same paste primitive as every other power command.
#[tauri::command]
pub fn paste_generated(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    text: String,
    save_history: bool,
) -> Result<(), String> {
    require_accessibility()?;
    hotkey::hide_popup(&app);
    if save_history {
        let preview: String = text.chars().take(200).collect();
        let _ = db::upsert_clip(
            &db,
            &crate::models::NewClip {
                content_type: crate::models::ContentType::Text,
                content_text: preview,
                content_data: text.clone(),
                byte_size: text.len() as i64,
            },
        );
        let _ = app.emit("clipboard-changed", ());
    }
    // Mark self-write so the clipboard watcher doesn't add a second (untrimmed)
    // entry on top of the one we just stored (or none, when history is off).
    watcher.mark_self_write(crate::models::ContentType::Text, &text);
    paste::paste_text(&text).map_err(map_err)
}

// ── Security command builders (sec) ───────────────────────────────────

/// The pentest-tool catalogue (presets + flag explanations + fields) — fetched
/// once at mount; the command string is built frontend-side.
#[tauri::command]
pub fn sec_catalog() -> crate::sec::SecCatalog {
    crate::sec::catalog()
}

#[tauri::command]
pub fn sec_get_defaults(db: State<'_, DbHandle>) -> Result<crate::sec::SecDefaults, String> {
    crate::sec::get_defaults(&db).map_err(map_err)
}

#[tauri::command]
pub fn sec_set_defaults(
    app: AppHandle,
    db: State<'_, DbHandle>,
    defaults: crate::sec::SecDefaults,
) -> Result<(), String> {
    crate::sec::set_defaults(&db, &defaults).map_err(map_err)?;
    let _ = app.emit("sec-defaults-changed", ());
    Ok(())
}

/// Terminal hand-off: open the user's terminal with `command` inserted. Runs
/// no pentest tool itself — it's `osascript` opening a terminal (macOS). The
/// caller (frontend) has already shell-quoted `command` and confirmed any sharp
/// preset. `auto_enter` defaults to false (the user submits it themselves).
#[tauri::command]
pub async fn sec_open_in_terminal(command: String, auto_enter: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || sec_open_in_terminal_blocking(command, auto_enter))
        .await
        .map_err(|e| format!("terminal task: {e}"))?
}

fn sec_open_in_terminal_blocking(command: String, auto_enter: bool) -> Result<(), String> {
    crate::sec::open_in_terminal(&command, auto_enter)
}

/// Whether a path exists (the wordlist existence check / autocomplete filter).
#[tauri::command]
pub fn sec_path_exists(path: String) -> bool {
    crate::sec::path_exists(&path)
}

// ── nosleep — persistent AC sleep profile (v0.124.0, macOS) ───────────

/// Settings key remembering the AC sleep timeout IR overwrote, so `off` can
/// restore it instead of guessing.
const KEY_NOSLEEP_PREV: &str = "nosleep.prev_ac_sleep";

#[tauri::command]
pub async fn nosleep_status() -> Result<crate::nosleep::NoSleepStatus, String> {
    tauri::async_runtime::spawn_blocking(crate::nosleep::status)
        .await
        .map_err(|e| format!("nosleep task: {e}"))
}

/// Toggle the persistent AC idle-sleep lock. `disable = true` → `pmset -c
/// sleep 0` (remembering the prior timeout); `false` → restore the remembered
/// timeout (fallback `DEFAULT_RESTORE_MIN`). One admin prompt per call.
#[tauri::command]
pub async fn nosleep_set(
    app: tauri::AppHandle,
    db: State<'_, DbHandle>,
    disable: bool,
) -> Result<crate::nosleep::NoSleepStatus, String> {
    // Remember the current AC value BEFORE disabling, so `off` restores it.
    // (What's worth keeping is the pure, unit-tested `value_to_remember`.)
    if disable {
        let cur = crate::nosleep::status();
        if let Some(v) = crate::nosleep::value_to_remember(true, cur.ac_sleep) {
            let _ = settings::set(&db, KEY_NOSLEEP_PREV, &v.to_string());
        }
    }
    let remembered = settings::get(&db, KEY_NOSLEEP_PREV).ok().flatten();
    let minutes = crate::nosleep::target_minutes(disable, remembered.as_deref());
    // The osascript admin prompt blocks → off the main thread.
    tauri::async_runtime::spawn_blocking(move || crate::nosleep::set_ac_sleep(minutes))
        .await
        .map_err(|e| format!("nosleep task: {e}"))??;
    // ⚠️ The footer's sleep indicator reads the pmset profile, which THIS
    // command just changed — without an event it showed the old answer until
    // the next 10 s poll (or, with the popup hidden, until the next open).
    let _ = app.emit("nosleep-changed", ());
    Ok(crate::nosleep::status())
}

// ── x! — the full-screen spectacle (v0.133.0) ─────────────────────────

/// Open the `x!` spectacle full-screen on the cursor's monitor.
#[tauri::command]
pub fn x_overlay_open(app: AppHandle, mode: Option<String>) {
    crate::xhype::open(&app, mode.as_deref().unwrap_or("features"));
}

/// What the overlay should say — read once by the webview on mount.
#[tauri::command]
pub fn x_overlay_payload() -> crate::xhype::XPayload {
    crate::xhype::payload()
}

/// Close it (Esc / any key, or when the piece ends).
#[tauri::command]
pub fn x_overlay_close(app: AppHandle) {
    crate::xhype::close(&app);
}

// ── alias — guided shell-alias creation (v0.127.0) ────────────────────

/// Append the alias to the current user's shell config (rc file on
/// macOS/Linux, `$PROFILE` via PowerShell on Windows). Duplicates are refused
/// with a clear message. Off the main thread — file IO + a possible process
/// spawn.
#[tauri::command]
pub async fn alias_create(
    name: String,
    command: String,
    overwrite: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::shell_alias::create(&name, &command, overwrite)
    })
    .await
    .map_err(|e| format!("alias task: {e}"))?
}

/// The aliases defined in the current user's rc file (macOS/Linux; empty on
/// Windows — the management section is gated there).
#[tauri::command]
pub async fn alias_list() -> Result<Vec<crate::shell_alias::AliasEntry>, String> {
    tauri::async_runtime::spawn_blocking(crate::shell_alias::list)
        .await
        .map_err(|e| format!("alias task: {e}"))?
}

/// Remove an alias from the rc file. Misses are a clear error, not a no-op.
#[tauri::command]
pub async fn alias_delete(name: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::shell_alias::delete(&name))
        .await
        .map_err(|e| format!("alias task: {e}"))?
}

// ── repo — git activity stats (v0.123.0) ──────────────────────────────

fn resolve_repo_target(target: Option<String>) -> Result<RepoTarget, String> {
    match target.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) if t.contains("://") || (t.contains('@') && t.contains(':')) => {
            Ok(RepoTarget::Remote(t.to_string()))
        }
        // A typed `~/…` must resolve; the URL branch above never reaches here.
        Some(t) => Ok(RepoTarget::Local(crate::path_arg::expand_user(
            t,
            dirs::home_dir().as_deref(),
        ))),
        None => {
            // Bare `repo` → the Finder-selected folder that is a git repo.
            #[cfg(target_os = "macos")]
            {
                let sel = crate::finder_selection::read().unwrap_or_default();
                let git = sel.into_iter().find(|p| p.join(".git").exists());
                match git {
                    Some(p) => Ok(RepoTarget::Local(p)),
                    None => Err("repo.no_target".to_string()),
                }
            }
            #[cfg(not(target_os = "macos"))]
            {
                Err("repo.no_target".to_string())
            }
        }
    }
}

enum RepoTarget {
    Remote(String),
    Local(std::path::PathBuf),
}

fn run_repo(
    target: RepoTarget,
    on_progress: &mut dyn FnMut(&str, u8),
) -> Result<crate::repo_stats::RepoAnalysis, String> {
    match target {
        RepoTarget::Remote(url) => crate::repo_stats::analyze_remote(&url, on_progress),
        RepoTarget::Local(path) => crate::repo_stats::analyze_local(&path),
    }
}

#[derive(serde::Serialize, Clone)]
struct RepoProgress {
    op: &'static str,
    phase: String,
    percent: u8,
}

fn progress_emitter(app: &AppHandle, op: &'static str) -> impl FnMut(&str, u8) {
    let app = app.clone();
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    move |phase: &str, percent: u8| {
        // ~10 events/s is plenty; always pass 100 %.
        if percent == 100 || last.elapsed() >= std::time::Duration::from_millis(100) {
            last = std::time::Instant::now();
            let _ = app.emit("repo-progress", RepoProgress { op, phase: phase.to_string(), percent });
        }
    }
}

/// Analyse a repo (URL, local path, or the Finder selection when omitted).
#[tauri::command]
pub async fn repo_analyze(
    app: AppHandle,
    target: Option<String>,
) -> Result<crate::repo_stats::RepoAnalysis, String> {
    let t = resolve_repo_target(target)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut emit = progress_emitter(&app, "analyze");
        run_repo(t, &mut emit)
    })
    .await
    .map_err(|e| format!("repo task: {e}"))?
}

/// Write the panel's already-computed stats (one range) as HTML/PDF to
/// ~/Downloads — no re-clone (the `loc_export` pattern).
#[tauri::command]
pub async fn repo_export(
    app: AppHandle,
    stats: crate::repo_stats::RepoStats,
    range: String,
    format: Option<String>,
    recent: Option<crate::repo_activity::RecentActivity>,
    github: Option<crate::github_api::GithubActivity>,
) -> Result<String, String> {
    let ext = match format.as_deref().unwrap_or("html") {
        "html" => "html",
        "pdf" => "pdf",
        other => return Err(format!("Unbekanntes Format: {other}")),
    };
    let range = crate::repo_stats::RangeKey::parse(&range).ok_or_else(|| format!("Unbekannter Zeitraum: {range}"))?;
    let (_name, slug) = crate::repo_stats::repo_identity(&stats.source);
    let html = crate::repo_stats::build_html_with(&stats, range, recent.as_ref(), github.as_ref());
    let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
    let suffix = if range == crate::repo_stats::RangeKey::All { String::new() } else { format!("-{}", serde_json::to_string(&range).unwrap_or_default().trim_matches('"')) };
    let out = dir.join(format!("{slug}-activity{suffix}.{ext}"));
    write_report(&app, html, &out)?;
    reveal_in_file_manager(&out);
    Ok(out.display().to_string())
}

/// GitHub pushes / PRs / issues for the last 24 h and 7 days (+ previous
/// periods). Separate from `repo_analyze` so the git numbers show at once.
#[tauri::command]
pub async fn repo_github_activity(
    owner: String,
    repo: String,
    now: Option<i64>,
) -> Result<crate::github_api::GithubActivity, String> {
    // Same validation as a parsed URL — owner/repo go into the API path.
    let u = crate::repo_url::parse_repo_url(&format!("https://github.com/{owner}/{repo}"))
        .ok_or_else(|| "github.http: ungültiges Repo".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        // Use the analysis' `now` when given, so git and GitHub rows describe
        // the SAME windows (and completeness is judged against them).
        let now = now.unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
        });
        crate::github_api::fetch_activity(&u.owner, &u.repo, crate::repo_clone::github_token().as_deref(), now)
    })
    .await
    .map_err(|e| format!("github task: {e}"))?
}

#[derive(serde::Serialize)]
pub struct RepoConfig {
    clone_dir: String,
    has_token: bool,
    gh_available: bool,
}

fn repo_clone_dir(db: &DbHandle) -> Option<std::path::PathBuf> {
    let home = dirs::home_dir();
    match crate::settings::get(db, "repo.clone_dir").ok().flatten().filter(|s| !s.trim().is_empty()) {
        Some(s) => Some(crate::path_arg::expand_user(&s, home.as_deref())),
        None => crate::repo_clone::default_clone_dir(home.as_deref(), dirs::download_dir().as_deref(), |p| p.is_dir()),
    }
}

#[tauri::command]
pub fn get_repo_config(db: State<'_, DbHandle>) -> RepoConfig {
    RepoConfig {
        clone_dir: repo_clone_dir(&db).map(|p| p.display().to_string()).unwrap_or_default(),
        has_token: crate::repo_clone::has_stored_token(),
        gh_available: crate::repo_clone::gh_available(),
    }
}

#[tauri::command]
pub fn set_repo_clone_dir(db: State<'_, DbHandle>, dir: String) -> Result<(), String> {
    crate::settings::set(&db, "repo.clone_dir", dir.trim()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_github_token(token: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::repo_clone::set_stored_token(&token))
        .await
        .map_err(|e| format!("token task: {e}"))?
}

/// Clone a GitHub repo into the configured folder (`name (2)`, … when taken).
#[tauri::command]
pub async fn repo_clone(app: AppHandle, db: State<'_, DbHandle>, url: String) -> Result<String, String> {
    let u = crate::repo_url::parse_repo_url(&url).ok_or_else(|| "Keine GitHub-Repo-URL.".to_string())?;
    let parent = repo_clone_dir(&db).ok_or_else(|| "Kein Zielordner — in Settings → Repositories festlegen.".to_string())?;
    let out = tauri::async_runtime::spawn_blocking(move || {
        let token = crate::repo_clone::github_token();
        let mut emit = progress_emitter(&app, "clone");
        crate::repo_clone::clone_to(&u, &parent, token.as_deref(), &mut emit)
    })
    .await
    .map_err(|e| format!("clone task: {e}"))??;
    reveal_in_file_manager(&out);
    Ok(out.display().to_string())
}

// ── clock — world clock zone persistence (v0.121.0) ───────────────────

/// Settings key for the world-clock zone list (JSON array of IANA tz ids).
const KEY_CLOCK_ZONES: &str = "clock.zones";

/// Read the persisted zone list as a raw JSON string (the frontend normalises
/// + supplies defaults when empty). Empty string = never set.
#[tauri::command]
pub fn get_clock_zones(db: State<'_, DbHandle>) -> Result<String, String> {
    Ok(settings::get(&db, KEY_CLOCK_ZONES)
        .map_err(map_err)?
        .unwrap_or_default())
}

/// Persist the zone list. `zones_json` is a JSON array of tz-id strings,
/// validated as parseable JSON before storing (a malformed value must never
/// wedge the panel; the frontend also normalises on read).
#[tauri::command]
pub fn set_clock_zones(db: State<'_, DbHandle>, zones_json: String) -> Result<(), String> {
    serde_json::from_str::<Vec<String>>(&zones_json)
        .map_err(|e| format!("invalid zones JSON: {e}"))?;
    settings::set(&db, KEY_CLOCK_ZONES, &zones_json).map_err(map_err)
}

// ── disk / daisy — DaisyDisk-style usage (v0.120.0) ───────────────────

/// Scan a folder (or the home dir when `path` is blank) and return the
/// bounded sunburst view + top files + volume info. Async + `spawn_blocking`
/// — a full `~` walk touches 10⁵–10⁶ files. Emits throttled
/// `disk-scan-progress` events while walking so the UI can show a live count.
/// The folder currently selected in Finder, if any — a directory as-is, a
/// file as its parent. `None` when nothing usable is selected or Automation
/// isn't granted (the caller then falls back to home).
#[cfg(target_os = "macos")]
fn finder_folder() -> Option<std::path::PathBuf> {
    // The same working folder the footer shows and touch/echo use — but
    // only when it comes from the SELECTION: without one, daisy keeps
    // scanning the home folder instead of the front window.
    let c = crate::finder_selection::context().ok()?;
    c.from_selection.then(|| std::path::PathBuf::from(c.dir))
}

#[cfg(not(target_os = "macos"))]
fn finder_folder() -> Option<std::path::PathBuf> {
    None
}

#[tauri::command]
pub async fn disk_scan(
    app: AppHandle,
    path: Option<String>,
) -> Result<crate::disk_usage::DiskScan, String> {
    use std::sync::Arc;
    // Bare `disk` prefers the folder selected in Finder (the `touch`/`loc`
    // convention), then falls back to home. A selected FILE resolves to its
    // parent directory — asking for a file's disk usage means its folder.
    let home = dirs::home_dir();
    let root = match path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        // `~/Downloads` is what people type — and what this command's own help
        // gives as an example. Taken literally it is a relative folder named
        // `~`, which does not exist.
        Some(p) => crate::path_arg::expand_user(p, home.as_deref()),
        None => finder_folder()
            .or(home)
            .ok_or_else(|| "Kein Home-Verzeichnis".to_string())?,
    };
    // Disks (mount, total, free) from sysinfo — passed into the pure scanner.
    let disks: Vec<(String, u64, u64)> = {
        use sysinfo::Disks;
        Disks::new_with_refreshed_list()
            .list()
            .iter()
            .map(|d| {
                (
                    d.mount_point().to_string_lossy().into_owned(),
                    d.total_space(),
                    d.available_space(),
                )
            })
            .collect()
    };
    let progress = Arc::new(crate::disk_usage::ScanProgress::default());

    // Progress emitter: poll the shared counters every 200 ms until the scan
    // signals done (a flag flipped after the blocking walk returns).
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let (app, progress, done) = (app.clone(), progress.clone(), done.clone());
        std::thread::spawn(move || {
            use std::sync::atomic::Ordering;
            while !done.load(Ordering::Relaxed) {
                let _ = app.emit(
                    "disk-scan-progress",
                    serde_json::json!({
                        "items": progress.items.load(Ordering::Relaxed),
                        "bytes": progress.bytes.load(Ordering::Relaxed),
                    }),
                );
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        });
    }

    let result = {
        let (progress, disks) = (progress.clone(), disks);
        tauri::async_runtime::spawn_blocking(move || {
            crate::disk_usage::scan(&root, &disks, &progress)
        })
        .await
        .map_err(|e| format!("disk task: {e}"))?
    };
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    result
}

/// Move a scanned file/folder to the Trash (the DaisyDisk "collector" — free
/// up the space you just found). macOS/Linux via the `trash` plugin path; the
/// path must exist and is confirmed on the frontend before this is called.
/// Trash a whole collection at once (v0.169.0). Per-item report — a path that
/// vanished between scan and click is reported, not fatal; see
/// `disk_usage::trash_batch`. Runs off the main thread: the Trash move can
/// block on a slow volume.
#[tauri::command]
pub async fn disk_trash_many(paths: Vec<String>) -> Result<crate::disk_usage::TrashReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        Ok(crate::disk_usage::trash_batch(&paths, |p| {
            if !p.exists() {
                return Err("Pfad existiert nicht mehr".to_string());
            }
            trash::delete(p).map_err(|e| format!("In den Papierkorb fehlgeschlagen: {e}"))
        }))
    })
    .await
    .map_err(|e| format!("disk task: {e}"))?
}

#[tauri::command]
pub async fn disk_trash(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path);
        if !p.exists() {
            return Err("Pfad existiert nicht mehr".to_string());
        }
        trash::delete(p).map_err(|e| format!("In den Papierkorb fehlgeschlagen: {e}"))
    })
    .await
    .map_err(|e| format!("disk task: {e}"))?
}

// ── adb — Android device control (v0.119.0) ───────────────────────────

/// adb availability + connected devices in one probe. Never errors — a
/// missing adb yields `found: false` (the panel renders the install card).
#[derive(serde::Serialize)]
pub struct AdbStatus {
    pub found: bool,
    pub devices: Vec<crate::adb::AdbDevice>,
    pub recording: bool,
}

#[tauri::command]
pub async fn adb_status(state: State<'_, crate::adb::AdbRecordState>) -> Result<AdbStatus, String> {
    let recording = crate::adb::record_active(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let found = crate::adb::adb_path().is_some();
        let devices = if found {
            crate::adb::list_devices().unwrap_or_default()
        } else {
            Vec::new()
        };
        Ok(AdbStatus {
            found,
            devices,
            recording,
        })
    })
    .await
    .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_dashboard(serial: String) -> Result<crate::adb::AdbDashboard, String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::dashboard(&serial))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_set(serial: String, what: String, value: i64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::set_control(&serial, &what, value))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_key(serial: String, keycode: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::press_key(&serial, &keycode))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_text(serial: String, text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::input_text(&serial, &text))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_tap(serial: String, x: i64, y: i64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::tap(&serial, x, y))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_swipe(
    serial: String,
    x1: i64,
    y1: i64,
    x2: i64,
    y2: i64,
    dur_ms: i64,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::swipe(&serial, x1, y1, x2, y2, dur_ms))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

/// Device screenshot → Mac clipboard + history (the qr/figlet canonical-PNG
/// path, so the watcher fuse arms and no duplicate image row appears).
#[tauri::command]
pub async fn adb_screenshot(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    serial: String,
) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    let png = tauri::async_runtime::spawn_blocking(move || crate::adb::screenshot_png(&serial))
        .await
        .map_err(|e| format!("adb task: {e}"))??;
    let b64 = B64.encode(&png);
    copy_png_to_clipboard_and_history(&app, &db, &watcher, &b64, "android", "screenshot")?;
    crate::sound::play(crate::sound::Sound::Screenshot);
    Ok(())
}

#[tauri::command]
pub async fn adb_record_start(
    state: State<'_, crate::adb::AdbRecordState>,
    serial: String,
) -> Result<(), String> {
    crate::adb::record_start(&state, &serial)
}

#[tauri::command]
pub async fn adb_record_stop(
    app: AppHandle,
    state: State<'_, crate::adb::AdbRecordState>,
) -> Result<String, String> {
    let path = crate::adb::record_stop(&state)?;
    let _ = &app; // reveal is path-only; AppHandle kept for signature parity
    reveal_in_file_manager(&path);
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn adb_packages(serial: String, include_system: bool) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::list_packages(&serial, include_system))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_app_action(
    serial: String,
    action: String,
    package: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::app_action(&serial, &action, &package))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_wifi_tcpip(serial: String, port: u16) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::wifi_enable_tcpip(&serial, port))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_wifi_connect(ip_port: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::wifi_connect(&ip_port))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_wifi_disconnect(serial: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::adb::wifi_disconnect(&serial))
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

// ── loc — lines-of-code statistics (v0.117.0) ─────────────────────────

/// Count lines of code. `paths` absent/empty → the live Finder selection
/// (macOS; surfaces the Automation sentinel like `get_finder_selection`).
/// Async + `spawn_blocking` — tokei walks a whole directory tree.
#[tauri::command]
pub async fn loc_count(
    paths: Option<Vec<String>>,
    respect_ignores: Option<bool>,
) -> Result<crate::loc::LocReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths: Vec<String> = match paths {
            // Typed paths, so `loc ~/claude/foo` has to resolve; the Finder
            // selection below is already absolute.
            Some(p) if !p.is_empty() => {
                let home = dirs::home_dir();
                p.iter()
                    .map(|s| crate::path_arg::expand_user_str(s, home.as_deref()))
                    .collect()
            }
            _ => {
                #[cfg(target_os = "macos")]
                {
                    let sel = crate::finder_selection::read()?;
                    if sel.is_empty() {
                        // Distinct from an Automation denial — the frontend
                        // renders "select a folder in Finder" for this one.
                        return Err("loc.no_selection".to_string());
                    }
                    sel.iter().map(|p| p.display().to_string()).collect()
                }
                #[cfg(not(target_os = "macos"))]
                {
                    // No Explorer-selection reading yet (same gap as md2pdf) —
                    // the explicit-path form works everywhere.
                    return Err("loc.no_selection".to_string());
                }
            }
        };
        crate::loc::count(&paths, respect_ignores.unwrap_or(true))
    })
    .await
    .map_err(|e| format!("loc task: {e}"))?
}

// ── Wakelock ──────────────────────────────────────────────────────────

/// Toggle the wakelock. Returns the resulting state (`true` = active,
/// `false` = off). On macOS this spawns `caffeinate -disu`; on
/// Windows / Linux it spawns the cursor-jiggle worker. Also emits
/// `wakelock-changed` with the resulting state so the popup's footer
/// LED can update without polling.
#[tauri::command]
pub fn wakelock_set(
    app: AppHandle,
    state: State<'_, crate::wakelock::WakelockState>,
    enable: bool,
    source: Option<String>,
    mode: Option<String>,
    keep_popup: Option<bool>,
) -> bool {
    // `mode` absent → Full, the historical behaviour (every existing caller).
    // "dark" (v0.116.0) = system awake, display free to sleep — see wakelock.rs.
    let wl_mode = crate::wakelock::WakelockMode::from_str(mode.as_deref().unwrap_or("full"));
    let new_state = crate::wakelock::set_enabled_with_mode(state.inner(), enable, wl_mode);
    let _ = app.emit("wakelock-changed", wakelock_status(&state));
    // Close the popup the normal way (on macOS this also `app.hide()`s, so
    // focus returns to the prior app), then — a beat LATER — pop the
    // status flourish. Showing the overlay shortly after `app.hide()` has
    // settled mirrors the screenshot-preview flow, which is the one path
    // that reliably orders a fresh Accessory-app window on-screen; showing
    // it synchronously (or after a window-only hide) left it off-screen.
    // Brand the toast by which keyword was used (`caffeine` vs `wakelock`);
    // both drive the identical animation/behaviour.
    let label = if source.as_deref() == Some("caffeine") {
        "Caffeine"
    } else {
        "Wakelock"
    };
    let (title, subtitle) = if new_state {
        match wl_mode {
            crate::wakelock::WakelockMode::Dark => (
                "Dark Wake On".to_string(),
                "System stays awake — screen may sleep",
            ),
            crate::wakelock::WakelockMode::Full => {
                (format!("{label} On"), "Sleep & screen lock are paused")
            }
        }
    } else {
        (format!("{label} Off"), "Normal sleep behaviour resumed")
    };
    let toast = crate::status_toast::StatusToast {
        kind: "wakelock".into(),
        on: new_state,
        title,
        subtitle: subtitle.into(),
    };
    if keep_popup.unwrap_or(false) {
        // Footer toggle (v0.129.1): the user is mid-session in the popup —
        // keep it open, still pop the flourish (the `wakelock-changed` event
        // above already updated the footer LED + tooltip).
        crate::status_toast::announce_keeping_popup(&app, toast);
    } else {
        crate::status_toast::announce(&app, toast);
    }
    new_state
}

/// Wakelock status for the footer: on + which mode. The `wakelock-changed`
/// event carries the same shape.
#[derive(serde::Serialize, Clone)]
pub struct WakelockStatus {
    pub on: bool,
    pub mode: String,
}

fn wakelock_status(state: &State<'_, crate::wakelock::WakelockState>) -> WakelockStatus {
    WakelockStatus {
        on: crate::wakelock::is_enabled(state.inner()),
        mode: crate::wakelock::current_mode(state.inner())
            .as_str()
            .to_string(),
    }
}

#[tauri::command]
pub fn wakelock_get(state: State<'_, crate::wakelock::WakelockState>) -> WakelockStatus {
    wakelock_status(&state)
}

/// Show an on-screen status toast (hide popup + animated flourish). Used
/// by the frontend for timer / alarm confirmations (wakelock fires its
/// own via `wakelock_set`).
#[tauri::command]
pub fn show_status_toast(app: AppHandle, kind: String, on: bool, title: String, subtitle: String) {
    crate::status_toast::announce(
        &app,
        crate::status_toast::StatusToast {
            kind,
            on,
            title,
            subtitle,
        },
    );
}

/// Pull the most recent status-toast payload (the toast window reads this
/// on mount + on each `status-toast-changed` event).
#[tauri::command]
pub fn get_status_toast(
    state: State<'_, crate::status_toast::LatestToast>,
) -> Option<crate::status_toast::StatusToast> {
    state.0.lock().clone()
}

/// Hide the toast window — called by the toast's own auto-dismiss timer.
#[tauri::command]
pub fn hide_status_toast(app: AppHandle) {
    crate::status_toast::set_hit_rect(&app, None);
    crate::status_toast::hide(&app);
}

/// The volume HUD's clickable card rect (window-local CSS px), or `None` when
/// nothing in the toast should take the mouse (v0.197.0).
#[tauri::command]
pub fn status_toast_hit_rect(app: AppHandle, rect: Option<crate::status_toast::HitRect>) {
    crate::status_toast::set_hit_rect(&app, rect);
}

/// The user finished a drag on the volume HUD — return key focus.
#[tauri::command]
pub fn status_toast_release_focus(app: AppHandle) {
    crate::status_toast::release_focus(&app);
}

// ── Appearance / theme ────────────────────────────────────────────────

const KEY_THEME: &str = "appearance.theme";
const KEY_ACCENT_COLOR: &str = "appearance.accent_color";
const KEY_COMMAND_COLOR: &str = "appearance.command_color";

/// Normalise an arbitrary hex colour string: `""` means "use the active
/// theme's default", otherwise `#rrggbb` (6 lowercase ASCII hex digits).
/// Anything else collapses to `""` on read or is rejected on write.
fn normalise_hex_color(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
    {
        return trimmed.to_ascii_lowercase();
    }
    String::new()
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HighlightColors {
    pub accent: String,
    pub command: String,
}

#[tauri::command]
pub fn get_highlight_colors(db: State<'_, DbHandle>) -> Result<HighlightColors, String> {
    let accent_raw = settings::get_or(&db, KEY_ACCENT_COLOR, "").map_err(map_err)?;
    let command_raw = settings::get_or(&db, KEY_COMMAND_COLOR, "").map_err(map_err)?;
    Ok(HighlightColors {
        accent: normalise_hex_color(&accent_raw),
        command: normalise_hex_color(&command_raw),
    })
}

#[tauri::command]
pub fn set_highlight_colors(
    db: State<'_, DbHandle>,
    accent: String,
    command: String,
) -> Result<(), String> {
    let accent_norm = normalise_hex_color(&accent);
    if !accent.trim().is_empty() && accent_norm.is_empty() {
        return Err(format!("invalid accent colour {accent:?} — expected #rrggbb or empty"));
    }
    let command_norm = normalise_hex_color(&command);
    if !command.trim().is_empty() && command_norm.is_empty() {
        return Err(format!("invalid command colour {command:?} — expected #rrggbb or empty"));
    }
    settings::set(&db, KEY_ACCENT_COLOR, &accent_norm).map_err(map_err)?;
    settings::set(&db, KEY_COMMAND_COLOR, &command_norm).map_err(map_err)
}

/// Normalise an arbitrary stored / incoming theme string to one of the
/// three valid values. Anything unrecognised collapses to `"system"`
/// so a hand-edited settings DB can never wedge the UI.
fn normalise_theme(s: &str) -> &'static str {
    match s {
        "light" => "light",
        "dark" => "dark",
        "apple-dark" => "apple-dark",
        _ => "system",
    }
}

/// Read the persisted theme preference. One of `"light"`, `"dark"`,
/// `"apple-dark"`, `"system"`. Defaults to `"system"` (follow the OS) on a fresh
/// install — the long-standing pre-v0.20.0 behaviour.
#[tauri::command]
pub fn get_theme_preference(db: State<'_, DbHandle>) -> Result<String, String> {
    let raw = settings::get_or(&db, KEY_THEME, "system").map_err(map_err)?;
    Ok(normalise_theme(&raw).to_string())
}

/// Persist the theme preference. Rejects anything that isn't one of
/// the valid values rather than silently storing garbage.
#[tauri::command]
pub fn set_theme_preference(db: State<'_, DbHandle>, theme: String) -> Result<(), String> {
    let normalised = normalise_theme(&theme);
    if normalised != theme {
        return Err(format!(
            "invalid theme {theme:?} — expected one of light / dark / apple-dark / system",
        ));
    }
    settings::set(&db, KEY_THEME, normalised).map_err(map_err)
}

// ── App language (English / German) ────────────────────────────────────

#[derive(Debug, Clone, serde::Serialize)]
pub struct LanguageInfo {
    /// Stored preference: `system` | `en` | `de`.
    pub setting: String,
    /// What the app actually shows: `en` | `de`.
    pub effective: crate::i18n::Lang,
    /// The OS language, for the "System (…)" option label.
    pub system: crate::i18n::Lang,
}

pub(crate) fn language_info(setting: &str) -> LanguageInfo {
    let system = crate::i18n::system_lang();
    LanguageInfo {
        setting: crate::i18n::normalise_setting(setting).to_string(),
        effective: crate::i18n::resolve(setting, system),
        system,
    }
}

#[tauri::command]
pub fn get_language(db: State<'_, DbHandle>) -> Result<LanguageInfo, String> {
    let raw = settings::get_or(&db, crate::i18n::KEY_LANGUAGE, "system").map_err(map_err)?;
    Ok(language_info(&raw))
}

/// Persist the language preference, switch Rust's own text (tray menu) and
/// tell every window (`language-changed`) so each one swaps its catalogue.
#[tauri::command]
pub fn set_language(
    app: AppHandle,
    db: State<'_, DbHandle>,
    setting: String,
) -> Result<LanguageInfo, String> {
    let normalised = crate::i18n::normalise_setting(&setting);
    if normalised != setting {
        return Err(format!("invalid language {setting:?} — expected system / en / de"));
    }
    settings::set(&db, crate::i18n::KEY_LANGUAGE, normalised).map_err(map_err)?;
    let info = language_info(normalised);
    crate::i18n::set_current(info.effective);
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || crate::retranslate_tray(&app2));
    let _ = app.emit("language-changed", &info);
    Ok(info)
}

// ── Feedback sounds (v0.84.57) ─────────────────────────────────────────

const KEY_SOUND_ENABLED: &str = "sound.enabled";

/// Read the persisted master sound toggle. Defaults to `true` (sounds on) on
/// a fresh install — the long-standing behaviour where the expand click
/// always played.
#[tauri::command]
pub fn get_sound_enabled(db: State<'_, DbHandle>) -> Result<bool, String> {
    settings::get_bool(&db, KEY_SOUND_ENABLED, true).map_err(map_err)
}

/// Persist the master sound toggle and apply it in-process immediately (so
/// the change takes effect without a relaunch).
#[tauri::command]
pub fn set_sound_enabled(db: State<'_, DbHandle>, enabled: bool) -> Result<(), String> {
    settings::set(
        &db,
        KEY_SOUND_ENABLED,
        if enabled { "true" } else { "false" },
    )
    .map_err(map_err)?;
    crate::sound::set_enabled(enabled);
    Ok(())
}

const KEY_SCREENSHOT_SOUND: &str = "sound.screenshot_style";

/// The screenshot cue's shutter style: "camera" (default) | "snap" | "dslr" |
/// "switch" | "off". Reads the live in-process atomic — seeded from settings at startup
/// and updated by every set, so it is always in sync with the DB and already
/// normalised.
#[tauri::command]
pub fn get_screenshot_sound() -> String {
    crate::sound::screenshot_style_str().to_string()
}

/// Persist + apply the screenshot shutter style, then play the newly chosen
/// sound once as an immediate preview (unless "off" / master toggle off) —
/// picking a sound you can't hear would be guesswork.
#[tauri::command]
pub fn set_screenshot_sound(db: State<'_, DbHandle>, style: String) -> Result<String, String> {
    let style = crate::sound::normalise_screenshot_style(&style);
    settings::set(&db, KEY_SCREENSHOT_SOUND, style).map_err(map_err)?;
    crate::sound::set_screenshot_style(style);
    crate::sound::play(crate::sound::Sound::Screenshot); // no-ops on Off
    Ok(style.to_string())
}

/// What the settings row of a selectable cue (`"ocr"` / `"expand"`) shows.
#[derive(serde::Serialize)]
pub struct CueSound {
    pub style: String,
    /// Every style, default first, `off` last.
    pub styles: Vec<String>,
}

fn cue_sound_of(set: &crate::sound::CueStyles) -> CueSound {
    CueSound {
        style: set.current_str().to_string(),
        styles: set.names().into_iter().map(String::from).collect(),
    }
}

#[tauri::command]
pub fn get_cue_sound(cue: String) -> Result<CueSound, String> {
    let (set, _) = crate::sound::cue_styles(&cue).ok_or_else(|| format!("unknown cue {cue:?}"))?;
    Ok(cue_sound_of(set))
}

/// Persist + apply a cue's sound, then play it once as a preview.
#[tauri::command]
pub fn set_cue_sound(db: State<'_, DbHandle>, cue: String, style: String) -> Result<CueSound, String> {
    let (set, sound) =
        crate::sound::cue_styles(&cue).ok_or_else(|| format!("unknown cue {cue:?}"))?;
    let style = set.normalise(&style);
    settings::set(&db, set.key, style).map_err(map_err)?;
    set.set(style);
    crate::sound::play(sound); // no-ops on off
    Ok(cue_sound_of(set))
}

// ── Clipboard privacy (v0.76.0) ────────────────────────────────────────

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ClipboardPrivacy {
    /// Comma/newline-separated app-name substrings never captured from.
    pub exclude_apps: String,
    /// Seconds after a copy to auto-wipe the clipboard (0 = off).
    pub auto_clear_seconds: u32,
}

#[tauri::command]
pub fn get_clipboard_privacy(db: State<'_, DbHandle>) -> Result<ClipboardPrivacy, String> {
    use crate::clipboard_watcher::{KEY_AUTO_CLEAR_SECS, KEY_EXCLUDE_APPS};
    let exclude_apps = settings::get_or(&db, KEY_EXCLUDE_APPS, "").map_err(map_err)?;
    let auto_clear_seconds = settings::get_or(&db, KEY_AUTO_CLEAR_SECS, "0")
        .map_err(map_err)?
        .trim()
        .parse::<u32>()
        .unwrap_or(0);
    Ok(ClipboardPrivacy {
        exclude_apps,
        auto_clear_seconds,
    })
}

#[tauri::command]
pub fn set_clipboard_privacy(
    db: State<'_, DbHandle>,
    exclude_apps: String,
    auto_clear_seconds: u32,
) -> Result<(), String> {
    use crate::clipboard_watcher::{KEY_AUTO_CLEAR_SECS, KEY_EXCLUDE_APPS};
    settings::set(&db, KEY_EXCLUDE_APPS, exclude_apps.trim()).map_err(map_err)?;
    // Clamp to a sane ceiling (1 hour) so a typo can't park a wipe forever.
    let secs = auto_clear_seconds.min(3600);
    settings::set(&db, KEY_AUTO_CLEAR_SECS, &secs.to_string()).map_err(map_err)?;
    Ok(())
}

// ── Popup overlay size (v0.49.0+) ──────────────────────────────────────

const KEY_WINDOW_SIZE: &str = "appearance.window_size";

/// Normalise a stored / incoming popup-size string to one of the three
/// valid presets. Anything unrecognised collapses to `"medium"` so a
/// hand-edited settings DB can never wedge the window.
fn normalise_window_size(s: &str) -> &'static str {
    match s {
        "small" => "small",
        "large" => "large",
        _ => "medium",
    }
}

/// Logical (point) dimensions for each popup-size preset. `medium` is the
/// historical 700×500 default the window ships with in `tauri.conf.json`.
fn window_size_dimensions(size: &str) -> (f64, f64) {
    match size {
        "small" => (600.0, 430.0),
        "large" => (840.0, 600.0),
        _ => (700.0, 500.0),
    }
}

/// Resize the popup window to a preset. The actual mutation is dispatched
/// to the main thread (macOS requires window changes there). Best-effort —
/// a missing window is a silent no-op. The next `show_and_position` recentres
/// the window using the new size, so no explicit re-centre is needed here.
fn resize_popup(app: &AppHandle, size: &str) {
    let (w, h) = window_size_dimensions(size);
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app2.get_webview_window(crate::hotkey::POPUP_LABEL) {
            let _ = win.set_size(tauri::LogicalSize::new(w, h));
        }
    });
}

/// Apply the persisted popup size at startup. Called from `lib.rs` setup so
/// the window opens at the user's chosen size from the very first show.
pub fn apply_window_size(app: &AppHandle, db: &DbHandle) {
    let size = settings::get_or(db, KEY_WINDOW_SIZE, "medium")
        .map(|s| normalise_window_size(&s).to_string())
        .unwrap_or_else(|_| "medium".to_string());
    resize_popup(app, &size);
}

/// Read the persisted popup-size preference. One of `"small"`, `"medium"`,
/// `"large"`. Defaults to `"medium"` on a fresh install.
#[tauri::command]
pub fn get_window_size_preference(db: State<'_, DbHandle>) -> Result<String, String> {
    let raw = settings::get_or(&db, KEY_WINDOW_SIZE, "medium").map_err(map_err)?;
    Ok(normalise_window_size(&raw).to_string())
}

/// Persist the popup-size preference and resize the live window. Rejects
/// anything that isn't one of the three valid presets.
#[tauri::command]
pub fn set_window_size_preference(
    app: AppHandle,
    db: State<'_, DbHandle>,
    size: String,
) -> Result<(), String> {
    let normalised = normalise_window_size(&size);
    if normalised != size {
        return Err(format!(
            "invalid window size {size:?} — expected one of small / medium / large",
        ));
    }
    settings::set(&db, KEY_WINDOW_SIZE, normalised).map_err(map_err)?;
    resize_popup(&app, normalised);
    Ok(())
}

// ── CRT popup animation duration (configurable, v0.113.0) ──────────────────

/// Settings key: duration (ms) of the popup's CRT power-ON. **`0` = off**
/// (instant show/hide, like `prefers-reduced-motion`).
///
/// Only the power-ON is stored. The power-OFF is DERIVED from it in the
/// frontend (`crtOffMs`), because `hidePopup` AWAITS the power-off before the
/// hide IPC: two independent fields would let a user make the dismiss outlast
/// the summon, and a decided-upon dismiss must never wait. One value keeps
/// that invariant structurally impossible to break.
const KEY_CRT_MS: &str = "appearance.crt_ms";

/// Ships-with value — mirrors `CRT_ON_MS` in `lib/md3-motion.ts` (pinned by a
/// test on both sides so the two can't drift).
pub const CRT_MS_DEFAULT: u32 = 250;
/// Below this the tube is a flicker rather than an animation.
pub const CRT_MS_MIN: u32 = 80;
/// Ceiling. Past this the popup stops feeling instant — see the perceived-
/// latency note on `CRT_ON_MS`; the user may go there, but not further.
pub const CRT_MS_MAX: u32 = 900;
/// Compile-time guard: the shipped default must sit inside its own bounds
/// (a default outside them would be silently clamped away on first save).
const _: () = assert!(CRT_MS_MIN <= CRT_MS_DEFAULT && CRT_MS_DEFAULT <= CRT_MS_MAX);

/// Pure: stored string → effective duration. Unset / blank / garbage falls
/// back to the default (a hand-edited DB must never wedge the popup shut or
/// leave it animating for a minute); `0` is honoured as "off"; everything else
/// is clamped into `[CRT_MS_MIN, CRT_MS_MAX]`.
fn normalise_crt_ms(raw: Option<&str>) -> u32 {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => CRT_MS_DEFAULT,
        Some(s) => match s.parse::<u32>() {
            Ok(0) => 0,
            Ok(n) => n.clamp(CRT_MS_MIN, CRT_MS_MAX),
            Err(_) => CRT_MS_DEFAULT,
        },
    }
}

/// The popup's CRT animation duration + the bounds the settings UI renders
/// (bounds come from here so they can't drift out of sync with the clamp).
#[derive(serde::Serialize)]
pub struct CrtAnimation {
    /// Power-on duration in ms; `0` = animation off.
    pub ms: u32,
    pub min: u32,
    pub max: u32,
    pub default_ms: u32,
}

pub(crate) fn crt_animation(db: &DbHandle) -> CrtAnimation {
    let raw = settings::get(db, KEY_CRT_MS).ok().flatten();
    CrtAnimation {
        ms: normalise_crt_ms(raw.as_deref()),
        min: CRT_MS_MIN,
        max: CRT_MS_MAX,
        default_ms: CRT_MS_DEFAULT,
    }
}

/// Read the CRT power-on duration (ms) plus its bounds. `0` = off.
#[tauri::command]
pub fn get_crt_animation(db: State<'_, DbHandle>) -> CrtAnimation {
    crt_animation(&db)
}

/// Persist the CRT power-on duration (clamped; `0` disables the animation) and
/// tell the popup right away — `playCrtOn` runs synchronously in the
/// `window-shown` handler, so the frontend caches the value and cannot read it
/// at animation time. Returns the stored value.
#[tauri::command]
pub fn set_crt_animation(app: AppHandle, db: State<'_, DbHandle>, ms: u32) -> Result<u32, String> {
    let stored = normalise_crt_ms(Some(&ms.to_string()));
    settings::set(&db, KEY_CRT_MS, &stored.to_string()).map_err(map_err)?;
    let _ = app.emit("crt-animation-changed", stored);
    Ok(stored)
}

// ── Animation stage: Full / Reduced / Off (v0.163.0) ────────────────────────

/// Settings key for the app-wide animation stage. `"full"` (the default)
/// defers to the OS `prefers-reduced-motion` hint; `"reduced"` and `"off"`
/// are absolute. The frontend's `lib/motion-stage.ts` mirrors this whitelist
/// and resolves the EFFECTIVE stage — this side only stores + broadcasts.
const KEY_ANIMATION_STAGE: &str = "appearance.animations";

/// Pure: stored string → valid stage. Anything unknown (hand-edited DB, a
/// future build's value) collapses to `"full"` — the shipped default — so a
/// bad value can never wedge the UI into a state this build can't render.
pub(crate) fn normalise_animation_stage(raw: Option<&str>) -> &'static str {
    match raw.map(str::trim) {
        Some("reduced") => "reduced",
        Some("off") => "off",
        _ => "full",
    }
}

/// Read the persisted animation stage ("full" / "reduced" / "off").
#[tauri::command]
pub fn get_animation_stage(db: State<'_, DbHandle>) -> String {
    let raw = settings::get(&db, KEY_ANIMATION_STAGE).ok().flatten();
    normalise_animation_stage(raw.as_deref()).to_string()
}

/// Persist the animation stage and broadcast it — every window listens for
/// `animation-stage-changed` (the `crt-animation-changed` pattern), so the
/// Settings change applies live without a restart. Returns the stored value.
#[tauri::command]
pub fn set_animation_stage(
    app: AppHandle,
    db: State<'_, DbHandle>,
    stage: String,
) -> Result<String, String> {
    let stored = normalise_animation_stage(Some(&stage));
    settings::set(&db, KEY_ANIMATION_STAGE, stored).map_err(map_err)?;
    let _ = app.emit("animation-stage-changed", stored);
    Ok(stored.to_string())
}

/// System sleep status for the footer indicator (v0.114.0). Async +
/// `spawn_blocking` because it spawns `pmset` twice — a sync command would run
/// the subprocess ON the main thread (see the v0.105.0 audit note above the
/// IPC checklist). Non-macOS returns `supported: false` without spawning.
#[tauri::command]
pub async fn get_sleep_status() -> Result<crate::sleep_status::SleepStatus, String> {
    tauri::async_runtime::spawn_blocking(crate::sleep_status::current)
        .await
        .map_err(|e| format!("sleep-status task: {e}"))
}

/// Free space on the disk holding the home folder (footer, v0.195.0).
/// `None` when no disk could be read. Off the main thread: refreshing the
/// disk list touches every mount, and a sleeping network volume can stall.
#[tauri::command]
pub async fn get_free_space() -> Result<Option<crate::free_space::FreeSpace>, String> {
    tauri::async_runtime::spawn_blocking(crate::free_space::current)
        .await
        .map_err(|e| format!("free-space task: {e}"))
}

/// Force-format paste — bypasses the `paste.plain_text_only` setting and
/// always uses the entry's original content type. Wired to Shift+Enter
/// in the popup as a one-shot override for users who normally paste as
/// plain text but want to keep formatting *this* time.
#[tauri::command]
pub fn paste_entry_formatted(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    id: i64,
) -> Result<(), String> {
    require_accessibility()?;
    let entry = db::get(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "entry not found".to_string())?;

    hotkey::hide_popup(&app);
    watcher.mark_self_write(entry.content_type, &entry.content_data);
    paste::paste_entry(&entry).map_err(map_err)?;
    db::touch(&db, id).map_err(map_err)?;
    let _ = app.emit("clipboard-changed", ());
    Ok(())
}

#[tauri::command]
pub fn delete_entry(db: State<'_, DbHandle>, id: i64) -> Result<(), String> {
    db::delete(&db, id).map_err(map_err)
}

/// Pin / unpin a clipboard entry. Pinned entries float to the top of the
/// history and are exempt from the 1 000-row prune.
#[tauri::command]
pub fn set_clip_pinned(
    app: AppHandle,
    db: State<'_, DbHandle>,
    id: i64,
    pinned: bool,
) -> Result<(), String> {
    db::set_pinned(&db, id, pinned).map_err(map_err)?;
    let _ = app.emit("clipboard-changed", ());
    Ok(())
}

/// Attach / update / clear a note on a clipboard entry. An empty string clears
/// the note (and re-exposes the entry to pruning). Noted entries are highlighted
/// in the list and exempt from the prune.
#[tauri::command]
pub fn set_clip_note(
    app: AppHandle,
    db: State<'_, DbHandle>,
    id: i64,
    note: String,
) -> Result<(), String> {
    db::set_note(&db, id, Some(note.as_str())).map_err(map_err)?;
    let _ = app.emit("clipboard-changed", ());
    Ok(())
}

#[tauri::command]
pub fn clear_history(db: State<'_, DbHandle>) -> Result<(), String> {
    db::clear(&db).map_err(map_err)
}

#[tauri::command]
pub fn toggle_capture(state: State<'_, WatcherState>, paused: bool) -> Result<(), String> {
    state.paused.store(paused, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub fn get_capture_state(state: State<'_, WatcherState>) -> bool {
    state.paused.load(Ordering::Relaxed)
}

#[tauri::command]
pub fn hide_popup(app: AppHandle) -> Result<(), String> {
    hotkey::hide_popup(&app);
    Ok(())
}

/// Hide the popup, write `text` to the clipboard, and synthesize the paste
/// shortcut. Used by the inline calculator (and any other "compute and
/// paste" flow). The freshly-written clipboard entry would normally be
/// picked up by the watcher and recorded in history; we mark the write
/// so the watcher skips that one event — calc/color results aren't worth
/// adding to history (they're cheap to recompute).
#[tauri::command]
pub fn paste_text(
    app: AppHandle,
    watcher: State<'_, WatcherState>,
    text: String,
) -> Result<(), String> {
    require_accessibility()?;
    hotkey::hide_popup(&app);
    watcher.mark_self_write(crate::models::ContentType::Text, &text);
    paste::paste_text(&text).map_err(map_err)
}

/// Toggle the popup's hide-on-blur behaviour. The frontend sets this to
/// `true` before opening a modal child window (file dialog) so the popup
/// stays visible while the modal owns focus, then resets to `false` once
/// the modal is dismissed.
#[tauri::command]
pub fn set_suppress_hide(state: State<'_, UiState>, suppress: bool) -> Result<(), String> {
    state.suppress_hide.store(suppress, Ordering::Relaxed);
    Ok(())
}

/// Persisted user preference: does clicking outside the popup close it?
/// (Settings → Popup behavior; default true = historical behaviour.)
#[tauri::command]
pub fn get_popup_close_on_blur(db: State<'_, DbHandle>) -> Result<bool, String> {
    crate::settings::get_bool(&db, "popup.close_on_blur", true).map_err(map_err)
}

#[tauri::command]
pub fn set_popup_close_on_blur(
    db: State<'_, DbHandle>,
    state: State<'_, UiState>,
    close: bool,
) -> Result<(), String> {
    crate::settings::set(
        &db,
        "popup.close_on_blur",
        if close { "true" } else { "false" },
    )
    .map_err(map_err)?;
    // Live effect — the window-event handler reads this atomic.
    state.close_on_blur.store(close, Ordering::SeqCst);
    Ok(())
}

// ── Snippets ─────────────────────────────────────────────────────────────────

#[tauri::command]
pub fn list_snippets(db: State<'_, DbHandle>) -> Result<Vec<Snippet>, String> {
    // Through the read cache (A5): the Snippets tab poll/refresh no longer
    // decrypts every body per call.
    snippets::list_all_cached(&db)
        .map(|v| (*v).clone())
        .map_err(map_err)
}

#[tauri::command]
pub fn get_snippet_storage(db: State<'_, DbHandle>) -> Result<snippets::SnippetStorage, String> {
    snippets::storage_stats(&db).map_err(map_err)
}

#[tauri::command]
pub fn find_snippets(db: State<'_, DbHandle>, query: String) -> Result<Vec<Snippet>, String> {
    snippets::find_by_query(&db, &query).map_err(map_err)
}

/// Create (id = null) or update (id = some) a snippet.
#[tauri::command]
pub fn upsert_snippet(
    db: State<'_, DbHandle>,
    ae: State<'_, auto_expand::AutoExpandState>,
    id: Option<i64>,
    abbreviation: String,
    title: String,
    body: String,
    category_id: Option<i64>,
) -> Result<i64, String> {
    let result = match id {
        None => snippets::create(&db, &abbreviation, &title, &body, category_id).map_err(map_err),
        Some(existing_id) => {
            snippets::update(&db, existing_id, &abbreviation, &title, &body, category_id)
                .map_err(map_err)?;
            Ok(existing_id)
        }
    };
    if result.is_ok() {
        auto_expand::rebuild_table(&db, &ae);
        crate::sync::request_sync();
    }
    result
}

// ── Snippet groups (categories) ─────────────────────────────────────────────

#[tauri::command]
pub fn list_snippet_categories(
    db: State<'_, DbHandle>,
) -> Result<Vec<snippets::SnippetCategory>, String> {
    snippets::list_categories(&db).map_err(map_err)
}

#[tauri::command]
pub fn create_snippet_category(db: State<'_, DbHandle>, name: String) -> Result<i64, String> {
    snippets::create_category(&db, &name).map_err(map_err)
}

#[tauri::command]
pub fn rename_snippet_category(
    db: State<'_, DbHandle>,
    id: i64,
    name: String,
) -> Result<(), String> {
    snippets::rename_category(&db, id, &name).map_err(map_err)
}

#[tauri::command]
pub fn delete_snippet_category(db: State<'_, DbHandle>, id: i64) -> Result<(), String> {
    snippets::delete_category(&db, id).map_err(map_err)
}

#[tauri::command]
pub fn reorder_snippet_categories(db: State<'_, DbHandle>, ids: Vec<i64>) -> Result<(), String> {
    snippets::reorder_categories(&db, &ids).map_err(map_err)
}

/// Move a snippet to a group (or ungroup it with `category_id = null`).
#[tauri::command]
pub fn set_snippet_category(
    db: State<'_, DbHandle>,
    id: i64,
    category_id: Option<i64>,
) -> Result<(), String> {
    snippets::set_category(&db, id, category_id).map_err(map_err)
}

#[tauri::command]
pub fn delete_snippet(
    db: State<'_, DbHandle>,
    ae: State<'_, auto_expand::AutoExpandState>,
    id: i64,
) -> Result<(), String> {
    snippets::delete(&db, id).map_err(map_err)?;
    auto_expand::rebuild_table(&db, &ae);
    crate::sync::request_sync();
    Ok(())
}

/// Paste a snippet: hide the popup, write body to clipboard, simulate Ctrl+V.
#[tauri::command]
pub fn paste_snippet(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    id: i64,
) -> Result<(), String> {
    require_accessibility()?;
    let snippet = snippets::get_by_id(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "snippet not found".to_string())?;

    hotkey::hide_popup(&app);
    // Expand dynamic placeholders ({date}, {clipboard}, {cursor}, …) against
    // the current clipboard, then paste and honour any {cursor} marker.
    let rendered = crate::expander::render_snippet_body(&snippet.body);
    watcher.mark_self_write(crate::models::ContentType::Text, &rendered.text);
    paste::paste_text(&rendered.text).map_err(map_err)?;
    let _ = paste::move_cursor_left(rendered.cursor_back);
    Ok(())
}

/// Import snippets from a JSON document. Existing rows with the same
/// abbreviation are overwritten. Per-row errors are returned in the result
/// instead of aborting the whole import.
#[tauri::command]
pub fn import_snippets(
    db: State<'_, DbHandle>,
    ae: State<'_, auto_expand::AutoExpandState>,
    json: String,
) -> Result<ImportResult, String> {
    let r = backup::import_snippets_json(&db, &json).map_err(map_err)?;
    auto_expand::rebuild_table(&db, &ae);
    crate::sync::request_sync();
    Ok(r)
}

/// Read a JSON file from disk and import its snippets. The path comes from the
/// native file dialog *or* from a drag-and-drop onto the Snippets tab. Accepts
/// every snippet-bearing shape we export (full backup / snippets-only backup /
/// lean snippet array) and imports ONLY the snippets + their groups.
#[tauri::command]
pub async fn import_snippets_from_file(
    app: AppHandle,
    db: State<'_, DbHandle>,
    path: String,
) -> Result<ImportResult, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let json = std::fs::read_to_string(&path).map_err(|e| format!("read {path}: {e}"))?;
        let r = backup::import_snippets_json(&db, &json).map_err(map_err)?;
        let ae = app.state::<auto_expand::AutoExpandState>();
        auto_expand::rebuild_table(&db, &ae);
        crate::sync::request_sync();
        Ok(r)
    })
    .await
    .map_err(map_err)?
}

/// Export all snippets + their groups to `path` as a snippets-only backup
/// document (the exchange format an external snippet editor round-trips
/// through). Returns the number of snippets written.
#[tauri::command]
pub async fn export_snippets_to_file(db: State<'_, DbHandle>, path: String) -> Result<usize, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let count = snippets::list_all_cached(&db).map(|v| v.len()).map_err(map_err)?;
        let json = backup::export_snippets_json(&db).map_err(map_err)?;
        std::fs::write(&path, &json).map_err(|e| format!("write {path}: {e}"))?;
        Ok(count)
    })
    .await
    .map_err(map_err)?
}

/// Re-import the bundled default AI-prompt snippets. Existing rows
/// sharing an `abbreviation` get overwritten; user snippets with
/// distinct abbreviations are untouched. Surfaced via the Snippets-tab
/// "Restore defaults" button.
#[tauri::command]
pub fn restore_default_prompts(
    db: State<'_, DbHandle>,
    ae: State<'_, auto_expand::AutoExpandState>,
) -> Result<ImportResult, String> {
    let r = seed::restore_defaults(&db).map_err(map_err)?;
    auto_expand::rebuild_table(&db, &ae);
    crate::sync::request_sync();
    Ok(r)
}

// ── Cloud sync with cue ──────────────────────────────────────────────────────

#[tauri::command]
pub fn get_sync_config(db: State<'_, DbHandle>) -> Result<crate::sync::SyncConfig, String> {
    crate::sync::get_config(&db).map_err(map_err)
}

#[tauri::command]
pub fn set_sync_config(
    db: State<'_, DbHandle>,
    config: crate::sync::SyncConfig,
) -> Result<crate::sync::SyncConfig, String> {
    crate::sync::set_config(&db, &config).map_err(map_err)?;
    if config.enabled {
        crate::sync::request_sync();
    }
    crate::sync::get_config(&db).map_err(map_err)
}

#[tauri::command]
pub fn get_sync_status(db: State<'_, DbHandle>) -> Result<crate::sync::SyncStatus, String> {
    crate::sync::get_status(&db).map_err(map_err)
}

#[tauri::command]
pub fn sync_now() -> Result<(), String> {
    crate::sync::request_sync();
    Ok(())
}

/// Live connection probe for the Settings-UI checkmarks — async so the
/// blocking HTTP call runs on the command thread pool, never the main thread.
#[tauri::command]
pub async fn sync_test_connection(
    db: State<'_, DbHandle>,
) -> Result<crate::sync::SyncProbe, String> {
    let cfg = crate::sync::get_config(&db).map_err(map_err)?;
    Ok(crate::sync::test_connection(&cfg))
}

// ── Notes ────────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn list_notes(db: State<'_, DbHandle>) -> Result<Vec<Note>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || notes::list_all(&db).map_err(map_err))
        .await
        .map_err(map_err)?
}

#[tauri::command]
pub fn list_note_categories(db: State<'_, DbHandle>) -> Result<Vec<String>, String> {
    notes::list_categories(&db).map_err(map_err)
}

/// Promote a clipboard entry to a persistent note. Returns the note's id.
/// Errors if the clip no longer exists (e.g. just got pruned).
#[tauri::command]
pub fn save_clip_as_note(
    db: State<'_, DbHandle>,
    clip_id: i64,
    title: String,
    category: String,
) -> Result<i64, String> {
    notes::save_from_clip(&db, clip_id, &title, &category)
        .map_err(map_err)?
        .ok_or_else(|| "clipboard entry not found".to_string())
}

#[tauri::command]
pub fn create_note(
    db: State<'_, DbHandle>,
    title: String,
    body: String,
    category: String,
) -> Result<i64, String> {
    notes::create_text(&db, &title, &body, &category).map_err(map_err)
}

#[tauri::command]
pub fn update_note(
    db: State<'_, DbHandle>,
    id: i64,
    title: String,
    body: String,
    category: String,
) -> Result<(), String> {
    notes::update(&db, id, &title, &body, &category).map_err(map_err)
}

#[tauri::command]
pub fn delete_note(db: State<'_, DbHandle>, id: i64) -> Result<(), String> {
    notes::delete(&db, id).map_err(map_err)
}

#[tauri::command]
pub fn clear_notes(db: State<'_, DbHandle>) -> Result<(), String> {
    notes::clear_all(&db).map_err(map_err)
}

/// Paste a note. Honours the `paste.plain_text_only` setting in the same
/// way `paste_entry` does: HTML / RTF notes get downgraded to their
/// plain-text preview when the toggle is on. Image / Files notes paste
/// as-is regardless.
#[tauri::command]
pub fn paste_note(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    id: i64,
) -> Result<(), String> {
    require_accessibility()?;
    let note = notes::get(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "note not found".to_string())?;

    let plain_only = settings::get_bool(&db, KEY_PLAIN_TEXT_ONLY, true).unwrap_or(true);

    hotkey::hide_popup(&app);
    if plain_only
        && matches!(
            note.content_type,
            crate::models::ContentType::Html | crate::models::ContentType::Rtf
        )
    {
        watcher.mark_self_write(crate::models::ContentType::Text, &note.content_text);
        paste::paste_text(&note.content_text).map_err(map_err)
    } else {
        watcher.mark_self_write(note.content_type, &note.content_data);
        paste::paste_payload(note.content_type, &note.content_data, &note.content_text)
            .map_err(map_err)
    }
}

/// Force-format paste for notes — bypasses the plain-text setting and
/// uses the note's original content type. Mirrors `paste_entry_formatted`
/// for symmetry; expose to the frontend if a Shift+click override on
/// the Notes-tab Paste button is wanted in a future iteration.
#[tauri::command]
pub fn paste_note_formatted(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    id: i64,
) -> Result<(), String> {
    require_accessibility()?;
    let note = notes::get(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "note not found".to_string())?;

    hotkey::hide_popup(&app);
    watcher.mark_self_write(note.content_type, &note.content_data);
    paste::paste_payload(note.content_type, &note.content_data, &note.content_text).map_err(map_err)
}

// ── Backup (full app export / import) ────────────────────────────────────────

/// Build a backup JSON document. Each section (history / snippets /
/// notes / totp / settings) is included only if the corresponding flag
/// is `true` — lets the user opt out of, say, exporting their clipboard
/// history when sharing snippets with a colleague. Defaults to *all true*
/// if invoked without the flags (legacy callers). If `password` is
/// provided, the backup is encrypted with AES-256-GCM + Argon2id.
/// All backup commands are `async` + `spawn_blocking`: a full export decrypts
/// every row (multi-MB image blobs included) + optionally runs Argon2id, an
/// import replays it row by row — as sync commands that beachballed the whole
/// app on the MAIN thread for the duration of a photo-heavy restore.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn export_backup(
    db: State<'_, DbHandle>,
    include_history: Option<bool>,
    include_snippets: Option<bool>,
    include_notes: Option<bool>,
    include_totp: Option<bool>,
    include_settings: Option<bool>,
    include_timesheet: Option<bool>,
    password: Option<String>,
) -> Result<String, String> {
    let opts = backup::ExportOptions {
        include_history: include_history.unwrap_or(true),
        include_snippets: include_snippets.unwrap_or(true),
        include_notes: include_notes.unwrap_or(true),
        include_totp: include_totp.unwrap_or(true),
        include_settings: include_settings.unwrap_or(true),
        include_timesheet: include_timesheet.unwrap_or(false),
    };
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        backup::export_json_maybe_encrypted(&db, opts, password.as_deref()).map_err(map_err)
    })
    .await
    .map_err(|e| format!("backup task: {e}"))?
}

/// Convenience: build the backup JSON and write it directly to `path`.
/// Returns the number of bytes written. Same selective semantics as
/// `export_backup`.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn save_backup_to_file(
    db: State<'_, DbHandle>,
    path: String,
    include_history: Option<bool>,
    include_snippets: Option<bool>,
    include_notes: Option<bool>,
    include_totp: Option<bool>,
    include_settings: Option<bool>,
    include_timesheet: Option<bool>,
    password: Option<String>,
) -> Result<usize, String> {
    let opts = backup::ExportOptions {
        include_history: include_history.unwrap_or(true),
        include_snippets: include_snippets.unwrap_or(true),
        include_notes: include_notes.unwrap_or(true),
        include_totp: include_totp.unwrap_or(true),
        include_settings: include_settings.unwrap_or(true),
        include_timesheet: include_timesheet.unwrap_or(false),
    };
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let json =
            backup::export_json_maybe_encrypted(&db, opts, password.as_deref()).map_err(map_err)?;
        std::fs::write(&path, &json).map_err(|e| format!("write {path}: {e}"))?;
        Ok(json.len())
    })
    .await
    .map_err(|e| format!("backup task: {e}"))?
}

/// Read a backup JSON file from `path` and merge it into the live database.
/// If the file is encrypted (detected automatically), the `password` parameter
/// is required. Returns import counts.
#[tauri::command]
pub async fn import_backup(
    db: State<'_, DbHandle>,
    path: String,
    password: Option<String>,
) -> Result<BackupImportResult, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let json = std::fs::read_to_string(&path).map_err(|e| format!("read {path}: {e}"))?;
        backup::import_json_maybe_encrypted(&db, &json, password.as_deref()).map_err(map_err)
    })
    .await
    .map_err(|e| format!("backup task: {e}"))?
}

/// Check if a backup file is encrypted. The frontend uses this to decide
/// whether to prompt for a password before importing.
#[tauri::command]
pub async fn is_backup_encrypted(path: String) -> Result<bool, String> {
    // Only inspect the first 512 bytes — encrypted envelopes have
    // `"encrypted": true` right at the start, avoiding reading multi-100 MB
    // plaintext backups into RAM just for a header check.
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::Read;
        let mut f = std::fs::File::open(&path).map_err(|e| format!("read {path}: {e}"))?;
        let mut buf = [0u8; 512];
        let n = f.read(&mut buf).map_err(|e| format!("read {path}: {e}"))?;
        let head = String::from_utf8_lossy(&buf[..n]);
        Ok(head.contains("\"encrypted\":true") || head.contains("\"encrypted\": true"))
    })
    .await
    .map_err(|e| format!("backup task: {e}"))?
}

// ── Passive auto-expansion (aText-style, v0.56.0) ──────────────────────────────

/// Read the passive auto-expansion config from settings (defaults applied).
#[tauri::command]
pub fn get_auto_expand_config(
    db: State<'_, DbHandle>,
) -> Result<auto_expand::AutoExpandConfig, String> {
    Ok(auto_expand::load_config(&db))
}

/// Persist a new auto-expansion config and (re)arm or disarm the passive
/// key monitor to match. Returns the now-effective config.
#[tauri::command]
pub fn set_auto_expand_config(
    app: AppHandle,
    db: State<'_, DbHandle>,
    ae: State<'_, auto_expand::AutoExpandState>,
    config: auto_expand::AutoExpandConfig,
) -> Result<auto_expand::AutoExpandConfig, String> {
    auto_expand::save_config(&db, &config).map_err(map_err)?;
    auto_expand::apply(&app, &db, &ae);
    Ok(auto_expand::load_config(&db))
}

// ── Configurable global action hotkeys ───────────────────────────────────────

/// List every configurable action hotkey with its effective + default binding.
#[tauri::command]
pub fn list_action_hotkeys(app: AppHandle) -> Vec<crate::hotkey::ActionHotkeyView> {
    crate::hotkey::action_views(&app)
}

/// Bind (or clear, with empty `shortcut`) an action hotkey. Validates against
/// every other binding; returns a human error on conflict / parse failure.
#[tauri::command]
pub fn set_action_hotkey(app: AppHandle, id: String, shortcut: String) -> Result<(), String> {
    crate::hotkey::set_action_hotkey(&app, &id, &shortcut)
}

/// Reset an action hotkey to its built-in default.
#[tauri::command]
pub fn reset_action_hotkey(app: AppHandle, id: String) -> Result<(), String> {
    crate::hotkey::reset_action_hotkey(&app, &id)
}

// ── boom — audio enhancement (DSP engine; phase 1a) ───────────────────────────

/// Whether the host supports the boom engine (macOS 14.2+ process-tap API).
#[tauri::command]
pub fn boom_available() -> bool {
    crate::boom::is_supported()
}

/// All built-in EQ presets (genre + device-correction).
#[tauri::command]
pub fn boom_presets() -> Vec<crate::boom::Preset> {
    crate::boom::presets()
}

/// Whether the audio backend is installed — macOS: the "boom Audio" virtual
/// driver; Windows: Equalizer APO (boom writes its config; no own driver).
#[tauri::command]
pub fn boom_driver_installed() -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::boom::macos::driver_present()
    }
    #[cfg(target_os = "windows")]
    {
        crate::boom::windows::available()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        false
    }
}

/// Install the bundled driver (admin prompt + coreaudiod restart).
#[tauri::command]
pub async fn boom_install_driver(app: AppHandle) -> Result<(), String> {
    // Waits on the admin password dialog — the app must stay responsive.
    tauri::async_runtime::spawn_blocking(move || boom_install_driver_blocking(app))
        .await
        .map_err(|e| format!("install task: {e}"))?
}

fn boom_install_driver_blocking(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        crate::boom::macos::install_driver(&app)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Ok(())
    }
}

/// Uninstall the driver (admin prompt + coreaudiod restart).
#[tauri::command]
pub async fn boom_uninstall_driver() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(boom_uninstall_driver_blocking)
        .await
        .map_err(|e| format!("uninstall task: {e}"))?
}

fn boom_uninstall_driver_blocking() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        crate::boom::macos::uninstall_driver()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(())
    }
}

/// Live level-meter readout (input/output RMS + clip).
#[tauri::command]
pub fn boom_levels() -> crate::boom::BoomLevels {
    crate::boom::levels()
}

/// Clear the mute on both bridge devices — the boom panel's "Unmute" button.
#[tauri::command]
pub fn boom_unmute() -> bool {
    crate::boom::unmute()
}

#[tauri::command]
pub fn get_boom_config(db: State<'_, DbHandle>) -> crate::boom::BoomConfig {
    crate::boom::BoomConfig::load(&db)
}

/// Persist the boom config (and, in phase 1b, push it to the live DSP engine).
#[tauri::command]
/// `async` — `boom::apply` starts/stops the CoreAudio bridge, which can block
/// on the engine lock while the idle gate is mid-probe (up to ~2.4 s). On the
/// main thread that froze the whole UI on a slider drag.
pub async fn set_boom_config(
    app: AppHandle,
    config: crate::boom::BoomConfig,
) -> Result<crate::boom::BoomConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<DbHandle>();
        config.save(&db).map_err(map_err)?;
        crate::boom::apply(&db); // start/stop the engine + push DSP params
        Ok(crate::boom::BoomConfig::load(&db))
    })
    .await
    .map_err(|e| format!("boom task: {e}"))?
}

// ── Window palette (Moom-style hover palette) ─────────────────────────────────

#[tauri::command]
pub fn get_window_palette_config(
    db: State<'_, DbHandle>,
) -> crate::window_palette::WindowPaletteConfig {
    crate::window_palette::WindowPaletteConfig::load(&db)
}

#[tauri::command]
pub fn set_window_palette_config(
    app: AppHandle,
    db: State<'_, DbHandle>,
    wp: State<'_, crate::window_palette::WindowPaletteState>,
    config: crate::window_palette::WindowPaletteConfig,
) -> Result<crate::window_palette::WindowPaletteConfig, String> {
    config.save(&db).map_err(map_err)?;
    crate::window_palette::apply(&app, &db, &wp);
    Ok(crate::window_palette::WindowPaletteConfig::load(&db))
}

/// Context for the palette webview (grid density + target-screen dimensions).
#[tauri::command]
pub fn window_palette_context() -> crate::window_palette::PaletteContext {
    #[cfg(target_os = "macos")]
    {
        crate::window_palette::macos::context()
    }
    #[cfg(not(target_os = "macos"))]
    {
        crate::window_palette::PaletteContext::default()
    }
}

/// Apply a chosen 0..1 fraction (preset or hex-grid selection) to the hovered
/// window, then close the palette.
#[tauri::command]
pub fn window_palette_apply(fx: f64, fy: f64, fw: f64, fh: f64) {
    #[cfg(target_os = "macos")]
    crate::window_palette::macos::apply_fraction(fx, fy, fw, fh);
    #[cfg(not(target_os = "macos"))]
    let _ = (fx, fy, fw, fh);
}

/// Dismiss the palette without changing the window (Esc / click-away).
#[tauri::command]
pub fn window_palette_cancel() {
    #[cfg(target_os = "macos")]
    {
        crate::window_palette::macos::cancel();
    }
}

/// Show the live screen-outline preview for a 0..1 fraction (hex-grid drag /
/// preset hover) — a frame on the actual screen where the window will land.
#[tauri::command]
pub fn window_palette_preview(fx: f64, fy: f64, fw: f64, fh: f64) {
    #[cfg(target_os = "macos")]
    crate::window_palette::macos::preview(fx, fy, fw, fh);
    #[cfg(not(target_os = "macos"))]
    let _ = (fx, fy, fw, fh);
}

/// Hide the live screen-outline preview.
#[tauri::command]
pub fn window_palette_preview_hide() {
    #[cfg(target_os = "macos")]
    crate::window_palette::macos::preview_hide();
}

// ── Window snapping (drag-to-snap) ────────────────────────────────────────────

/// Current window-snap config (opt-in; off by default).
#[tauri::command]
pub fn get_window_snap_config(db: State<'_, DbHandle>) -> crate::window_snap::WindowSnapConfig {
    crate::window_snap::WindowSnapConfig::load(&db)
}

/// Persist a new window-snap config and (re)start/stop the drag monitor.
#[tauri::command]
pub fn set_window_snap_config(
    app: AppHandle,
    db: State<'_, DbHandle>,
    ws: State<'_, crate::window_snap::WindowSnapState>,
    config: crate::window_snap::WindowSnapConfig,
) -> Result<crate::window_snap::WindowSnapConfig, String> {
    config.save(&db).map_err(map_err)?;
    crate::window_snap::apply(&app, &db, &ws);
    Ok(crate::window_snap::WindowSnapConfig::load(&db))
}

// ── Cursor wrap-around ("Infinity Monitor") ──────────────────────────────────

/// Current cursor-wrap config (on by default).
#[tauri::command]
pub fn get_cursor_wrap_config(db: State<'_, DbHandle>) -> crate::cursor_wrap::CursorWrapConfig {
    crate::cursor_wrap::CursorWrapConfig::load(&db)
}

/// Persist a new cursor-wrap config and (re)start/stop the wrap monitor.
#[tauri::command]
pub fn set_cursor_wrap_config(
    app: AppHandle,
    db: State<'_, DbHandle>,
    cw: State<'_, crate::cursor_wrap::CursorWrapState>,
    config: crate::cursor_wrap::CursorWrapConfig,
) -> Result<crate::cursor_wrap::CursorWrapConfig, String> {
    config.save(&db).map_err(map_err)?;
    crate::cursor_wrap::apply(&app, &db, &cw);
    Ok(crate::cursor_wrap::CursorWrapConfig::load(&db))
}

// ── Keep-alive (always running) ──────────────────────────────────────────────

/// Is the keep-alive supervisor installed (app auto-relaunches when not running)?
#[tauri::command]
pub fn get_keepalive_enabled() -> bool {
    keepalive::is_enabled()
}

/// Install / remove the keep-alive supervisor; returns the now-effective state.
#[tauri::command]
pub fn set_keepalive_enabled(enabled: bool) -> Result<bool, String> {
    keepalive::set_enabled(enabled)?;
    Ok(keepalive::is_enabled())
}

// ── Touchpad gestures ────────────────────────────────────────────────────────

/// Current touchpad-gesture config (opt-in; off by default).
#[tauri::command]
pub fn get_gesture_config(db: State<'_, DbHandle>) -> gestures::GestureConfig {
    gestures::GestureConfig::load(&db)
}

/// Persist a new gesture config and (re)start or stop the OS capture source to
/// match. Returns the now-effective config.
#[tauri::command]
/// `async` — `gestures::apply` stops the capture source, which joins its
/// run-loop thread. On the main thread a slow (or wedged) join froze the UI.
pub async fn set_gesture_config(
    app: AppHandle,
    config: gestures::GestureConfig,
) -> Result<gestures::GestureConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<DbHandle>();
        let g = app.state::<gestures::GestureState>();
        config.save(&db).map_err(map_err)?;
        gestures::apply(&app, &db, &g);
        // The typing level reads key-downs from the app's one keyboard tap;
        // switching gestures / the typing guard arms or releases it.
        let ae = app.state::<auto_expand::AutoExpandState>();
        auto_expand::apply(&app, &db, &ae);
        Ok(gestures::GestureConfig::load(&db))
    })
    .await
    .map_err(|e| format!("gesture task: {e}"))?
}

/// The gesture → action bindings, and whether the user ever saved a list
/// (otherwise they are the built-in set derived from the historic switches).
#[derive(serde::Serialize)]
pub struct GestureBindingsView {
    pub bindings: Vec<gestures::bindings::GestureBinding>,
    pub customised: bool,
    pub min_fingers: u8,
    pub max_fingers: u8,
    /// Ids of bindings whose script was not approved on this Mac.
    pub unapproved: Vec<String>,
}

fn bindings_view(db: &DbHandle) -> GestureBindingsView {
    let bindings = gestures::bindings::load(db);
    GestureBindingsView {
        unapproved: bindings
            .iter()
            .filter(|b| crate::actions::unapproved(db, &b.action.script_hashes()))
            .map(|b| b.id.clone())
            .collect(),
        bindings,
        customised: gestures::bindings::is_customised(db),
        min_fingers: gestures::bindings::MIN_FINGERS,
        max_fingers: gestures::bindings::MAX_FINGERS,
    }
}

#[tauri::command]
pub fn gesture_bindings_get(db: State<'_, DbHandle>) -> GestureBindingsView {
    bindings_view(&db)
}

/// Save the bindings. The running capture reads them in place — the next
/// gesture uses the new list, no restart.
#[tauri::command]
pub fn gesture_bindings_set(
    db: State<'_, DbHandle>,
    bindings: Vec<gestures::bindings::GestureBinding>,
) -> Result<GestureBindingsView, String> {
    // A script WRITTEN in this save may run here; one that was already stored
    // (a sync, a backup) is not approved by saving something else.
    let before: Vec<String> = gestures::bindings::load(&db).iter().flat_map(|b| b.action.script_hashes()).collect();
    let after: Vec<String> = bindings.iter().flat_map(|b| b.action.script_hashes()).collect();
    gestures::bindings::save(&db, bindings)?;
    crate::actions::approve(&db, &crate::actions::newly_written(&before, &after));
    Ok(bindings_view(&db))
}

/// The user read what a stored rule runs and allows it on this Mac. `scope` =
/// `gesture` (id = binding id), `logi` (id = control id) or `keys` (id = rule
/// id); `seen` = the texts
/// the dialog showed. Approves what is STORED under that id, and only when it
/// is exactly what was shown (it may have changed through a sync meanwhile).
#[tauri::command]
pub fn actions_approve(db: State<'_, DbHandle>, scope: String, id: String, seen: Vec<String>) -> Result<(), String> {
    let actions: Vec<gestures::bindings::BindingAction> = match scope.as_str() {
        "gesture" => gestures::bindings::load(&db).into_iter().filter(|b| b.id == id).map(|b| b.action).collect(),
        "logi" => crate::logi::load(&db)
            .buttons
            .get(&id)
            .map(|b| [&b.press, &b.up, &b.down, &b.left, &b.right].into_iter().flatten().cloned().collect())
            .unwrap_or_default(),
        "keys" => crate::keys::load(&db).into_iter().filter(|r| r.id == id).map(|r| r.action).collect(),
        "mouse" => crate::mouse::load(&db).into_iter().filter(|r| r.id == id).map(|r| r.action).collect(),
        "modkeys" => crate::modkeys::load(&db).taps.into_iter().filter(|r| r.id == id).map(|r| r.action).collect(),
        _ => return Err("unknown scope".into()),
    };
    let shown: Vec<String> = actions.iter().flat_map(|a| a.guarded()).map(|(_, t)| t.to_string()).collect();
    if shown != seen {
        return Err(crate::i18n::t("act.err.changed"));
    }
    let hashes: Vec<String> = actions.iter().flat_map(|a| a.script_hashes()).collect();
    crate::actions::approve(&db, &hashes);
    Ok(())
}

/// The keyboard rules (shortcut → action) and what the editor needs to know
/// about them.
#[derive(serde::Serialize)]
pub struct KeysView {
    pub rules: Vec<crate::keys::KeyRule>,
    /// Ids of rules whose script was not approved on this Mac.
    pub unapproved: Vec<String>,
    /// Ids of rules whose shortcut the system refused (another app has it).
    pub failed: Vec<String>,
    /// Rules for a single app are possible on this system.
    pub per_app: bool,
    /// The keyboard tap that rules for a single app need is running.
    pub tap_ok: bool,
}

fn keys_view(app: &tauri::AppHandle, db: &DbHandle) -> KeysView {
    let rules = crate::keys::load(db);
    KeysView {
        unapproved: rules
            .iter()
            .filter(|r| crate::actions::unapproved(db, &r.action.script_hashes()))
            .map(|r| r.id.clone())
            .collect(),
        rules,
        failed: app.try_state::<crate::keys::KeyRuleState>().map(|s| s.failed()).unwrap_or_default(),
        per_app: cfg!(target_os = "macos"),
        tap_ok: crate::auto_expand::tap_live(),
    }
}

#[tauri::command]
pub fn keys_get(app: tauri::AppHandle, db: State<'_, DbHandle>) -> KeysView {
    keys_view(&app, &db)
}

/// Save the keyboard rules and register them. Refused when a shortcut is
/// already used elsewhere in the app.
#[tauri::command]
pub fn keys_set(app: tauri::AppHandle, db: State<'_, DbHandle>, rules: Vec<crate::keys::KeyRule>) -> Result<KeysView, String> {
    let before: Vec<String> = crate::keys::load(&db).iter().flat_map(|r| r.action.script_hashes()).collect();
    let after: Vec<String> = rules.iter().flat_map(|r| r.action.script_hashes()).collect();
    let taken = crate::hotkey::live_bindings(&app, Some(crate::hotkey::BindingOwner::KeyRules));
    crate::keys::save(&db, rules, &taken)?;
    crate::keys::apply(&app);
    crate::actions::approve(&db, &crate::actions::newly_written(&before, &after));
    Ok(keys_view(&app, &db))
}

/// Save all bindings (gestures, keyboard and mouse rules, modifier keys) as
/// one file in ~/Downloads — to carry them to another Mac.
#[tauri::command]
pub async fn bindings_export(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<DbHandle>();
        let file = crate::cheatsheet::export(&db);
        let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
        let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
        let out = crate::cheatsheet::free_name(&dir, "inspector-rust-bindings", "json", |p| p.exists());
        std::fs::write(&out, json).map_err(|e| e.to_string())?;
        reveal_in_file_manager(&out);
        Ok(out.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Read a bindings file and replace the parts it carries. Everything is
/// checked before anything is written; scripts in it stay unapproved.
#[tauri::command]
pub async fn bindings_import(app: tauri::AppHandle, path: String) -> Result<crate::cheatsheet::ImportSummary, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path);
        let len = std::fs::metadata(p).map_err(|e| e.to_string())?.len();
        if len > crate::cheatsheet::MAX_FILE_BYTES {
            return Err(crate::i18n::t("cheat.err.too_big"));
        }
        let text = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
        let file = crate::cheatsheet::parse(&text)?;
        let taken = crate::hotkey::live_bindings(&app, Some(crate::hotkey::BindingOwner::KeyRules));
        let file = crate::cheatsheet::validate(file, &taken)?;
        let db = app.state::<DbHandle>();
        let summary = crate::cheatsheet::save(&db, file)?;
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            crate::keys::apply(&app2);
        });
        crate::mouse::apply(&app);
        crate::modkeys::apply(&app);
        tracing::info!("cheatsheet: imported {summary:?}");
        Ok(summary)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The cheat sheet (rows labelled by the panel) as PDF or HTML in Downloads.
#[tauri::command]
pub async fn cheatsheet_export(
    app: AppHandle,
    rows: Vec<crate::cheatsheet::CheatRow>,
    title: String,
    subject: String,
    format: Option<String>,
) -> Result<String, String> {
    let ext = match format.as_deref().unwrap_or("pdf") {
        "html" => "html",
        "pdf" => "pdf",
        other => return Err(format!("Unbekanntes Format: {other}")),
    };
    let html = crate::cheatsheet::cheat_html(&rows, &title, &subject);
    let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
    let out = crate::cheatsheet::free_name(&dir, "inspector-rust-cheatsheet", ext, |p| p.exists());
    write_report(&app, html, &out)?;
    reveal_in_file_manager(&out);
    Ok(out.display().to_string())
}

/// Modifier keys: double taps, hyper key, moving windows.
#[derive(serde::Serialize)]
pub struct ModKeysView {
    pub config: crate::modkeys::ModKeysConfig,
    /// Ids of double-tap rules whose script was not approved on this Mac.
    pub unapproved: Vec<String>,
    pub supported: bool,
    pub tap_ok: bool,
    pub accessibility: bool,
}

fn modkeys_view(db: &DbHandle) -> ModKeysView {
    let config = crate::modkeys::load(db);
    ModKeysView {
        unapproved: config
            .taps
            .iter()
            .filter(|r| crate::actions::unapproved(db, &r.action.script_hashes()))
            .map(|r| r.id.clone())
            .collect(),
        config,
        supported: crate::modkeys::supported(),
        tap_ok: crate::modkeys::tap_ok(),
        accessibility: crate::expander::accessibility_granted(),
    }
}

#[tauri::command]
pub fn modkeys_get(db: State<'_, DbHandle>) -> ModKeysView {
    modkeys_view(&db)
}

/// Save the modifier-key settings; they apply at once (incl. the Caps Lock
/// mapping, which runs `hidutil` — hence async).
#[tauri::command]
pub async fn modkeys_set(app: tauri::AppHandle, config: crate::modkeys::ModKeysConfig) -> Result<ModKeysView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<DbHandle>();
        let before: Vec<String> = crate::modkeys::load(&db).taps.iter().flat_map(|r| r.action.script_hashes()).collect();
        let after: Vec<String> = config.taps.iter().flat_map(|r| r.action.script_hashes()).collect();
        crate::modkeys::save(&db, config)?;
        crate::modkeys::apply(&app);
        crate::actions::approve(&db, &crate::actions::newly_written(&before, &after));
        Ok(modkeys_view(&db))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The mouse rules (button or wheel → action) and what the editor needs to
/// know about them.
#[derive(serde::Serialize)]
pub struct MouseRulesView {
    pub rules: Vec<crate::mouse::MouseRule>,
    /// Ids of rules whose script was not approved on this Mac.
    pub unapproved: Vec<String>,
    /// Mouse rules exist on this system.
    pub supported: bool,
    /// The event tap is running (always false while no rule is on).
    pub tap_ok: bool,
    /// The Accessibility permission the tap needs is granted.
    pub accessibility: bool,
}

fn mouse_rules_view(db: &DbHandle) -> MouseRulesView {
    let rules = crate::mouse::load(db);
    MouseRulesView {
        unapproved: rules
            .iter()
            .filter(|r| crate::actions::unapproved(db, &r.action.script_hashes()))
            .map(|r| r.id.clone())
            .collect(),
        rules,
        supported: crate::mouse::supported(),
        tap_ok: crate::mouse::tap_ok(),
        accessibility: crate::expander::accessibility_granted(),
    }
}

#[tauri::command]
pub fn mouse_rules_get(db: State<'_, DbHandle>) -> MouseRulesView {
    mouse_rules_view(&db)
}

/// Save the mouse rules; they apply at once.
#[tauri::command]
pub fn mouse_rules_set(app: tauri::AppHandle, db: State<'_, DbHandle>, rules: Vec<crate::mouse::MouseRule>) -> Result<MouseRulesView, String> {
    let before: Vec<String> = crate::mouse::load(&db).iter().flat_map(|r| r.action.script_hashes()).collect();
    let after: Vec<String> = rules.iter().flat_map(|r| r.action.script_hashes()).collect();
    crate::mouse::save(&db, rules)?;
    crate::mouse::apply(&app);
    crate::actions::approve(&db, &crate::actions::newly_written(&before, &after));
    Ok(mouse_rules_view(&db))
}

/// Back to the built-in set.
#[tauri::command]
pub fn gesture_bindings_reset(db: State<'_, DbHandle>) -> Result<GestureBindingsView, String> {
    gestures::bindings::reset(&db)?;
    Ok(bindings_view(&db))
}

/// "Show the gesture" in the bindings editor: while on, recognised gestures
/// are logged but not performed (ends by itself after 15 s).
#[tauri::command]
pub fn gesture_capture(on: bool) {
    gestures::set_capture(on);
}

/// The identifier an app-specific binding matches (macOS: the bundle id from
/// the app's Info.plist). `None` when it can't be read.
#[tauri::command]
pub async fn app_bundle_id(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || app_bundle_id_blocking(&path)).await.ok().flatten()
}

#[cfg(target_os = "macos")]
fn app_bundle_id_blocking(path: &str) -> Option<String> {
    let plist = std::path::Path::new(path).join("Contents/Info.plist");
    if !plist.exists() {
        return None;
    }
    let out = std::process::Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"])
        .arg(&plist)
        .output()
        .ok()?;
    let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !id.is_empty()).then_some(id)
}

#[cfg(not(target_os = "macos"))]
fn app_bundle_id_blocking(path: &str) -> Option<String> {
    // Elsewhere the frontmost probe reports the app's name — the file stem.
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned())
}

/// Live view of the `gestures` panel: latest frame with each contact's
/// classification, typing state and the last 20 decisions. Polled ~30 Hz
/// while the panel is visible; cheap (two uncontended locks).
#[tauri::command]
pub fn gesture_live(state: State<'_, gestures::GestureState>) -> gestures::LiveSnapshot {
    gestures::live_snapshot(&state)
}

/// Save new guard thresholds from the panel's sliders. macOS updates the
/// running pipeline in place; elsewhere the capture is restarted. `async` —
/// the restart path joins threads.
#[tauri::command]
pub async fn gesture_set_guard(
    app: AppHandle,
    guard: gestures::guard::GuardConfig,
) -> Result<gestures::GestureConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<DbHandle>();
        let g = app.state::<gestures::GestureState>();
        gestures::set_guard(&app, &db, &g, guard).map_err(map_err)
    })
    .await
    .map_err(|e| format!("gesture task: {e}"))?
}

/// The guard's default thresholds (the panel's "reset" target — one source,
/// the Rust `Default`, rather than a copy in TypeScript).
#[tauri::command]
pub fn gesture_default_guard() -> gestures::guard::GuardConfig {
    gestures::guard::GuardConfig::default()
}

/// Empty the panel's decision log.
#[tauri::command]
pub fn gesture_live_clear() {
    gestures::clear_live_log();
}

/// Start recording the raw touch frames for `secs` seconds (written as a trace
/// to the app data dir when it ends; `gesture-trace-saved` carries the path).
#[tauri::command]
pub fn gesture_record_start(app: AppHandle, secs: u64) -> Result<(), String> {
    gestures::start_recording(&app, secs)
}

/// Recorder state (running, time left, frames so far).
#[tauri::command]
pub fn gesture_record_status() -> gestures::RecordStatus {
    gestures::record_status()
}

/// Saved recordings, newest first.
#[tauri::command]
pub fn gesture_trace_list() -> Result<Vec<gestures::TraceFile>, String> {
    gestures::list_traces()
}

/// Replay a saved recording against the current config. `async` — reads and
/// parses a file that can be several MB.
#[tauri::command]
pub async fn gesture_trace_replay(
    app: AppHandle,
    name: String,
) -> Result<Vec<gestures::trace::ReplayRow>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<DbHandle>();
        gestures::replay_trace_file(&db, &name)
    })
    .await
    .map_err(|e| format!("replay task: {e}"))?
}

/// Delete one saved recording (panel). Only trace file names are accepted.
#[tauri::command]
pub fn gesture_trace_delete(name: String) -> Result<(), String> {
    gestures::delete_trace(&name)
}

/// Delete every saved recording; returns how many.
#[tauri::command]
pub fn gesture_trace_delete_all() -> Result<usize, String> {
    gestures::delete_all_traces()
}

/// Start the guided calibration (countdown + three steps); progress and the
/// proposal arrive with `gesture_live`.
#[tauri::command]
pub fn gesture_calibrate_start(app: AppHandle) -> Result<(), String> {
    gestures::start_calibration(&app)
}

/// Stop a running calibration or discard its proposal.
#[tauri::command]
pub fn gesture_calibrate_cancel() {
    gestures::cancel_calibration();
}

/// Save the calibration's proposal. `async` — may restart the capture.
#[tauri::command]
pub async fn gesture_calibrate_apply(app: AppHandle) -> Result<gestures::GestureConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<DbHandle>();
        let g = app.state::<gestures::GestureState>();
        gestures::apply_calibration(&app, &db, &g).map_err(map_err)
    })
    .await
    .map_err(|e| format!("gesture task: {e}"))?
}

// ── Text expander ────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct ExpanderConfig {
    pub enabled: bool,
    pub hotkey: String,
    /// Whether the OS-level synthetic-input permission is granted.
    /// macOS: Accessibility. Other OSes: always `true`.
    pub accessibility_granted: bool,
}

/// Read the expander config from the settings table, applying defaults
/// for any missing key. Used by the frontend on Settings panel mount.
#[tauri::command]
pub fn get_expander_config(db: State<'_, DbHandle>) -> Result<ExpanderConfig, String> {
    let enabled = settings::get_bool(&db, expander::KEY_ENABLED, false).map_err(map_err)?;
    let hotkey =
        settings::get_or(&db, expander::KEY_HOTKEY, expander::DEFAULT_HOTKEY).map_err(map_err)?;
    Ok(ExpanderConfig {
        enabled,
        hotkey,
        accessibility_granted: expander::accessibility_granted(),
    })
}

/// Probe whether Inspector Rust currently has Accessibility access. Cheap; safe
/// to call repeatedly (e.g. polling from the Settings panel after the
/// user grants in System Settings).
#[tauri::command]
pub fn get_accessibility_status() -> bool {
    expander::accessibility_granted()
}

/// Trigger the macOS "would like to control this computer" dialog and
/// add Inspector Rust to the Accessibility list. Returns the (still-likely-false)
/// trusted status immediately after the prompt fires.
#[tauri::command]
pub fn request_accessibility_grant() -> bool {
    expander::request_accessibility_grant()
}

/// Open the System Settings → Privacy & Security → Accessibility pane
/// (macOS only). On other OSes this is a no-op.
#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), String> {
    expander::open_accessibility_settings().map_err(map_err)
}

/// Wipe stale TCC entries for Inspector Rust and fire the system Accessibility
/// prompt with the current cdhash. Used when the user has the toggle
/// "on" in System Settings but the running process still sees itself as
/// untrusted (the typical "stale grant from a previous build" state).
#[tauri::command]
pub fn force_reset_and_request_grant() -> Result<bool, String> {
    expander::force_reset_and_request_grant().map_err(map_err)
}

// ── Screen Recording (macOS TCC ScreenCapture policy) ─────────────────────

/// Whether Inspector Rust currently has the Screen Recording grant. Cheap;
/// safe to poll from the Settings panel after the user grants it.
/// Always `true` on non-macOS (no equivalent permission gate).
#[tauri::command]
pub fn get_screen_recording_status() -> bool {
    screen_recording::screen_recording_granted()
}

/// Trigger the macOS Screen Recording prompt. Returns the (still-likely-
/// false) status immediately. The user usually has to relaunch Inspector Rust
/// after granting because macOS caches the TCC verdict per-process.
#[tauri::command]
pub fn request_screen_recording_grant() -> bool {
    screen_recording::request_screen_recording_grant()
}

/// Open System Settings → Privacy & Security → Screen Recording.
#[tauri::command]
pub fn open_screen_recording_settings() -> Result<(), String> {
    screen_recording::open_screen_recording_settings().map_err(map_err)
}

/// Reset the Screen Recording TCC entry for Inspector Rust (no sudo needed
/// for the user's own bundle id) and re-fire the prompt. Mirror of
/// `force_reset_and_request_grant` but for the screencapture policy.
#[tauri::command]
pub async fn force_reset_screen_recording_grant() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let _ = std::process::Command::new("tccutil")
            .args(["reset", "ScreenCapture", "io.celox.inspector-rust"])
            .status();
        Ok(screen_recording::request_screen_recording_grant())
    })
    .await
    .map_err(map_err)?
}

// ── Automation→Finder (macOS TCC AppleEvents policy) ──────────────────

/// Whether Inspector Rust can read the Finder selection (TCC Automation
/// → Finder grant). Probes by sending a trivial `tell application "Finder"
/// to return name` and checking for the errno -1743 "not permitted"
/// reply. *Important:* the first probe ever made after install triggers
/// the macOS Automation prompt — there's no separate "not determined"
/// state in the TCC AppleEvents policy. We accept that: the prompt copy
/// (NSAppleEventsUsageDescription in Info.plist) explains the request,
/// and once the user grants it the check is silent every time after.
///
/// Always `true` on non-macOS (no equivalent permission).
///
/// `async` + `spawn_blocking`: the probe is an osascript spawn with a 2 s
/// watchdog, and Settings polls it while the grant is missing — as a sync
/// command every probe parked the main thread.
#[tauri::command]
pub async fn get_finder_automation_status() -> bool {
    tauri::async_runtime::spawn_blocking(finder_automation_granted)
        .await
        .unwrap_or(true)
}

/// True on macOS 15.4+ when Pasteboard privacy is set to "Always Deny",
/// which silently blocks clipboard history capture.
#[tauri::command]
pub fn get_pasteboard_access_denied() -> bool {
    crate::clipboard_watcher::is_pasteboard_denied()
}

fn finder_automation_granted() -> bool {
    #[cfg(target_os = "macos")]
    {
        // Match `finder_selection::read` — re-use it so the probe goes
        // through the exact same code path the feature does. An empty
        // selection counts as success. The `finder.automation_denied`
        // sentinel is what we treat as "not granted".
        match crate::finder_selection::read() {
            Ok(_) => true,
            Err(e) => e != crate::finder_selection::ERR_AUTOMATION_DENIED,
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Open System Settings → Privacy & Security → Automation, where the
/// user grants per-app Apple-Events automation. macOS deep-link URL
/// scheme has stayed compatible from Catalina through Sonoma.
#[tauri::command]
pub fn open_finder_automation_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Automation")
            .status()
            .map_err(map_err)?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("only macOS has the Automation permission".into())
    }
}

/// Open System Settings → Privacy & Security → Full Disk Access, where the user
/// grants the app read access to protected locations. Used by `disk` when a
/// scan's root is permission-denied (an unreadable folder otherwise looks
/// deceptively "empty"). Same deep-link scheme as the other privacy panes.
#[tauri::command]
pub fn open_full_disk_access_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .status()
            .map_err(map_err)?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("only macOS has the Full Disk Access permission".into())
    }
}

/// Reset the Automation→Finder TCC entry and re-fire the prompt. The
/// `AppleEvents` service in TCC keys both ends of the pair; a single
/// reset by bundle id wipes our entry on every target app (currently
/// only Finder).
#[tauri::command]
pub async fn force_reset_finder_automation_grant() -> bool {
    #[cfg(target_os = "macos")]
    {
        tauri::async_runtime::spawn_blocking(|| {
            let _ = std::process::Command::new("tccutil")
                .args(["reset", "AppleEvents", "io.celox.inspector-rust"])
                .status();
            // Re-probe to fire the prompt; result is ignored — the caller
            // polls `get_finder_automation_status` on a 1 s tick anyway.
            finder_automation_granted()
        })
        .await
        .unwrap_or(true)
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Quit the running app process. Intended for the Settings panel's
/// "Quit Inspector Rust" button after the user grants Accessibility — macOS
/// caches `AXIsProcessTrusted()` per-process, so a freshly granted app
/// stays "untrusted" until restarted.
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// Relaunch Inspector Rust by spawning a fresh instance of the installed `.app`
/// and exiting the current process. Used by the Settings panel's auto-
/// restart prompt after the user grants Accessibility — `open` returns
/// immediately, the new Inspector Rust process inherits the just-granted TCC
/// state, and the old process exits cleanly.
///
/// macOS-only meaningful behaviour. On other platforms it just exits.
#[tauri::command]
pub fn relaunch_app(app: AppHandle) {
    #[cfg(target_os = "macos")]
    {
        // Detach `open` so the spawned process is fully owned by launchd —
        // not by us — and survives the `app.exit(0)` that follows.
        let _ = std::process::Command::new("open")
            .arg("-n") // -n: open a new instance even if one is already running
            .arg("/Applications/InspectorRust.app")
            .spawn();
        // Tiny delay so `open` has a chance to actually fork before we exit.
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    app.exit(0);
}

// ── Autostart (login item / LaunchAgent) ────────────────────────────────────

/// Whether Inspector Rust is set to launch automatically on login. On macOS this
/// checks for `~/Library/LaunchAgents/InspectorRust.plist`; on Windows it
/// checks the run-key registry entry. Both go through the
/// `tauri-plugin-autostart` `AutoLaunchManager`.
#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

/// Enable or disable autostart. Returns the *now-effective* state (read
/// back from the OS) so the caller can reconcile its UI with reality
/// without a separate round-trip. Emits the `autostart-changed` event so
/// the tray menu and any other listeners (the Settings panel itself
/// re-renders on the IPC result) stay in sync.
#[tauri::command]
pub fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    let am = app.autolaunch();
    let res = if enabled { am.enable() } else { am.disable() };
    res.map_err(|e| e.to_string())?;
    let now = am.is_enabled().map_err(|e| e.to_string())?;
    let _ = app.emit("autostart-changed", now);
    Ok(now)
}

/// Show the system-wide screen eyedropper. Returns immediately;
/// the picked hex (or `null` on cancel) is delivered later via the
/// Tauri event `"color-picked"`.
///
/// - macOS uses Apple's `NSColorSampler` (10.15+) — must run on the
///   main thread, dispatched via `app.run_on_main_thread`.
/// - Windows spawns a worker thread that puts up a fullscreen layered
///   overlay and reads the pixel under the cursor on click.
///
/// Hides the popup window before sampling and re-shows it on result —
/// the popup is `alwaysOnTop`, so without hiding it the user can't
/// sample any area covered by it (NSColorSampler reads live screen
/// pixels including the popup's).
#[tauri::command]
pub fn pick_screen_color(app: AppHandle) -> Result<(), String> {
    use tauri::Manager;

    // The popup is `alwaysOnTop`. NSColorSampler renders its loupe at
    // a window level just BELOW alwaysOnTop on macOS Tahoe — leaving
    // the popup visible obscures the loupe entirely, so the user can't
    // see what they're sampling. Hide the popup before showing the
    // sampler; it gets re-shown by `clear_pick_suppress_hide` once the
    // user clicks (or cancels).
    if let Some(ui) = app.try_state::<UiState>() {
        ui.suppress_hide.store(true, Ordering::Relaxed);
    }
    if let Some(w) = app.get_webview_window(crate::hotkey::POPUP_LABEL) {
        // Windows only: park the popup on the cursor's monitor before hiding.
        // ⚠️ NOT on macOS (field report 2026-10-05: "nach dem Color Picker ist
        // das Overlay verschoben"): the park MOVES the window, and a cancel
        // re-shows it right there. The park existed for NSColorSampler, which
        // drew its loupe on the app's last-active screen; the custom loupe
        // finds the cursor's monitor itself.
        #[cfg(not(target_os = "macos"))]
        crate::hotkey::park_on_cursor_monitor(&w);
        let _ = w.hide();
    }

    #[cfg(target_os = "macos")]
    {
        // Custom loupe (snapshot magnified in an overlay) so the live hex is
        // shown under the loupe; emits `color-picked` on pick/cancel, exactly
        // like the old NSColorSampler path the modal listens for.
        open_color_loupe(&app, true);
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        let app_for_thread = app.clone();
        std::thread::spawn(move || {
            let result = crate::screen_picker::pick_color_blocking().ok();
            finish_modal_pick(&app_for_thread, result);
        });
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        clear_pick_suppress_hide(&app);
        Err("screen color picker not implemented on this platform".to_string())
    }
}

/// Restores the popup-and-modal state after a screen-pick finishes.
///
/// Sequencing here is delicate. The naïve order — show window, demote
/// activation policy, clear suppress-hide — caused the popup to vanish
/// the instant the policy demote ran on macOS Tahoe (the demote
/// dispatched a focus-loss event, the focus handler ran with the
/// suppress-hide flag *just* cleared, and called `hide_popup` before
/// the user saw the result).
///
/// Fix: defer the suppress-hide clear *and* the policy demote to a
/// background thread that sleeps long enough for the focus events
/// from the show / set_focus calls to drain. The popup stays visible,
/// the user sees the picked color, and the Dock icon disappears half
/// a second later.
fn clear_pick_suppress_hide(app: &AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window(crate::hotkey::POPUP_LABEL) {
        let _ = w.show();
        let _ = w.set_focus();
    }
    let app2 = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        if let Some(ui) = app2.try_state::<UiState>() {
            ui.suppress_hide.store(false, Ordering::Relaxed);
        }
        #[cfg(target_os = "macos")]
        {
            // Demote on the main thread — AppKit policy changes are
            // expected from the main run loop.
            let _ = app2.run_on_main_thread(|| {
                crate::screen_picker::demote_to_accessory();
            });
        }
    });
}

/// Persist a new expander config and re-register the global hotkey.
/// Returns the (now-effective) config so the frontend can confirm what
/// actually got applied — if the hotkey string was malformed, the function
/// errors *before* writing settings, leaving the previous registration in
/// place.
#[tauri::command]
pub fn set_expander_config(
    app: AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, ExpanderShortcutState>,
    ae: State<'_, auto_expand::AutoExpandState>,
    enabled: bool,
    hotkey: String,
) -> Result<ExpanderConfig, String> {
    // Re-register first — if the hotkey is invalid, this fails and we
    // don't touch the persisted settings.
    hotkey::register_expander(&app, &state, &hotkey, enabled).map_err(map_err)?;

    settings::set(&db, expander::KEY_HOTKEY, &hotkey).map_err(map_err)?;
    settings::set(
        &db,
        expander::KEY_ENABLED,
        if enabled { "true" } else { "false" },
    )
    .map_err(map_err)?;

    // Arm/disarm the passive keystroke monitor: enabling the abbreviation
    // hotkey makes it track keystrokes so `Alt+1` can expand the typed word
    // from the buffer (reliable everywhere, incl. terminals).
    auto_expand::apply(&app, &db, &ae);

    Ok(ExpanderConfig {
        enabled,
        hotkey,
        accessibility_granted: expander::accessibility_granted(),
    })
}

// ── Popup hotkey ─────────────────────────────────────────────────────────

/// Read the user-configured popup hotkey (or the default if never set).
#[tauri::command]
pub fn get_popup_hotkey(db: State<'_, DbHandle>) -> Result<String, String> {
    settings::get_or(&db, hotkey::KEY_POPUP_HOTKEY, hotkey::DEFAULT_POPUP_HOTKEY).map_err(map_err)
}

/// The hard-coded default. Used by the frontend to display "reset" / "default" hints.
#[tauri::command]
pub fn get_popup_hotkey_default() -> String {
    hotkey::DEFAULT_POPUP_HOTKEY.to_string()
}

/// Set the popup hotkey: validate not colliding with the other globals
/// (OCR / Screenshot / Eyedropper / Finder / expander / direct slots),
/// re-register, persist. On any failure (invalid string, collision)
/// the **old** popup hotkey stays armed — nothing is persisted, so a
/// user can keep clicking around safely.
#[tauri::command]
pub fn set_popup_hotkey(
    app: AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, hotkey::PopupShortcutState>,
    hotkey: String,
) -> Result<String, String> {
    hotkey::register_popup(&app, &state, &hotkey).map_err(map_err)?;
    settings::set(&db, hotkey::KEY_POPUP_HOTKEY, &hotkey).map_err(map_err)?;
    Ok(hotkey)
}

// ── Clipboard-history hotkey (second popup hotkey) ────────────────────────

/// Read the user-configured clipboard-history hotkey (or the default).
#[tauri::command]
pub fn get_history_hotkey(db: State<'_, DbHandle>) -> Result<String, String> {
    settings::get_or(
        &db,
        hotkey::KEY_HISTORY_HOTKEY,
        hotkey::DEFAULT_HISTORY_HOTKEY,
    )
    .map_err(map_err)
}

/// The hard-coded default for the clipboard-history hotkey.
#[tauri::command]
pub fn get_history_hotkey_default() -> String {
    hotkey::DEFAULT_HISTORY_HOTKEY.to_string()
}

/// Set the second (clipboard-history) popup hotkey. An empty string disables
/// it. Validates against the other globals + the main popup hotkey; on failure
/// the old binding stays and nothing is persisted.
#[tauri::command]
pub fn set_history_hotkey(
    app: AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, hotkey::PopupShortcutState>,
    hotkey: String,
) -> Result<String, String> {
    hotkey::register_history_hotkey(&app, &state, &hotkey).map_err(map_err)?;
    settings::set(&db, hotkey::KEY_HISTORY_HOTKEY, &hotkey).map_err(map_err)?;
    Ok(hotkey)
}

// ── TOTP (2FA) ──────────────────────────────────────────────────────────

/// List all TOTP entries (without the secret). Sorted by issuer.
#[tauri::command]
pub fn totp_list(db: State<'_, DbHandle>) -> Result<Vec<crate::totp_store::TotpEntry>, String> {
    crate::totp_store::list(&db).map_err(map_err)
}

/// Add a new TOTP entry. Secret is base32-encoded per RFC 4648 (the
/// format every authenticator QR code uses). Defaults: 6 digits, 30s, SHA1.
#[tauri::command]
pub fn totp_add(
    db: State<'_, DbHandle>,
    issuer: String,
    account: String,
    secret: String,
    digits: Option<u32>,
    period: Option<u32>,
    algorithm: Option<String>,
) -> Result<crate::totp_store::TotpEntry, String> {
    crate::totp_store::add(
        &db,
        &issuer,
        &account,
        &secret,
        digits.unwrap_or(6),
        period.unwrap_or(30),
        &algorithm.unwrap_or_else(|| "SHA1".into()),
    )
    .map_err(map_err)
}

#[tauri::command]
pub fn totp_delete(db: State<'_, DbHandle>, id: i64) -> Result<(), String> {
    crate::totp_store::delete(&db, id).map_err(map_err)
}

/// Persist a manual drag-reorder: `ids` in the desired top-to-bottom order.
#[tauri::command]
pub fn totp_set_order(db: State<'_, DbHandle>, ids: Vec<i64>) -> Result<(), String> {
    crate::totp_store::set_order(&db, &ids).map_err(map_err)
}

/// Update every field of an entry (incl. the secret, re-encrypted).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn totp_update(
    db: State<'_, DbHandle>,
    id: i64,
    issuer: String,
    account: String,
    secret: String,
    digits: Option<u32>,
    period: Option<u32>,
    algorithm: Option<String>,
) -> Result<(), String> {
    crate::totp_store::update(
        &db,
        id,
        &issuer,
        &account,
        &secret,
        digits.unwrap_or(6),
        period.unwrap_or(30),
        &algorithm.unwrap_or_else(|| "SHA1".into()),
    )
    .map_err(map_err)
}

/// Remove duplicate entries (same issuer+account+secret). Returns the count.
#[tauri::command]
pub fn totp_remove_duplicates(db: State<'_, DbHandle>) -> Result<usize, String> {
    crate::totp_store::remove_duplicates(&db).map_err(map_err)
}

/// Delete every entry. Returns the count removed.
#[tauri::command]
pub fn totp_delete_all(db: State<'_, DbHandle>) -> Result<usize, String> {
    crate::totp_store::delete_all(&db).map_err(map_err)
}

/// Current code + seconds-until-next-roll for a single entry.
#[tauri::command]
pub fn totp_current_code(
    db: State<'_, DbHandle>,
    id: i64,
) -> Result<crate::totp_store::TotpCode, String> {
    crate::totp_store::current_code(&db, id).map_err(map_err)
}

/// Current codes for every entry in one shot — the management
/// overlay polls this once a second instead of N IPCs.
#[tauri::command]
pub async fn totp_current_codes_all(db: State<'_, DbHandle>) -> Result<Vec<TotpCodeEntry>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let codes = crate::totp_store::current_codes_all(&db).map_err(map_err)?;
        Ok(codes
            .into_iter()
            .map(|(id, c)| TotpCodeEntry {
                id,
                code: c.code,
                seconds_remaining: c.seconds_remaining,
            })
            .collect())
    })
    .await
    .map_err(map_err)?
}

#[derive(serde::Serialize)]
pub struct TotpCodeEntry {
    pub id: i64,
    pub code: String,
    pub seconds_remaining: u32,
}

/// Import TOTP entries from any of the supported formats (otpauth://,
/// otpauth-migration://, Aegis JSON, 2FAS JSON, plaintext URI list).
/// Per-entry failures are silently dropped — the count of successes
/// is what the UI reports.
#[derive(serde::Serialize)]
pub struct TotpImportResult {
    pub added: usize,
    #[serde(default)]
    pub skipped: usize,
    /// Entries that parsed but failed validation at insert (e.g. empty issuer,
    /// undecodable secret) — surfaced so the UI never under-reports drops.
    #[serde(default)]
    pub failed: usize,
    pub error: Option<String>,
}

fn totp_import_inner(db: &DbHandle, input: &str) -> TotpImportResult {
    let parsed = match crate::totp_import::import_auto(input) {
        Ok(p) => p,
        Err(e) => {
            return TotpImportResult {
                added: 0,
                skipped: 0,
                failed: 0,
                error: Some(format!("{e:#}")),
            };
        }
    };
    let parsed_len = parsed.len();
    let mut seen = crate::totp_store::existing_keys(db).unwrap_or_default();
    let mut added = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    for entry in parsed {
        let key = crate::totp_store::dedup_key(&entry.issuer, &entry.account, &entry.secret_base32);
        if !seen.insert(key) {
            skipped += 1;
            continue;
        }
        match crate::totp_store::add(
            db,
            &entry.issuer,
            &entry.account,
            &entry.secret_base32,
            entry.digits,
            entry.period,
            &entry.algorithm,
        ) {
            Ok(_) => added += 1,
            Err(e) => {
                failed += 1;
                tracing::warn!("totp_import: skipping entry {entry:?}: {e:#}");
            }
        }
    }
    let unsupported = crate::totp_import::candidate_count(input)
        .map(|c| c.saturating_sub(parsed_len))
        .unwrap_or(0);
    failed += unsupported;
    TotpImportResult {
        added,
        skipped,
        failed,
        error: None,
    }
}

#[tauri::command]
pub async fn totp_import(db: State<'_, DbHandle>, input: String) -> Result<TotpImportResult, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || Ok(totp_import_inner(&db, &input)))
        .await
        .map_err(map_err)?
}

/// Import TOTP entries from a **file path** (drag-and-drop). Reads the file as
/// UTF-8 text and runs the same autodetecting importer as `totp_import`.
#[tauri::command]
pub async fn totp_import_file(db: State<'_, DbHandle>, path: String) -> Result<TotpImportResult, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let input = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                return Ok(TotpImportResult {
                    added: 0,
                    skipped: 0,
                    failed: 0,
                    error: Some(format!("Couldn't read {path}: {e}")),
                });
            }
        };
        Ok(totp_import_inner(&db, &input))
    })
    .await
    .map_err(map_err)?
}

/// Export all entries as a newline-separated list of `otpauth://`
/// URIs. **Plaintext** — the user must understand they're holding the
/// crown jewels of their 2FA. UI hint says so.
#[tauri::command]
pub async fn totp_export(db: State<'_, DbHandle>) -> Result<String, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let uris = crate::totp_import::export_otpauth_uris(&db).map_err(map_err)?;
        Ok(uris.join("\n"))
    })
    .await
    .map_err(map_err)?
}

/// Trigger an expand-at-cursor cycle programmatically (no hotkey press).
/// Hides the popup first so the synthetic Cmd+Shift+← / Cmd+C / Cmd+V
/// land in the previously focused app instead of Inspector Rust itself.
///
/// Dispatches the enigo work to the **main thread** because enigo's macOS
/// `Key::Unicode(...)` mapping uses TSM (Text Services Manager) which
/// asserts main-thread, and dies with EXC_BREAKPOINT otherwise.
#[tauri::command]
pub fn trigger_expand_at_cursor(app: AppHandle) -> Result<(), String> {
    hotkey::hide_popup(&app);
    let app2 = app.clone();
    // The focus-settle delay must NOT run on the main thread — sleeping the
    // AppKit run loop for 250 ms freezes the whole UI. Wait on a worker, then
    // dispatch only the enigo synthesis to the main thread (enigo's macOS TSM
    // mapping asserts main-thread).
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let _ = app2.clone().run_on_main_thread(move || {
            if let Some(db) = app2.try_state::<DbHandle>() {
                let watcher = app2.try_state::<WatcherState>();
                if let Err(e) = expander::expand_at_cursor(&db, watcher.as_deref()) {
                    tracing::warn!("expand_at_cursor failed: {e:#}");
                }
            }
        });
    });
    Ok(())
}

/// Diagnose the capture half of expansion: select previous word, copy,
/// look up — but **don't paste**. Returns what was captured and whether
/// any snippet matches. Used by the Settings panel's "Test now" button.
///
/// Same main-thread requirement as `trigger_expand_at_cursor`. Uses a
/// blocking `mpsc` to ferry the result back from the main-thread closure
/// to the IPC handler thread.
/// ⚠️ MUST stay `async`. As a sync command this ran ON the main thread and
/// then blocked on `rx.recv()` — while the only sender is a closure that a
/// worker posts back via `run_on_main_thread`, i.e. work the parked main
/// thread would have to pump itself. `tx` is cloned into that closure, so the
/// channel never even disconnects: clicking Settings → "Diagnose" froze the
/// whole app (tray, hotkeys, popup) permanently, force-quit only — and via the
/// auto-expand event tap on the main run loop, system-wide keystroke delivery
/// with it. `spawn_blocking` keeps the main thread free to run the closure.
#[tauri::command]
pub async fn diagnose_expand_at_cursor(app: AppHandle) -> Result<expander::DiagnoseResult, String> {
    tauri::async_runtime::spawn_blocking(move || diagnose_expand_blocking(app))
        .await
        .map_err(|e| format!("diagnose task: {e}"))?
}

fn diagnose_expand_blocking(app: AppHandle) -> Result<expander::DiagnoseResult, String> {
    hotkey::hide_popup(&app);
    let app2 = app.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    // Focus-settle delay off the main thread (see `trigger_expand_at_cursor`);
    // only the capture itself is dispatched onto the main thread.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let tx2 = tx.clone();
        let dispatched = app2.clone().run_on_main_thread(move || {
            let result = match app2.try_state::<DbHandle>() {
                Some(db) => expander::diagnose_at_cursor(&db).map_err(|e| e.to_string()),
                None => Err("db state not initialized".to_string()),
            };
            let _ = tx2.send(result);
        });
        if let Err(e) = dispatched {
            let _ = tx.send(Err(format!("dispatch to main thread: {e}")));
        }
    });
    rx.recv()
        .map_err(|e| format!("main thread didn't reply: {e}"))?
}

// ── Direct hotkey → snippet slots ───────────────────────────────────────────

/// A direct slot with the bound snippet's display info resolved. `None`
/// abbreviation/title means the snippet has since been deleted (the slot
/// is dangling — pressing the hotkey does nothing; the UI shows it so the
/// user can rebind or remove it).
#[derive(Debug, Serialize)]
pub struct DirectSlotView {
    pub hotkey: String,
    pub snippet_id: i64,
    pub abbreviation: Option<String>,
    pub title: Option<String>,
}

fn resolve_slots(db: &DbHandle, slots: &[expander::DirectSlot]) -> Vec<DirectSlotView> {
    slots
        .iter()
        .map(|s| {
            let snip = snippets::get_by_id(db, s.snippet_id).ok().flatten();
            DirectSlotView {
                hotkey: s.hotkey.clone(),
                snippet_id: s.snippet_id,
                abbreviation: snip.as_ref().map(|x| x.abbreviation.clone()),
                title: snip.as_ref().map(|x| x.title.clone()),
            }
        })
        .collect()
}

#[tauri::command]
pub fn get_direct_slots(db: State<'_, DbHandle>) -> Result<Vec<DirectSlotView>, String> {
    let slots = expander::get_direct_slots(&db).map_err(map_err)?;
    Ok(resolve_slots(&db, &slots))
}

/// Replace the direct-slot list: validate snippet ids, (re-)register the
/// global shortcuts (this rejects collisions with the popup / OCR /
/// abbreviation hotkeys and duplicates), then persist. Returns the
/// re-resolved list. Nothing is persisted if registration fails.
#[tauri::command]
pub fn set_direct_slots(
    app: AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, ExpanderShortcutState>,
    slots: Vec<expander::DirectSlot>,
) -> Result<Vec<DirectSlotView>, String> {
    let parsed: Vec<expander::DirectSlot> = slots
        .into_iter()
        .map(|s| expander::DirectSlot {
            hotkey: s.hotkey.trim().to_string(),
            snippet_id: s.snippet_id,
        })
        .collect();
    for s in &parsed {
        if snippets::get_by_id(&db, s.snippet_id)
            .map_err(map_err)?
            .is_none()
        {
            return Err(format!("snippet id {} no longer exists", s.snippet_id));
        }
    }
    hotkey::register_direct_slots(&app, &state, &parsed).map_err(map_err)?;
    expander::set_direct_slots(&db, &parsed).map_err(map_err)?;
    Ok(resolve_slots(&db, &parsed))
}

// ── Image recolor ───────────────────────────────────────────────────────────

fn parse_hex_rgb(hex: &str) -> Result<(u8, u8, u8), String> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return Err(format!("hex must be 6 chars, got {:?}", hex));
    }
    let r = u8::from_str_radix(&s[0..2], 16).map_err(|e| format!("invalid red: {e}"))?;
    let g = u8::from_str_radix(&s[2..4], 16).map_err(|e| format!("invalid green: {e}"))?;
    let b = u8::from_str_radix(&s[4..6], 16).map_err(|e| format!("invalid blue: {e}"))?;
    Ok((r, g, b))
}

/// Tint an image entry to `hex` and store the result as a new history
/// entry. The original is left untouched so the user can recover it.
/// Emits `clipboard-changed` to refresh the popup list.
#[tauri::command]
pub async fn recolor_image_entry(
    app: AppHandle,
    db: State<'_, DbHandle>,
    id: i64,
    hex: String,
) -> Result<i64, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || recolor_image_entry_blocking(app, &db, id, hex))
        .await
        .map_err(|e| format!("recolor task: {e}"))?
}

fn recolor_image_entry_blocking(
    app: AppHandle,
    db_ref: &DbHandle,
    id: i64,
    hex: String,
) -> Result<i64, String> {
    let db: DbHandle = db_ref.clone(); // owned, so the body's `&db` stays a single borrow
    use base64::{engine::general_purpose::STANDARD as B64, Engine};

    let (r, g, b) = parse_hex_rgb(&hex)?;
    let entry = db::get(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "entry not found".to_string())?;
    if !matches!(entry.content_type, crate::models::ContentType::Image) {
        return Err("entry is not an image".to_string());
    }

    let png_bytes = B64
        .decode(entry.content_data.as_bytes())
        .map_err(|e| format!("base64 decode: {e}"))?;
    let recolored = recolor::recolor_png(&png_bytes, r, g, b).map_err(map_err)?;
    let b64 = B64.encode(&recolored);
    let byte_size = recolored.len() as i64;

    // Use the brightness/dimensions plus the chosen tint as the
    // human-readable preview line. Keeps it visually distinct from the
    // source entry in the history list.
    let summary = format!(
        "[image · tinted #{}]",
        hex.trim_start_matches('#').to_uppercase()
    );

    let new_id = db::upsert_clip(
        &db,
        &crate::models::NewClip {
            content_type: crate::models::ContentType::Image,
            content_text: summary,
            content_data: b64,
            byte_size,
        },
    )
    .map_err(map_err)?;

    // Refresh the list so the new entry surfaces at the top.
    let _ = app.emit("clipboard-changed", ());
    Ok(new_id)
}

/// Shared body of the frontend-rendered-PNG copy commands (`qr_copy_png`,
/// `figlet_copy_png`): decode the canvas base64, write the image to the
/// clipboard CANONICALLY (re-encoded through clipboard-rs's own encoder — the
/// exact payload the watcher reads back, so the self-write fuse matches and no
/// duplicate `[image W×H]` row lands next to the intended one), and persist a
/// history entry under `[<kind> · label-or-size]`.
fn copy_png_to_clipboard_and_history(
    app: &AppHandle,
    db: &DbHandle,
    watcher: &WatcherState,
    png_b64: &str,
    kind: &str,
    label: &str,
) -> Result<i64, String> {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};

    let bytes = B64
        .decode(png_b64.as_bytes())
        .map_err(|e| format!("base64 decode: {e}"))?;
    let canon_b64 = crate::image_ops::write_clipboard_png_canonical(&bytes).map_err(map_err)?;
    watcher.mark_self_write(crate::models::ContentType::Image, &canon_b64);

    let byte_size = (canon_b64.len() * 3 / 4) as i64; // decoded bytes ≈ b64 len × 3/4
    let summary = png_history_summary(kind, label, byte_size);
    let new_id = db::upsert_clip(
        db,
        &crate::models::NewClip {
            content_type: crate::models::ContentType::Image,
            content_text: summary,
            content_data: canon_b64,
            byte_size,
        },
    )
    .map_err(map_err)?;
    let _ = app.emit("clipboard-changed", ());
    Ok(new_id)
}

/// History row label for a copied PNG: `[qr · hello]`, falling back to the
/// byte size when no label was given; long labels are truncated (the history
/// list is a one-liner). Pure — unit-tested below.
fn png_history_summary(kind: &str, label: &str, byte_size: i64) -> String {
    const MAX_LABEL: usize = 60;
    let label = label.trim();
    if label.is_empty() {
        return format!("[{kind} · {byte_size} B]");
    }
    let shown: String = if label.chars().count() > MAX_LABEL {
        let cut: String = label.chars().take(MAX_LABEL).collect();
        format!("{cut}…")
    } else {
        label.to_string()
    };
    format!("[{kind} · {shown}]")
}

/// Copy a frontend-rendered PNG (base64) to the clipboard + history. Used by
/// the `qr` command, which renders the QR to a canvas and hands the PNG here.
#[tauri::command]
pub fn qr_copy_png(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    png_b64: String,
    label: String,
) -> Result<i64, String> {
    copy_png_to_clipboard_and_history(&app, &db, &watcher, &png_b64, "qr", &label)
}

/// Copy a frontend-rendered figlet-banner PNG (base64) to the clipboard +
/// history — the `figlet` command's Shift+Enter path (the banner rendered to a
/// tightly-cropped, theme-coloured image for targets that mangle monospace).
#[tauri::command]
pub fn figlet_copy_png(
    app: AppHandle,
    db: State<'_, DbHandle>,
    watcher: State<'_, WatcherState>,
    png_b64: String,
    label: String,
) -> Result<i64, String> {
    copy_png_to_clipboard_and_history(&app, &db, &watcher, &png_b64, "figlet", &label)
}

/// Sample-based "is this image mostly grayscale?" probe. Returned value
/// is in [0, 1] — frontend treats anything below ~0.1 as "looks
/// monochrome, recolor button worth showing".
#[tauri::command]
pub async fn image_chromaticity(db: State<'_, DbHandle>, id: i64) -> Result<f32, String> {
    // Full PNG decode per image preview (every arrow step through images).
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || image_chromaticity_blocking(&db, id))
        .await
        .map_err(|e| format!("chromaticity task: {e}"))?
}

fn image_chromaticity_blocking(db_ref: &DbHandle, id: i64) -> Result<f32, String> {
    let db: DbHandle = db_ref.clone(); // owned, so the body's `&db` stays a single borrow
    use base64::{engine::general_purpose::STANDARD as B64, Engine};

    let entry = db::get(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "entry not found".to_string())?;
    if !matches!(entry.content_type, crate::models::ContentType::Image) {
        return Err("entry is not an image".to_string());
    }
    let png_bytes = B64
        .decode(entry.content_data.as_bytes())
        .map_err(|e| format!("base64 decode: {e}"))?;
    recolor::max_chromaticity_sample(&png_bytes, 4096).map_err(map_err)
}

/// Result returned to the frontend after an OCR run. `text` is empty
/// when the user cancelled (`cancelled = true`) or when Vision found no
/// text in the region — the UI uses the boolean to differentiate "user
/// pressed Esc" from "no text detected" so a toast can be skipped in
/// the cancel case.
#[derive(serde::Serialize)]
pub struct OcrResult {
    pub text: String,
    pub cancelled: bool,
    /// Length in characters — handy for a frontend "Recognized 142
    /// chars" toast without re-measuring on the JS side.
    pub chars: usize,
}

/// Run the OCR pipeline: hide popup → interactive region capture →
/// OCR → write to clipboard → add to history. Shared between the IPC
/// command (tray "OCR region…", future button) and the global
/// shortcut handler.
///
/// Blocks for the duration of the screencapture (user-driven) plus the
/// Vision call (~50–500 ms depending on region size). Always invoke
/// from a worker thread so the IPC handler thread / shortcut callback
/// thread doesn't stall.
pub fn run_ocr_pipeline(app: &AppHandle) -> Result<OcrResult, String> {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    use clipboard_rs::{Clipboard, ClipboardContext};

    // Pre-check Screen Recording. Without it, `screencapture -i`
    // returns 0 + an empty file on recent macOS versions — the user
    // sees the marquee never appear and has no error to act on.
    // Returning the sentinel here lets the JS side surface a clear
    // "grant Screen Recording" toast and a button into the right
    // System Settings pane.
    if !screen_recording::screen_recording_granted() {
        return Err(ERR_NO_SCREEN_RECORDING.to_string());
    }

    // Load the text model while the user still drags the region — a model
    // macOS has dropped takes seconds to tens of seconds to come back.
    ocr::prewarm();

    // Hide the popup so the screencapture overlay shows over the
    // *previously* focused window — same UX as Cmd+Shift+4.
    hotkey::hide_popup(app);

    let t_capture = std::time::Instant::now();
    let png_bytes = match region_picker::capture() {
        Ok(b) => b,
        Err(e) => {
            // Distinguish "user cancelled" from a real error.
            if e.downcast_ref::<region_picker::Cancelled>().is_some() {
                return Ok(OcrResult {
                    text: String::new(),
                    cancelled: true,
                    chars: 0,
                });
            }
            return Err(format!("region capture failed: {e:#}"));
        }
    };

    let capture_ms = t_capture.elapsed().as_millis();
    let t_ocr = std::time::Instant::now();
    let text = ocr::recognize(&png_bytes).map_err(|e| format!("ocr failed: {e:#}"))?;
    tracing::info!(
        "OCR: region {capture_ms} ms (incl. dragging), recognition {} ms, {} KB",
        t_ocr.elapsed().as_millis(),
        png_bytes.len() / 1024
    );
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(OcrResult {
            text: String::new(),
            cancelled: false,
            chars: 0,
        });
    }

    // Write to system clipboard. Mark first so the watcher doesn't
    // double-capture this as a fresh user-initiated copy.
    if let Some(watcher) = app.try_state::<WatcherState>() {
        watcher.mark_self_write(crate::models::ContentType::Text, trimmed);
    }
    let ctx = ClipboardContext::new().map_err(|e| format!("clipboard ctx init: {e:?}"))?;
    ctx.set_text(trimmed.to_string())
        .map_err(|e| format!("set_text: {e:?}"))?;

    // Persist the source PNG FIRST (when the setting is opted in) so
    // the recognised text gets the later `last_used_at` timestamp and
    // ends up at the top of the history list. By default the PNG is
    // skipped — keeps the history list focused on the *text* the user
    // actually wanted, instead of doubling up with a screenshot they
    // can't paste back into a text field. Toggle this back on via
    // Settings → Capture → "Keep OCR source image in history".
    if let Some(db) = app.try_state::<DbHandle>() {
        let save_source = settings::get_bool(&db, KEY_OCR_SAVE_SOURCE, false).unwrap_or(false);
        if save_source {
            let b64 = B64.encode(&png_bytes);
            let summary = format!("[ocr source · {} B]", png_bytes.len());
            let byte_size = png_bytes.len() as i64;
            if let Err(e) = db::upsert_clip(
                &db,
                &crate::models::NewClip {
                    content_type: crate::models::ContentType::Image,
                    content_text: summary,
                    content_data: b64,
                    byte_size,
                },
            ) {
                tracing::warn!("OCR: failed to save source image to history: {e:#}");
            }
        }
        // Then the recognised text — this becomes the most-recent
        // entry, matching what's on the clipboard and what Enter will
        // paste.
        if let Err(e) = db::upsert_clip(
            &db,
            &crate::models::NewClip {
                content_type: crate::models::ContentType::Text,
                content_text: trimmed.to_string(),
                content_data: trimmed.to_string(),
                byte_size: trimmed.len() as i64,
            },
        ) {
            tracing::warn!("OCR: failed to save recognised text to history: {e:#}");
        }
    }
    let _ = app.emit("clipboard-changed", ());
    crate::sound::play(crate::sound::Sound::Ocr);

    let chars = trimmed.chars().count();
    Ok(OcrResult {
        text: trimmed.to_string(),
        cancelled: false,
        chars,
    })
}

/// IPC entry point — the menu / button caller.
///
/// ⚠️ MUST stay `async` + `spawn_blocking`: a SYNC Tauri command runs ON the
/// main thread (the old comment here claimed otherwise). The pipeline waits
/// 5–30 s on the interactive `screencapture -i` marquee — as a sync command
/// that froze tray, hotkeys and every webview for the whole drag.
#[tauri::command]
pub async fn ocr_region(app: AppHandle) -> Result<OcrResult, String> {
    tauri::async_runtime::spawn_blocking(move || run_ocr_pipeline(&app))
        .await
        .map_err(|e| format!("ocr task: {e}"))?
}

/// Result of a screenshot region capture. `cancelled` distinguishes
/// "user pressed Esc" from "captured N bytes" — the UI skips the
/// "saved to clipboard" toast in the cancel case.
#[derive(serde::Serialize)]
pub struct ScreenshotResult {
    pub cancelled: bool,
    /// PNG payload size in bytes — for a frontend "Captured 12.3 KB"
    /// toast without re-measuring on the JS side.
    pub bytes: usize,
}

/// Run the screenshot pipeline: hide popup → interactive region
/// capture → write PNG to a temp file → spawn the floating preview
/// window on the cursor's monitor (bottom-left, CleanShot-X style).
/// The user chooses Save / Discard / Edit from the preview, which
/// runs the appropriate IPC (`screenshot_preview_*`). Until then NO
/// clipboard write, NO Downloads file, NO history entry — so
/// discarding is a true discard.
///
/// Shared between the IPC command (tray "Screenshot Region") and the
/// global shortcut handler. Blocks for the duration of the
/// screencapture (user-driven) — always invoke from a worker thread.
pub fn run_screenshot_pipeline(app: &AppHandle) -> Result<ScreenshotResult, String> {
    run_capture_pipeline(app, region_picker::CaptureMode::Region, 0)
}

/// Generalised screenshot pipeline (v0.57.0): capture via `mode` after an
/// optional `delay_seconds` self-timer, then the same staging → clipboard →
/// floating-preview flow as the region path. `run_screenshot_pipeline` is the
/// region/no-delay shorthand used by the tray + `Ctrl+Shift+S`.
pub fn run_capture_pipeline(
    app: &AppHandle,
    mode: region_picker::CaptureMode,
    delay_seconds: u32,
) -> Result<ScreenshotResult, String> {
    run_capture_pipeline_with(app, mode, delay_seconds, false)
}

/// The global shortcut (and tray / CLI): an open popup STAYS open, so the
/// app itself can be in the picture. A screenshot started from inside the
/// popup (`shot`, the footer button) hides it as before — there the popup is
/// only the way to ask for the shot.
pub fn run_screenshot_pipeline_keeping_popup(app: &AppHandle) -> Result<ScreenshotResult, String> {
    run_capture_pipeline_with(app, region_picker::CaptureMode::Region, 0, true)
}

/// Whether a capture leaves the popup on screen. Pure.
pub fn capture_keeps_popup(asked: bool, popup_visible: bool) -> bool {
    asked && popup_visible
}

/// While alive, the visible popup survives losing focus to the capture and
/// Escape belongs to the capture (not to the popup's Esc watcher). Restores
/// the previous state when dropped — on every way out of the pipeline.
struct KeepPopup {
    app: AppHandle,
    was_suppressed: bool,
}

impl KeepPopup {
    fn start(app: &AppHandle) -> Self {
        let was_suppressed = app
            .try_state::<UiState>()
            .map(|s| s.suppress_hide.swap(true, Ordering::Relaxed))
            .unwrap_or(false);
        hotkey::CAPTURE_KEEPS_POPUP.store(true, Ordering::Relaxed);
        #[cfg(target_os = "macos")]
        crate::esc_watch::disarm();
        Self { app: app.clone(), was_suppressed }
    }
}

impl Drop for KeepPopup {
    fn drop(&mut self) {
        hotkey::CAPTURE_KEEPS_POPUP.store(false, Ordering::Relaxed);
        if let Some(s) = self.app.try_state::<UiState>() {
            s.suppress_hide.store(self.was_suppressed, Ordering::Relaxed);
        }
        // The popup is still open but no longer has the keys: Escape must
        // close it again (the watcher was kept off during the capture).
        #[cfg(target_os = "macos")]
        if let Some(w) = self.app.get_webview_window(hotkey::POPUP_LABEL) {
            if w.is_visible().unwrap_or(false) && !w.is_focused().unwrap_or(true) {
                crate::esc_watch::arm(&self.app, false);
            }
        }
    }
}

fn run_capture_pipeline_with(
    app: &AppHandle,
    mode: region_picker::CaptureMode,
    delay_seconds: u32,
    keep_popup: bool,
) -> Result<ScreenshotResult, String> {
    if !screen_recording::screen_recording_granted() {
        return Err(ERR_NO_SCREEN_RECORDING.to_string());
    }
    let popup_visible = app
        .get_webview_window(hotkey::POPUP_LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    let keep = capture_keeps_popup(keep_popup, popup_visible).then(|| KeepPopup::start(app));

    // Capture the frontmost app name BEFORE hiding the popup or
    // starting screencapture — once those run, focus may already
    // have shifted to System Events / our own process. macOS-only;
    // best-effort, never fails the pipeline.
    let captured_app_name = crate::frontmost_app::name();

    if keep.is_none() {
        hotkey::hide_popup(app);
    }

    // Self-timer: wait before capturing so the user can set up the shot.
    // Capped at 60 s defensively. The popup is already hidden.
    if delay_seconds > 0 {
        std::thread::sleep(std::time::Duration::from_secs(delay_seconds.min(60) as u64));
    }

    let png_bytes = match mode.capture() {
        Ok(b) => b,
        Err(e) => {
            if e.downcast_ref::<region_picker::Cancelled>().is_some() {
                return Ok(ScreenshotResult {
                    cancelled: true,
                    bytes: 0,
                });
            }
            return Err(format!("{} capture failed: {e:#}", mode.as_str()));
        }
    };
    // The capture is over: focus rules and Escape are the popup's again.
    drop(keep);

    // Stage the PNG to the OS cache dir under a timestamped name. The
    // preview window reads it via a `convertFileSrc`-style URL; the
    // Save / Discard / Edit IPCs move or delete it.
    let cache = dirs::cache_dir()
        .map(|d| d.join("InspectorRust"))
        .ok_or_else(|| "no cache dir on this system".to_string())?;
    std::fs::create_dir_all(&cache)
        .map_err(|e| format!("create cache dir {}: {e}", cache.display()))?;
    let temp_path = cache.join(format!(
        "screenshot-pending-{}.png",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    std::fs::write(&temp_path, &png_bytes)
        .map_err(|e| format!("write temp screenshot {}: {e}", temp_path.display()))?;

    // ── Auto-clipboard ────────────────────────────────────────────────
    // Write the captured PNG to the system clipboard IMMEDIATELY,
    // before showing the preview. The user wanted the screenshot
    // ready to paste right away — the preview's Save / Discard /
    // Edit just decides what *else* happens to it (on-disk file +
    // history). `mark_self_write` keeps the clipboard watcher from
    // capturing this as a separate clipboard event.
    {
        use base64::{engine::general_purpose::STANDARD as B64, Engine};
        use clipboard_rs::{common::RustImage, Clipboard, ClipboardContext, RustImageData};
        let b64 = B64.encode(&png_bytes);
        if let Some(watcher) = app.try_state::<WatcherState>() {
            watcher.mark_self_write(crate::models::ContentType::Image, &b64);
        }
        match ClipboardContext::new() {
            Ok(ctx) => match RustImageData::from_bytes(&png_bytes) {
                Ok(img) => {
                    if let Err(e) = ctx.set_image(img) {
                        tracing::warn!("auto-clipboard set_image: {e:?}");
                    }
                }
                Err(e) => tracing::warn!("auto-clipboard decode png: {e:?}"),
            },
            Err(e) => tracing::warn!("auto-clipboard ctx init: {e:?}"),
        }
    }

    // Stash the path + app name in shared state so the preview-window
    // IPCs can pick them up without the frontend round-tripping. When
    // the previous preview is pinned, we still write the new PNG to
    // clipboard + history (already done above) but DON'T replace the
    // pinned preview's pending entry or re-show the window. The new
    // shot still ends up everywhere it normally would; just the
    // floating preview stays put.
    let pinned = app
        .try_state::<crate::screenshot_preview::PendingScreenshot>()
        .map(|p| p.inner().pinned.load(std::sync::atomic::Ordering::SeqCst))
        .unwrap_or(false);

    if !pinned {
        if let Some(pending) = app.try_state::<crate::screenshot_preview::PendingScreenshot>() {
            // `replace` hands back the superseded capture so its temp PNG can
            // be deleted — overwriting it silently leaked one file per
            // ignored preview (see discard_superseded).
            let old = pending
                .inner()
                .current
                .lock()
                .replace(crate::screenshot_preview::Pending {
                    path: temp_path.clone(),
                    app_name: captured_app_name.clone(),
                    // A fresh capture lives in the cache dir — discardable.
                    saved: false,
                });
            crate::screenshot_preview::discard_superseded(old);
        } else {
            tracing::warn!("PendingScreenshot state missing — preview won't work");
        }

        // Build (or reuse) and position the preview window. Failure isn't
        // fatal — the temp PNG is still on disk and the user can rerun.
        if let Err(e) = crate::screenshot_preview::show_preview(app) {
            tracing::warn!("screenshot preview window: {e:#}");
        }
    } else {
        tracing::info!(
            "screenshot preview pinned — keeping existing preview, new PNG only goes to clipboard"
        );
        // The new capture is already on the clipboard AND in history (the
        // history row carries the bytes itself) — with no preview to feed,
        // its temp file has no further reader. Unstashed it was unreachable
        // by every cleanup path, i.e. a guaranteed orphan.
        if let Err(e) = std::fs::remove_file(&temp_path) {
            tracing::debug!("pinned-branch capture cleanup: {e}");
        }
    }

    let _ = app.emit("clipboard-changed", ());
    crate::sound::play(crate::sound::Sound::Screenshot);

    Ok(ScreenshotResult {
        cancelled: false,
        bytes: png_bytes.len(),
    })
}

/// IPC entry point. Same threading rule as `ocr_region`: off the main
/// thread, or the capture wait (and the preview-window build, which needs
/// the main thread's event loop) stalls/deadlocks the app.
#[tauri::command]
pub async fn screenshot_region(app: AppHandle) -> Result<ScreenshotResult, String> {
    tauri::async_runtime::spawn_blocking(move || run_screenshot_pipeline(&app))
        .await
        .map_err(|e| format!("screenshot task: {e}"))?
}

/// Settings key: the last capture mode used (for `screenshot_repeat_last`).
const KEY_SHOT_LAST_MODE: &str = "screenshot.last_mode";

/// Capture in a specific `mode` ("region" | "fullscreen" | "window") with an
/// optional self-timer `delay_seconds`. Remembers the mode so
/// `screenshot_repeat_last` can replay it. (v0.57.0)
///
/// `async`: the self-timer alone sleeps up to 60 s — on the main thread
/// that froze the whole app until the shot was taken.
#[tauri::command]
pub async fn screenshot_capture(
    app: AppHandle,
    db: State<'_, DbHandle>,
    mode: String,
    delay_seconds: Option<u32>,
) -> Result<ScreenshotResult, String> {
    let m = region_picker::CaptureMode::from_str_loose(&mode);
    let _ = settings::set(&db, KEY_SHOT_LAST_MODE, m.as_str());
    let delay = delay_seconds.unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || run_capture_pipeline(&app, m, delay))
        .await
        .map_err(|e| format!("screenshot task: {e}"))?
}

/// Repeat the last capture mode (defaults to region if none stored). (v0.57.0)
#[tauri::command]
pub async fn screenshot_repeat_last(
    app: AppHandle,
    db: State<'_, DbHandle>,
) -> Result<ScreenshotResult, String> {
    let stored = settings::get_or(&db, KEY_SHOT_LAST_MODE, "region")
        .unwrap_or_else(|_| "region".to_string());
    let m = region_picker::CaptureMode::from_str_loose(&stored);
    tauri::async_runtime::spawn_blocking(move || run_capture_pipeline(&app, m, 0))
        .await
        .map_err(|e| format!("screenshot task: {e}"))?
}

/// Run the eyedropper pipeline: hide popup → fire screen color picker
/// (macOS NSColorSampler loupe / Windows GDI overlay) → write the
/// picked hex string (`#RRGGBB`) to the system clipboard and add it
/// as a Text history entry. Used by the `Ctrl+Shift+C` global shortcut
/// and the tray's *Pick Color* menu item.
///
/// Distinct from `pick_screen_color` (which is the popup-modal entry
/// point and re-shows the popup with the picked color in the modal).
/// This pipeline is fire-and-forget — no popup, no modal, just the
/// hex on your clipboard, parallel to the OCR + screenshot global
/// shortcut UX.
pub fn run_eyedropper_pipeline(app: &AppHandle) {
    use tauri::Manager;

    // The popup is `alwaysOnTop`; hide it before showing the loupe so
    // the loupe sits on top and the user can sample anywhere on screen.
    if let Some(ui) = app.try_state::<UiState>() {
        ui.suppress_hide.store(true, Ordering::Relaxed);
    }
    if let Some(w) = app.get_webview_window(crate::hotkey::POPUP_LABEL) {
        // Multi-screen fix: park the popup on the cursor's monitor BEFORE
        // hiding it. When NSColorSampler shows its loupe, macOS positions
        // it on the calling app's *primary* screen — and that primary
        // screen is decided by where the app's last-active window was.
        // Without this park step, the loupe always appears on the main
        // display, even if the user moved the cursor to a secondary one.
        crate::hotkey::park_on_cursor_monitor(&w);
        let _ = w.hide();
    }

    #[cfg(target_os = "macos")]
    {
        // Custom loupe with the live hex under it (snapshot magnified in an
        // overlay). On pick it writes the hex to clipboard + history; on cancel
        // it just restores focus — same outcomes as the old NSColorSampler path.
        open_color_loupe(app, false);
    }
    #[cfg(target_os = "windows")]
    {
        let app_for_thread = app.clone();
        std::thread::spawn(move || {
            if let Ok(hex) = crate::screen_picker::pick_color_blocking() {
                write_eyedropper_result(&app_for_thread, &hex);
            }
            clear_eyedropper_no_popup(&app_for_thread);
        });
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        clear_eyedropper_no_popup(app);
    }
}

/// IPC entry point for the eyedropper. Tray + frontend button alternative
/// to the `Ctrl+Shift+C` global shortcut. Returns immediately; the actual
/// pick is async (macOS) or runs on a worker thread (Windows).
#[tauri::command]
pub fn eyedropper_to_clipboard(app: AppHandle) -> Result<(), String> {
    run_eyedropper_pipeline(&app);
    Ok(())
}

// ── Custom screen loupe (eyedropper with live hex under the loupe) ─────────
// macOS: a one-shot snapshot of the cursor's display, magnified in a fullscreen
// overlay webview where the live hex is rendered under the loupe (Apple's
// NSColorSampler can't show that). `event_mode` distinguishes the two callers:
// the modal "pick from screen" (emits `color-picked`) vs. the hotkey/tray
// eyedropper (writes the hex to clipboard + history).

pub const LOUPE_LABEL: &str = "color-loupe";

#[derive(serde::Serialize)]
pub struct LoupeData {
    b64: String,
    event_mode: bool,
    point: bool,
}

/// Capture the cursor's display + open the loupe overlay. The capture +
/// window build run on a worker thread (screencapture blocks ~100 ms, and
/// building a window from a worker lets Tauri marshal it onto the event loop —
/// the proven pattern from the record stop bar).
pub fn open_color_loupe(app: &AppHandle, event_mode: bool) {
    open_loupe(app, event_mode, false);
}

fn open_loupe(app: &AppHandle, event_mode: bool, point: bool) {
    let app2 = app.clone();
    std::thread::spawn(move || {
        let idx = cursor_display_index(&app2);
        let b64 = match crate::color_loupe::capture_display_b64(idx) {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!("color loupe capture failed: {e:#}");
                if point {
                    finish_point_pick(&app2, None);
                } else if event_mode {
                    clear_pick_suppress_hide(&app2);
                } else {
                    clear_eyedropper_no_popup(&app2);
                }
                return;
            }
        };
        if let Some(st) = app2.try_state::<crate::color_loupe::LoupeState>() {
            *st.0.lock() = Some(crate::color_loupe::Session { b64, event_mode, point });
        }
        build_loupe_overlay(&app2);
        let app_esc = app2.clone();
        std::thread::spawn(move || arm_loupe_escape(&app_esc));
    });
}

/// 1-based index (for `screencapture -D`) of the display under the cursor.
/// Matches the cursor's monitor (via the proven global cursor query) against
/// the active-display list order. macOS only; elsewhere returns 1 (the
/// fullscreen fallback ignores it).
fn cursor_display_index(app: &AppHandle) -> usize {
    #[cfg(target_os = "macos")]
    {
        if let Some(w) = app.get_webview_window(crate::hotkey::POPUP_LABEL) {
            let monitors = w.available_monitors().unwrap_or_default();
            if let Some(m) = crate::screenshot_preview::pick_cursor_monitor_globally(&monitors) {
                let p = m.position();
                let rects = crate::display_rects::physical_rects();
                if !rects.is_empty() {
                    let mut best = 0usize;
                    let mut best_d = i64::MAX;
                    for (i, (rx, ry, _, _)) in rects.iter().enumerate() {
                        let dx = (*rx - p.x) as i64;
                        let dy = (*ry - p.y) as i64;
                        let d = dx * dx + dy * dy;
                        if d < best_d {
                            best_d = d;
                            best = i;
                        }
                    }
                    return best + 1;
                }
            }
        }
    }
    let _ = app;
    1
}

fn build_loupe_overlay(app: &AppHandle) {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    if let Some(existing) = app.get_webview_window(LOUPE_LABEL) {
        let _ = existing.close();
    }
    let win =
        match WebviewWindowBuilder::new(app, LOUPE_LABEL, WebviewUrl::App("index.html".into()))
            .title("Color loupe")
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .visible(false)
            .build()
        {
            Ok(w) => w,
            Err(e) => {
                tracing::warn!("build color loupe overlay: {e}");
                return;
            }
        };
    // Cover the cursor's monitor (same approach + caveats as the record overlay).
    let monitors = win.available_monitors().unwrap_or_default();
    let geom = crate::screenshot_preview::pick_cursor_monitor_globally(&monitors)
        .or_else(|| win.primary_monitor().ok().flatten())
        .map(|m| {
            let p = m.position();
            let s = m.size();
            (p.x, p.y, s.width, s.height)
        });
    let apply = |w: &tauri::WebviewWindow| {
        if let Some((x, y, ww, hh)) = geom {
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            let _ = w.set_size(tauri::PhysicalSize::new(ww, hh));
        }
    };
    apply(&win);
    let _ = win.show();
    apply(&win);
    let _ = win.set_focus();
    if let Some((x, y, ww, hh)) = geom {
        let app_d = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(90));
            let app_m = app_d.clone();
            let _ = app_d.run_on_main_thread(move || {
                if let Some(w) = app_m.get_webview_window(LOUPE_LABEL) {
                    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
                    let _ = w.set_size(tauri::PhysicalSize::new(ww, hh));
                }
            });
        });
    }
}

fn arm_loupe_escape(app: &AppHandle) {
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};
    let esc = Shortcut::new(None, Code::Escape);
    let _ = app.global_shortcut().unregister(esc);
    let app2 = app.clone();
    if let Err(e) = app
        .global_shortcut()
        .on_shortcut(esc, move |_a, _sc, event| {
            if event.state == ShortcutState::Pressed {
                let app3 = app2.clone();
                std::thread::spawn(move || do_cancel_loupe(&app3));
            }
        })
    {
        tracing::debug!("arm_loupe_escape: couldn't register global Esc: {e:#}");
    }
}

fn disarm_loupe_escape(app: &AppHandle) {
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut};
    let _ = app
        .global_shortcut()
        .unregister(Shortcut::new(None, Code::Escape));
}

fn finish_loupe(app: &AppHandle) {
    disarm_loupe_escape(app);
    if let Some(w) = app.get_webview_window(LOUPE_LABEL) {
        let _ = w.close();
    }
}

/// End of a pick started from the colour modal's "pick from screen" button.
///
/// A picked colour ends the job, same as the global eyedropper hotkey: hex to
/// clipboard + history (with the copy sound), and the overlay stays HIDDEN —
/// re-showing it was what the user saw as "the overlay jumped" (2026-10-05).
/// `color-picked` is still emitted so the modal records the colour; the
/// `popup-hidden` that `hide_popup` emits closes it for the next open.
/// A cancel brings the overlay back unchanged, so the user is back in the
/// modal where they left it.
fn finish_modal_pick(app: &AppHandle, hex: Option<String>) {
    let _ = app.emit("color-picked", hex.clone());
    match hex {
        Some(h) => {
            write_eyedropper_result(app, &h);
            crate::hotkey::hide_popup(app);
            clear_eyedropper_no_popup(app);
        }
        None => clear_pick_suppress_hide(app),
    }
}

/// (event mode, point mode) of the loupe that just ended.
fn take_loupe_modes(app: &AppHandle) -> (bool, bool) {
    app.try_state::<crate::color_loupe::LoupeState>()
        .and_then(|st| st.0.lock().take())
        .map(|s| (s.event_mode, s.point))
        .unwrap_or((false, false))
}

fn take_loupe_mode(app: &AppHandle) -> bool {
    take_loupe_modes(app).0
}

/// A screen point picked for an automation (global top-left points).
#[derive(serde::Serialize, Clone)]
pub struct PickedPoint {
    x: f64,
    y: f64,
    display: Option<String>,
    /// The window under the point (another app's), when there is one.
    window: Option<crate::automation::WindowAnchor>,
}

/// End of a point pick: tell the editor, bring the popup back.
fn finish_point_pick(app: &AppHandle, p: Option<PickedPoint>) {
    let _ = app.emit("point-picked", p);
    clear_pick_suppress_hide(app);
}

/// Open the loupe to pick a point on the screen for an automation step.
#[tauri::command]
pub fn automation_pick_point(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if let Some(ui) = app.try_state::<UiState>() {
            ui.suppress_hide.store(true, Ordering::Relaxed);
        }
        if let Some(w) = app.get_webview_window(crate::hotkey::POPUP_LABEL) {
            let _ = w.hide();
        }
        open_loupe(&app, false, true);
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err("macOS only".into())
    }
}

/// The user clicked in the loupe while picking a point: the pointer is
/// exactly there, so its global position is the point.
#[tauri::command]
pub fn color_loupe_pick_point(app: AppHandle) {
    let (_, point) = take_loupe_modes(&app);
    finish_loupe(&app);
    if !point {
        return;
    }
    #[cfg(target_os = "macos")]
    {
        let Some(p) = crate::automation::macos::cursor() else {
            finish_point_pick(&app, None);
            return;
        };
        let p = crate::automation::Point { x: p.x.round(), y: p.y.round() };
        // The loupe still covers the screen; look for the window under the
        // point once it is gone (off the main thread — AX may take a moment).
        let app2 = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let picked = PickedPoint {
                x: p.x,
                y: p.y,
                display: crate::automation::macos::display_at(p),
                window: crate::automation::macos::anchor_at(p),
            };
            finish_point_pick(&app2, Some(picked));
        });
    }
    #[cfg(not(target_os = "macos"))]
    finish_point_pick(&app, None);
}

fn do_pick_loupe(app: &AppHandle, hex: String) {
    let event_mode = take_loupe_mode(app);
    finish_loupe(app);
    if event_mode {
        finish_modal_pick(app, Some(hex));
    } else {
        write_eyedropper_result(app, &hex);
        clear_eyedropper_no_popup(app);
    }
}

fn do_cancel_loupe(app: &AppHandle) {
    let (event_mode, point) = take_loupe_modes(app);
    finish_loupe(app);
    if point {
        finish_point_pick(app, None);
    } else if event_mode {
        finish_modal_pick(app, None);
    } else {
        clear_eyedropper_no_popup(app);
    }
}

/// The loupe overlay fetches its snapshot + mode.
#[tauri::command]
pub fn color_loupe_data(state: State<'_, crate::color_loupe::LoupeState>) -> Option<LoupeData> {
    state.0.lock().as_ref().map(|s| LoupeData {
        b64: s.b64.clone(),
        event_mode: s.event_mode,
        point: s.point,
    })
}

/// The user clicked a pixel — commit the picked hex.
#[tauri::command]
pub fn color_loupe_pick(app: AppHandle, hex: String) {
    do_pick_loupe(&app, hex);
}

/// The user dismissed the loupe (Esc / click-away).
#[tauri::command]
pub fn color_loupe_cancel(app: AppHandle) {
    do_cancel_loupe(&app);
}

// ── Finder selection (macOS) ──────────────────────────────────────────

/// One Finder-selected item — path + display name + size + image-ness.
/// `is_image` is a cheap extension test (`png`/`jpg`/`jpeg`/`webp`/`gif`/`bmp`/`heic`/`tiff`);
/// good enough to decide whether to surface the resize action.
#[derive(serde::Serialize, Clone)]
pub struct FinderItem {
    pub path: String,
    pub name: String,
    pub size_bytes: Option<u64>,
    pub is_image: bool,
}

fn finder_item_from_path(p: &std::path::Path) -> FinderItem {
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let size_bytes = std::fs::metadata(p).map(|m| m.len()).ok();
    let is_image = p
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" | "heif" | "tiff" | "tif"
            )
        })
        .unwrap_or(false);
    FinderItem {
        path: p.display().to_string(),
        name,
        size_bytes,
        is_image,
    }
}

/// Read the current Finder selection. Returns an empty list when
/// nothing is selected. Errors with the `finder.automation_denied`
/// sentinel when the user hasn't granted Automation→Finder in System
/// Settings (frontend turns that into a tailored banner).
///
/// `async`: the read is an osascript spawn (~300 ms, up to the watchdog).
#[tauri::command]
pub async fn get_finder_selection() -> Result<Vec<FinderItem>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let paths = crate::finder_selection::read()?;
        Ok(paths.iter().map(|p| finder_item_from_path(p)).collect())
    })
    .await
    .map_err(|e| format!("finder task: {e}"))?
}

/// Resize a single image file with Lanczos3, writing the output next
/// to the source as `<stem>-<W>x<H>.<ext>`. Returns the output path
/// so the frontend can show "Saved foo-1200x800.png" toast.
/// Dimensions of the clipboard image, or null when there is none.
#[tauri::command]
pub async fn clipboard_image_size() -> Option<(u32, u32)> {
    tauri::async_runtime::spawn_blocking(crate::image_ops::clipboard_image_dimensions)
        .await
        .ok()
        .and_then(|r| r.ok())
}

/// Dimensions + format of each path, for the `rz` preview.
///
/// Async + `spawn_blocking`: this is file IO over a whole Finder selection and
/// a sync command would run it on the main thread.
#[tauri::command]
pub async fn image_sizes(paths: Vec<String>) -> Vec<crate::image_ops::ImageInfo> {
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .iter()
            .map(|p| crate::image_ops::probe_image(std::path::Path::new(p)))
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub async fn resize_file(path: String, width: u32, height: u32) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || resize_file_blocking(path, width, height))
        .await
        .map_err(|e| format!("resize task: {e}"))?
}

fn resize_file_blocking(path: String, width: u32, height: u32) -> Result<String, String> {
    let src = std::path::PathBuf::from(&path);
    let r = crate::image_ops::resize_file_to_neighbor(&src, width, height).map_err(map_err)?;
    Ok(r.path.display().to_string())
}

/// Optimise a single PNG file losslessly with oxipng, writing the
/// result next to the source as `<stem>-optim.png`. Returns the output
/// path + before/after byte counts.
#[tauri::command]
pub async fn optimize_file(path: String) -> Result<crate::image_ops::OptimResult, String> {
    tauri::async_runtime::spawn_blocking(move || optimize_file_blocking(path))
        .await
        .map_err(|e| format!("optimize task: {e}"))?
}

fn optimize_file_blocking(path: String) -> Result<crate::image_ops::OptimResult, String> {
    let src = std::path::PathBuf::from(&path);
    crate::image_ops::optimize_file_to_neighbor(&src).map_err(map_err)
}

/// Convert a single WebP, SVG, JPEG, GIF or BMP file into a sibling PNG
/// (`<stem>.png`, or `<stem> 2.png` if taken). Runs on a blocking worker thread.
#[tauri::command]
pub async fn convert_to_png_file(
    path: String,
) -> Result<crate::image_ops::ConvertPngResult, String> {
    tauri::async_runtime::spawn_blocking(move || convert_to_png_file_blocking(path))
        .await
        .map_err(|e| format!("convert_to_png task: {e}"))?
}

fn convert_to_png_file_blocking(
    path: String,
) -> Result<crate::image_ops::ConvertPngResult, String> {
    let trimmed = path.trim().trim_matches('"').trim_matches('\'');
    let expanded = if let Some(rest) = trimmed.strip_prefix("~/") {
        dirs::home_dir()
            .map(|h| h.join(rest))
            .unwrap_or_else(|| std::path::PathBuf::from(trimmed))
    } else {
        std::path::PathBuf::from(trimmed)
    };
    crate::image_ops::convert_file_to_png_neighbor(&expanded).map_err(map_err)
}

/// Current NoSpeaker (Force Touch trackpad haptic audio) status.
#[tauri::command]
pub fn nospeaker_status() -> crate::nospeaker::NoSpeakerStatus {
    crate::nospeaker::status()
}

/// Start playing a NoSpeaker preset (`melody`, `sweep`, `scale`, `beat`, `say`)
/// on the MacBook Force Touch trackpad actuator. Runs synthesis off the main thread.
#[tauri::command]
pub async fn nospeaker_play(
    preset: String,
    text: Option<String>,
) -> Result<crate::nospeaker::NoSpeakerStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::nospeaker::play(&preset, text.as_deref())
    })
    .await
    .map_err(|e| format!("nospeaker task: {e}"))?
}

/// Stop any active NoSpeaker playback immediately.
#[tauri::command]
pub fn nospeaker_stop() -> crate::nospeaker::NoSpeakerStatus {
    crate::nospeaker::stop()
}

/// `touch <name>` — create an empty file in the frontmost file-manager
/// window's folder (Finder on macOS, Explorer on Windows), or the Desktop
/// when none is open. Returns the absolute path created. On macOS this needs
/// the Automation→Finder TCC grant (returns the `finder.automation_denied`
/// sentinel on a miss).
#[tauri::command]
pub async fn finder_touch(
    name: String,
    content: Option<String>,
    append: Option<bool>,
) -> Result<String, String> {
    // Two osascript round trips (front dir + reveal) — off the main thread,
    // like its sibling `finder_open_terminal`.
    let append = append.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || finder_touch_blocking(name, content, append))
        .await
        .map_err(|e| format!("touch task: {e}"))?
}

fn finder_touch_blocking(name: String, content: Option<String>, append: bool) -> Result<String, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        crate::finder_selection::create_file(&name, content.as_deref().unwrap_or(""), append)
            .map(|p| p.display().to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (name, content, append);
        Err("touch needs Finder (macOS) or Explorer (Windows)".into())
    }
}

/// The working folder + selection of the front Finder/Explorer window, for the
/// popup footer (one osascript round trip → off the main thread).
#[tauri::command]
pub async fn finder_context() -> Result<crate::finder_selection::FinderContext, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        tauri::async_runtime::spawn_blocking(crate::finder_selection::context)
            .await
            .map_err(|e| format!("finder context task: {e}"))?
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err("finder context: macOS/Windows only".into())
    }
}

/// `mkdir <name>` — create a folder in the frontmost file-manager window's
/// folder (Finder on macOS, Explorer on Windows), or the Desktop when none
/// is open. Returns the absolute path created.
#[tauri::command]
pub async fn finder_mkdir(name: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || finder_mkdir_blocking(name))
        .await
        .map_err(|e| format!("mkdir task: {e}"))?
}

fn finder_mkdir_blocking(name: String) -> Result<String, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        crate::finder_selection::create_dir(&name).map(|p| p.display().to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = name;
        Err("mkdir needs Finder (macOS) or Explorer (Windows)".into())
    }
}

/// `terminal` — open the user's terminal at the frontmost file-manager
/// window's folder: iTerm2/Terminal.app on macOS, Windows Terminal / PowerShell
/// / cmd on Windows (Explorer folder, or Desktop when none is open). Returns
/// the directory opened. `async` + `spawn_blocking` — the macOS path shells
/// out to osascript/`open` (a hung Finder or slow iTerm cold-launch must not
/// sit on the main thread).
#[tauri::command]
pub async fn finder_open_terminal() -> Result<String, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        tauri::async_runtime::spawn_blocking(|| {
            crate::finder_selection::open_terminal().map(|p| p.display().to_string())
        })
        .await
        .map_err(|e| format!("terminal task: {e}"))?
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err("terminal needs Finder (macOS) or Explorer (Windows)".into())
    }
}

/// `md2pdf [path]` — Markdown → PDF, the same action as the Ctrl+Shift+M
/// hotkey but invokable from the search bar. With `path` it converts that
/// file; bare, it converts the file-manager selection. Spawns a worker so
/// the command returns immediately (macOS WKWebView rendering needs the
/// main thread, dispatched from the worker; Windows uses Edge headless on
/// the worker). Result is surfaced via the same notification as the hotkey.
#[tauri::command]
pub async fn md_to_pdf_run(app: AppHandle, path: Option<String>) -> Result<(), String> {
    // Without a path it reads the Finder selection (osascript, up to the 2 s
    // watchdog) — off the main thread.
    tauri::async_runtime::spawn_blocking(move || md_to_pdf_run_blocking(app, path))
        .await
        .map_err(|e| format!("md2pdf task: {e}"))?
}

/// The render options for a conversion: the stored footer and the stored
/// "planned page breaks" choice, with the flags of this call on top.
pub(crate) fn md2pdf_opts(app: &AppHandle, dark: bool, sign: bool, smart: Option<bool>) -> crate::md_to_pdf::RenderOpts {
    use tauri::Manager;
    let stored = app
        .try_state::<DbHandle>()
        .and_then(|db| settings::get(&db, crate::md_to_pdf::KEY_FOOTER).ok().flatten());
    let stored_smart = app
        .try_state::<DbHandle>()
        .and_then(|db| settings::get(&db, crate::md_to_pdf::KEY_SMART).ok().flatten());
    let mut opts = crate::md_to_pdf::render_opts(dark, sign, stored.as_deref());
    opts.smart = crate::md_to_pdf::smart_choice(smart, stored_smart.as_deref());
    opts
}

/// Convert these files to PDF in the background and report the outcome with
/// the usual notification (search-bar command, hotkey, macOS service).
pub(crate) fn md2pdf_convert(app: AppHandle, paths: Vec<std::path::PathBuf>, opts: crate::md_to_pdf::RenderOpts) {
    let app2 = app;
    std::thread::spawn(move || {
        // macOS: WKWebView render must run on the main thread; bounce
        // through a oneshot channel. Other platforms convert in-thread.
        // Reading and building (pandoc, spreadsheets) stays on this thread;
        // only the printing goes to the main thread.
        let prepared = crate::md_to_pdf::prepare(&paths, &opts, false);
        #[cfg(target_os = "macos")]
        let summary = {
            let (tx, rx) = std::sync::mpsc::channel::<crate::md_to_pdf::ConvertSummary>();
            let _ = app2.run_on_main_thread(move || {
                let _ = tx.send(crate::md_to_pdf::write_prepared(prepared));
            });
            rx.recv().unwrap_or_default()
        };
        #[cfg(not(target_os = "macos"))]
        let summary = crate::md_to_pdf::write_prepared(prepared);

        tracing::info!(
            "md2pdf: {} converted, {} skipped, {} failed",
            summary.converted.len(),
            summary.skipped.len(),
            summary.failed.len()
        );
        for (path, why) in &summary.failed {
            tracing::warn!("md2pdf: {} failed: {why}", path.display());
        }
        crate::md_to_pdf::notify(&summary);
    });
}

fn md_to_pdf_run_blocking(app: AppHandle, path: Option<String>) -> Result<(), String> {
    // Resolve the target paths up front so a bad/empty selection errors
    // synchronously (the frontend can show it) before we spawn.
    // `--dark` (first or last word) picks the dark theme; the rest is the path.
    // `--sign` adds the footer from Settings → Markdown → PDF.
    let flags = path.as_deref().map(crate::md_to_pdf::split_flags).unwrap_or_default();
    let opts = md2pdf_opts(&app, flags.dark, flags.sign, flags.smart);
    let path = flags.path;
    let arg_path = path
        .map(|p| p.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
        .filter(|p| !p.is_empty())
        .map(|p| crate::path_arg::expand_user(&p, dirs::home_dir().as_deref()));
    // Only read the Finder selection when no path was typed (osascript costs
    // up to its 2 s watchdog, and a typed path wins anyway).
    let selection = if arg_path.is_some() {
        Ok(Vec::new())
    } else {
        #[cfg(target_os = "macos")]
        {
            crate::finder_selection::read()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err("md2pdf: pass a file path (selection reading is macOS-only for now)".to_string())
        }
    };
    if let Err(e) = &selection {
        if e == crate::finder_selection::ERR_AUTOMATION_DENIED {
            return Err(e.clone());
        }
    }
    let paths = crate::md_to_pdf::choose_inputs(arg_path, selection, |p| p.is_file(), |p| crate::to_pdf::resolve_kind(p).is_some())?;

    md2pdf_convert(app, paths, opts);
    Ok(())
}

/// Something already uses the transcription engine (a file job, dictation,
/// a meeting, the editor's word transcription).
pub(crate) fn transcription_busy() -> bool {
    crate::transcribe::status().is_some_and(|j| j.is_active())
        || crate::live_transcribe::is_active()
        || crate::meeting::is_running()
        // The editor's word transcription holds the helper's file slot.
        || crate::transcribe_client::is_busy()
        || crate::record::editor_is_transcribing()
}

/// The Whisper model the user chose (Settings → Meeting).
pub(crate) fn transcription_model(app: &AppHandle) -> String {
    use tauri::Manager;
    app.try_state::<crate::db::DbHandle>()
        .map(|db| crate::meeting::MeetingConfig::load(&db).model)
        .unwrap_or_else(|| transcribe_protocol::models::DEFAULT_MODEL.into())
}

/// Local media → TXT, with the same selection/path workflow as md2pdf.
/// Starts a background job and returns its first snapshot; progress arrives
/// as `transcribe-progress`, the end as `transcribe-done`. Input errors are
/// recorded as a failed job so the panel shows them where everything else is.
/// While a job runs, a second call returns `transcribe.busy`.
#[tauri::command]
pub async fn transcribe_run(
    app: AppHandle,
    arg: String,
) -> Result<crate::transcribe::Job, String> {
    transcribe_start_blocking(app, arg, None).await
}

/// Files dropped onto the transcription panel: transcribed with the flags
/// of `arg` (`--format`, `--copy`, `--language`), which must name no path.
#[tauri::command]
pub async fn transcribe_run_paths(
    app: AppHandle,
    paths: Vec<String>,
    arg: String,
) -> Result<crate::transcribe::Job, String> {
    transcribe_start_blocking(app, arg, Some(paths)).await
}

/// Copy the finished text of file `index` of the current job.
#[tauri::command]
pub fn transcribe_copy_text(app: AppHandle, index: usize) -> bool {
    crate::transcribe::copy_text(&app, index)
}

async fn transcribe_start_blocking(
    app: AppHandle,
    arg: String,
    dropped: Option<Vec<String>>,
) -> Result<crate::transcribe::Job, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if transcription_busy() {
            return Err(crate::transcribe::ERR_BUSY.to_string());
        }
        let model = transcription_model(&app);
        let inputs = (|| {
            if !crate::transcribe_client::supported() {
                return Err(crate::transcribe::user_error(crate::transcribe_client::ERR_UNSUPPORTED));
            }
            let args = crate::transcribe::parse_args(&arg)?;
            if args.live.is_some() {
                // `--start` / `--stop` go through `transcribe_live_*`.
                return Err(crate::i18n::t("trx.live_route"));
            }
            crate::transcribe::lang_of(args.language.as_deref())?;
            crate::meeting::model_ready(&model).map_err(|e| crate::transcribe::user_error(&e))?;
            let opts = crate::transcribe::RunOpts { formats: args.formats.clone(), copy: args.copy };
            if let Some(dropped) = dropped {
                let files = crate::transcribe::dropped_inputs(&dropped, |p| p.is_file())?;
                return Ok::<_, String>((files, args.language, opts));
            }
            // A link: yt-dlp fetches the audio first.
            if let Some(url) = args.path.as_deref().and_then(crate::transcribe::link_of) {
                if crate::social_dl::yt_dlp_path().is_none() {
                    return Err(crate::i18n::t("trx.no_ytdlp"));
                }
                return Ok((vec![crate::transcribe::Input::Url(url)], args.language, opts));
            }
            let path = args
                .path
                .as_deref()
                .map(|p| crate::path_arg::expand_user(p, dirs::home_dir().as_deref()));
            let selection = if path.is_some() {
                Ok(Vec::new())
            } else {
                #[cfg(target_os = "macos")]
                {
                    crate::finder_selection::read()
                }
                #[cfg(not(target_os = "macos"))]
                {
                    Err("transcribe: Dateipfad angeben (Finder-Auswahl nur unter macOS)".into())
                }
            };
            let paths = crate::transcribe::choose_inputs(path, selection, |p| p.is_file())?;
            Ok((paths.into_iter().map(crate::transcribe::Input::File).collect(), args.language, opts))
        })();
        match inputs {
            Ok((inputs, language, opts)) => crate::transcribe::start_inputs(app, inputs, language, model, opts),
            Err(e) => Ok(crate::transcribe::record_failure(&app, e)),
        }
    })
    .await
    .map_err(|e| format!("transcribe task: {e}"))?
}

/// The current or last transcription job (panel reconnect).
#[tauri::command]
pub fn transcribe_status() -> Option<crate::transcribe::Job> {
    crate::transcribe::status()
}

/// Start live dictation (`transcribe --start [--language xx]`). `arg` is the
/// command argument; it is parsed here so the language rules stay in one place.
#[tauri::command]
pub async fn transcribe_live_start(
    app: AppHandle,
    arg: String,
) -> Result<crate::live_transcribe::LiveJob, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let args = crate::transcribe::parse_args(&arg)?;
        let source = if args.room {
            crate::live_transcribe::LiveSource::Room
        } else if args.song {
            crate::live_transcribe::LiveSource::System
        } else {
            crate::live_transcribe::LiveSource::Mic
        };
        crate::live_transcribe::start(app, args.language, source)
    })
    .await
    .map_err(|e| format!("transcribe live: {e}"))?
}

/// Stop recording; the session finalizes and copies the text.
#[tauri::command]
pub fn transcribe_live_stop() -> Option<crate::live_transcribe::LiveJob> {
    crate::live_transcribe::stop()
}

/// The current (or last) dictation — for a panel that opens later.
#[tauri::command]
pub fn transcribe_live_status() -> Option<crate::live_transcribe::LiveJob> {
    crate::live_transcribe::status()
}

/// Discard the dictation (nothing is copied).
#[tauri::command]
pub fn transcribe_live_cancel() -> bool {
    crate::live_transcribe::cancel()
}

/// Cancel the running transcription. Finished transcripts stay on disk.
#[tauri::command]
pub fn transcribe_cancel() -> bool {
    crate::transcribe::cancel()
}

/// Runs the hotkey-driven Finder-selection pipeline: read the
/// selection, open the popup, emit the `finder-selection-loaded`
/// event with the items. Mirrors the pattern of the OCR / eyedropper
/// pipelines so the hotkey handler stays tiny.
pub fn run_finder_selection_pipeline(app: &AppHandle) {
    let items_result = crate::finder_selection::read();
    // Show the popup regardless of result — even an Automation-denied
    // error needs a visible surface to display the permission banner.
    let _ = crate::hotkey::show_popup(app);
    match items_result {
        Ok(paths) => {
            let items: Vec<FinderItem> = paths.iter().map(|p| finder_item_from_path(p)).collect();
            let _ = app.emit("finder-selection-loaded", items);
        }
        Err(e) => {
            if e == crate::finder_selection::ERR_AUTOMATION_DENIED {
                let _ = app.emit("finder-automation-needed", ());
            } else {
                tracing::warn!("finder selection: {e}");
                let _ = app.emit("finder-selection-loaded", Vec::<FinderItem>::new());
            }
        }
    }
}

// ── Power commands (search-bar shell): rz / optim / rmvvls ────────────

/// `rz <W>x<H>` — resize the clipboard image to the given dimensions
/// (Lanczos3 sampling) and write it back. Also pushes the resized image
/// into history as a new entry so the user can recover it.
#[tauri::command]
pub async fn resize_clipboard_image(
    app: AppHandle,
    width: u32,
    height: u32,
) -> Result<crate::image_ops::ResizeResult, String> {
    tauri::async_runtime::spawn_blocking(move || resize_clipboard_image_blocking(app, width, height))
        .await
        .map_err(|e| format!("resize task: {e}"))?
}

fn resize_clipboard_image_blocking(
    app: AppHandle,
    width: u32,
    height: u32,
) -> Result<crate::image_ops::ResizeResult, String> {
    let res = crate::image_ops::resize_clipboard_image_lanczos(width, height).map_err(map_err)?;
    // Mark the watcher so the round-trip doesn't get double-captured,
    // then push the resized PNG into history as a fresh entry.
    if let Some(_watcher) = app.try_state::<WatcherState>() {
        // The watcher's self-write fuse keys on (content_type, b64).
        // We didn't keep the PNG bytes here; the watcher's own capture
        // would fire on the clipboard set anyway and store it once.
        // No-op on our side.
    }
    let _ = app.emit("clipboard-changed", ());
    Ok(res)
}

/// `optim` — read clipboard image, run through oxipng (lossless), save
/// to `~/Downloads/inspector-rust-optim-<ts>.png`. Does NOT touch the
/// clipboard.
#[tauri::command]
pub async fn optimize_clipboard_image() -> Result<crate::image_ops::OptimResult, String> {
    tauri::async_runtime::spawn_blocking(optimize_clipboard_image_blocking)
        .await
        .map_err(|e| format!("optimize task: {e}"))?
}

fn optimize_clipboard_image_blocking() -> Result<crate::image_ops::OptimResult, String> {
    crate::image_ops::optimize_clipboard_png().map_err(map_err)
}

/// `rmvvls <text>` — strip vowels from `text` and write the result to
/// the system clipboard (plus a history entry so the user can find it
/// again). Vowels = a/e/i/o/u + their uppercase + the German umlauts
/// ä/ö/ü/Ä/Ö/Ü. Returns the stripped string for the UI to display.
#[tauri::command]
pub fn remove_vowels_to_clipboard(app: AppHandle, text: String) -> Result<String, String> {
    use clipboard_rs::{Clipboard, ClipboardContext};

    let stripped = strip_vowels(&text);

    if let Some(watcher) = app.try_state::<WatcherState>() {
        watcher.mark_self_write(crate::models::ContentType::Text, &stripped);
    }
    let ctx = ClipboardContext::new().map_err(|e| format!("clipboard ctx: {e:?}"))?;
    ctx.set_text(stripped.clone())
        .map_err(|e| format!("set_text: {e:?}"))?;

    if let Some(db) = app.try_state::<DbHandle>() {
        let _ = db::upsert_clip(
            &db,
            &crate::models::NewClip {
                content_type: crate::models::ContentType::Text,
                content_text: stripped.clone(),
                content_data: stripped.clone(),
                byte_size: stripped.len() as i64,
            },
        );
    }
    let _ = app.emit("clipboard-changed", ());
    Ok(stripped)
}

// ── System commands (kill / reboot / shutdown / lock) ─────────────────

/// List running processes for the `kill` live picker. Sorted by memory
/// usage descending so the picker surfaces heavy apps first.
///
/// `async`: a full sysinfo process refresh is too slow for the main thread.
#[tauri::command]
pub async fn list_processes() -> Result<Vec<crate::system_commands::ProcessInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        crate::system_commands::list_running_processes().map_err(map_err)
    })
    .await
    .map_err(|e| format!("process task: {e}"))?
}

/// `kill <pid>` — send SIGTERM (graceful) by default, or SIGKILL (force
/// quit) when `force = true`. Requires no special permission for
/// processes owned by the current user.
#[tauri::command]
pub async fn kill_process(pid: u32, force: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || kill_process_blocking(pid, force))
        .await
        .map_err(|e| format!("kill task: {e}"))?
}

fn kill_process_blocking(pid: u32, force: bool) -> Result<(), String> {
    crate::system_commands::kill_process_by_pid(pid, force).map_err(map_err)
}

/// `reboot` — restart the system gracefully via `osascript` → loginwindow.
/// macOS will show its usual "These apps have unsaved changes…" prompt;
/// no sudo required.
#[tauri::command]
pub fn system_reboot() -> Result<(), String> {
    crate::system_commands::system_reboot().map_err(map_err)
}

/// `shutdown` — power down the system gracefully (same graceful path as
/// reboot, just a different Apple Event).
#[tauri::command]
pub fn system_shutdown() -> Result<(), String> {
    crate::system_commands::system_shutdown().map_err(map_err)
}

/// `lock` — lock the screen via `pmset displaysleepnow`. Requires no
/// privilege.
#[tauri::command]
pub fn system_lock() -> Result<(), String> {
    crate::system_commands::system_lock().map_err(map_err)
}

/// Adjust the system output volume by `delta` percentage points
/// (positive = louder, negative = quieter). Returns the new level
/// (0–100). Bound to Shift+↑ / Shift+↓ while the popup is open.
#[tauri::command]
pub fn adjust_volume(delta: i32) -> Result<u8, String> {
    crate::system_commands::adjust_system_volume(delta).map_err(map_err)
}

/// Read the current system output volume (0–100), or null if no read-back.
#[tauri::command]
pub async fn get_system_volume() -> Option<u8> {
    // Outputs without a volume control fall back to osascript (~300 ms).
    tauri::async_runtime::spawn_blocking(crate::system_commands::get_system_volume).await.ok().flatten()
}

/// Set the system output volume to an absolute level; returns the applied level.
#[tauri::command]
pub async fn set_system_volume(level: i32) -> Option<u8> {
    tauri::async_runtime::spawn_blocking(move || crate::system_commands::set_system_volume(level)).await.ok().flatten()
}

/// `mute` — toggle the system output mute. Returns the new state
/// (`true` = now muted). macOS-only.
#[tauri::command]
pub async fn toggle_mute() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| crate::system_commands::toggle_system_mute().map_err(map_err))
        .await
        .map_err(|e| format!("mute: {e}"))?
}

/// Commit an already-transformed string to the clipboard + History.
/// The string-manipulation transforms (`Cmd/Ctrl+1…9` on a selected
/// text entry) are computed frontend-side in `lib/text-transform.ts`;
/// this is the shared write path — mark self-write so the watcher
/// skips it, set the clipboard, push a Text history entry.
///
/// The result is always a **new** entry at the top of the history; the clip it
/// was derived from keeps its own content *and its position* (it is deliberately
/// not touched). `source_id` + `kind` record that lineage (v0.93.1) so the list
/// can draw the git-graph rail between the copy and its original.
#[tauri::command]
pub fn commit_transformed_text(
    app: AppHandle,
    text: String,
    source_id: Option<i64>,
    kind: Option<String>,
) -> Result<(), String> {
    use clipboard_rs::{Clipboard, ClipboardContext};

    if let Some(watcher) = app.try_state::<WatcherState>() {
        watcher.mark_self_write(crate::models::ContentType::Text, &text);
    }
    let ctx = ClipboardContext::new().map_err(|e| format!("clipboard ctx: {e:?}"))?;
    ctx.set_text(text.clone())
        .map_err(|e| format!("set_text: {e:?}"))?;

    if let Some(db) = app.try_state::<DbHandle>() {
        if let Err(e) = db::upsert_clip_derived(
            &db,
            &crate::models::NewClip {
                content_type: crate::models::ContentType::Text,
                content_text: text.clone(),
                content_data: text.clone(),
                byte_size: text.len() as i64,
            },
            source_id,
            kind.as_deref(),
        ) {
            tracing::warn!("transform: failed to save transformed text to history: {e:#}");
        }
    }
    let _ = app.emit("clipboard-changed", ());
    Ok(())
}

/// Strip vowels (English aeiou + uppercase + German umlauts) from `s`.
/// Pure function — public so the unit tests can exercise it without
/// going through the IPC + clipboard plumbing.
pub fn strip_vowels(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !matches!(
                c,
                'a' | 'e'
                    | 'i'
                    | 'o'
                    | 'u'
                    | 'A'
                    | 'E'
                    | 'I'
                    | 'O'
                    | 'U'
                    | 'ä'
                    | 'ö'
                    | 'ü'
                    | 'Ä'
                    | 'Ö'
                    | 'Ü'
            )
        })
        .collect()
}

#[cfg(test)]
mod theme_tests {
    use super::{normalise_hex_color, normalise_theme};

    #[test]
    fn normalises_highlight_hex_colors() {
        assert_eq!(normalise_hex_color(""), "");
        assert_eq!(normalise_hex_color("   "), "");
        assert_eq!(normalise_hex_color("#0A84FF"), "#0a84ff");
        assert_eq!(normalise_hex_color(" #f43f5e "), "#f43f5e");
        assert_eq!(normalise_hex_color("0a84ff"), "");
        assert_eq!(normalise_hex_color("#fff"), "");
        assert_eq!(normalise_hex_color("#gggggg"), "");
        assert_eq!(normalise_hex_color("red; background:url(x)"), "");
    }

    #[test]
    fn passes_through_the_valid_themes() {
        assert_eq!(normalise_theme("light"), "light");
        assert_eq!(normalise_theme("dark"), "dark");
        assert_eq!(normalise_theme("apple-dark"), "apple-dark");
        assert_eq!(normalise_theme("system"), "system");
    }

    #[test]
    fn collapses_unknown_to_system() {
        // A hand-edited settings DB or a value from a future build must
        // never wedge the UI — anything unrecognised becomes "system".
        assert_eq!(normalise_theme("midnight"), "system");
        assert_eq!(normalise_theme(""), "system");
        assert_eq!(normalise_theme("DARK"), "system"); // case-sensitive
        assert_eq!(normalise_theme("Light"), "system");
        assert_eq!(normalise_theme("Apple-Dark"), "system");
        assert_eq!(normalise_theme("  dark  "), "system"); // no trimming
    }

    #[test]
    fn return_value_is_a_static_str_safe_to_store() {
        // Guard: normalise_theme must always return one of the literal
        // whitelist values, never echo the input back.
        for input in ["light", "dark", "apple-dark", "system", "garbage", ""] {
            let out = normalise_theme(input);
            assert!(
                matches!(out, "light" | "dark" | "apple-dark" | "system"),
                "normalise_theme({input:?}) returned {out:?} — not in whitelist",
            );
        }
    }
}

#[cfg(test)]
mod window_size_tests {
    use super::{normalise_window_size, window_size_dimensions};

    #[test]
    fn passes_through_the_three_valid_presets() {
        assert_eq!(normalise_window_size("small"), "small");
        assert_eq!(normalise_window_size("medium"), "medium");
        assert_eq!(normalise_window_size("large"), "large");
    }

    #[test]
    fn collapses_unknown_to_medium() {
        assert_eq!(normalise_window_size("huge"), "medium");
        assert_eq!(normalise_window_size(""), "medium");
        assert_eq!(normalise_window_size("SMALL"), "medium"); // case-sensitive
        assert_eq!(normalise_window_size(" small "), "medium"); // no trimming
    }

    #[test]
    fn dimensions_grow_monotonically_with_preset() {
        let (sw, sh) = window_size_dimensions("small");
        let (mw, mh) = window_size_dimensions("medium");
        let (lw, lh) = window_size_dimensions("large");
        assert!(
            sw < mw && mw < lw,
            "widths must increase small < medium < large"
        );
        assert!(
            sh < mh && mh < lh,
            "heights must increase small < medium < large"
        );
        // Medium stays the historical default the window ships with.
        assert_eq!((mw, mh), (700.0, 500.0));
    }

    #[test]
    fn unknown_dimensions_fall_back_to_medium() {
        assert_eq!(window_size_dimensions("garbage"), (700.0, 500.0));
    }
}

#[cfg(test)]
mod strip_vowels_tests {
    use super::strip_vowels;

    #[test]
    fn removes_english_vowels_lowercase() {
        assert_eq!(strip_vowels("hello world"), "hll wrld");
    }

    #[test]
    fn removes_uppercase_vowels() {
        assert_eq!(strip_vowels("HELLO World"), "HLL Wrld");
    }

    #[test]
    fn removes_german_umlauts() {
        assert_eq!(strip_vowels("hällo wörld"), "hll wrld");
        assert_eq!(strip_vowels("ÄÖÜ"), "");
    }

    #[test]
    fn keeps_y_and_consonants() {
        assert_eq!(strip_vowels("fly by myself"), "fly by myslf");
    }

    #[test]
    fn keeps_whitespace_punctuation_digits() {
        assert_eq!(strip_vowels("a, b! 123 c."), ", b! 123 c.");
    }

    #[test]
    fn handles_empty_string() {
        assert_eq!(strip_vowels(""), "");
    }

    #[test]
    fn handles_string_of_only_vowels() {
        assert_eq!(strip_vowels("aeiouäöüAEIOU"), "");
    }

    #[test]
    fn preserves_emoji_and_non_latin_letters() {
        assert_eq!(strip_vowels("hello 🦀 世界"), "hll 🦀 世界");
    }
}

#[cfg(test)]
mod png_summary_tests {
    use super::png_history_summary;

    #[test]
    fn labelled_and_unlabelled_forms() {
        assert_eq!(png_history_summary("qr", "hello", 123), "[qr · hello]");
        assert_eq!(png_history_summary("figlet", "  ", 456), "[figlet · 456 B]");
        assert_eq!(png_history_summary("figlet", "", 0), "[figlet · 0 B]");
    }

    #[test]
    fn label_is_trimmed_and_long_labels_truncate_on_char_boundaries() {
        assert_eq!(png_history_summary("figlet", "  hi  ", 1), "[figlet · hi]");
        let long = "ä".repeat(80); // multibyte — a byte cut would panic/split
        let s = png_history_summary("figlet", &long, 1);
        assert_eq!(s, format!("[figlet · {}…]", "ä".repeat(60)));
    }
}

#[cfg(test)]
mod crt_animation_tests {
    use super::{normalise_crt_ms, CRT_MS_DEFAULT, CRT_MS_MAX, CRT_MS_MIN};

    #[test]
    fn unset_blank_and_garbage_fall_back_to_the_default() {
        // A hand-edited settings DB must never wedge the popup shut (0 would be
        // "off", which is a legitimate choice — but only when actually written).
        for raw in [
            None,
            Some(""),
            Some("   "),
            Some("fast"),
            Some("-1"),
            Some("1.5"),
        ] {
            assert_eq!(normalise_crt_ms(raw), CRT_MS_DEFAULT, "raw={raw:?}");
        }
    }

    #[test]
    fn zero_is_honoured_as_off_and_is_not_clamped_up_to_the_minimum() {
        assert_eq!(normalise_crt_ms(Some("0")), 0);
    }

    #[test]
    fn everything_else_is_clamped_into_the_valid_range() {
        assert_eq!(normalise_crt_ms(Some("1")), CRT_MS_MIN);
        assert_eq!(normalise_crt_ms(Some("79")), CRT_MS_MIN);
        assert_eq!(normalise_crt_ms(Some("250")), 250);
        assert_eq!(normalise_crt_ms(Some("100000")), CRT_MS_MAX);
        assert_eq!(normalise_crt_ms(Some(" 300 ")), 300); // whitespace tolerated
    }

    #[test]
    fn the_default_mirrors_the_frontend() {
        // (Default-inside-bounds is a compile-time `const _: () = assert!(…)`.)
        // Mirrors `CRT_ON_MS` in core/frontend/src/lib/md3-motion.ts, whose test
        // asserts the same three numbers — neither side may drift alone.
        assert_eq!((CRT_MS_DEFAULT, CRT_MS_MIN, CRT_MS_MAX), (250, 80, 900));
    }
}

#[cfg(test)]
mod animation_stage_tests {
    use super::normalise_animation_stage;

    #[test]
    fn valid_stages_pass_through() {
        assert_eq!(normalise_animation_stage(Some("full")), "full");
        assert_eq!(normalise_animation_stage(Some("reduced")), "reduced");
        assert_eq!(normalise_animation_stage(Some("off")), "off");
        assert_eq!(normalise_animation_stage(Some(" off ")), "off"); // trimmed
    }

    #[test]
    fn unknown_values_collapse_to_the_default() {
        // Mirrors `normaliseAnimationStage` in lib/motion-stage.ts — a
        // hand-edited DB must render the default experience, never wedge.
        for raw in [None, Some(""), Some("OFF"), Some("none"), Some("voll")] {
            assert_eq!(normalise_animation_stage(raw), "full", "raw={raw:?}");
        }
    }
}

#[cfg(test)]
mod save_image_name_tests {
    use super::{image_basename_from_summary, sanitize_file_slug};

    #[test]
    fn slug_collapses_and_trims_non_alnum() {
        assert_eq!(sanitize_file_slug("Hello World!"), "hello-world");
        assert_eq!(sanitize_file_slug("  --foo__bar--  "), "foo-bar");
        assert_eq!(sanitize_file_slug("Grüße 🎉"), "gr-e"); // non-ASCII → separators
        assert_eq!(sanitize_file_slug(""), "");
        assert_eq!(sanitize_file_slug("!!!"), "");
    }

    #[test]
    fn slug_caps_length() {
        let long = "a".repeat(100);
        assert_eq!(sanitize_file_slug(&long).len(), 40);
    }

    #[test]
    fn summary_derives_kind_and_label() {
        assert_eq!(
            image_basename_from_summary("[figlet · Hello]"),
            "figlet-hello"
        );
        assert_eq!(image_basename_from_summary("[qr · 123 B]"), "qr-123-b");
        assert_eq!(
            image_basename_from_summary("[screenshot · 4 KB]"),
            "screenshot-4-kb"
        );
    }

    #[test]
    fn plain_or_unparseable_summaries_fall_back() {
        assert_eq!(
            image_basename_from_summary("[image 640×480]"),
            "inspector-rust-image"
        );
        assert_eq!(
            image_basename_from_summary("random text"),
            "inspector-rust-image"
        );
        assert_eq!(image_basename_from_summary(""), "inspector-rust-image");
        // `[image · label]` — the generic kind stays generic on purpose.
        assert_eq!(
            image_basename_from_summary("[image · x]"),
            "inspector-rust-image"
        );
    }

    #[test]
    fn kind_without_label_is_just_the_kind() {
        assert_eq!(image_basename_from_summary("[figlet · ]"), "figlet");
    }
}

fn write_eyedropper_result(app: &AppHandle, hex: &str) {
    use clipboard_rs::{Clipboard, ClipboardContext};
    if let Some(watcher) = app.try_state::<WatcherState>() {
        watcher.mark_self_write(crate::models::ContentType::Text, hex);
    }
    if let Ok(ctx) = ClipboardContext::new() {
        let _ = ctx.set_text(hex.to_string());
    }
    if let Some(db) = app.try_state::<DbHandle>() {
        let _ = db::upsert_clip(
            &db,
            &crate::models::NewClip {
                content_type: crate::models::ContentType::Text,
                content_text: hex.to_string(),
                content_data: hex.to_string(),
                byte_size: hex.len() as i64,
            },
        );
    }
    let _ = app.emit("clipboard-changed", ());
    crate::sound::play(crate::sound::Sound::Copy);
}

/// Cleanup variant for the global eyedropper flow — clears the
/// suppress-hide flag + demotes the macOS activation policy back to
/// Accessory, **without** re-showing the popup window. The user
/// invoked the picker from a global hotkey / tray menu; the popup
/// wasn't open before, and re-showing it would be a UX surprise.
/// Mirrors the deferred sequencing of `clear_pick_suppress_hide`.
fn clear_eyedropper_no_popup(app: &AppHandle) {
    let app2 = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        if let Some(ui) = app2.try_state::<UiState>() {
            ui.suppress_hide.store(false, Ordering::Relaxed);
        }
        #[cfg(target_os = "macos")]
        {
            let _ = app2.run_on_main_thread(|| {
                crate::screen_picker::demote_to_accessory();
            });
        }
    });
}

/// Background-remove an image entry via corner-sampled chroma-key, save
/// the resulting transparent PNG to `~/Downloads/inspector-rust-cutout-<ts>.png`,
/// and return the path string. The history entry is left untouched —
/// this is a "save the cutout to a file" action, not a clipboard
/// modification.
#[tauri::command]
pub async fn cut_out_image_entry(db: State<'_, DbHandle>, id: i64) -> Result<String, String> {
    // Full decode + U2Net inference (0.3–2 s) — never on the main thread.
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || cut_out_image_entry_blocking(&db, id))
        .await
        .map_err(|e| format!("cutout task: {e}"))?
}

fn cut_out_image_entry_blocking(db_ref: &DbHandle, id: i64) -> Result<String, String> {
    let db: DbHandle = db_ref.clone(); // owned, so the body's `&db` stays a single borrow
    use base64::{engine::general_purpose::STANDARD as B64, Engine};

    let entry = db::get(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "entry not found".to_string())?;
    if !matches!(entry.content_type, crate::models::ContentType::Image) {
        return Err("entry is not an image".to_string());
    }
    let png_bytes = B64
        .decode(entry.content_data.as_bytes())
        .map_err(|e| format!("base64 decode: {e}"))?;

    write_cutout(&png_bytes, None)
}

/// Filesystem-safe slug from a free-text label: lowercase, alnum runs kept,
/// everything else collapsed to single `-`, trimmed, capped at 40 chars.
/// Empty/degenerate input → `""` (caller falls back to a generic name).
/// Pure — unit-tested below.
fn sanitize_file_slug(label: &str) -> String {
    let mut out = String::new();
    let mut dash = true; // suppress a leading dash
    for c in label.chars() {
        if out.chars().count() >= 40 {
            break;
        }
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash {
            out.push('-');
            dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

/// Derive a descriptive Downloads base name from a history row's summary.
/// Command-generated images carry a `[kind · label]` summary — `[figlet ·
/// hello]` → `figlet-hello`, `[qr · 123 B]` → `qr-123-b`, `[screenshot ·
/// 4 KB]` → `screenshot-4-kb`; a plain `[image 640×480]` or anything
/// unparseable falls back to `inspector-rust-image`. Pure — unit-tested.
fn image_basename_from_summary(summary: &str) -> String {
    let s = summary.trim();
    if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        if let Some((kind, label)) = inner.split_once('·') {
            let kind = sanitize_file_slug(kind);
            let label = sanitize_file_slug(label);
            if !kind.is_empty() && kind != "image" {
                return if label.is_empty() {
                    kind
                } else {
                    format!("{kind}-{label}")
                };
            }
        }
    }
    "inspector-rust-image".to_string()
}

/// Write PNG bytes to `~/Downloads/<base>-<ts>.png` and return the path.
fn write_png_to_downloads(png_bytes: &[u8], base: &str) -> Result<std::path::PathBuf, String> {
    use chrono::Local;
    let dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| "no Downloads or home directory available".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create downloads dir: {e}"))?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let filename = format!("{base}-{stamp}.png");
    let out_path = dir.join(&filename);
    std::fs::write(&out_path, png_bytes).map_err(|e| format!("write {filename}: {e}"))?;
    Ok(out_path)
}

/// Save an image clipboard entry (PNG bytes already in the row) to
/// `~/Downloads/<name>-<ts>.png` — the name is derived from the row's summary
/// (`[figlet · hello]` → `figlet-hello-…`, plain images →
/// `inspector-rust-image-…`). Doesn't transform the image in any way — it's
/// the "I want this on disk" companion to cutout / recolor. Particularly
/// useful after a recolor since the new tinted entry only lives in the SQLite
/// history otherwise.
#[tauri::command]
pub fn save_image_entry_to_downloads(db: State<'_, DbHandle>, id: i64) -> Result<String, String> {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};

    let entry = db::get(&db, id)
        .map_err(map_err)?
        .ok_or_else(|| "entry not found".to_string())?;
    if !matches!(entry.content_type, crate::models::ContentType::Image) {
        return Err("entry is not an image".to_string());
    }
    let png_bytes = B64
        .decode(entry.content_data.as_bytes())
        .map_err(|e| format!("base64 decode: {e}"))?;

    let base = image_basename_from_summary(&entry.content_text);
    let out_path = write_png_to_downloads(&png_bytes, &base)?;
    Ok(out_path.to_string_lossy().into_owned())
}

/// Save a frontend-rendered figlet-banner PNG (base64) straight to
/// `~/Downloads/figlet[-<slug>]-<ts>.png` and reveal it in the file manager —
/// the figlet Cmd/Ctrl+Shift+Enter path (create → file on disk in one
/// keystroke, no history detour).
#[tauri::command]
pub fn figlet_save_png(png_b64: String, label: String) -> Result<String, String> {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};

    let bytes = B64
        .decode(png_b64.as_bytes())
        .map_err(|e| format!("base64 decode: {e}"))?;
    let slug = sanitize_file_slug(&label);
    let base = if slug.is_empty() {
        "figlet".to_string()
    } else {
        format!("figlet-{slug}")
    };
    let out_path = write_png_to_downloads(&bytes, &base)?;
    reveal_in_file_manager(&out_path);
    Ok(out_path.to_string_lossy().into_owned())
}

/// Same as `cut_out_image_entry` but for an arbitrary image file on
/// disk (any of the formats `image::load_from_memory` supports — PNG,
/// JPEG, WebP, GIF, BMP). Used when the selected history row is a
/// **Files** entry pointing at a single image — copying a JPG/HEIC out
/// of Finder is the typical path. Output is still PNG with alpha so
/// the cutout's transparency survives.
#[tauri::command]
pub async fn cut_out_image_file(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || cut_out_image_file_blocking(path))
        .await
        .map_err(|e| format!("cutout task: {e}"))?
}

pub(crate) fn cut_out_image_file_blocking(path: String) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("read {path}: {e}"))?;
    // The output filename embeds the input's stem so the user can
    // tell two cutouts apart in Downloads (timestamp alone makes them
    // anonymous). Falls back to "image" if the path has no stem.
    let stem = std::path::Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    write_cutout(&bytes, Some(stem))
}

/// Internal helper: run cutout, write to ~/Downloads, return the saved
/// path. `name_hint` becomes the filename prefix when present, falling
/// back to the timestamp-only name when absent.
///
/// Uses the ML pipeline (`cutout_ml`) — real subject segmentation via
/// the embedded U2Netp ONNX model. The chroma-key implementation in
/// `cutout.rs` is kept around for future use (e.g. as a fast-path for
/// known-uniform-background entries) but no longer wired by default
/// because it failed too noisily on real photos.
fn write_cutout(image_bytes: &[u8], name_hint: Option<&str>) -> Result<String, String> {
    use chrono::Local;

    let png_bytes = cutout_ml::cut_out_subject(image_bytes).map_err(map_err)?;

    // ~/Downloads is the agreed output location. Falls back to the
    // home directory only if Downloads doesn't resolve (very unusual on
    // a desktop OS, but better than failing the whole action).
    let dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| "no Downloads or home directory available".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create downloads dir: {e}"))?;

    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let filename = match name_hint {
        Some(n) if !n.is_empty() => format!("{n}-cutout-{stamp}.png"),
        _ => format!("inspector-rust-cutout-{stamp}.png"),
    };
    let out_path = dir.join(&filename);
    std::fs::write(&out_path, &png_bytes).map_err(|e| format!("write {filename}: {e}"))?;

    Ok(out_path.to_string_lossy().into_owned())
}

// ── Linux desktop shortcuts (GNOME/Cinnamon gsettings) ───────────────────────

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
pub struct LinuxShortcutBindingInput {
    pub id: String,
    pub binding: String,
}

/// Scan occupied keys, terminal conflicts, and recommended bindings.
#[cfg(target_os = "linux")]
#[tauri::command]
pub fn linux_scan_desktop_shortcuts(
    db: State<'_, DbHandle>,
) -> Result<desktop_shortcuts::ShortcutSetupScan, String> {
    desktop_shortcuts::scan_shortcut_setup(&db).map_err(map_err)
}

/// Apply user-chosen bindings (or auto-pick when `bindings` is empty).
#[cfg(target_os = "linux")]
#[tauri::command]
pub fn linux_apply_desktop_shortcuts(
    db: State<'_, DbHandle>,
    bindings: Vec<LinuxShortcutBindingInput>,
) -> Result<(), String> {
    let pairs: Vec<(String, String)> = bindings.into_iter().map(|b| (b.id, b.binding)).collect();
    desktop_shortcuts::apply_shortcut_setup(&db, pairs).map_err(map_err)
}

/// Convert a recorded W3C hotkey to GNOME gsettings accel format.
#[cfg(target_os = "linux")]
#[tauri::command]
pub fn linux_web_hotkey_to_gsettings(shortcut: String) -> Result<String, String> {
    desktop_shortcuts::web_hotkey_to_gsettings(&shortcut)
}

// ── Cleaning workflow (v0.60.0) ────────────────────────────────────────────────

/// Snapshot of the in-flight / pending clean job — so a freshly-opened panel
/// can reconnect to a scan/execute that survived Esc, or reuse a finished
/// scan view without re-walking the disk.
#[tauri::command]
pub fn cleaner_status(store: State<'_, cleaner::PlanStore>) -> cleaner::CleanStatus {
    store.status()
}

/// Read-only dry-run scan for the current cleaner config. Deletes nothing.
///
/// The file-granular plan is **kept in the backend** (`PlanStore`, v0.84.264)
/// and only the *aggregated* view — one row per directory — crosses the IPC
/// boundary: a DerivedData / cache scan is 100k+ files, which is both useless
/// to look at and expensive to serialise twice (out and back). `cleaner_execute`
/// then takes just the ticked directory rows.
///
/// **Survives overlay close (v0.101.1):** the walk runs to completion even if
/// the panel unmounts; emits `clean-done` so App can toast / a reopen can
/// reconnect. Concurrent starts return `clean.busy`.
///
/// **Async** (→ worker thread): the Standard level scans the whole user cache
/// dir and the dev roots — walking that on the main thread would freeze the UI.
#[tauri::command]
pub async fn cleaner_scan(
    app: AppHandle,
    db: State<'_, DbHandle>,
    store: State<'_, cleaner::PlanStore>,
) -> Result<cleaner::CleanPlanView, String> {
    if !store.begin_scan() {
        return Err(cleaner::ERR_BUSY.into());
    }
    let cfg = cleaner::load_config(&db);
    // Blocking walk off the async worker.
    let walked = tauri::async_runtime::spawn_blocking(move || {
        let plan = cleaner::scan(&cfg);
        let view = cleaner::aggregate_dirs(&plan, &cleaner::enabled_roots_by_cat(&cfg));
        (plan, view)
    })
    .await;

    let outcome = match walked {
        Err(join) => Err(join.to_string()),
        Ok((plan, view)) => {
            store.finish_scan(plan, view.clone());
            Ok(view)
        }
    };
    if outcome.is_err() {
        store.fail_job();
    }
    let done = cleaner::CleanDone {
        kind: "scan".into(),
        view: outcome.as_ref().ok().cloned(),
        result: None,
        error: outcome.as_ref().err().cloned(),
    };
    let _ = app.emit("clean-done", &done);
    outcome
}

/// Delete the files under the ticked directory rows of the last scan.
///
/// `selected` holds `CleanDir.path` values from `cleaner_scan`'s view. The
/// stored plan is filtered down to the items under them, and every path is
/// then **re-validated** against the current config's allowlist (containment +
/// non-symlink + per-category exclusions) before it is removed — deletion stays
/// file-by-file, so nothing that appeared *after* the scan is ever caught up in
/// it. Returns counts + freed bytes + per-path errors (never aborts the batch).
///
/// **Survives overlay close (v0.101.1):** emits `clean-done` when finished so a
/// closed panel still gets a status toast. Concurrent starts → `clean.busy`.
#[tauri::command]
pub async fn cleaner_execute(
    app: AppHandle,
    db: State<'_, DbHandle>,
    store: State<'_, cleaner::PlanStore>,
    selected: Vec<String>,
) -> Result<cleaner::CleanResult, String> {
    let plan = store.begin_execute()?;
    let cfg = cleaner::load_config(&db);
    let walked = tauri::async_runtime::spawn_blocking(move || {
        let roots = cleaner::enabled_roots_by_cat(&cfg);
        let chosen = cleaner::filter_by_selection(&plan, &roots, &selected);
        cleaner::execute(&cfg, &chosen)
    })
    .await;

    let outcome = match walked {
        Err(join) => Err(join.to_string()),
        Ok(res) => Ok(res),
    };
    match &outcome {
        Ok(_) => store.finish_execute_ok(),
        Err(_) => store.finish_execute_err(),
    }
    let done = cleaner::CleanDone {
        kind: "execute".into(),
        view: None,
        result: outcome.as_ref().ok().cloned(),
        error: outcome.as_ref().err().cloned(),
    };
    let _ = app.emit("clean-done", &done);
    outcome
}

#[tauri::command]
pub fn get_cleaner_config(db: State<'_, DbHandle>) -> Result<cleaner::CleanerConfig, String> {
    Ok(cleaner::load_config(&db))
}

/// The full category catalogue for this OS (key + label + level +
/// default_enabled) so Settings can render per-category checkboxes. Takes the
/// config because the stale-artifact categories' roots are derived from the
/// user's dev roots.
#[tauri::command]
pub fn cleaner_categories(db: State<'_, DbHandle>) -> Vec<cleaner::Category> {
    cleaner::categories(&cleaner::load_config(&db))
}

#[tauri::command]
pub fn set_cleaner_config(
    db: State<'_, DbHandle>,
    config: cleaner::CleanerConfig,
) -> Result<cleaner::CleanerConfig, String> {
    cleaner::save_config(&db, &config).map_err(map_err)?;
    Ok(cleaner::load_config(&db))
}

// ── Monitor brightness (v0.62.0) ───────────────────────────────────────────────

/// Enumerate DDC-capable monitors with their current brightness. Slow (probes
/// each display) — the overlay calls it once on open.
#[tauri::command]
pub fn list_brightness_monitors() -> Vec<crate::brightness::MonitorInfo> {
    crate::brightness::enumerate()
}

#[tauri::command]
pub fn get_monitor_brightness(id: u32) -> Result<u8, String> {
    crate::brightness::get(id)
}

/// Set monitor `id` to `percent` (0–100). The frontend debounces during a
/// slider drag so we don't flood the (sometimes slow) DDC bus.
#[tauri::command]
pub fn set_monitor_brightness(db: State<'_, DbHandle>, id: u32, percent: u8) -> Result<(), String> {
    crate::brightness::set(id, percent)?;
    // Remember the level so a restart re-applies it (gamma dies with the app).
    crate::brightness::persist_current(&db, id);
    Ok(())
}

/// Drive the EDR boost for monitor `id` to `percent` (the full slider value;
/// ≤ 100 / 0 = off). macOS EDR-capable displays only; a no-op elsewhere.
/// `async` (2026-08-16): the teardown fade sleeps ~150 ms while queueing its
/// fade frames onto the main thread — as a sync command it PARKED the main
/// thread through that loop, so none of the queued frames could render (they
/// fired in a burst right before close, reproducing the exact white flash the
/// fade exists to prevent) and the slider stalled. Off-main, the fade actually
/// plays.
#[tauri::command]
pub async fn set_edr_level(app: AppHandle, id: u32, percent: u16) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::brightness::set_edr_level(&app, id, percent);
        let db = app.state::<DbHandle>();
        crate::brightness::persist_current(&db, id);
    })
    .await
    .map_err(|e| format!("edr task: {e}"))
}

/// List the system audio output devices (`sound` command). Marks the default.
#[tauri::command]
pub fn list_audio_outputs() -> Result<Vec<crate::audio::AudioDevice>, String> {
    crate::audio::list_outputs()
}

/// Everything the footer's audio menu shows in one read: the outputs, whether
/// boom is on, its virtual device and the real device the bridge plays on.
#[derive(Serialize)]
pub struct AudioRoute {
    pub devices: Vec<crate::audio::AudioDevice>,
    pub boom_enabled: bool,
    pub boom_installed: bool,
    /// Id of the "boom Audio" device (hidden from the list).
    pub boom_device: Option<String>,
    /// Real device behind the bridge while boom plays (else `None`).
    pub boom_target: Option<String>,
}

#[tauri::command]
pub async fn audio_route(db: State<'_, DbHandle>) -> Result<AudioRoute, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let devices = crate::audio::list_outputs()?;
        let boom_enabled = crate::boom::BoomConfig::load(&db).enabled;
        #[cfg(target_os = "macos")]
        let (boom_device, boom_target) = (
            crate::boom::macos::boom_device().map(|d| d.to_string()),
            crate::boom::macos::bridge_target().map(|d| d.to_string()),
        );
        #[cfg(not(target_os = "macos"))]
        let (boom_device, boom_target): (Option<String>, Option<String>) = (None, None);
        Ok(AudioRoute {
            devices,
            boom_enabled,
            boom_installed: boom_device.is_some(),
            boom_device,
            boom_target,
        })
    })
    .await
    .map_err(|e| format!("audio route task: {e}"))?
}

/// Set the default audio output device by its opaque per-platform id.
#[tauri::command]
pub fn set_audio_output(id: String) -> Result<(), String> {
    crate::audio::set_output(&id)
}

/// System uptime in whole seconds for the live `uptime` command. Cheap (a
/// single sysctl/proc read, no `System` instance). The frontend anchors this to
/// a high-resolution timer and animates the sub-second digits down to µs.
#[tauri::command]
pub fn get_uptime_secs() -> u64 {
    sysinfo::System::uptime()
}

/// One live snapshot of system stats for the `stats` command (CPU / memory /
/// disks / network / temps / fans / battery). Blocks ~200 ms (CPU sample
/// window) — `async` + `spawn_blocking`, because a sync `#[tauri::command]`
/// runs ON the main thread (the documented deadlock trap): with the stats
/// panel polling every 1.5 s the old sync form stalled the UI ~13 % of the
/// time it was open. The frontend polls this on an interval.
#[tauri::command]
pub async fn get_system_stats() -> Result<crate::system_stats::SystemStats, String> {
    tauri::async_runtime::spawn_blocking(crate::system_stats::gather)
        .await
        .map_err(|e| format!("stats task: {e}"))
}

/// The processes using the most CPU and memory (the `stats` panel asks every
/// few seconds while it is open).
#[tauri::command]
pub async fn stats_top_processes() -> Result<crate::system_stats::TopProcs, String> {
    tauri::async_runtime::spawn_blocking(crate::system_stats::top_processes)
        .await
        .map_err(|e| format!("stats task: {e}"))
}

/// Current ambient-light reading for the `lumen` command. `None` means that
/// this device/OS exposes no supported sensor; it is a normal hardware state.
#[tauri::command]
pub async fn get_ambient_light() -> Result<Option<crate::ambient_light::AmbientLightReading>, String>
{
    tauri::async_runtime::spawn_blocking(crate::ambient_light::read)
        .await
        .map_err(|e| format!("ambient-light task: {e}"))
}

/// Downsampled system-stats history over the last `range_secs` seconds (for the
/// Stats panel's "history" view). Backed by the always-on background sampler.
#[tauri::command]
pub fn get_stats_history(
    db: State<'_, DbHandle>,
    range_secs: i64,
) -> crate::stats_history::StatsHistory {
    crate::stats_history::history(&db, range_secs)
}

// ── Philips Hue (`hue` command, v0.84.40) ───────────────────────────────────

/// Connection status: do we have a bridge IP + paired username, and does the
/// bridge answer? Drives the connect-vs-control branch in the Hue panel.
///
/// EVERY network-touching hue command below is `async` + `spawn_blocking`: a
/// sync `#[tauri::command]` runs ON the main thread, and a stale bridge IP
/// (router reboot, DHCP change) froze the whole app for the 5 s `ureq`
/// timeout — per ←/→ keypress on the brightness slider in the worst case.
#[tauri::command]
pub async fn hue_status(db: State<'_, DbHandle>) -> Result<crate::hue::HueStatus, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bridge_ip = crate::hue::bridge_ip(&db);
        let user = crate::hue::username(&db);
        let paired = bridge_ip.is_some() && user.is_some();
        // "connected" = we can actually list lights right now.
        let connected = match (&bridge_ip, &user) {
            (Some(ip), Some(u)) => crate::hue::list_lights(ip, u).is_ok(),
            _ => false,
        };
        crate::hue::HueStatus {
            connected,
            bridge_ip,
            paired,
        }
    })
    .await
    .map_err(|e| format!("hue task: {e}"))
}

/// Best-effort local SSDP discovery of a bridge IP (no cloud). May take ~3 s;
/// the frontend calls it on a button press, not on mount.
#[tauri::command]
pub async fn hue_discover() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(crate::hue::discover_bridge)
        .await
        .map_err(|e| format!("hue task: {e}"))
}

/// Persist a manually-entered bridge IP (discovery fallback).
#[tauri::command]
pub fn hue_set_bridge_ip(db: State<'_, DbHandle>, ip: String) -> Result<(), String> {
    settings::set(&db, crate::hue::KEY_BRIDGE_IP, ip.trim()).map_err(map_err)
}

/// Pair with the bridge at `ip` (the user must have pressed the link button).
/// On success the created username is stored; the IP is stored too. Returns the
/// `hue.link_button` sentinel if the button wasn't pressed.
#[tauri::command]
pub async fn hue_pair(db: State<'_, DbHandle>, ip: String) -> Result<(), String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let ip = ip.trim().to_string();
        let user = crate::hue::pair(&ip)?;
        settings::set(&db, crate::hue::KEY_BRIDGE_IP, &ip).map_err(map_err)?;
        settings::set(&db, crate::hue::KEY_USERNAME, &user).map_err(map_err)?;
        Ok(())
    })
    .await
    .map_err(|e| format!("hue task: {e}"))?
}

/// Forget the stored bridge + username (re-pair from scratch).
#[tauri::command]
pub fn hue_forget(db: State<'_, DbHandle>) -> Result<(), String> {
    settings::set(&db, crate::hue::KEY_BRIDGE_IP, "").map_err(map_err)?;
    settings::set(&db, crate::hue::KEY_USERNAME, "").map_err(map_err)
}

fn hue_creds(db: &DbHandle) -> Result<(String, String), String> {
    let ip = crate::hue::bridge_ip(db).ok_or("hue.not_connected")?;
    let user = crate::hue::username(db).ok_or("hue.not_connected")?;
    Ok((ip, user))
}

/// List all lamps with their current state.
#[tauri::command]
pub async fn hue_list_lights(db: State<'_, DbHandle>) -> Result<Vec<crate::hue::HueLight>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (ip, user) = hue_creds(&db)?;
        crate::hue::list_lights(&ip, &user)
    })
    .await
    .map_err(|e| format!("hue task: {e}"))?
}

/// Set a single lamp: on/off, optional brightness %, optional hex colour.
#[tauri::command]
pub async fn hue_set_light(
    db: State<'_, DbHandle>,
    id: String,
    on: bool,
    brightness: Option<u8>,
    hex: Option<String>,
) -> Result<(), String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (ip, user) = hue_creds(&db)?;
        crate::hue::set_light(&ip, &user, &id, on, brightness, hex.as_deref())
    })
    .await
    .map_err(|e| format!("hue task: {e}"))?
}

/// Set **all** lamps at once (group 0): on/off, optional brightness %, colour.
#[tauri::command]
pub async fn hue_set_all(
    db: State<'_, DbHandle>,
    on: bool,
    brightness: Option<u8>,
    hex: Option<String>,
) -> Result<(), String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (ip, user) = hue_creds(&db)?;
        crate::hue::set_all(&ip, &user, on, brightness, hex.as_deref())
    })
    .await
    .map_err(|e| format!("hue task: {e}"))?
}

// ── Weather (`weather` command, v0.97.0) ────────────────────────────────────

/// Fetch current conditions + a 5-day forecast for the given city, or — when
/// `city` is `None`/empty — for the caller's IP-geolocated location. Two OWM
/// HTTP round-trips (+ an IP-geolocate without a city) at a 6 s timeout each —
/// `async` + `spawn_blocking`, because as a sync command this ran on the MAIN
/// thread and an unreachable network froze the entire app for up to ~12 s.
/// `Err(weather::ERR_NO_KEY)` when unconfigured.
#[tauri::command]
pub async fn weather_fetch(
    db: State<'_, DbHandle>,
    city: Option<String>,
) -> Result<crate::weather::WeatherReport, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::weather::fetch(&db, city))
        .await
        .map_err(|e| format!("weather task: {e}"))?
}

/// The weather config for the settings UI (whether a key is stored + units).
/// The API key itself never crosses IPC.
#[tauri::command]
pub fn get_weather_config(db: State<'_, DbHandle>) -> crate::weather::WeatherConfig {
    crate::weather::config(&db)
}

/// Persist the OpenWeather API key (trimmed; empty clears it) + units.
#[tauri::command]
pub fn set_weather_config(
    db: State<'_, DbHandle>,
    api_key: Option<String>,
    units: Option<String>,
) -> Result<(), String> {
    if let Some(k) = api_key {
        crate::weather::set_api_key(&db, &k)?;
    }
    if let Some(u) = units {
        crate::weather::set_units(&db, &u)?;
    }
    Ok(())
}

// ── Token usage (`tokens` command, v0.101.0) ────────────────────────────────

/// Fetch Claude Code usage from the local Token Tracker (`:5010`).
/// `period` is `"today"` | `"7d"` | `"30d"` | `"all"` (default `"today"`).
/// `include_sessions` (default false) loads the heavy sessions list — only
/// needed for the Sessions sub-tab.
/// `Err(token_usage::ERR_UNREACHABLE)` when nothing is listening.
#[tauri::command]
pub async fn token_usage_fetch(
    period: Option<String>,
    include_sessions: Option<bool>,
) -> Result<crate::token_usage::Snapshot, String> {
    let p = match period.as_deref().unwrap_or("today") {
        "today" => crate::token_usage::Period::Today,
        "7d" => crate::token_usage::Period::Days7,
        "all" => crate::token_usage::Period::All,
        _ => crate::token_usage::Period::Days30,
    };
    // async + spawn_blocking — the tracker joins a thread::scope of HTTP
    // requests (4 s timeout each; the 30d sessions payload is multi-second),
    // which as a sync command blocked the main thread for the whole join.
    tauri::async_runtime::spawn_blocking(move || {
        crate::token_usage::fetch_default(p, include_sessions.unwrap_or(false))
    })
    .await
    .map_err(|e| format!("token-usage task: {e}"))?
}

// ── Claude subscription limits (`limits` / `quota`) ─────────────────────────

/// Current Claude usage limits. Hits the network only when the cache is due
/// (poll interval) and no 429 backoff runs; otherwise returns the cache.
/// async + spawn_blocking: reads the keychain via a subprocess and does HTTPS.
#[tauri::command]
pub async fn claude_limits_status(
    db: State<'_, DbHandle>,
    force: Option<bool>,
) -> Result<crate::claude_limits::LimitsStatus, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::claude_limits::status(&db, force.unwrap_or(false))
    })
    .await
    .map_err(|e| format!("limits task: {e}"))
}

/// Set the poll interval in minutes (clamped to 2..=60); returns the applied value.
#[tauri::command]
pub fn set_claude_limits_poll(db: State<'_, DbHandle>, minutes: u32) -> Result<u32, String> {
    crate::claude_limits::set_poll_minutes(&db, minutes).map_err(|e| e.to_string())
}

/// Ids of limits whose window chart is open (v0.196.0).
#[tauri::command]
pub fn get_limits_forecast_open(db: State<'_, DbHandle>) -> Vec<String> {
    crate::claude_limits::forecast_open(&db)
}

#[tauri::command]
pub fn set_limits_forecast_open(db: State<'_, DbHandle>, ids: Vec<String>) -> Result<(), String> {
    crate::claude_limits::set_forecast_open(&db, &ids).map_err(|e| e.to_string())
}

// ── Retro overlay `8bit` / `16bit` — settings + presets (phase 1) ──────────

/// All bundled palettes (8-bit fixed lists and 16-bit channel depths).
#[tauri::command]
pub fn retro_palettes() -> Vec<crate::retro::Palette> {
    crate::retro::palettes().to_vec()
}

#[tauri::command]
pub fn retro_get_config(db: State<'_, DbHandle>) -> crate::retro::config::RetroConfig {
    crate::retro::config::load(&db)
}

/// Save (clamped per mode), push to a running overlay / the preview, and
/// return what was stored.
#[tauri::command]
pub fn retro_set_config(
    db: State<'_, DbHandle>,
    config: crate::retro::config::RetroConfig,
) -> Result<crate::retro::config::RetroConfig, String> {
    let saved = crate::retro::config::save(&db, &config).map_err(|e| e.to_string())?;
    crate::retro::control::apply(&saved);
    Ok(saved)
}

/// Reset the ACTIVE mode to its defaults.
#[tauri::command]
pub fn retro_reset(db: State<'_, DbHandle>) -> Result<crate::retro::config::RetroConfig, String> {
    let mut c = crate::retro::config::load(&db);
    c.reset_active();
    let saved = crate::retro::config::save(&db, &c).map_err(|e| e.to_string())?;
    crate::retro::control::apply(&saved);
    Ok(saved)
}

/// Built-in presets first, then the user's.
#[tauri::command]
pub fn retro_presets(db: State<'_, DbHandle>) -> Vec<crate::retro::config::Preset> {
    crate::retro::config::all_presets(&db)
}

/// Save the active mode's current settings under `name`.
#[tauri::command]
pub fn retro_preset_save(
    db: State<'_, DbHandle>,
    name: String,
) -> Result<Vec<crate::retro::config::Preset>, String> {
    use crate::retro::config as rc;
    let cfg = rc::load(&db);
    let mut user = rc::user_presets(&db);
    rc::upsert_preset(
        &mut user,
        rc::Preset { name, mode: cfg.mode, settings: cfg.active().clone(), builtin: false },
    )?;
    rc::save_user_presets(&db, &user).map_err(|e| e.to_string())?;
    Ok(rc::all_presets(&db))
}

#[tauri::command]
pub fn retro_preset_delete(
    db: State<'_, DbHandle>,
    name: String,
) -> Result<Vec<crate::retro::config::Preset>, String> {
    use crate::retro::config as rc;
    let mut user = rc::user_presets(&db);
    rc::remove_preset(&mut user, &name)?;
    rc::save_user_presets(&db, &user).map_err(|e| e.to_string())?;
    Ok(rc::all_presets(&db))
}

/// Load a preset into the config (switches the mode) and save it.
#[tauri::command]
pub fn retro_preset_apply(
    db: State<'_, DbHandle>,
    name: String,
) -> Result<crate::retro::config::RetroConfig, String> {
    use crate::retro::config as rc;
    let all = rc::all_presets(&db);
    let p = rc::find_preset(&all, &name).ok_or_else(|| format!("Kein Preset „{}“.", name.trim()))?;
    let mut c = rc::load(&db);
    c.apply_preset(p);
    let saved = rc::save(&db, &c).map_err(|e| e.to_string())?;
    crate::retro::control::apply(&saved);
    Ok(saved)
}

/// Select a palette (the mode follows), save, apply.
#[tauri::command]
pub fn retro_select_palette(
    db: State<'_, DbHandle>,
    id: String,
) -> Result<crate::retro::config::RetroConfig, String> {
    use crate::retro::config as rc;
    let mut c = rc::load(&db);
    c.select_palette(&id)?;
    let saved = rc::save(&db, &c).map_err(|e| e.to_string())?;
    crate::retro::control::apply(&saved);
    Ok(saved)
}

/// Running state, platform support, permissions.
#[tauri::command]
pub fn retro_status() -> crate::retro::control::RetroStatus {
    crate::retro::control::status()
}

/// `on` / `off` / `toggle`. Returns immediately; the overlay comes up on a
/// worker thread and announces itself via `retro-state-changed`.
#[tauri::command]
pub fn retro_run(app: AppHandle, action: String) -> Result<(), String> {
    use crate::retro::control as c;
    match action.as_str() {
        "on" => {
            if !c::is_running() {
                c::start_async(&app)
            }
        }
        "off" => c::stop_async(&app),
        "toggle" => c::toggle_async(&app),
        other => return Err(format!("unbekannte Aktion {other}")),
    }
    Ok(())
}

#[tauri::command]
pub fn retro_toggle_focus(app: AppHandle) -> Option<bool> {
    crate::retro::control::toggle_focus(&app)
}

#[tauri::command]
pub fn retro_toggle_lens(app: AppHandle) -> Option<bool> {
    crate::retro::control::toggle_lens(&app)
}

/// Start the panel's live preview (≤ 10 fps, `retro-preview-frame` events).
#[tauri::command]
pub async fn retro_preview_start(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::retro::control::preview_start(&app))
        .await
        .map_err(|e| format!("preview task: {e}"))?
}

#[tauri::command]
pub async fn retro_preview_stop() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(crate::retro::control::preview_stop)
        .await
        .map_err(|e| format!("preview task: {e}"))
}

/// Open the system settings pane for a missing permission.
#[tauri::command]
pub fn retro_open_permission(kind: String) -> Result<(), String> {
    match kind.as_str() {
        "screen" => crate::screen_recording::open_screen_recording_settings().map_err(|e| e.to_string()),
        _ => {
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("/usr/bin/open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
            #[cfg(not(target_os = "macos"))]
            Ok(())
        }
    }
}

// ── Clipboard-history cap (configurable, v0.98.0) ───────────────────────────

/// The current clipboard-history cap + its valid bounds (for the settings UI).
#[derive(serde::Serialize)]
pub struct HistoryLimit {
    pub max: i64,
    pub min: i64,
    pub ceiling: i64,
}

#[tauri::command]
pub fn get_history_max(db: State<'_, DbHandle>) -> HistoryLimit {
    HistoryLimit {
        max: crate::db::max_entries(&db),
        min: crate::db::MIN_HISTORY_ENTRIES,
        ceiling: crate::db::MAX_HISTORY_ENTRIES,
    }
}

/// Size / dead-space readout for Settings → Clipboard history (cheap PRAGMAs).
#[tauri::command]
pub async fn db_space(db: State<'_, DbHandle>) -> Result<crate::db::DbSpace, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::db::space(&db).map_err(map_err))
        .await
        .map_err(map_err)?
}

/// Full compaction on demand (PERFORMANCE-PLAN A1). `async` + `spawn_blocking`:
/// VACUUM on a 300 MB file holds the DB mutex for seconds — never on the main
/// thread. Returns the space after.
#[tauri::command]
pub async fn db_compact(app: AppHandle) -> Result<crate::db::DbSpace, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<DbHandle>();
        let before = crate::db::space(&db).map_err(map_err)?;
        let after = crate::db::compact(&db).map_err(map_err)?;
        tracing::info!(
            "db: compacted {:.1} MB → {:.1} MB (freelist {} → {} pages)",
            before.bytes as f64 / 1_048_576.0,
            after.bytes as f64 / 1_048_576.0,
            before.freelist_pages,
            after.freelist_pages
        );
        Ok(after)
    })
    .await
    .map_err(|e| format!("compact task: {e}"))?
}

/// Set the cap (clamped) and prune immediately. Returns the stored value and
/// emits `clipboard-changed` so the list reflects any pruning right away.
#[tauri::command]
pub async fn set_history_max(app: AppHandle, db: State<'_, DbHandle>, max: i64) -> Result<i64, String> {
    let db = db.inner().clone();
    let stored = tauri::async_runtime::spawn_blocking(move || {
        crate::db::set_max_entries(&db, max).map_err(map_err)
    })
    .await
    .map_err(map_err)??;
    let _ = app.emit("clipboard-changed", ());
    Ok(stored)
}

// ── record (stage 1): picker, session, projects ─────────────────────────────

/// Path of the `ir-record` command line inside the bundle (next to the app
/// binary); `None` in a dev build, where the helper isn't there.
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn record_cli_path() -> Option<String> {
    let p = std::env::current_exe().ok()?.parent()?.join("ir-record");
    p.is_file().then(|| p.to_string_lossy().into_owned())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn record_status(state: State<'_, crate::record::session::RecordState>) -> crate::record::RecordStatus {
    state.status()
}

/// Show the recording HUD (built on a worker thread; the popup is hidden first).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_open_hud(app: AppHandle) -> Result<(), String> {
    crate::record::session::open_hud(&app)
}

/// Teleprompter notes window (built on a worker thread).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_open_notes(app: AppHandle) -> Result<(), String> {
    crate::record::session::open_notes(&app);
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_close_notes(app: AppHandle) -> Result<(), String> {
    crate::record::session::close_notes(&app);
    Ok(())
}

#[cfg(target_os = "macos")]
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct RecordNotes {
    pub text: String,
    pub font: u32,
    pub speed: u32,
}

/// Notes text + font size + scroll speed (settings `record.notes*`).
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn get_record_notes(db: State<'_, DbHandle>) -> RecordNotes {
    let get = |k: &str| crate::settings::get(&db, k).ok().flatten();
    let num = |k: &str, d: u32| get(k).and_then(|v| v.trim().parse().ok()).unwrap_or(d);
    RecordNotes {
        text: get("record.notes").unwrap_or_default(),
        font: num("record.notes_font", 28).clamp(12, 96),
        speed: num("record.notes_scroll_speed", 0).min(100),
    }
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn set_record_notes(db: State<'_, DbHandle>, notes: RecordNotes) -> Result<(), String> {
    crate::settings::set(&db, "record.notes", &notes.text).map_err(map_err)?;
    crate::settings::set(&db, "record.notes_font", &notes.font.clamp(12, 96).to_string()).map_err(map_err)?;
    crate::settings::set(&db, "record.notes_scroll_speed", &notes.speed.min(100).to_string()).map_err(map_err)?;
    Ok(())
}

/// Present Apple's content-sharing picker; the answer arrives as
/// `record-source-picked` / `record-pick-cancelled`.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_pick_source(app: AppHandle, kind: crate::record::project::SourceKind) -> Result<(), String> {
    crate::record::session::pick_source(&app, kind)
}

/// Free-area source: shows the drag overlay on the display under the cursor.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_pick_region(app: AppHandle) -> Result<(), String> {
    crate::record::session::pick_region(&app)
}

/// The region overlay confirmed an area (window-local points).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_region_chosen(app: AppHandle, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    // Building the display filter waits on ScreenCaptureKit (up to 5 s).
    tauri::async_runtime::spawn_blocking(move || crate::record::session::region_chosen(&app, (x, y, w, h)))
        .await
        .map_err(|e| format!("record task: {e}"))?
}

/// The region overlay was dismissed.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_region_cancel(app: AppHandle) -> Result<(), String> {
    crate::record::session::region_cancelled(&app);
    Ok(())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_start(
    app: AppHandle,
    opts: crate::record::StartOptions,
) -> Result<crate::record::RecordStatus, String> {
    tauri::async_runtime::spawn_blocking(move || crate::record::session::start(&app, opts))
        .await
        .map_err(|e| format!("record task: {e}"))?
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_pause(app: AppHandle) -> Result<crate::record::RecordStatus, String> {
    crate::record::session::pause(&app)
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_resume(app: AppHandle) -> Result<crate::record::RecordStatus, String> {
    crate::record::session::resume(&app)
}

/// Finish the take; returns the project folder.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_stop(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::record::session::stop(&app))
        .await
        .map_err(|e| format!("record task: {e}"))?
}

/// Abort the take and move its folder to the Trash.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_cancel(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::record::session::cancel(&app))
        .await
        .map_err(|e| format!("record task: {e}"))?
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_list_projects(
    db: State<'_, DbHandle>,
    state: State<'_, crate::record::session::RecordState>,
) -> Result<Vec<crate::record::session::ProjectListItem>, String> {
    let root = crate::record::RecordConfig::load(&db).root();
    let active = state.active_dir();
    #[cfg(target_arch = "aarch64")]
    let edited = crate::record::editor_ipc::open_dir();
    #[cfg(not(target_arch = "aarch64"))]
    let edited: Option<std::path::PathBuf> = None;
    tauri::async_runtime::spawn_blocking(move || {
        crate::record::session::list_items(&root, active.as_deref(), edited.as_deref())
    })
        .await
        .map_err(|e| format!("record task: {e}"))
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_reveal_project(app: AppHandle, dir: String) -> Result<(), String> {
    crate::record::session::reveal_project(&app, std::path::Path::new(&dir))
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_delete_project(app: AppHandle, dir: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::record::session::delete_project(&app, std::path::Path::new(&dir))
    })
    .await
    .map_err(|e| format!("record task: {e}"))?
}

/// Renames a project (title only); returns the stored title.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_rename_project(app: AppHandle, dir: String, title: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::record::session::rename_project(&app, std::path::Path::new(&dir), &title)
    })
    .await
    .map_err(|e| format!("record task: {e}"))?
}

/// "Open project…": a native folder picker starting in the recordings folder. Any folder may
/// be picked (a project moved elsewhere); it must hold a `project.json`. Returns the
/// canonical folder, or null when the picker was cancelled.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn record_open_dialog(
    app: AppHandle,
    db: State<'_, DbHandle>,
    ui: State<'_, UiState>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let root = crate::record::RecordConfig::load(&db).root();
    // The picker takes focus: the popup must not hide under it (it would unmount the panel).
    ui.suppress_hide.store(true, Ordering::Relaxed);
    let picked = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let mut b = app.dialog().file().set_title(crate::i18n::t("rec4.projects.open_title"));
            if root.is_dir() {
                b = b.set_directory(&root);
            }
            b.blocking_pick_folder()
        })
        .await
    };
    ui.suppress_hide.store(false, Ordering::Relaxed);
    let Some(picked) = picked.map_err(|e| format!("record task: {e}"))? else { return Ok(None) };
    let path = picked.into_path().map_err(|_| crate::record::editor_ipc::ERR_NOT_PROJECT.to_string())?;
    crate::record::editor_ipc::open_target(&path)
        .map(|p| Some(p.to_string_lossy().into_owned()))
        .map_err(str::to_string)
}

// ── record (stage 2): editor + render helper ────────────────────────────────
// All async: everything here may wait on the helper (or build a window on the main
// thread), so the blocking part always runs in `spawn_blocking`.

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
async fn editor_blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| format!("editor task: {e}"))?
}

/// Open a project in the editor window (window + render helper + preview).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_open(
    app: AppHandle,
    dir: String,
    from_editor: Option<bool>,
) -> Result<crate::record::editor_ipc::EditorInit, String> {
    editor_blocking(move || {
        // A running export would be killed by the open: refuse before the popup closes, so
        // the record panel can show why. A folder that is no project is refused here too.
        crate::record::editor_ipc::open_allowed()?;
        crate::record::editor_ipc::open_target(std::path::Path::new(&dir)).map_err(str::to_string)?;
        // Opened from the `record` panel: close the popup FIRST and let its `app.hide()`
        // (which deactivates the app) settle, so the editor's `set_focus` comes after it and
        // keeps focus. The window itself survives the hide either way (`setCanHide: NO`).
        // From the editor's own project list (⌘O) there is no popup to close.
        if from_editor != Some(true) {
            crate::hotkey::hide_popup(&app);
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        crate::record::editor_ipc::open_editor(&app, std::path::PathBuf::from(dir))
    })
    .await
}

/// The open session (for the editor window when it mounts), or null.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_current() -> Result<Option<crate::record::editor_ipc::EditorInit>, String> {
    editor_blocking(|| Ok(crate::record::editor_ipc::current())).await
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_update(
    app: AppHandle,
    session_id: u64,
    doc: crate::record::editor::EditDoc,
) -> Result<crate::record::editor::EditorView, String> {
    editor_blocking(move || crate::record::editor_ipc::update(&app, session_id, doc)).await
}

/// Whether the open editor's render helper can run the camera background segmentation (it
/// reported a model in `Ready`). `false` without a session or helper.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_segmentation_available() -> Result<bool, String> {
    editor_blocking(|| Ok(crate::record::editor_ipc::segmentation_available())).await
}

/// Appends the auto-zoom planner's zooms to the open document; the editor records the
/// returned document as one undo step. Without pointer data the view comes back unchanged.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_auto_zoom(app: AppHandle, session_id: u64) -> Result<crate::record::editor::EditorView, String> {
    editor_blocking(move || crate::record::editor_ipc::auto_zoom(&app, session_id)).await
}

/// Switches to, adds or removes one of the open project's formats (`op`: switch, add, remove).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_variant(
    app: AppHandle,
    session_id: u64,
    op: String,
    aspect: crate::record::editor::Aspect,
) -> Result<crate::record::editor::EditorView, String> {
    editor_blocking(move || crate::record::editor_ipc::variant(&app, session_id, &op, aspect)).await
}

/// Makes the noise-suppressed microphone files the open document asks for; returns the view.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_denoise(session_id: u64) -> Result<crate::record::editor::EditorView, String> {
    editor_blocking(move || crate::record::editor_ipc::denoise(session_id)).await
}

/// Pauses and filler words of the open project that could be cut (nothing is changed).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_autocut_suggest(
    session_id: u64,
    opts: Option<crate::record::autocut::AutocutOpts>,
) -> Result<crate::record::editor_ipc::AutocutResult, String> {
    editor_blocking(move || crate::record::editor_ipc::autocut_suggest(session_id, opts.unwrap_or_default())).await
}

/// Transcribes every recording the open project's clips play (model from the `meeting`
/// settings) and returns the word transcripts; the UI merges them into its latest document
/// and records one undo step via `editor_update`. Progress: `record-editor-transcribe`.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_transcribe(
    app: AppHandle,
    session_id: u64,
    lang: transcribe_protocol::Lang,
) -> Result<crate::record::editor_ipc::TranscribeResult, String> {
    editor_blocking(move || crate::record::editor_ipc::transcribe_project(&app, session_id, lang)).await
}

/// Stops the editor's transcription; recordings already done are kept.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_transcribe_cancel() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(crate::record::editor_ipc::transcribe_cancel)
        .await
        .map_err(|e| format!("editor task: {e}"))
}

/// Moves clip `from` to position `to` with everything on it; the UI records the answer.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_move_clip(
    app: AppHandle,
    session_id: u64,
    from: usize,
    to: usize,
) -> Result<crate::record::editor::EditorView, String> {
    editor_blocking(move || crate::record::editor_ipc::move_clip(&app, session_id, from, to)).await
}

/// A copy of clip `index` right behind it; the UI records the answer.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_duplicate_clip(
    app: AppHandle,
    session_id: u64,
    index: usize,
) -> Result<crate::record::editor::EditorView, String> {
    editor_blocking(move || crate::record::editor_ipc::duplicate_clip(&app, session_id, index)).await
}

/// Copies another finished project of the recordings folder into the open one and appends it
/// as a clip. Only direct children of the recordings root are accepted.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_import_take(
    app: AppHandle,
    db: State<'_, DbHandle>,
    session_id: u64,
    project_dir: String,
) -> Result<crate::record::editor::EditorView, String> {
    let root = crate::record::RecordConfig::load(&db).root();
    editor_blocking(move || {
        let src = crate::record::session::project_dir_inside_root(&root, std::path::Path::new(&project_dir))
            .map_err(|_| crate::record::session::ERR_TAKE_NOT_PROJECT.to_string())?;
        crate::record::editor_ipc::import_take(&app, session_id, &src)
    })
    .await
}

/// Records a voiceover from the playhead: the microphone into `<project>/assets/` while the
/// preview plays from `programme_ms` (started here). Level events: `record-voiceover-level`.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_voiceover_start(
    app: AppHandle,
    session_id: u64,
    programme_ms: u64,
) -> Result<crate::record::voiceover::VoiceoverState, String> {
    editor_blocking(move || crate::record::editor_ipc::voiceover_start(&app, session_id, programme_ms)).await
}

/// Ends the take and adds it as a voiceover track; the UI records the answer as one undo step.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_voiceover_stop(app: AppHandle, session_id: u64) -> Result<crate::record::editor::EditorView, String> {
    editor_blocking(move || crate::record::editor_ipc::voiceover_stop(&app, session_id)).await
}

/// Ends the take without a track and removes its file.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_voiceover_cancel(app: AppHandle, session_id: u64) -> Result<(), String> {
    editor_blocking(move || crate::record::editor_ipc::voiceover_cancel(&app, session_id)).await
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_seek(app: AppHandle, programme_ms: u64) -> Result<Option<crate::record::editor_ipc::SourcePos>, String> {
    editor_blocking(move || crate::record::editor_ipc::seek(&app, programme_ms)).await
}

/// Programme → source on the open document (no side effects; trim drags).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_to_source(programme_ms: u64) -> Result<Option<crate::record::editor_ipc::SourcePos>, String> {
    editor_blocking(move || crate::record::editor_ipc::to_source(programme_ms)).await
}

/// A track edge dragged to `programme_ms`: its new anchor, file offset and span, as Rust
/// plays it (no side effects; the UI records the patch as one undo step).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_track_edge(
    session_id: u64,
    index: usize,
    id: String,
    edge: crate::record::audio_tracks::TrackEdge,
    programme_ms: f64,
) -> Result<Option<crate::record::audio_tracks::EdgeResult>, String> {
    editor_blocking(move || crate::record::editor_ipc::track_edge(session_id, index, &id, edge, programme_ms)).await
}

/// Source → programme on the open document (no side effects).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_to_programme(clip: usize, source_ms: u64) -> Result<u64, String> {
    editor_blocking(move || crate::record::editor_ipc::to_programme(clip, source_ms)).await
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_play(app: AppHandle, playing: bool) -> Result<crate::record::editor_ipc::PlaybackState, String> {
    editor_blocking(move || crate::record::editor_ipc::play(&app, playing)).await
}

/// Playhead + transport state (advances the clock; never starts a helper).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_position() -> Result<Option<crate::record::editor_ipc::PlaybackState>, String> {
    // Off the async runtime: the tick may write to a full helper stdin.
    editor_blocking(|| Ok(crate::record::editor_ipc::position())).await
}

/// Raw bytes: `gen u64 LE`, `w u32 LE`, `h u32 LE`, RGBA — empty when nothing is newer.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_frame(since_gen: u64) -> Result<tauri::ipc::Response, String> {
    let bytes = editor_blocking(move || Ok(crate::record::editor_ipc::frame(since_gen))).await?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_resize(app: AppHandle, w: u32, h: u32) -> Result<(), String> {
    editor_blocking(move || crate::record::editor_ipc::resize(&app, w, h)).await
}

/// `count` evenly spaced thumbnails as `data:image/jpeg;base64,…` URLs.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_thumbs(app: AppHandle, count: u32) -> Result<Vec<String>, String> {
    editor_blocking(move || crate::record::editor_ipc::thumbs(&app, count)).await
}

/// The inspector's wallpapers, pointer themes and whether the take has pointer data.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_assets(app: AppHandle) -> Result<crate::record::editor_ipc::EditorAssets, String> {
    editor_blocking(move || crate::record::editor_ipc::assets(&app)).await
}

/// Copies a picked image (`kind` "image"), pointer ("cursor") or music file ("audio") into
/// the open project's `assets/`; returns the file name the document refers to (music: and
/// its length, read through the render helper).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_import_asset(
    app: AppHandle,
    session_id: u64,
    src: String,
    kind: crate::record::editor_ipc::AssetKind,
) -> Result<crate::record::editor_ipc::ImportedAsset, String> {
    editor_blocking(move || crate::record::editor_ipc::import_asset(&app, session_id, std::path::Path::new(&src), kind)).await
}

// ── record (stage 4): style presets ──────────────────────────────────────

/// The presets folder's files and the one new projects start with. A default whose file is
/// gone is cleared here; a broken one is still reported, so the menu can clear it.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordPresetsList {
    pub presets: Vec<crate::record::presets::PresetEntry>,
    pub default_file: Option<String>,
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn record_presets_list(db: State<'_, DbHandle>) -> Result<RecordPresetsList, String> {
    let db = db.inner().clone();
    editor_blocking(move || {
        let root = crate::record::RecordConfig::load(&db).root();
        let presets = crate::record::presets::list_presets(&root);
        let stored = crate::record::session::load_default_preset(&db);
        let default_file = stored.as_deref().and_then(|f| crate::record::presets::match_file(&presets, f)).map(|p| p.file.clone());
        if stored.is_some() && default_file.is_none() {
            let _ = crate::record::session::save_default_preset(&db, None);
        }
        Ok(RecordPresetsList { presets, default_file })
    })
    .await
}

/// Whether the stored default names `file` (without case, as the disk compares names).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn is_default_preset(db: &DbHandle, file: &str) -> bool {
    crate::record::session::load_default_preset(db).is_some_and(|d| d.to_lowercase() == file.to_lowercase())
}

/// Saves the open document's look (background, frame, pointer, aspect) as a preset.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn record_preset_save(
    db: State<'_, DbHandle>,
    session_id: u64,
    name: String,
) -> Result<crate::record::presets::PresetEntry, String> {
    let root = crate::record::RecordConfig::load(&db).root();
    editor_blocking(move || crate::record::editor_ipc::preset_save(session_id, &root, &name)).await
}

/// Applies a preset to the open document; the editor records the answer as one undo step.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn record_preset_apply(
    app: AppHandle,
    db: State<'_, DbHandle>,
    session_id: u64,
    file: String,
) -> Result<crate::record::editor::EditorView, String> {
    let root = crate::record::RecordConfig::load(&db).root();
    editor_blocking(move || crate::record::editor_ipc::preset_apply(&app, session_id, &root, &file)).await
}

/// Renames a preset; a renamed default stays the default.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn record_preset_rename(
    db: State<'_, DbHandle>,
    file: String,
    name: String,
) -> Result<crate::record::presets::PresetEntry, String> {
    let db = db.inner().clone();
    editor_blocking(move || {
        let root = crate::record::RecordConfig::load(&db).root();
        let was_default = is_default_preset(&db, &file);
        let entry = crate::record::presets::rename_preset(&root, &file, &name)?;
        if was_default {
            crate::record::session::save_default_preset(&db, Some(&entry.file)).map_err(|e| e.to_string())?;
        }
        Ok(entry)
    })
    .await
}

/// Deletes a preset file; a deleted default is no longer the default.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn record_preset_delete(db: State<'_, DbHandle>, file: String) -> Result<(), String> {
    let db = db.inner().clone();
    editor_blocking(move || {
        let root = crate::record::RecordConfig::load(&db).root();
        crate::record::presets::delete_preset(&root, &file)?;
        if is_default_preset(&db, &file) {
            crate::record::session::save_default_preset(&db, None).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
}

/// The preset new projects start with (`null` = the standard look). Only a readable preset
/// can be the default.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn record_preset_set_default(db: State<'_, DbHandle>, file: Option<String>) -> Result<(), String> {
    let db = db.inner().clone();
    editor_blocking(move || {
        if let Some(f) = &file {
            let root = crate::record::RecordConfig::load(&db).root();
            crate::record::presets::read_preset(&root, f)?;
        }
        crate::record::session::save_default_preset(&db, file.as_deref()).map_err(|e| e.to_string())
    })
    .await
}

/// Shows the presets folder in the Finder (created when missing, so there is something to show).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn record_presets_reveal(db: State<'_, DbHandle>) -> Result<(), String> {
    let root = crate::record::RecordConfig::load(&db).root();
    editor_blocking(move || {
        let dir = crate::record::presets::presets_dir(&root);
        std::fs::create_dir_all(&dir).map_err(|_| crate::record::presets::ERR_WRITE.to_string())?;
        reveal_in_file_manager(&dir);
        Ok(())
    })
    .await
}

/// Start an export into ~/Downloads; returns the target path. Progress and the outcome
/// arrive as `record-export-progress` / `record-export-done` / `record-export-failed`.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_export(app: AppHandle, opts: crate::record::editor_ipc::ExportOptions) -> Result<String, String> {
    editor_blocking(move || crate::record::editor_ipc::export(&app, opts)).await
}

/// What an export with `opts` would produce (size, codec, bitrate, warnings).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_export_info(
    opts: crate::record::editor_ipc::ExportOptions,
) -> Result<crate::record::editor_ipc::ExportInfo, String> {
    editor_blocking(move || crate::record::editor_ipc::export_info(opts)).await
}

/// Saves the frame at `programme_ms` as a cover image into Downloads; returns its path.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_export_cover(
    app: AppHandle,
    opts: crate::record::editor_ipc::ExportOptions,
    programme_ms: u64,
) -> Result<String, String> {
    editor_blocking(move || crate::record::editor_ipc::export_cover(&app, opts, programme_ms)).await
}

/// The platform presets of the export dialog.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub fn editor_platform_presets() -> Vec<crate::record::platform::PlatformSpec> {
    crate::record::platform::platform_presets().to_vec()
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_cancel_export() -> Result<(), String> {
    editor_blocking(crate::record::editor_ipc::cancel_export).await
}

/// Start a new render helper after `record-editor-fatal` and re-open the preview.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_restart(app: AppHandle) -> Result<crate::record::editor_ipc::PlaybackState, String> {
    editor_blocking(move || crate::record::editor_ipc::restart(&app)).await
}

/// Save, stop the helper (≤ 2 s, then killed) and close the editor window.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tauri::command]
pub async fn editor_close(app: AppHandle) -> Result<(), String> {
    editor_blocking(move || {
        crate::record::editor_ipc::close(&app, true, None);
        Ok(())
    })
    .await
}

/// Microphones for the record HUD/settings (`id` is what `record.mic_device` stores).
#[tauri::command]
pub async fn record_mic_devices() -> Result<Vec<crate::mic_capture::MicDevice>, String> {
    tauri::async_runtime::spawn_blocking(crate::mic_capture::inputs).await.map_err(|e| format!("record task: {e}"))
}

/// Starts (or keeps) the HUD's microphone level meter on `device` (empty = default input).
#[tauri::command]
pub async fn record_mic_meter_start(device: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::record::mic_meter::start(&device))
        .await
        .map_err(|e| format!("record task: {e}"))
}

#[tauri::command]
pub async fn record_mic_meter_stop() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(crate::record::mic_meter::stop).await.map_err(|e| format!("record task: {e}"))
}

/// The meter's newest level (`null` when no meter runs). Polling keeps the meter alive.
#[tauri::command]
pub fn record_mic_level() -> Option<crate::record::mic_meter::MicLevel> {
    crate::record::mic_meter::level()
}

/// Starts (or keeps) the HUD's live camera picture. Needs granted camera permission.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_camera_preview_start(device: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let list = crate::record::camera::devices();
        let dev = crate::record::camera::pick_device(&list, &device).ok_or_else(|| crate::i18n::t("rec5.camera_no_device"))?;
        crate::record::camera_preview::start(&dev.id)
    })
    .await
    .map_err(|e| format!("record task: {e}"))?
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_camera_preview_stop() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(crate::record::camera_preview::stop).await.map_err(|e| format!("record task: {e}"))
}

/// The newest preview frame: 8 bytes generation (LE) + JPEG, empty when nothing newer than
/// `since`. Polling keeps the preview alive.
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn record_camera_preview_frame(since: u64) -> tauri::ipc::Response {
    tauri::ipc::Response::new(crate::record::camera_preview::frame(since))
}

/// Video capture devices for the record HUD/settings (AVFoundation can take a moment).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_camera_devices() -> Result<Vec<crate::record::camera::CameraDevice>, String> {
    tauri::async_runtime::spawn_blocking(crate::record::camera::devices)
        .await
        .map_err(|e| format!("record task: {e}"))
}

/// The camera permission as it stands (never asks).
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn record_camera_auth() -> crate::record::camera::CameraAuth {
    crate::record::camera::authorization()
}

/// Shows the system camera dialog when the permission is undecided and waits for the answer.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_camera_request() -> Result<crate::record::camera::CameraAuth, String> {
    tauri::async_runtime::spawn_blocking(crate::record::camera::request_access)
        .await
        .map_err(|e| format!("record task: {e}"))
}

/// System Settings → Privacy & Security → Camera.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn record_open_camera_settings() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Camera")
            .status()
            .map(|_| ())
            .map_err(map_err)
    })
    .await
    .map_err(|e| format!("record task: {e}"))?
}

/// The stored config; an empty project folder comes back resolved.
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn get_record_config(db: State<'_, DbHandle>) -> crate::record::RecordConfig {
    let mut c = crate::record::RecordConfig::load(&db);
    if c.project_dir.is_empty() {
        c.project_dir = c.root().to_string_lossy().into_owned();
    }
    c
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn set_record_config(
    db: State<'_, DbHandle>,
    config: crate::record::RecordConfig,
) -> Result<crate::record::RecordConfig, String> {
    config.save(&db).map_err(map_err)?;
    Ok(get_record_config(db))
}

/// The record editor's key map: the stored deviations from the defaults (`{}` = all defaults).
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn get_record_shortcuts(db: State<'_, DbHandle>) -> serde_json::Value {
    crate::record::session::load_shortcuts(&db)
}

/// Stores the deviations and tells every window (the editor and Settings show the same map).
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn set_record_shortcuts(
    app: AppHandle,
    db: State<'_, DbHandle>,
    shortcuts: serde_json::Value,
) -> Result<serde_json::Value, String> {
    crate::record::session::save_shortcuts(&db, &shortcuts).map_err(map_err)?;
    let stored = crate::record::session::load_shortcuts(&db);
    let _ = app.emit("record-shortcuts-changed", &stored);
    Ok(stored)
}

/// Reveal a file in Finder (macOS) / Explorer (Windows) with it selected.
pub(crate) fn reveal_in_file_manager(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .spawn();
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let arg = format!("/select,\"{}\"", path.display());
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(arg)
            .spawn();
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = path;
    }
}

// ── Audio swap (replace / overlay a video's audio) ───────────────────────────

/// Window label for the audio-swap overlay.
pub const AUDIO_SWAP_LABEL: &str = "audio-swap";

/// Holds the Finder-selected video for the audio-swap overlay to pick up on
/// open (the hotkey reads the selection on a worker thread, then opens the UI).
#[derive(Default)]
pub struct AudioSwapState {
    pub video: parking_lot::Mutex<Option<std::path::PathBuf>>,
}

/// Build the audio-swap overlay window (centered, decorated). Must run on the
/// main thread (dispatched via `run_on_main_thread` from the hotkey worker).
pub fn build_audio_swap_overlay(app: &AppHandle) -> Result<(), String> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    if let Some(existing) = app.get_webview_window(AUDIO_SWAP_LABEL) {
        let _ = existing.set_focus();
        return Ok(());
    }
    let win =
        WebviewWindowBuilder::new(app, AUDIO_SWAP_LABEL, WebviewUrl::App("index.html".into()))
            .title("Replace / overlay audio")
            .inner_size(560.0, 660.0)
            .min_inner_size(460.0, 540.0)
            .resizable(true)
            .always_on_top(true)
            .center()
            .visible(true)
            .build()
            .map_err(|e| format!("build audio-swap overlay: {e}"))?;
    let _ = win.set_focus();
    Ok(())
}

#[tauri::command]
pub fn open_audio_swap_overlay(app: AppHandle) -> Result<(), String> {
    build_audio_swap_overlay(&app)
}

/// The Finder-selected video path (if any) the overlay should preload.
#[tauri::command]
pub fn audio_swap_get_selected_video(state: State<'_, AudioSwapState>) -> Option<String> {
    state
        .video
        .lock()
        .clone()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Media duration in seconds (video or audio), for the overlay's timeline.
#[tauri::command]
pub async fn audio_swap_probe(path: String) -> Option<f64> {
    // ffprobe spawn — off the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        crate::audio_swap::probe_duration(std::path::Path::new(&path))
    })
    .await
    .ok()
    .flatten()
}

/// Whether `yt-dlp` is installed (gates the YouTube field in the overlay).
#[tauri::command]
pub fn audio_swap_ytdlp_available() -> bool {
    crate::audio_swap::yt_dlp_path().is_some()
}

/// Download a URL's audio (m4a) via yt-dlp; returns the produced file path.
/// `async` → Tauri runs it off the main thread (yt-dlp can take a while).
#[tauri::command]
pub async fn audio_swap_download_youtube(url: String) -> Result<String, String> {
    let dir = dirs::cache_dir()
        .map(|d| d.join("InspectorRust").join("audioswap"))
        .ok_or("no cache dir")?;
    let p = crate::audio_swap::download_youtube_audio(&url, &dir)?;
    Ok(p.to_string_lossy().into_owned())
}

/// Mux the chosen audio into the video per `spec`; returns the output path and
/// reveals it in Finder/Explorer. `async` → runs off the main thread (ffmpeg).
#[tauri::command]
pub async fn audio_swap_apply(
    app: AppHandle,
    video: String,
    audio: String,
    spec: crate::audio_swap::SwapSpec,
) -> Result<String, String> {
    let out = crate::audio_swap::apply_swap(
        std::path::Path::new(&video),
        std::path::Path::new(&audio),
        spec,
    )?;
    reveal_in_file_manager(&out);
    let s = out.to_string_lossy().into_owned();
    let _ = app.emit("audio-swap-done", s.clone());
    Ok(s)
}

#[tauri::command]
pub fn audio_swap_cancel_overlay(app: AppHandle) {
    if let Some(w) = app.get_webview_window(AUDIO_SWAP_LABEL) {
        let _ = w.close();
    }
}

// ── Social-media download (YouTube / Instagram / TikTok / Facebook) ───────────

/// Whether yt-dlp is available (shared by the social downloader + audio-swap).
#[tauri::command]
pub fn social_ytdlp_available() -> bool {
    crate::social_dl::yt_dlp_path().is_some()
}

/// Download a social-media URL's video/audio into ~/Downloads; reveals it.
/// `async` → runs off the main thread (yt-dlp can take a while).
/// Download the small audio-only proxy for the trim preview and return its
/// path. Async + `spawn_blocking`: this is a network download.
#[tauri::command]
pub async fn social_audio_proxy(url: String) -> Result<String, String> {
    let dir = dirs::cache_dir()
        .ok_or("no cache folder")?
        .join("InspectorRust")
        .join("proxies");
    tauri::async_runtime::spawn_blocking(move || crate::social_dl::proxy_audio(&url, &dir))
        .await
        .map_err(|e| format!("proxy task: {e}"))?
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn social_download(
    app: AppHandle,
    url: String,
    mode: crate::social_dl::DlMode,
    // ⚠️ A batch must NOT reveal each file: every reveal raises Finder, which
    // steals focus — and a focus loss hides the popup, unmounting the queue
    // that is driving the batch. The link grabber passes `false` and reveals
    // once when it is done. Absent = true, so the single-link path is unchanged.
    reveal: Option<bool>,
    // Optional trim range in seconds. ⚠️ Absent = the download is byte-for-byte
    // what it was before the trim feature existed.
    section: Option<(f64, f64)>,
    // Optional file name (the ZDF page videos). Absent = yt-dlp's metadata.
    title: Option<String>,
    // Optional sub-folder of Downloads — a SoundCloud set's name, so its
    // tracks land together. Foreign text: `set_folder` makes it one safe path
    // component. Absent = Downloads itself (unchanged).
    folder: Option<String>,
) -> Result<String, String> {
    let downloads = dirs::download_dir().ok_or("no Downloads folder")?;
    let dir = match folder.as_deref() {
        Some(name) => crate::social_dl::set_folder(&downloads, name),
        None => downloads,
    };
    let out = crate::social_dl::download(&url, mode, &dir, section, title.as_deref())?;
    if reveal.unwrap_or(true) {
        reveal_in_file_manager(&out);
    }
    let s = out.to_string_lossy().into_owned();
    let _ = app.emit("social-download-done", s.clone());
    Ok(s)
}

/// Show one path in Finder/Explorer. The link grabber downloads a whole batch
/// with `reveal: false` and calls this once at the end — twelve reveals would
/// raise the file manager twelve times, and each one steals focus.
#[tauri::command]
pub fn reveal_path(path: String) {
    reveal_in_file_manager(std::path::Path::new(&path));
}

/// Title, channel, duration, thumbnail and description for one link — what
/// the preview shows BEFORE anything is downloaded.
///
/// ⚠️ Async + `spawn_blocking`: yt-dlp needs ~4 s per link (measured), and a
/// sync command would run that on the main thread. The frontend caches the
/// result per URL, debounces typing and caps how many run at once.
/// Every video embedded on a zdfheute article (yt-dlp alone finds only the
/// lead one). Empty for any other page. Async: a network fetch.
#[tauri::command]
pub async fn zdf_page_videos(url: String) -> Result<Vec<crate::social_dl::PageVideo>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::social_dl::page_videos(&url))
        .await
        .map_err(|e| format!("zdf page task: {e}"))?
}

#[tauri::command]
pub async fn social_metadata(url: String) -> Result<crate::social_dl::SocialMeta, String> {
    tauri::async_runtime::spawn_blocking(move || crate::social_dl::metadata(&url))
        .await
        .map_err(|e| format!("metadata task: {e}"))?
}

// ── benchmark / performance — CPU benchmark (v0.150.0) ──────────────────────

/// What the PREVIEW shows before anything runs: how much work, how long, on
/// how many threads, and against which yardstick.
#[derive(serde::Serialize)]
pub struct BenchPlan {
    pub workloads: Vec<String>,
    pub estimated_seconds: f64,
    pub threads: usize,
    pub baseline_machine: String,
    pub machine: crate::bench::MachineInfo,
}

#[tauri::command]
pub async fn bench_plan() -> Result<BenchPlan, String> {
    tauri::async_runtime::spawn_blocking(|| BenchPlan {
        workloads: crate::bench::WORKLOADS
            .iter()
            .map(|w| w.name.to_string())
            .collect(),
        estimated_seconds: crate::bench::estimated_seconds(),
        threads: crate::bench::thread_count(),
        baseline_machine: crate::bench::BASELINE_MACHINE.to_string(),
        machine: crate::bench::machine_info(),
    })
    .await
    .map_err(|e| e.to_string())
}

/// Run the benchmark and file the result.
///
/// ⚠️ Async + `spawn_blocking`: this saturates every core for ~9 s. A sync
/// command runs ON the main thread and would freeze the whole UI — including
/// the progress it is supposed to be reporting.
#[tauri::command]
pub async fn bench_run(app: AppHandle) -> Result<crate::bench::BenchRun, String> {
    let handle = app.clone();
    let run = tauri::async_runtime::spawn_blocking(move || {
        crate::bench::run(|done, total, name| {
            let _ = handle.emit(
                "bench-progress",
                serde_json::json!({ "done": done, "total": total, "name": name }),
            );
        })
    })
    .await
    .map_err(|e| format!("Benchmark-Task: {e}"))?;
    crate::bench::save(&run)?;
    Ok(run)
}

#[tauri::command]
pub async fn bench_history() -> Result<Vec<crate::bench::BenchRun>, String> {
    tauri::async_runtime::spawn_blocking(crate::bench::history)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn bench_delete(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::bench::delete(&id))
        .await
        .map_err(|e| e.to_string())?
}

/// Import a run another machine produced (its JSON file).
#[tauri::command]
pub async fn bench_import(path: String) -> Result<crate::bench::BenchRun, String> {
    tauri::async_runtime::spawn_blocking(move || crate::bench::import(std::path::Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
}

/// Export one run, or a comparison when several ids are given.
#[tauri::command]
pub async fn bench_export(
    app: AppHandle,
    ids: Vec<String>,
    format: String,
) -> Result<String, String> {
    let ext = match format.as_str() {
        "html" => "html",
        "pdf" => "pdf",
        other => return Err(format!("Unbekanntes Format: {other}")),
    };
    let (html, stem) = tauri::async_runtime::spawn_blocking(move || {
        let all = crate::bench::history();
        // Keep the ORDER the user picked — the first run is the reference the
        // deltas are measured against.
        let picked: Vec<_> = ids
            .iter()
            .filter_map(|id| all.iter().find(|r| &r.id == id).cloned())
            .collect();
        match picked.len() {
            0 => Err("Kein Lauf ausgewählt".to_string()),
            1 => Ok((
                crate::bench_export::build_html(&picked[0]),
                "benchmark".to_string(),
            )),
            n => Ok((
                crate::bench_export::build_compare_html(&picked),
                format!("benchmark-vergleich-{n}"),
            )),
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
    let out = dir.join(format!("{stem}.{ext}"));
    write_report(&app, html, &out)?;
    reveal_in_file_manager(&out);
    Ok(out.to_string_lossy().into_owned())
}

// ── Trim (local audio/video) ─────────────────────────────────────────────────

/// Window label for the trim overlay.
pub const TRIM_LABEL: &str = "trim-overlay";

/// Build the trim overlay window (centered). Opened by the `trim` command.
#[tauri::command]
pub fn trim_open_overlay(app: AppHandle) -> Result<(), String> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    if let Some(existing) = app.get_webview_window(TRIM_LABEL) {
        let _ = existing.set_focus();
        return Ok(());
    }
    let win = WebviewWindowBuilder::new(&app, TRIM_LABEL, WebviewUrl::App("index.html".into()))
        .title("Trim audio / video")
        .inner_size(520.0, 480.0)
        .min_inner_size(440.0, 420.0)
        .resizable(true)
        .always_on_top(true)
        .center()
        .visible(true)
        .build()
        .map_err(|e| format!("build trim overlay: {e}"))?;
    let _ = win.set_focus();
    Ok(())
}

/// A file the trim window should load instead of asking (set by the macOS
/// service "IR: Trim"). Taken once.
static TRIM_PRESET: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// Open the trim window on this file.
pub(crate) fn trim_open_with(app: AppHandle, path: String) -> Result<(), String> {
    *TRIM_PRESET.lock() = Some(path);
    trim_open_overlay(app)
}

#[tauri::command]
pub fn trim_take_preset() -> Option<String> {
    TRIM_PRESET.lock().take()
}

#[tauri::command]
pub fn trim_cancel_overlay(app: AppHandle) {
    if let Some(w) = app.get_webview_window(TRIM_LABEL) {
        let _ = w.close();
    }
}

/// `{ duration, isVideo }` for the picked file (drives the overlay's timeline).
#[derive(serde::Serialize)]
pub struct TrimFileInfo {
    pub duration: f64,
    pub is_video: bool,
}

#[tauri::command]
pub async fn trim_file_info(path: String) -> Option<TrimFileInfo> {
    // Two ffprobe spawns — off the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path);
        let duration = crate::audio_swap::probe_duration(p)?;
        Some(TrimFileInfo {
            duration,
            is_video: crate::media_trim::has_video_stream(p),
        })
    })
    .await
    .ok()
    .flatten()
}

/// Probe a media file, stage a zero-copy cache hardlink for webview playback,
/// and extract waveform peaks for the inline right-preview trim timeline.
#[tauri::command]
pub async fn trim_prepare_preview(path: String) -> Result<crate::media_trim::TrimPreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let trimmed = path.trim().trim_matches('"').trim_matches('\'');
        let expanded = if let Some(rest) = trimmed.strip_prefix("~/") {
            dirs::home_dir()
                .map(|h| h.join(rest))
                .unwrap_or_else(|| std::path::PathBuf::from(trimmed))
        } else {
            std::path::PathBuf::from(trimmed)
        };
        crate::media_trim::prepare_preview(&expanded)
    })
    .await
    .map_err(|e| format!("trim preview task: {e}"))?
}

/// Trim a file; returns the output path (revealed). `async` → off main thread.
#[tauri::command]
pub async fn trim_apply(
    app: AppHandle,
    input: String,
    start: f64,
    end: f64,
    lossless: bool,
    audio_only: Option<bool>,
) -> Result<String, String> {
    let audio_only = audio_only.unwrap_or(false);
    let out = tauri::async_runtime::spawn_blocking(move || {
        crate::media_trim::apply_trim_with_mode(
            std::path::Path::new(&input),
            start,
            end,
            lossless,
            audio_only,
        )
    })
    .await
    .map_err(|e| format!("trim task: {e}"))??;
    reveal_in_file_manager(&out);
    let s = out.to_string_lossy().into_owned();
    let _ = app.emit("trim-done", s.clone());
    Ok(s)
}

/// Window label for the brightness slider overlay.
pub const BRIGHTNESS_OVERLAY_LABEL: &str = "brightness-overlay";

/// Open the brightness overlay: hide the popup *window*, then build/show a
/// small interactive (focusable, NOT click-through) always-on-top window
/// centred on screen with one slider per monitor.
#[tauri::command]
pub fn brightness_open(app: AppHandle) -> Result<(), String> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    // Hide only the popup *window* — deliberately NOT `hotkey::hide_popup`,
    // which on macOS calls `app.hide()`. Hiding the whole app deactivates it,
    // and the freshly-shown overlay then never comes to the front / can't take
    // key focus (the bug: triggering `brightness` did "nothing"). The overlay
    // is interactive and needs focus, so keep the app active and just hide the
    // popup window. We still emit `popup-hidden` so the popup resets its state.
    if let Some(popup) = app.get_webview_window(hotkey::POPUP_LABEL) {
        let _ = popup.hide();
    }
    let _ = app.emit("popup-hidden", ());
    // Always build a FRESH overlay (close any leftover one first) so the
    // monitor list is re-enumerated on every open — a reused window keeps its
    // stale React state and wouldn't re-probe DDC.
    if let Some(existing) = app.get_webview_window(BRIGHTNESS_OVERLAY_LABEL) {
        let _ = existing.close();
    }
    let win = WebviewWindowBuilder::new(
        &app,
        BRIGHTNESS_OVERLAY_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title("Brightness")
    .inner_size(380.0, 360.0)
    .resizable(false)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .shadow(true)
    .visible(false)
    .center()
    .build()
    .map_err(|e| format!("build brightness overlay: {e}"))?;
    let _ = win.show();
    let _ = win.set_focus();
    Ok(())
}

/// Close the brightness overlay (called by its own close button / Esc).
#[tauri::command]
pub fn brightness_close(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(BRIGHTNESS_OVERLAY_LABEL) {
        let _ = win.close();
    }
    Ok(())
}

// ── Meme picker (v0.70.0) ──────────────────────────────────────────────────────

/// List all memes in the configured library (recursive scan). Cheap enough to
/// call when the picker opens; the frontend fuzzy-filters the result.
#[tauri::command]
pub async fn list_memes(db: State<'_, DbHandle>) -> Result<Vec<meme::MemeEntry>, String> {
    // Walks the meme folder recursively — by default a Google Drive streaming
    // folder whose reads can go over the network: never on the main thread.
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || meme::list(&db))
        .await
        .map_err(|e| format!("meme scan: {e}"))
}

/// Copy a meme file to the clipboard (animation preserved on macOS via a
/// file-URL on the pasteboard).
#[tauri::command]
pub fn copy_meme(path: String) -> Result<(), String> {
    meme::copy_to_clipboard(&path)
}

/// Settings → Markdown → PDF: the footer of `md2pdf --sign`.
#[derive(serde::Serialize)]
pub struct Md2pdfFooter {
    /// What is stored ("" = unset, the default applies).
    pub template: String,
    pub default_template: String,
    /// The line as it would be printed today (without a document title).
    pub preview: String,
}

fn md2pdf_footer_info(db: &DbHandle) -> Md2pdfFooter {
    let stored = settings::get(db, crate::md_to_pdf::KEY_FOOTER).ok().flatten().unwrap_or_default();
    let opts = crate::md_to_pdf::render_opts(false, true, Some(&stored));
    Md2pdfFooter {
        preview: crate::md_to_pdf::resolve_footer(opts.footer.as_deref().unwrap_or_default(), opts.year, &opts.user, None),
        default_template: crate::md_to_pdf::DEFAULT_FOOTER.to_string(),
        template: stored.trim().to_string(),
    }
}

#[tauri::command]
pub fn get_md2pdf_footer(db: State<'_, DbHandle>) -> Md2pdfFooter {
    md2pdf_footer_info(&db)
}

/// Persist the footer template. A blank value resets to the default.
#[tauri::command]
pub fn set_md2pdf_footer(db: State<'_, DbHandle>, template: String) -> Result<Md2pdfFooter, String> {
    settings::set(&db, crate::md_to_pdf::KEY_FOOTER, template.trim()).map_err(map_err)?;
    Ok(md2pdf_footer_info(&db))
}

/// Settings → Markdown → PDF: plan the page breaks without `--smart`.
#[tauri::command]
pub fn get_md2pdf_smart(db: State<'_, DbHandle>) -> bool {
    let stored = settings::get(&db, crate::md_to_pdf::KEY_SMART).ok().flatten();
    crate::md_to_pdf::smart_choice(None, stored.as_deref())
}

#[tauri::command]
pub fn set_md2pdf_smart(db: State<'_, DbHandle>, enabled: bool) -> Result<bool, String> {
    settings::set(&db, crate::md_to_pdf::KEY_SMART, if enabled { "1" } else { "0" }).map_err(map_err)?;
    Ok(enabled)
}

/// The currently configured meme library directory (the `meme.dir` setting,
/// or the home-relative default). Used by Settings → Meme library.
#[tauri::command]
pub fn get_meme_dir(db: State<'_, DbHandle>) -> String {
    meme::meme_dir(&db).to_string_lossy().to_string()
}

/// Persist the meme library directory. A blank value resets to the default.
#[tauri::command]
pub fn set_meme_dir(db: State<'_, DbHandle>, dir: String) -> Result<(), String> {
    settings::set(&db, meme::KEY_MEME_DIR, dir.trim()).map_err(map_err)
}

// ── snitch — network monitor + best-effort per-app blocker (macOS) ──────────

/// List apps/processes with live network connections, marking which are in the
/// blocked set. Drives the `snitch` app-toggle panel.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_list_apps(
    db: State<'_, DbHandle>,
) -> Result<Vec<crate::snitch::AppConnections>, String> {
    let blocked = crate::snitch::load_blocked(&db);
    let conns = crate::snitch::live_connections();
    Ok(crate::snitch::apps_from_connections(&conns, &blocked))
}

/// The raw live connections (for the `snitch map` world-map view).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_connections() -> Result<Vec<crate::snitch::Connection>, String> {
    Ok(crate::snitch::live_connections())
}

/// Resolve public IPs → locations (online, batched). Private IPs are skipped.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_geolocate(ips: Vec<String>) -> Result<Vec<crate::snitch::GeoLocation>, String> {
    Ok(crate::snitch::geolocate(&ips))
}

/// Per-process live throughput (bytes/s) — the map highlights connections
/// whose process is actively transferring. Blocks ~1 s (two nettop samples).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_activity() -> Result<Vec<crate::snitch::NetActivity>, String> {
    Ok(crate::snitch::activity())
}

/// Geolocate this machine's own public IP — the map's "home" origin that the
/// connection arcs radiate from. `None` → the map omits arcs.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_home() -> Result<Option<crate::snitch::GeoLocation>, String> {
    Ok(crate::snitch::geolocate_self())
}

/// Set the blocked-app set (persisted + written to the daemon-readable file).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_set_blocked(
    db: State<'_, DbHandle>,
    blocked: Vec<String>,
) -> Result<(), String> {
    crate::snitch::save_blocked(&db, &blocked);
    Ok(())
}

/// Whether the blocker daemon is currently armed (running as root).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_is_armed() -> Result<bool, String> {
    Ok(crate::snitch::is_armed())
}

/// Arm the blocker (one admin prompt → launches the root pf watcher).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_arm() -> Result<(), String> {
    crate::snitch::arm()
}

/// Disarm the blocker (drops a stop-file; the root daemon self-cleans pf).
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn snitch_disarm() -> Result<(), String> {
    crate::snitch::disarm()
}

// ── Shazam song recognition (mic → signature → Shazam API) ──────────────────

/// Recognize a song from a 16 kHz mono PCM recording (the frontend records the
/// mic + downsamples). Generates the Shazam signature + queries the public API,
/// and persists a match to the local history. `Ok(None)` = no match. Async →
/// runs off the main thread (FFT + network).
#[tauri::command]
pub async fn shazam_recognize(
    db: State<'_, DbHandle>,
    samples: Vec<i16>,
) -> Result<Option<crate::shazam::ShazamMatch>, String> {
    let result = crate::shazam::recognize(&samples)?;
    if let Some(m) = &result {
        let _ = crate::shazam::history_insert(&db, m); // best-effort persistence
    }
    Ok(result)
}

// ── Live mic capture (native cpal streaming) ────────────────────────────────

/// Holds the running mic stream so `mic_capture_stop` can end it. The cpal
/// stream lives on the capture worker thread; this only holds the stop handle.
/// Shared by the BPM detector + disco (the frontend ref-counts start/stop, so
/// there's ever only ONE native capture broadcasting the `mic-audio` event).
#[derive(Default)]
pub struct MicCaptureState(pub parking_lot::Mutex<Option<crate::mic_capture::MicStream>>);

/// Start streaming the mic to the frontend (event `mic-audio`) — native
/// capture, no webview `getUserMedia` device-reconfiguration glitch.
#[tauri::command]
pub fn mic_capture_start(app: AppHandle, state: State<'_, MicCaptureState>) {
    let mut g = state.0.lock();
    // Replace any existing stream (e.g. a Retry re-mount) so we never end up
    // with a dead/torn-down capture the frontend is still waiting on.
    if let Some(old) = g.take() {
        old.stop();
    }
    *g = Some(crate::mic_capture::start(app, "mic-audio"));
}

/// Stop the mic stream (releases the input device).
#[tauri::command]
pub fn mic_capture_stop(state: State<'_, MicCaptureState>) {
    if let Some(s) = state.0.lock().take() {
        s.stop();
    }
}

/// Guards against a second concurrent `shazam_listen` — reopening the panel
/// mid-recognition must not open the mic a second time. The recognition runs
/// entirely in the backend, so it survives the panel/overlay closing.
static SHAZAM_LISTENING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a background recognition is currently in flight (so a freshly-opened
/// panel can reconnect to it instead of starting a new recording).
#[tauri::command]
pub fn shazam_is_listening() -> bool {
    SHAZAM_LISTENING.load(Ordering::SeqCst)
}

/// Record `seconds` from the mic **natively** (cpal, bypassing the webview so
/// playback doesn't stutter), then recognize + persist. Emits `shazam-progress`
/// (0..1) ~10×/s during recording and a final `shazam-done` (match/none/error)
/// so a closed overlay's run still surfaces. `Ok(None)` = no match. The run
/// lives in the backend, so it **keeps going even after the panel unmounts**.
#[tauri::command]
pub async fn shazam_listen(
    app: AppHandle,
    db: State<'_, DbHandle>,
    seconds: Option<u32>,
) -> Result<Option<crate::shazam::ShazamMatch>, String> {
    let outcome = listen_and_recognize(&app, &db, seconds).await;
    // Announce completion so a closed panel / App-level toast can react.
    let done = crate::shazam::ShazamDone {
        matched: outcome.as_ref().ok().and_then(|o| o.clone()),
        error: outcome.as_ref().err().cloned(),
    };
    let _ = app.emit("shazam-done", &done);
    outcome
}

/// Record from the mic, recognize, persist a match to the Shazam history.
/// Shared by `shazam_listen` and `lyrics_capture`; the busy flag guards both
/// (one cpal input stream at a time).
async fn listen_and_recognize(
    app: &AppHandle,
    db: &DbHandle,
    seconds: Option<u32>,
) -> Result<Option<crate::shazam::ShazamMatch>, String> {
    // Reject a concurrent start (avoids a second cpal input stream).
    if SHAZAM_LISTENING.swap(true, Ordering::SeqCst) {
        return Err("shazam.busy".into());
    }
    // Always clear the flag when this returns, whatever the outcome.
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            SHAZAM_LISTENING.store(false, Ordering::SeqCst);
        }
    }
    let _guard = Guard;

    let secs = seconds.unwrap_or(10);
    let app2 = app.clone();
    // Record on a blocking worker (cpal + ~10 s wait); progress via events.
    let rec = tauri::async_runtime::spawn_blocking(move || {
        crate::shazam::record_mic_16k(secs, move |p| {
            let _ = app2.emit("shazam-progress", p);
        })
    })
    .await;

    // Flatten the JoinError + record/recognize errors into one Result.
    let outcome: Result<Option<crate::shazam::ShazamMatch>, String> = match rec {
        Err(join) => Err(join.to_string()),
        Ok(Err(e)) => Err(e),
        Ok(Ok(samples)) => tauri::async_runtime::spawn_blocking(move || {
            crate::shazam::recognize(&samples)
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r),
    };

    if let Ok(Some(m)) = &outcome {
        let _ = crate::shazam::history_insert(db, m);
    }
    outcome
}

/// `shazam lyrics`: identify the song playing, fetch its lyrics (lrclib.net)
/// and put them in the clipboard + clipboard history. Runs entirely in the
/// backend, so it finishes even if the overlay is closed; `lyrics-done`
/// announces the outcome (the App shows a toast when the panel is closed).
#[tauri::command]
pub async fn lyrics_capture(
    app: AppHandle,
    db: State<'_, DbHandle>,
    seconds: Option<u32>,
) -> Result<crate::shazam::LyricsCapture, String> {
    let outcome = match listen_and_recognize(&app, &db, seconds).await {
        Err(e) => crate::shazam::LyricsCapture::failed(e),
        Ok(None) => crate::shazam::LyricsCapture::default(),
        Ok(Some(m)) => {
            let (artist, title) = (m.artist.clone(), m.title.clone());
            let fetched = tauri::async_runtime::spawn_blocking(move || {
                crate::shazam::fetch_lyrics(&artist, &title)
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            match fetched {
                Ok(Some(text)) => {
                    let clip = crate::shazam::lyrics_clip_text(&m.title, &m.artist, &text);
                    let copied = commit_transformed_text(app.clone(), clip, None, None).is_ok();
                    crate::shazam::LyricsCapture { matched: Some(m), lyrics: Some(text), copied, error: None }
                }
                Ok(None) => crate::shazam::LyricsCapture { matched: Some(m), ..Default::default() },
                Err(e) => crate::shazam::LyricsCapture { matched: Some(m), error: Some(e), ..Default::default() },
            }
        }
    };
    let _ = app.emit("lyrics-done", &outcome);
    Ok(outcome)
}

/// Open the matched song in Spotify — the desktop app if installed, else the
/// web player. `url` is the stored Spotify link; `title`/`artist` the fallback
/// search terms.
#[tauri::command]
pub fn open_spotify(url: String, title: String, artist: String) -> Result<(), String> {
    crate::shazam::open_spotify(&url, &title, &artist)
}

/// Recent Shazam recognitions (newest first), for the panel's history view.
#[tauri::command]
pub async fn shazam_history_list(
    db: State<'_, DbHandle>,
    limit: Option<u32>,
) -> Result<Vec<crate::shazam::ShazamHistoryEntry>, String> {
    crate::shazam::history_list(&db, limit.unwrap_or(100)).map_err(map_err)
}

/// Delete one history entry.
#[tauri::command]
pub async fn shazam_history_delete(db: State<'_, DbHandle>, id: i64) -> Result<(), String> {
    crate::shazam::history_delete(&db, id).map_err(map_err)
}

/// Clear the whole Shazam history.
#[tauri::command]
pub async fn shazam_history_clear(db: State<'_, DbHandle>) -> Result<(), String> {
    crate::shazam::history_clear(&db).map_err(map_err)
}

/// Fetch lyrics for a recognized track (lrclib.net, anonymous). Async — the
/// blocking HTTP call runs on the command thread pool. `Ok(None)` = the
/// catalogue has no lyrics for this track.
#[tauri::command]
pub async fn shazam_lyrics(artist: String, title: String) -> Result<Option<String>, String> {
    crate::shazam::fetch_lyrics(&artist, &title)
}

/// Fetch a track's lyrics and translate them to German (per-line, via a keyless
/// endpoint). Async. `Ok(None)` = the catalogue has no lyrics for this track;
/// the detected source language is returned so the UI can note a German song.
#[tauri::command]
pub async fn shazam_lyrics_translated(
    artist: String,
    title: String,
) -> Result<Option<crate::shazam::TranslatedLyrics>, String> {
    crate::shazam::fetch_lyrics_translated(&artist, &title, "de")
}

/// Live translation for the `tr*` search-bar commands (Google gtx → MyMemory
/// fallback, both keyless). Runs the blocking HTTP on a `spawn_blocking` task
/// so a debounced live-preview call never stalls the async runtime. On failure
/// the frontend keeps the browser-open (`translateUrl`) fallback.
#[tauri::command]
pub async fn translate_text(
    text: String,
    source: String,
    target: String,
) -> Result<crate::translate::Translation, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::translate::translate(&text, &source, &target)
    })
    .await
    .map_err(|e| format!("translate task: {e}"))?
}

// ------------------------------------------------------------------- iris

/// Arm the mic-triggered screen vignette. `threshold_spl` omitted → reuse the
/// last saved threshold (or the raspi5-parity default of 55 SPL).
///
/// `async` on purpose: it builds one overlay window per monitor, and building a
/// webview window from a *sync* command blocks the main thread and deadlocks.
#[tauri::command]
pub async fn iris_start(
    app: tauri::AppHandle,
    db: State<'_, DbHandle>,
    state: State<'_, crate::iris::IrisState>,
    threshold_spl: Option<f32>,
) -> Result<f32, String> {
    crate::iris::start(&app, &db, &state, threshold_spl)
}

/// Disarm and tear the overlays down. Idempotent.
#[tauri::command]
pub async fn iris_stop(
    app: tauri::AppHandle,
    state: State<'_, crate::iris::IrisState>,
) -> Result<(), String> {
    crate::iris::stop(&app, &state);
    Ok(())
}

/// Current state + the threshold that a bare `iris` would arm with.
#[tauri::command]
pub async fn iris_status(
    db: State<'_, DbHandle>,
    state: State<'_, crate::iris::IrisState>,
) -> Result<crate::iris::IrisStatus, String> {
    Ok(crate::iris::status(&state, &db))
}

/// Retune a running session (or just persist for the next arm). Returns the
/// clamped value actually applied.
#[tauri::command]
pub async fn iris_set_threshold(
    db: State<'_, DbHandle>,
    state: State<'_, crate::iris::IrisState>,
    threshold_spl: f32,
) -> Result<f32, String> {
    Ok(crate::iris::set_threshold(&state, &db, threshold_spl))
}

#[cfg(test)]
mod project_map_tests {
    use super::parse_project_map;

    #[test]
    fn parses_pairs_and_trims() {
        let m = parse_project_map("kiez-finder = kiez\n bcsbook=bcs ");
        assert_eq!(
            m,
            vec![
                ("kiez-finder".to_string(), "kiez".to_string()),
                ("bcsbook".to_string(), "bcs".to_string()),
            ]
        );
    }

    #[test]
    fn ignores_blank_lines_comments_and_half_pairs() {
        let m = parse_project_map("\n# a comment\nnoequals\n=missing\nkey=\nalpha=a\n");
        assert_eq!(m, vec![("alpha".to_string(), "a".to_string())]);
    }

    #[test]
    fn a_later_entry_overrides_an_earlier_one_case_insensitively() {
        let m = parse_project_map("Alpha=old\nalpha=new");
        assert_eq!(m, vec![("Alpha".to_string(), "new".to_string())]);
    }

    #[test]
    fn an_empty_map_is_empty_not_an_error() {
        assert!(parse_project_map("").is_empty());
    }
}

// ── Device sync (shared folder, v0.139.0) ───────────────────────────────────

#[tauri::command]
pub fn get_device_sync_config(
    db: tauri::State<'_, DbHandle>,
) -> Result<crate::device_sync::DeviceSyncConfig, String> {
    crate::device_sync::get_config(&db).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_device_sync_config(
    db: tauri::State<'_, DbHandle>,
    config: crate::device_sync::DeviceSyncConfig,
) -> Result<(), String> {
    crate::device_sync::set_config(&db, &config).map_err(|e| e.to_string())?;
    crate::device_sync::request_sync();
    Ok(())
}

/// Status is a filesystem read (the shared folder may be an iCloud mount that
/// blocks), so it never runs on the main thread.
#[tauri::command]
pub async fn get_device_sync_status(
    db: tauri::State<'_, DbHandle>,
) -> Result<crate::device_sync::DeviceSyncStatus, String> {
    let db = (*db).clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::device_sync::get_status(&db).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The shared secret. Stored in THIS device's keychain and never synced —
/// the same passphrase has to be entered on every Mac that joins.
#[tauri::command]
pub fn set_device_sync_passphrase(passphrase: String) -> Result<(), String> {
    crate::device_sync::set_passphrase(passphrase.trim()).map_err(|e| e.to_string())?;
    crate::device_sync::request_sync();
    Ok(())
}

/// Run one cycle now. Async — it does argon2 + file IO.
#[tauri::command]
pub async fn device_sync_now(
    app: AppHandle,
    db: tauri::State<'_, DbHandle>,
) -> Result<crate::device_sync::SyncStats, String> {
    let db = (*db).clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cfg = crate::device_sync::get_config(&db).map_err(|e| e.to_string())?;
        let pass = crate::device_sync::get_passphrase();
        if !crate::device_sync::should_run(&cfg, pass.is_some()) {
            return Err("devicesync.not_ready".to_string());
        }
        let stats = crate::device_sync::cycle(&db, &cfg, &pass.unwrap_or_default())
            .map_err(|e| format!("{e:#}"))?;
        crate::device_sync::after_cycle(&app, &db, &stats);
        Ok(stats)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Auto-backup — scheduled encrypted snapshots to a folder (v0.170.0) ──────

#[tauri::command]
pub fn get_auto_backup_config(
    db: State<'_, DbHandle>,
) -> Result<crate::auto_backup::AutoBackupConfig, String> {
    crate::auto_backup::get_config(db.inner()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_auto_backup_config(
    db: State<'_, DbHandle>,
    config: crate::auto_backup::AutoBackupConfig,
) -> Result<(), String> {
    crate::auto_backup::set_config(db.inner(), &config).map_err(|e| e.to_string())?;
    crate::auto_backup::request_check(); // a freshly enabled/re-timed backup fires soon
    Ok(())
}

#[tauri::command]
pub async fn get_auto_backup_status(
    db: State<'_, DbHandle>,
) -> Result<crate::auto_backup::AutoBackupStatus, String> {
    let db = (*db).clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::auto_backup::get_status(&db).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Store (or, with an empty string, remove) the backup password in the OS
/// keychain. Never written to a file or the settings table.
#[tauri::command]
pub fn set_auto_backup_password(password: String) -> Result<(), String> {
    crate::auto_backup::set_password(&password).map_err(|e| e.to_string())?;
    crate::auto_backup::request_check();
    Ok(())
}

/// List the snapshots in the configured folder (newest first) for the restore
/// picker.
#[tauri::command]
pub async fn auto_backup_list_snapshots(
    db: State<'_, DbHandle>,
) -> Result<Vec<crate::auto_backup::SnapshotInfo>, String> {
    let db = (*db).clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cfg = crate::auto_backup::get_config(&db).map_err(|e| e.to_string())?;
        crate::auto_backup::list_snapshots(&cfg.folder, &crate::auto_backup::own_device_tag(&db).id).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Force a backup now (writes even if unchanged). Returns the outcome for a toast.
#[tauri::command]
pub async fn auto_backup_now(
    db: State<'_, DbHandle>,
) -> Result<crate::auto_backup::CycleOutcome, String> {
    let db = (*db).clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cfg = crate::auto_backup::get_config(&db).map_err(|e| e.to_string())?;
        let pass = crate::auto_backup::get_password();
        if !crate::auto_backup::should_run(&cfg, pass.is_some()) {
            return Err("autobackup.not_ready".to_string());
        }
        let now = chrono::Utc::now().timestamp_millis();
        let outcome = crate::auto_backup::cycle(&db, &cfg, pass.as_deref(), true, now)
            .map_err(|e| format!("{e:#}"))?;
        let _ = crate::settings::set(&db, crate::auto_backup::KEY_LAST_CHECK_MS, &now.to_string());
        let _ = crate::settings::set(&db, crate::auto_backup::KEY_LAST_ERROR, "");
        if outcome.wrote {
            let _ = crate::settings::set(&db, crate::auto_backup::KEY_LAST_MS, &now.to_string());
        }
        Ok(outcome)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Restore a snapshot into the live DB. `replace` = wipe-then-apply; otherwise
/// merge. Encrypted files need `password`. Emits `clipboard-changed` +
/// `snippets-synced` so the UI reflects the restored data.
#[tauri::command]
pub async fn auto_backup_restore(
    app: AppHandle,
    db: State<'_, DbHandle>,
    path: String,
    password: Option<String>,
    replace: bool,
) -> Result<BackupImportResult, String> {
    let db = (*db).clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        crate::auto_backup::restore(&db, &path, password.as_deref(), replace)
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("clipboard-changed", ());
    let _ = app.emit("snippets-synced", ());
    Ok(res)
}

// ── loc export — one HTML renderer, three formats (v0.141.0) ────────────────

/// Write the current `loc` report to `~/Downloads` as HTML, PDF or PNG and
/// reveal it. `format` is "html" | "pdf" | "png".
///
/// ⚠️ PDF and PNG render through WebKit, which asserts the MAIN thread — so
/// the work is dispatched there from this worker, exactly like `md2pdf`.
/// Write a finished report to `out`, rendering through WebKit for `pdf`/`png`.
///
/// ⚠️ **Every caller must be an `async` command.** WebKit asserts the MAIN
/// thread, so the render is dispatched there and awaited on a channel — a sync
/// `#[tauri::command]` runs ON the main thread and would block waiting for
/// itself. The 40 s cap keeps a wedged WebView from hanging the caller forever.
pub(crate) fn write_report(app: &AppHandle, html: String, out: &std::path::Path) -> Result<(), String> {
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("html");
    if ext == "html" || ext == "csv" {
        return std::fs::write(out, &html).map_err(|e| format!("Schreiben fehlgeschlagen: {e}"));
    }
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let (h, o, is_pdf) = (html, out.to_path_buf(), ext == "pdf");
    app.run_on_main_thread(move || {
        let r = if is_pdf {
            crate::md_to_pdf::html_to_pdf(&h, &o)
        } else {
            crate::md_to_pdf::html_to_png(&h, &o)
        };
        let _ = tx.send(r);
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(40))
        .map_err(|_| "Rendern hat zu lange gedauert".to_string())?
}

/// Paired Bluetooth devices with live connection state (macOS).
/// Async + `spawn_blocking`: IOBluetooth calls are sync FFI.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn bluetooth_list() -> Result<Vec<crate::bluetooth::BtDevice>, String> {
    tauri::async_runtime::spawn_blocking(crate::bluetooth::list)
        .await
        .map_err(|e| format!("bluetooth task: {e}"))?
}

/// ⚠️ `openConnection` BLOCKS until the OS timeout (~10 s on an off device) —
/// spawn_blocking is load-bearing, not style.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn bluetooth_connect(address: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::bluetooth::connect(&address))
        .await
        .map_err(|e| format!("bluetooth task: {e}"))?
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn bluetooth_disconnect(address: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::bluetooth::disconnect(&address))
        .await
        .map_err(|e| format!("bluetooth task: {e}"))?
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn bluetooth_unpair(address: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::bluetooth::unpair(&address))
        .await
        .map_err(|e| format!("bluetooth task: {e}"))?
}

/// Bruno breakdown → HTML/PDF in the shared report design. The numbers arrive
/// computed from the frontend (bruno computes in TS); this only renders.
#[tauri::command]
pub async fn bruno_export(
    app: AppHandle,
    report: crate::bruno_export::BrunoReport,
    format: String,
) -> Result<String, String> {
    let html = crate::bruno_export::build_html(&report);
    let mode = if report.mode == "self" {
        "unternehmer"
    } else {
        "angestellt"
    };
    let stem = crate::media_name::sanitize_stem(&format!(
        "netto-{}-{}",
        mode,
        report.base_year.round() as i64
    ));
    let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
    let ext = match format.as_str() {
        "html" => "html",
        "pdf" => "pdf",
        other => return Err(format!("Unbekanntes Format: {other}")),
    };
    let out = dir.join(format!("{stem}.{ext}"));
    write_report(&app, html, &out)?;
    reveal_in_file_manager(&out);
    Ok(out.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn loc_export(
    app: AppHandle,
    report: crate::loc::LocReport,
    format: String,
) -> Result<String, String> {
    let html = crate::loc_export::build_html(&report);
    let stem = crate::media_name::sanitize_stem(&format!("loc-{}", report.root_label));
    let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
    let ext = match format.as_str() {
        "html" => "html",
        "pdf" => "pdf",
        "png" => "png",
        other => return Err(format!("Unbekanntes Format: {other}")),
    };
    let out = dir.join(format!("{stem}.{ext}"));

    write_report(&app, html, &out)?;
    reveal_in_file_manager(&out);
    Ok(out.to_string_lossy().into_owned())
}

// ── pagespeed — Google PageSpeed Insights, desktop + mobile (v0.142.0) ──────

/// Analyse a URL. Both strategies run in parallel inside `analyze`; the whole
/// thing is network-bound, so it never touches the main thread.
#[tauri::command]
pub async fn pagespeed_analyze(
    db: tauri::State<'_, DbHandle>,
    url: String,
) -> Result<crate::pagespeed::PageSpeedReport, String> {
    let key = crate::pagespeed::get_key(&db);
    tauri::async_runtime::spawn_blocking(move || crate::pagespeed::analyze(&url, &key))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_pagespeed_key(db: tauri::State<'_, DbHandle>) -> Result<bool, String> {
    // Only WHETHER a key is stored — the key itself never crosses IPC, the
    // same rule the weather key follows.
    Ok(!crate::pagespeed::get_key(&db).trim().is_empty())
}

#[tauri::command]
pub fn set_pagespeed_key(db: tauri::State<'_, DbHandle>, key: String) -> Result<(), String> {
    crate::pagespeed::set_key(&db, &key).map_err(|e| e.to_string())
}

/// Export the report — desktop AND mobile in one document. `format` is
/// "html" | "pdf"; same pipeline as the loc export, so the two stay
/// consistent.
#[tauri::command]
pub async fn pagespeed_export(
    app: AppHandle,
    report: crate::pagespeed::PageSpeedReport,
    format: String,
) -> Result<String, String> {
    let html = crate::pagespeed_export::build_html(&report);
    let host = report
        .url
        .split("://")
        .nth(1)
        .unwrap_or(&report.url)
        .split('/')
        .next()
        .unwrap_or("seite");
    let stem = crate::media_name::sanitize_stem(&format!("pagespeed-{host}"));
    let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
    let ext = match format.as_str() {
        "html" => "html",
        "pdf" => "pdf",
        other => return Err(format!("Unbekanntes Format: {other}")),
    };
    let out = dir.join(format!("{stem}.{ext}"));

    write_report(&app, html, &out)?;
    reveal_in_file_manager(&out);
    Ok(out.to_string_lossy().into_owned())
}

/// Export a QR PNG or printable STL to Downloads without changing the clipboard.
#[tauri::command]
pub async fn qr_save(
    png_b64: Option<String>,
    matrix: Option<Vec<Vec<bool>>>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::qr::save(png_b64, matrix))
        .await
        .map_err(|e| e.to_string())?
}

/// Run an internet speed test (Cloudflare). Emits `speedtest-progress` while it
/// runs and `speedtest-done` when it ends; the result is stored in the history.
/// Network + seconds of work → off the main thread. The run lives in the
/// backend, so closing the panel doesn't abort it.
#[tauri::command]
pub async fn speedtest_run(
    app: tauri::AppHandle,
    db: State<'_, DbHandle>,
) -> Result<crate::speedtest::SpeedtestResult, String> {
    use tauri::Emitter as _;
    let db = db.inner().clone();
    let app2 = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
        let r = crate::speedtest::run(|p| {
            // ≤ ~12 events/s, but every phase end gets through.
            if p.fraction >= 1.0 || last.elapsed() >= std::time::Duration::from_millis(80) {
                last = std::time::Instant::now();
                let _ = app2.emit("speedtest-progress", p);
            }
        });
        if let Ok(result) = &r {
            if let Err(e) = crate::speedtest::history_insert(&db, result) {
                tracing::warn!("speedtest: history insert failed: {e}");
            }
        }
        r
    })
    .await
    .map_err(|e| format!("speedtest task: {e}"))?;
    if !matches!(&res, Err(e) if e == crate::speedtest::ERR_BUSY) {
        let _ = app.emit("speedtest-done", res.as_ref().err().cloned());
    }
    res
}

/// Whether a speed test is currently running (a reopened panel reconnects).
#[tauri::command]
pub fn speedtest_running() -> bool {
    crate::speedtest::is_running()
}

#[tauri::command]
pub fn speedtest_history(
    db: State<'_, DbHandle>,
    limit: Option<u32>,
) -> Result<Vec<crate::speedtest::SpeedtestHistoryEntry>, String> {
    crate::speedtest::history_list(&db, limit.unwrap_or(20).min(200)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn speedtest_clear_history(db: State<'_, DbHandle>) -> Result<(), String> {
    crate::speedtest::history_clear(&db).map_err(|e| e.to_string())
}

/// `pulse`: live memory-pressure / swap / SSD-write state from the RAM ring.
#[tauri::command]
pub fn pulse_live() -> crate::pulse::sampler::PulseLive {
    crate::pulse::sampler::live()
}

/// `pulse`: aggregated history for "1h" | "24h" | "7d" | "30d" | "90d".
#[tauri::command]
pub async fn pulse_history(range: String) -> Result<crate::pulse::sampler::PulseHistory, String> {
    tauri::async_runtime::spawn_blocking(move || crate::pulse::sampler::history(&range))
        .await
        .map_err(|e| format!("pulse task: {e}"))?
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn get_pulse_config() -> crate::pulse::sampler::PulseConfig {
    crate::pulse::sampler::config()
}

#[tauri::command]
pub fn set_pulse_config(
    db: State<'_, DbHandle>,
    config: crate::pulse::sampler::PulseConfig,
) -> Result<crate::pulse::sampler::PulseConfig, String> {
    let cfg = config.normalized();
    cfg.save(&db).map_err(|e| e.to_string())?;
    crate::pulse::sampler::apply_config(cfg.clone());
    Ok(cfg)
}

/// Fetch the caller's public IP and approximate ISP geolocation.
#[tauri::command]
pub async fn ip_fetch() -> Result<crate::ip::IpReport, String> {
    tauri::async_runtime::spawn_blocking(crate::ip::fetch)
        .await
        .map_err(|e| format!("ip task: {e}"))?
}

/// Exchange rates for `convert` / `cv` (ECB via frankfurter + BTC/ETH via
/// CoinGecko), cached in the settings table. Network → off the main thread.
#[tauri::command]
pub async fn fx_rates(
    db: State<'_, DbHandle>,
    force: Option<bool>,
) -> Result<crate::fx_rates::FxRates, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::fx_rates::get(&db, force.unwrap_or(false)))
        .await
        .map_err(|e| format!("fx task: {e}"))
}

// ── btsniff: Bluetooth capture analyzer ──────────────────────────────────
// Stage 1 — deterministic file analyzer (.pklg / btsnoop / pcapng). The
// heavy IO/parse runs in `spawn_blocking`; committing to the session state is
// a quick locked write. The live-GATT backend (Stage 2) will add commands.

/// Load + parse a capture file into the analysis session.
#[tauri::command]
pub async fn btsniff_open_file(
    path: String,
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<crate::bluetooth_capture::OpenResult, String> {
    let loaded =
        tauri::async_runtime::spawn_blocking(move || crate::bluetooth_capture::load(&path))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
    Ok(crate::bluetooth_capture::store(&state.session, loaded))
}

/// Inspector detail for one packet (bytes + decoded fields + byte-diff mask).
#[tauri::command]
pub fn btsniff_packet(
    index: usize,
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<crate::bluetooth_capture::models::BtPacketDetail, String> {
    crate::bluetooth_capture::packet_detail(&state.session, index).map_err(|e| e.to_string())
}

/// The current session summary (recomputed from the packets).
#[tauri::command]
pub fn btsniff_stats(
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> crate::bluetooth_capture::models::CaptureStats {
    crate::bluetooth_capture::stats(&state.session)
}

/// Serialise the loaded session to JSON and write it to `path`.
#[tauri::command]
pub async fn btsniff_export_json(
    path: String,
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<(), String> {
    // Building the JSON borrows the session (no await held across the lock);
    // this runs on the async runtime, not the main thread. The file write goes
    // to spawn_blocking.
    let json = crate::bluetooth_capture::export_json(&state.session).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::write(&path, json).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The timestamped default filename for a JSON export (never any device data).
#[tauri::command]
pub fn btsniff_default_filename() -> String {
    crate::bluetooth_capture::export::default_json_filename_now()
}

/// Sanitise a user-edited export filename before it becomes the save-dialog
/// suggestion — strips path parts, control chars, and MAC-address runs (§21).
#[tauri::command]
pub fn btsniff_sanitize_filename(name: String) -> String {
    crate::bluetooth_capture::export::sanitize_export_name(&name, chrono::Local::now())
}

// ── btsniff LIVE capture (Stage 2) ────────────────────────────────────────
// A CoreBluetooth BLE advertisement scanner on macOS; a clean "macOS only"
// report elsewhere (§28). The state machine + buffer + batching live in
// `bluetooth_capture::{capture,live}` (pure, tested); this layer owns the Tauri
// event stream + the backend calls.
use crate::bluetooth_capture::live::{self, LiveShared, LiveStatus, SetupStatus};
use crate::bluetooth_capture::models::CaptureState;

/// Is a live backend available on this platform + what to tell the user (§16).
#[tauri::command]
pub fn btsniff_setup_status() -> SetupStatus {
    #[cfg(target_os = "macos")]
    {
        crate::bluetooth_capture::macos::setup_status()
    }
    #[cfg(not(target_os = "macos"))]
    {
        live::unsupported_setup()
    }
}

/// Batched emitter: every ~120 ms it streams newly-captured packets (unless the
/// view is paused) + a status tick (drives the counters/clock/state), and exits
/// once the session reaches a terminal state — so no timer/thread leaks (§20).
fn spawn_live_emitter(app: AppHandle, live: std::sync::Arc<LiveShared>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(120));
        let batch = live.drain_for_emit();
        if !batch.is_empty() {
            let _ = app.emit("btsniff-packet", &batch);
        }
        let status = live.status();
        let _ = app.emit("btsniff-state", &status);
        if matches!(
            status.state,
            CaptureState::Stopped | CaptureState::Idle | CaptureState::Error
        ) {
            break;
        }
    });
}

#[tauri::command]
pub fn btsniff_live_start(
    app: AppHandle,
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<LiveStatus, String> {
    let live = state.live.clone();
    // Already running? No-op (idempotent start).
    if matches!(
        live.state(),
        CaptureState::Starting | CaptureState::Capturing | CaptureState::PausedView
    ) {
        return Ok(live.status());
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = &app;
        live.set_error("Live Bluetooth capture is currently available on macOS only.");
        return Ok(live.status());
    }
    #[cfg(target_os = "macos")]
    {
        // A lingering Stopped/Error session returns to Idle first.
        if matches!(live.state(), CaptureState::Stopped | CaptureState::Error) {
            let _ = live.transition(CaptureState::Idle);
        }
        // Fresh buffer + clock; view unpaused.
        {
            live.store
                .lock()
                .map_err(|_| "live store poisoned")?
                .clear();
            let mut meta = live.meta.lock().map_err(|_| "live meta poisoned")?;
            meta.view_paused = false;
            meta.started_at_ms = live::now_ms();
        }
        live.transition(CaptureState::Starting)?;
        // The delegate drives Starting → Capturing (or → Error) from the
        // CoreBluetooth state callback.
        crate::bluetooth_capture::macos::start(&app, live.clone())?;
        spawn_live_emitter(app.clone(), live.clone());
        Ok(live.status())
    }
}

#[tauri::command]
pub fn btsniff_live_stop(
    app: AppHandle,
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<LiveStatus, String> {
    let live = state.live.clone();
    if matches!(
        live.state(),
        CaptureState::Capturing | CaptureState::PausedView
    ) {
        let _ = live.transition(CaptureState::Stopping);
    }
    #[cfg(target_os = "macos")]
    {
        crate::bluetooth_capture::macos::stop(&app)?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = &app;
    }
    // resume the view so the captured packets are all visible, then finalise
    if let Ok(mut meta) = live.meta.lock() {
        meta.view_paused = false;
    }
    let _ = live.transition(CaptureState::Stopped);
    Ok(live.status())
}

/// Pause the VIEW only — the backend keeps capturing into the buffer (§9).
#[tauri::command]
pub fn btsniff_live_pause(
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<LiveStatus, String> {
    let live = state.live.clone();
    live.transition(CaptureState::PausedView)?;
    if let Ok(mut meta) = live.meta.lock() {
        meta.view_paused = true;
    }
    Ok(live.status())
}

#[tauri::command]
pub fn btsniff_live_resume(
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<LiveStatus, String> {
    let live = state.live.clone();
    if let Ok(mut meta) = live.meta.lock() {
        meta.view_paused = false;
    }
    live.transition(CaptureState::Capturing)?;
    Ok(live.status())
}

/// Clear the current live buffer (the frontend confirms first if unsaved).
#[tauri::command]
pub fn btsniff_live_clear(
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<LiveStatus, String> {
    let live = state.live.clone();
    live.store
        .lock()
        .map_err(|_| "live store poisoned")?
        .clear();
    Ok(live.status())
}

#[tauri::command]
pub fn btsniff_live_status(state: State<'_, crate::bluetooth_capture::BtSniffState>) -> LiveStatus {
    state.live.status()
}

/// Inspector detail for a live packet (bytes + decoded + byte-diff), by stable index.
#[tauri::command]
pub fn btsniff_live_packet(
    index: u32,
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<crate::bluetooth_capture::models::BtPacketDetail, String> {
    let store = state.live.store.lock().map_err(|_| "live store poisoned")?;
    let pos = store
        .position_of(index)
        .ok_or_else(|| "packet no longer in buffer".to_string())?;
    crate::bluetooth_capture::diff::detail(store.packets(), pos)
        .ok_or_else(|| "packet not found".to_string())
}

/// Export the live session to JSON (§13). `.pklg`/pcapng writing of synthesised
/// advertisement records is a documented follow-up; the analyzer READS all
/// three formats today.
#[tauri::command]
pub async fn btsniff_live_export_json(
    path: String,
    state: State<'_, crate::bluetooth_capture::BtSniffState>,
) -> Result<(), String> {
    let json = {
        let store = state.live.store.lock().map_err(|_| "live store poisoned")?;
        crate::bluetooth_capture::export::build_json("live-ble", store.packets(), &store.stats())
    };
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::write(&path, json).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Layered e-mail deliverability check (syntax → DNS/MX → non-invasive SMTP).
/// All network work is bounded by tight timeouts inside `mailcheck::check`; it
/// runs on `spawn_blocking` so the UI never blocks. Never sends mail.
#[tauri::command]
pub async fn mailcheck_run(email: String) -> Result<crate::mailcheck::MailCheckResult, String> {
    tauri::async_runtime::spawn_blocking(move || crate::mailcheck::check(&email))
        .await
        .map_err(|e| format!("mailcheck task: {e}"))
}

// ── Logitech mouse (HID++) ───────────────────────────────────────────────────

/// Cached status + stored configuration; no device traffic.
#[tauri::command]
pub fn logi_view(db: State<'_, DbHandle>) -> crate::logi::LogiView {
    let config = crate::logi::load(db.inner());
    crate::logi::LogiView { unapproved: crate::logi::unapproved_buttons(db.inner(), &config), status: crate::logi::status(), config }
}

/// Read battery and settings from the mouse again (blocks on the device).
#[tauri::command]
pub async fn logi_refresh(db: State<'_, DbHandle>) -> Result<crate::logi::LogiView, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let config = crate::logi::load(&db);
        crate::logi::LogiView { unapproved: crate::logi::unapproved_buttons(&db, &config), status: crate::logi::refresh(), config }
    })
    .await
    .map_err(|e| format!("logi task: {e}"))
}

/// Save a configuration and write it to the connected mouse.
#[tauri::command]
pub async fn logi_set_config(
    db: State<'_, DbHandle>,
    config: crate::logi::LogiConfig,
) -> Result<crate::logi::LogiView, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let before = crate::logi::load(&db).script_hashes();
        let config = crate::logi::save(&db, config)?;
        crate::actions::approve(&db, &crate::actions::newly_written(&before, &config.script_hashes()));
        let status = crate::logi::apply(config.clone());
        Ok(crate::logi::LogiView { unapproved: crate::logi::unapproved_buttons(&db, &config), status, config })
    })
    .await
    .map_err(|e| format!("logi task: {e}"))?
}

/// Ask for Input Monitoring and open its pane in System Settings.
#[tauri::command]
pub async fn logi_request_access() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let granted = crate::logi::request_access();
        #[cfg(target_os = "macos")]
        if !granted {
            let _ = std::process::Command::new("/usr/bin/open")
                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")
                .status();
        }
        granted
    })
    .await
    .map_err(|e| format!("logi task: {e}"))
}

#[cfg(test)]
mod main_thread_tests {
    /// A SYNC `#[tauri::command]` runs ON the main thread; these spawn
    /// processes, decode images, run ML inference or do network I/O and froze
    /// tray, hotkeys and every window while they ran ("app hangs",
    /// 2026-09-27). Pinned so none of them quietly goes back to `pub fn`.
    #[test]
    fn blocking_commands_stay_off_the_main_thread() {
        let src = include_str!("commands.rs");
        for name in [
            "ocr_region",
            "screenshot_region",
            "screenshot_capture",
            "screenshot_repeat_last",
            "get_finder_automation_status",
            "force_reset_finder_automation_grant",
            "get_finder_selection",
            "list_processes",
            "audio_swap_probe",
            "trim_file_info",
            "trim_prepare_preview",
            "get_app_icon",
            "image_chromaticity",
            "optimize_file",
            "optimize_clipboard_image",
            "convert_to_png_file",
            "resize_file",
            "resize_clipboard_image",
            "recolor_image_entry",
            "cut_out_image_entry",
            "cut_out_image_file",
            "finder_touch",
            "finder_mkdir",
            "kill_process",
            "launch_app",
            "track_push_bcsbook",
            "boom_install_driver",
            "boom_uninstall_driver",
            "sec_open_in_terminal",
            "md_to_pdf_run",
        ] {
            assert!(
                src.contains(&format!("pub async fn {name}(")),
                "{name} must be an async command (spawn_blocking), not run on the main thread"
            );
            assert!(
                !src.contains(&format!("pub fn {name}(")),
                "{name} is a sync command again — it would block the main thread"
            );
        }
    }
}

#[cfg(test)]
mod color_pick_flow_tests {
    const SRC: &str = include_str!("commands.rs");

    fn body(name: &str) -> &'static str {
        let start = SRC.find(&format!("fn {name}(")).expect("fn exists");
        let rest = &SRC[start..];
        &rest[..rest.find("\n}\n").expect("fn end")]
    }

    /// A pick from the modal ends the job: clipboard + hidden overlay. Only a
    /// cancel brings the overlay back (field report 2026-10-05).
    #[test]
    fn a_modal_pick_hides_the_overlay_and_a_cancel_restores_it() {
        let b = body("finish_modal_pick");
        let some = &b[b.find("Some(h) =>").unwrap()..b.find("None =>").unwrap()];
        assert!(some.contains("write_eyedropper_result"));
        assert!(some.contains("hide_popup"));
        assert!(!some.contains("clear_pick_suppress_hide"), "a pick must not re-show the overlay");
        assert!(b[b.find("None =>").unwrap()..].contains("clear_pick_suppress_hide"));
    }

    /// macOS must not park (= move) the overlay before the pick, or a cancel
    /// re-shows it somewhere else.
    #[test]
    fn the_macos_pick_never_moves_the_overlay() {
        let b = body("pick_screen_color");
        let park = b.find("park_on_cursor_monitor").expect("park still used off macOS");
        let gate = b[..park].rfind("#[cfg(not(target_os = \"macos\"))]").expect("park is gated");
        assert!(park - gate < 80, "the gate sits directly on the park call");
    }
}

// ── Spotify (macOS): play history + control ────────────────────────────────

/// Current player state. `ask` = the user ran the command, so the macOS
/// Automation prompt may appear; otherwise AppleScript only with a granted
/// permission. Async: osascript + TCC are blocking calls.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn spotify_now(ask: bool) -> crate::spotify::macos::Now {
    tauri::async_runtime::spawn_blocking(move || crate::spotify::macos::now(ask))
        .await
        .unwrap_or_else(|_| crate::spotify::macos::now(false))
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn spotify_control(
    action: crate::spotify::macos::Control,
    value: Option<f64>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::spotify::macos::control(action, value))
        .await
        .map_err(|e| format!("spotify: {e}"))?
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn spotify_history(
    db: State<'_, DbHandle>,
    query: crate::spotify::store::HistoryQuery,
) -> Result<crate::spotify::store::HistoryPage, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let conn = db.lock();
        crate::spotify::store::query(&conn, &query).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("spotify: {e}"))?
}

/// Write the (filtered) history to ~/Downloads as JSON / CSV / Markdown —
/// never overwriting — and reveal it. Returns the path.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn spotify_history_export(
    db: State<'_, DbHandle>,
    format: String,
    query: crate::spotify::store::HistoryQuery,
) -> Result<String, String> {
    use crate::spotify::export;
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let fmt = export::Format::parse(&format).ok_or_else(|| format!("Unbekanntes Format: {format}"))?;
        let rows = {
            let conn = db.lock();
            crate::spotify::store::all(&conn, &query).map_err(|e| e.to_string())?
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let text = export::render(&rows, fmt, &export::iso_local, now);
        let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
        let stem = format!("spotify-history-{}", chrono::Local::now().format("%Y-%m-%d"));
        let name = export::free_name(&stem, fmt.extension(), |n| dir.join(n).exists());
        let out = dir.join(name);
        std::fs::write(&out, text).map_err(|e| format!("Schreiben fehlgeschlagen: {e}"))?;
        reveal_in_file_manager(&out);
        Ok(out.display().to_string())
    })
    .await
    .map_err(|e| format!("spotify: {e}"))?
}

/// Most played artists (Tab completion of `spotify history artist`).
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn spotify_top_artists(
    db: State<'_, DbHandle>,
    limit: u32,
) -> Result<Vec<crate::spotify::store::ArtistCount>, String> {
    let conn = db.lock();
    crate::spotify::store::top_artists(&conn, limit.min(500)).map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn spotify_history_delete(db: State<'_, DbHandle>, id: i64) -> Result<(), String> {
    let conn = db.lock();
    crate::spotify::store::delete(&conn, id).map_err(|e| e.to_string())
}

/// Remove every finished entry (the current play stays). Returns the count.
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn spotify_history_clear(db: State<'_, DbHandle>) -> Result<usize, String> {
    let conn = db.lock();
    crate::spotify::store::clear(&conn).map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn get_spotify_config(db: State<'_, DbHandle>) -> crate::spotify::macos::SpotifyConfig {
    crate::spotify::macos::load_config(&db)
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn set_spotify_config(
    db: State<'_, DbHandle>,
    config: crate::spotify::macos::SpotifyConfig,
) -> Result<(), String> {
    crate::spotify::macos::save_config(&db, config)
}

/// System Settings → Privacy & Security → Automation.
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn spotify_open_automation_settings() -> Result<(), String> {
    std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Automation")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

// ── GitHub analytics (`github` command; reference docs/github.md) ───────────

async fn gh_blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("github: {e}"))?
}

/// Connection, cache age, rate limit, login state. Never a token.
#[tauri::command]
pub async fn github_status(db: State<'_, DbHandle>) -> Result<crate::github::service::Status, String> {
    let db = db.inner().clone();
    gh_blocking(move || Ok(crate::github::service::status(&db))).await
}

/// Start the browser login (device flow): returns the code to type.
#[tauri::command]
pub async fn github_device_start(db: State<'_, DbHandle>) -> Result<crate::github::service::DeviceView, String> {
    let db = db.inner().clone();
    gh_blocking(move || crate::github::service::device_start(&db)).await
}

#[tauri::command]
pub fn github_device_cancel() {
    crate::github::service::device_cancel();
}

#[tauri::command]
pub async fn github_disconnect(db: State<'_, DbHandle>) -> Result<(), String> {
    let db = db.inner().clone();
    gh_blocking(move || {
        crate::github::service::disconnect(&db);
        Ok(())
    })
    .await
}

/// Refresh if due (`force` = the user asked; still gated by the rate limit).
#[tauri::command]
pub async fn github_refresh(
    db: State<'_, DbHandle>,
    force: bool,
) -> Result<crate::github::service::RefreshResult, String> {
    let db = db.inner().clone();
    gh_blocking(move || crate::github::service::refresh(&db, force)).await
}

/// The dashboard from the local history (None = nothing fetched yet).
#[tauri::command]
pub async fn github_dashboard(
    db: State<'_, DbHandle>,
    range: String,
    sort: crate::github::SortKey,
) -> Result<Option<crate::github::service::Dashboard>, String> {
    use crate::github::service as s;
    let db = db.inner().clone();
    gh_blocking(move || {
        let Some(user) = s::user_id(&db) else { return Ok(None) };
        let conn = db.lock();
        s::build_dashboard(&conn, user, s::now_ms(), s::range_ms(&range), sort).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn github_repo(
    db: State<'_, DbHandle>,
    query: String,
    range: String,
) -> Result<crate::github::service::RepoDetail, String> {
    use crate::github::service as s;
    let db = db.inner().clone();
    gh_blocking(move || s::repo_detail(&db, &query, s::range_ms(&range))).await
}

/// Commit activity, releases, languages and traffic of one repository —
/// cached a day; fetched on demand, so the detail never waits for it.
#[tauri::command]
pub async fn github_repo_extras(
    db: State<'_, DbHandle>,
    query: String,
) -> Result<crate::github::service::RepoExtras, String> {
    let db = db.inner().clone();
    gh_blocking(move || crate::github::service::repo_extras(&db, &query)).await
}

/// Write `github-<login>-<date>.json|csv` to Downloads and reveal it.
#[tauri::command]
pub async fn github_export(
    db: State<'_, DbHandle>,
    format: String,
    include_private: bool,
) -> Result<String, String> {
    use crate::github::service as s;
    let db = db.inner().clone();
    gh_blocking(move || {
        let user = s::user_id(&db).ok_or_else(|| crate::github::ERR_NOT_CONNECTED.to_string())?;
        let login = crate::settings::get(&db, "github.login").ok().flatten().unwrap_or_else(|| "github".into());
        let (text, ext) = {
            let conn = db.lock();
            s::export_text(&conn, user, &login, &format, include_private, s::now_ms())?
        };
        let dir = dirs::download_dir().ok_or_else(|| "Kein Downloads-Ordner".to_string())?;
        let stem = format!("github-{}-{}", login, chrono::Local::now().format("%Y-%m-%d"));
        let name = crate::spotify::export::free_name(&stem, ext, |n| dir.join(n).exists());
        let out = dir.join(name);
        std::fs::write(&out, text).map_err(|e| format!("Schreiben fehlgeschlagen: {e}"))?;
        reveal_in_file_manager(&out);
        Ok(out.display().to_string())
    })
    .await
}

#[tauri::command]
pub fn get_github_config(db: State<'_, DbHandle>) -> crate::github::service::GithubConfig {
    crate::github::service::GithubConfig::load(&db)
}

#[tauri::command]
pub fn set_github_config(
    db: State<'_, DbHandle>,
    config: crate::github::service::GithubConfig,
) -> Result<crate::github::service::GithubConfig, String> {
    config.save(&db)?;
    Ok(crate::github::service::GithubConfig::load(&db))
}


// ── meeting: live transcription of microphone + system audio ────────────────

#[tauri::command]
pub async fn meeting_start(
    db: State<'_, DbHandle>,
    sources: Option<Vec<transcribe_protocol::Source>>,
) -> Result<crate::meeting::MeetingState, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::meeting::start(&db, sources))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn meeting_stop() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(crate::meeting::stop).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn meeting_status() -> crate::meeting::MeetingState {
    crate::meeting::status()
}

#[tauri::command]
pub async fn meeting_set_source(source: transcribe_protocol::Source, on: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::meeting::set_source(source, on))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn meeting_sessions(db: State<'_, DbHandle>) -> Result<Vec<transcribe_protocol::session::SessionSummary>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || crate::meeting::sessions(&db))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_meeting_config(db: State<'_, DbHandle>) -> crate::meeting::MeetingConfig {
    crate::meeting::MeetingConfig::load(&db)
}

#[tauri::command]
pub fn set_meeting_config(
    app: AppHandle,
    db: State<'_, DbHandle>,
    config: crate::meeting::MeetingConfig,
) -> Result<crate::meeting::MeetingConfig, String> {
    let cfg = config.normalized();
    let before = crate::meeting::MeetingConfig::load(&db).lang;
    cfg.save(&db)?;
    crate::meeting_ui::apply_config(&app, &cfg);
    // A running meeting follows a language change at once, no restart.
    if cfg.lang != before {
        crate::meeting::set_lang(cfg.lang)?;
    }
    Ok(cfg)
}

/// What is transcribing right now (`meeting` / `dictation` / `file`), so the
/// popup can reopen its panel.
#[tauri::command]
pub fn active_transcription() -> Option<&'static str> {
    crate::meeting::active_kind(
        crate::meeting::is_running(),
        crate::live_transcribe::is_active(),
        crate::transcribe::status().is_some_and(|j| j.is_active()),
    )
}

/// Change a running dictation's language (`de` / `en` / `auto`).
#[tauri::command]
pub fn transcribe_live_set_lang(language: Option<String>) -> Result<Option<crate::live_transcribe::LiveJob>, String> {
    crate::live_transcribe::set_lang(language)
}

/// The ticker's own buttons: mode (`bar`/`mini`/`max`), switch it off,
/// remember where it was dragged, or dock it again.
#[derive(Debug, serde::Deserialize)]
pub struct TickerPatch {
    pub mode: Option<String>,
    pub visible: Option<bool>,
    #[serde(default)]
    pub save_place: bool,
    #[serde(default)]
    pub reset_place: bool,
}

#[tauri::command]
pub fn ticker_update(
    app: AppHandle,
    db: State<'_, DbHandle>,
    patch: TickerPatch,
) -> Result<crate::meeting::MeetingConfig, String> {
    let mut cfg = crate::meeting::MeetingConfig::load(&db);
    if let Some(m) = patch.mode {
        cfg.ticker.mode = m;
    }
    if let Some(v) = patch.visible {
        cfg.ticker.visible = v;
    }
    if patch.reset_place {
        cfg.ticker.place = None;
    }
    if patch.save_place {
        if let Some(p) = crate::ticker::current_place(&app) {
            cfg.ticker.place = Some(p);
        }
    }
    let cfg = cfg.normalized();
    cfg.save(&db)?;
    crate::meeting_ui::apply_config(&app, &cfg);
    Ok(cfg)
}

#[tauri::command]
pub fn meeting_model_status() -> Vec<crate::meeting::ModelStatus> {
    crate::meeting::model_status()
}

#[tauri::command]
pub async fn meeting_model_download(model: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::meeting::download_model(&model))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn meeting_model_cancel() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(crate::meeting::cancel_download).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn meeting_input_devices() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(crate::meeting::input_devices).await.map_err(|e| e.to_string())
}

/// Connected displays, for the ticker's screen choice.
#[tauri::command]
pub fn meeting_displays(app: AppHandle) -> Vec<String> {
    crate::ticker::display_names(&app)
}

#[cfg(test)]
mod capture_popup_tests {
    use super::capture_keeps_popup;

    #[test]
    fn only_the_shortcut_keeps_an_open_popup() {
        assert!(capture_keeps_popup(true, true));
        assert!(!capture_keeps_popup(true, false), "nothing to keep");
        assert!(!capture_keeps_popup(false, true), "a shot asked for inside the popup hides it");
    }

    #[test]
    fn the_shortcut_and_the_tray_keep_the_popup_the_popups_own_commands_do_not() {
        let hotkey = include_str!("hotkey.rs");
        let cli = include_str!("cli_dispatch.rs");
        assert!(hotkey.contains("run_screenshot_pipeline_keeping_popup(&app)"));
        assert!(cli.contains("run_screenshot_pipeline_keeping_popup(&app)"));
        let own = include_str!("commands.rs");
        let ipc = own.split("pub async fn screenshot_region").nth(1).unwrap();
        assert!(ipc[..300].contains("run_screenshot_pipeline(&app)"));
        // While the popup is kept, losing focus must not arm its Esc watcher.
        assert!(include_str!("lib.rs").contains("!hotkey::CAPTURE_KEEPS_POPUP.load(Ordering::Relaxed)"));
    }
}

/// The macOS services the app offers ("IR: …"), for Settings. Empty where
/// there are none.
#[tauri::command]
pub fn services_list() -> Vec<crate::services::ServiceView> {
    if cfg!(target_os = "macos") {
        crate::services::views()
    } else {
        Vec::new()
    }
}

/// Have macOS read the services again, then open the place where they are
/// switched on and off (System Settings → Keyboard → Keyboard Shortcuts).
#[tauri::command]
pub async fn services_refresh(open_settings: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        tauri::async_runtime::spawn_blocking(move || {
            crate::services::refresh();
            if open_settings {
                let _ = std::process::Command::new("/usr/bin/open")
                    .arg("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
                    .status();
            }
        })
        .await
        .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = open_settings;
        Ok(())
    }
}

/// What a macOS service left for the popup (a command, or text for a new
/// snippet). Taken once.
#[tauri::command]
pub fn services_take_handoff() -> Option<crate::services::Handoff> {
    crate::services::take_handoff()
}

// ── Automations (`automation/`) ─────────────────────────────────────────

/// Connected displays — macOS knows them, elsewhere a run never starts.
fn automation_displays() -> Vec<crate::automation::Display> {
    #[cfg(target_os = "macos")]
    {
        crate::automation::macos::displays()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

#[derive(serde::Serialize)]
pub struct AutomationView {
    list: Vec<crate::automation::Automation>,
    status: crate::automation::runner::Status,
    /// Ids of automations with a script not approved on this Mac.
    unapproved: Vec<String>,
}

fn automation_view(db: &DbHandle, list: Vec<crate::automation::Automation>) -> AutomationView {
    let unapproved = list
        .iter()
        .filter(|a| crate::actions::unapproved(db, &crate::automation::script_hashes(std::slice::from_ref(*a))))
        .map(|a| a.id.clone())
        .collect();
    AutomationView { list, status: crate::automation::runner::status(), unapproved }
}

#[tauri::command]
pub async fn automation_list(db: State<'_, DbHandle>) -> Result<AutomationView, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let list = crate::automation::load(&db);
        automation_view(&db, list)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Emitted after every save/delete so the search bar re-reads the keywords.
pub const AUTOMATION_CHANGED_EVENT: &str = "automation-changed";

/// `builtins`: the search bar's own keywords (aliases and hidden triggers
/// included) — an automation keyword may not take one of them.
#[tauri::command]
pub async fn automation_save(
    app: AppHandle,
    db: State<'_, DbHandle>,
    automation: crate::automation::Automation,
    builtins: Option<Vec<String>>,
) -> Result<AutomationView, String> {
    let db = db.inner().clone();
    let view = tauri::async_runtime::spawn_blocking(move || {
        let list = crate::automation::save(&db, automation, &automation_displays(), &builtins.unwrap_or_default())?;
        Ok::<_, String>(automation_view(&db, list))
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit(AUTOMATION_CHANGED_EVENT, ());
    Ok(view)
}

#[tauri::command]
pub async fn automation_delete(app: AppHandle, db: State<'_, DbHandle>, id: String) -> Result<AutomationView, String> {
    let db = db.inner().clone();
    let view = tauri::async_runtime::spawn_blocking(move || {
        let list = crate::automation::delete(&db, &id)?;
        Ok::<_, String>(automation_view(&db, list))
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit(AUTOMATION_CHANGED_EVENT, ());
    Ok(view)
}

/// Start a stored automation: the popup goes away first, so the target app
/// has the focus when the first step runs. `text` fills `{text}` in its
/// paste steps — in a copy; the stored automation never changes.
#[tauri::command]
pub async fn automation_run(
    app: AppHandle,
    db: State<'_, DbHandle>,
    id: String,
    text: Option<String>,
) -> Result<(), String> {
    let db = db.inner().clone();
    let list = tauri::async_runtime::spawn_blocking(move || crate::automation::load(&db))
        .await
        .map_err(|e| e.to_string())?;
    let stored = list.into_iter().find(|a| a.id == id).ok_or_else(|| crate::i18n::t("auto.err.not_found"))?;
    let mut a = crate::automation::render(&stored, text.as_deref())?;
    crate::automation::validate(&mut a, &automation_displays())?;
    let dbh = app.state::<DbHandle>().inner().clone();
    if crate::actions::unapproved(&dbh, &crate::automation::script_hashes(std::slice::from_ref(&a))) {
        return Err(crate::i18n::t("act.err.not_approved"));
    }
    crate::automation::runner::start(&app, a)?;
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || crate::hotkey::hide_popup(&app2));
    Ok(())
}

#[tauri::command]
pub fn automation_stop() {
    crate::automation::runner::cancel();
}

#[tauri::command]
pub fn automation_status() -> crate::automation::runner::Status {
    crate::automation::runner::status()
}
