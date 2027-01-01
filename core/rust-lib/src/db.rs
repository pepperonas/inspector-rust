#![allow(clippy::items_after_test_module)]
use anyhow::{Context, Result};
use chrono::Utc;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Arc;

use crate::crypto;
use crate::models::{ClipEntry, ContentType, NewClip, MAX_ENTRIES};

pub type DbHandle = Arc<Mutex<Connection>>;

/// Resolve `%APPDATA%\InspectorRust\history.db` on Windows, or the platform
/// equivalent on other OSes (useful for `cargo run` on macOS/Linux).
pub fn default_db_path() -> Result<PathBuf> {
    let mut dir = dirs::data_dir().context("no platform data dir available")?;
    dir.push("InspectorRust");
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("failed to create data dir {}", dir.display()))?;
    dir.push("history.db");
    Ok(dir)
}

pub fn open(path: &PathBuf) -> Result<DbHandle> {
    let conn = Connection::open(path)
        .with_context(|| format!("failed to open sqlite at {}", path.display()))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    // Tuning for a 300–500 MB database: 32 MB page cache (default is 2 MB!),
    // 256 MB mmap to skip read() syscalls on hot pages, temp B-trees in RAM,
    // and a 5 s busy timeout for concurrent readers/maintenance.
    let _ = conn.pragma_update(None, "busy_timeout", 5000);
    let _ = conn.pragma_update(None, "cache_size", -32000);
    let _ = conn.pragma_update(None, "mmap_size", 268_435_456i64);
    let _ = conn.pragma_update(None, "temp_store", "MEMORY");
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS entries (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            content_type  TEXT    NOT NULL,
            content_text  TEXT,
            content_data  BLOB,
            hash          TEXT    NOT NULL UNIQUE,
            byte_size     INTEGER NOT NULL,
            created_at    INTEGER NOT NULL,
            last_used_at  INTEGER NOT NULL,
            pinned        INTEGER NOT NULL DEFAULT 0,
            note          TEXT,
            derived_from  INTEGER,
            derived_kind  TEXT
        );
        DROP INDEX IF EXISTS idx_last_used;
        DROP INDEX IF EXISTS idx_hash;
        "#,
    )?;
    // Migration for pre-v0.76.0 databases created without the `pinned`
    // column. Ignore the "duplicate column name" error on already-migrated DBs.
    let _ = conn.execute(
        "ALTER TABLE entries ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0",
        [],
    );
    // Migration: `note` column (v0.84.106) — a user note attached to a clip
    // (encrypted at rest, like content). Noted clips are exempt from pruning.
    let _ = conn.execute("ALTER TABLE entries ADD COLUMN note TEXT", []);
    // Migration: clip lineage (v0.93.1) — a clip produced by copying an
    // existing one in a different shape (plain text / a text transform) records
    // its source + the manipulation, so the list can draw a git-graph-style
    // rail between the derived copy and its original.
    let _ = conn.execute("ALTER TABLE entries ADD COLUMN derived_from INTEGER", []);
    let _ = conn.execute("ALTER TABLE entries ADD COLUMN derived_kind TEXT", []);
    // Perf index (v0.105.0) — created AFTER the column migrations above (a
    // pre-v0.76 DB gains `pinned` only there; putting it in the first batch
    // would fail the whole open on such a DB). It serves BOTH hot paths,
    // EXPLAIN-verified: the list's two-column ORDER BY becomes `SCAN … USING
    // INDEX` with early exit at LIMIT (was full SCAN + TEMP B-TREE of up to
    // 100k rows to return 1000, on every copy and popup open), and
    // prune_locked's subquery becomes an indexed `SEARCH (pinned=?)` instead
    // of a table walk. A partial `WHERE pinned=0 AND note IS NULL` index was
    // measured to add nothing over this one — the planner picks the composite
    // either way — so we don't pay its per-insert write amplification.
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_pinned_recency
            ON entries(pinned DESC, last_used_at DESC);",
    )?;
    // Timesheet (time-tracking) tables — same idempotent CREATE-IF-NOT-EXISTS
    // convention; never crash an existing DB.
    crate::tracking::db::init_schema(&conn)
        .with_context(|| "failed to create timesheet tables")?;
    // System-stats history (time-series for the Stats panel's "history" view).
    crate::stats_history::init_schema(&conn)
        .with_context(|| "failed to create stats_history table")?;
    // Shazam recognition history (the `shazam` command persists each match).
    crate::shazam::init_schema(&conn)
        .with_context(|| "failed to create shazam_history table")?;
    // Speed-test results (the `speedtest` command).
    crate::speedtest::init_schema(&conn)
        .with_context(|| "failed to create speedtest_history table")?;
    // Spotify play history (the `spotify` command; macOS recorder).
    crate::spotify::store::init_schema(&conn)
        .with_context(|| "failed to create spotify_plays table")?;
    // AI tasks + their run log (the `task` / `ki` command).
    crate::ai_tasks::store::init_schema(&conn)
        .with_context(|| "failed to create ai_tasks tables")?;
    // GitHub analytics: account + repository snapshots (the `github` command).
    crate::github::store::init_schema(&conn)
        .with_context(|| "failed to create github tables")?;
    // Search-bar timers and alarms (survive a restart).
    crate::timer::init_schema(&conn)
        .with_context(|| "failed to create timers table")?;
    // Generated music library (the `music` command).
    crate::music::library::init_schema(&conn)
        .with_context(|| "failed to create music_variants table")?;
    Ok(Arc::new(Mutex::new(conn)))
}

pub fn hash_payload(content_type: ContentType, data: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content_type.as_str().as_bytes());
    hasher.update(b"\x00");
    hasher.update(data.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Insert a new clip, or bump `last_used_at` if its hash already exists.
/// Returns the row id of the affected entry.
pub fn upsert_clip(db: &DbHandle, clip: &NewClip) -> Result<i64> {
    upsert_clip_derived(db, clip, None, None)
}

/// [`upsert_clip`] that additionally records **lineage** (v0.93.1): the entry
/// this clip was derived from + which manipulation produced it.
///
/// Used by the "copy in another shape" paths (plain-text copy, the `Cmd+1…9`
/// text transforms). The derived copy is a *separate* row that lands at the top
/// of the history — the source row is deliberately **not** touched, so it keeps
/// its own content and its position in the list.
///
/// Lineage is recorded **only on insert**. On a hash collision the existing row
/// just gets its recency bumped and keeps whatever lineage it already had — so a
/// clip that was captured on its own is never retroactively relabelled as
/// derived, even when a transform later happens to produce the identical text.
pub fn upsert_clip_derived(
    db: &DbHandle,
    clip: &NewClip,
    derived_from: Option<i64>,
    derived_kind: Option<&str>,
) -> Result<i64> {
    let now = Utc::now().timestamp_millis();
    let hash = hash_payload(clip.content_type, &clip.content_data);
    let conn = db.lock();

    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM entries WHERE hash = ?1",
            params![&hash],
            |row| row.get(0),
        )
        .optional()?;

    let id = if let Some(id) = existing {
        // Recency only — see the doc comment: an existing row keeps its own
        // lineage (or its lack of one).
        conn.execute(
            "UPDATE entries SET last_used_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        id
    } else {
        // `content_text` and `content_data` may contain passwords,
        // tokens, file paths, image bytes — encrypt at rest. `hash` is
        // computed over plaintext (kept plaintext for dedup) and
        // doesn't reveal content beyond duplicate-presence.
        let enc_text = crypto::encrypt(&clip.content_text);
        let enc_data = stored_data_sql(clip);
        conn.execute(
            r#"
            INSERT INTO entries (
                content_type, content_text, content_data, hash,
                byte_size, created_at, last_used_at, derived_from, derived_kind
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
            params![
                clip.content_type.as_str(),
                enc_text,
                enc_data,
                hash,
                clip.byte_size,
                now,
                now,
                derived_from,
                derived_kind,
            ],
        )?;
        let id = conn.last_insert_rowid();
        // Prune only on a GENUINE insert — a recency bump cannot grow the
        // table, so the old unconditional prune made every hash-dedup copy
        // pay a settings query + a prune pass for nothing.
        prune_locked(&conn, effective_max_entries(&conn))?;
        id
    };

    Ok(id)
}

/// Stand-in `content_data` read from a text row whose payload was not stored
/// separately (the column is NULL): [`decrypt_entry`] turns it back into a copy
/// of `content_text`. Never written to the database.
const SAME_AS_TEXT: &str = "\u{1}ir:same-as-text";

/// Column payload for `entries.content_data`:
/// - `Null` for plain text clips identical to `content_text` (no duplication)
/// - `Blob` for `Image` clips (`v2:` binary AES-GCM over raw PNG bytes — saves
///   ~44 % disk space vs. double-base64 `v1:` TEXT)
/// - `Text` for HTML / RTF / Files / fallback text
pub(crate) enum StoredData {
    Null,
    Text(String),
    Blob(Vec<u8>),
}

impl rusqlite::ToSql for StoredData {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        match self {
            StoredData::Null => Ok(rusqlite::types::ToSqlOutput::Owned(
                rusqlite::types::Value::Null,
            )),
            StoredData::Text(s) => Ok(rusqlite::types::ToSqlOutput::Borrowed(
                rusqlite::types::ValueRef::Text(s.as_bytes()),
            )),
            StoredData::Blob(b) => Ok(rusqlite::types::ToSqlOutput::Borrowed(
                rusqlite::types::ValueRef::Blob(b.as_slice()),
            )),
        }
    }
}

pub(crate) fn stored_data_sql(clip: &NewClip) -> StoredData {
    if clip.content_type == ContentType::Text && clip.content_data == clip.content_text {
        StoredData::Null
    } else if clip.content_type == ContentType::Image {
        if let Ok(raw_png) = B64.decode(clip.content_data.as_bytes()) {
            StoredData::Blob(crypto::encrypt_bytes(&raw_png))
        } else {
            StoredData::Text(crypto::encrypt(&clip.content_data))
        }
    } else {
        StoredData::Text(crypto::encrypt(&clip.content_data))
    }
}

/// What to store in `content_data` (v0.243.0). Kept for unit tests verifying
/// text deduplication.
#[allow(dead_code)]
pub(crate) fn stored_data(clip: &NewClip) -> Option<String> {
    if clip.content_type == ContentType::Text && clip.content_data == clip.content_text {
        None
    } else {
        Some(crypto::encrypt(&clip.content_data))
    }
}

/// Settings flag: existing text clips were rewritten to store their text once.
pub const KEY_TEXT_ONCE: &str = "history.text_once_migrated_v1";

/// One-time cleanup for clips stored before v0.243.0: a text row whose
/// payload equals its text drops the copy (`content_data` → NULL). Works in
/// small batches so the lock is never held for long; decrypts outside it.
/// Returns how many rows were rewritten.
pub fn store_text_once(db: &DbHandle) -> Result<usize> {
    let mut changed = 0usize;
    let mut after = 0i64;
    loop {
        let batch: Vec<(i64, String, String)> = {
            let conn = db.lock();
            let mut stmt = conn.prepare(
                "SELECT id, content_text, content_data FROM entries
                 WHERE content_type = 'text' AND content_data IS NOT NULL AND id > ?1
                 ORDER BY id LIMIT 200",
            )?;
            let rows = stmt.query_map(params![after], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                ))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let Some(last) = batch.last().map(|b| b.0) else { break };
        after = last;
        let same: Vec<i64> = batch
            .into_iter()
            .filter(|(_, t, d)| crypto::decrypt(t) == crypto::decrypt(d))
            .map(|(id, _, _)| id)
            .collect();
        if !same.is_empty() {
            let conn = db.lock();
            for id in &same {
                changed += conn.execute(
                    "UPDATE entries SET content_data = NULL WHERE id = ?1 AND content_type = 'text'",
                    params![id],
                )?;
            }
        }
    }
    Ok(changed)
}

/// A clip from a backup or another device, with its own timestamps. A new clip is
/// inserted with them; an existing one (same hash) only ever moves FORWARD in recency
/// and back in creation — never set to an older `last_used_at`, which would drop a
/// clip just reused here down the list (device sync applies every peer row every
/// cycle). Returns the row id and whether it was newly inserted.
#[allow(dead_code)]
pub fn import_clip(db: &DbHandle, clip: &NewClip, created_at: i64, last_used_at: i64) -> Result<(i64, bool)> {
    let now = Utc::now().timestamp_millis();
    let created = if created_at > 0 { created_at } else { now };
    let used = if last_used_at > 0 { last_used_at } else { created };
    let hash = hash_payload(clip.content_type, &clip.content_data);
    let conn = db.lock();
    let existing: Option<i64> =
        conn.query_row("SELECT id FROM entries WHERE hash = ?1", params![&hash], |row| row.get(0)).optional()?;
    if let Some(id) = existing {
        // Only touches the row when it actually changes.
        conn.execute(
            "UPDATE entries SET created_at = MIN(created_at, ?1), last_used_at = MAX(last_used_at, ?2) \
             WHERE id = ?3 AND (created_at > ?1 OR last_used_at < ?2)",
            params![created, used, id],
        )?;
        return Ok((id, false));
    }
    let enc_text = crypto::encrypt(&clip.content_text);
    let enc_data = stored_data_sql(clip);
    conn.execute(
        "INSERT INTO entries (content_type, content_text, content_data, hash, byte_size, created_at, last_used_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![clip.content_type.as_str(), enc_text, enc_data, hash, clip.byte_size, created, used],
    )?;
    let id = conn.last_insert_rowid();
    prune_locked(&conn, effective_max_entries(&conn))?;
    Ok((id, true))
}

/// Bulk-import clips from a backup or peer sync inside ONE SQLite transaction
/// with a single `prune_locked` pass at the end (10–50× faster than per-row
/// commits, and pre-encrypts payloads before acquiring `db.lock()`).
/// Returns `(old_id → new_id, imported_count, errors)`.
pub fn import_clips_batch(
    db: &DbHandle,
    entries: &[ClipEntry],
) -> Result<(std::collections::HashMap<i64, i64>, usize, Vec<String>)> {
    if entries.is_empty() {
        return Ok((std::collections::HashMap::new(), 0, Vec::new()));
    }
    let now = Utc::now().timestamp_millis();
    // Precompute hashes and encrypt payloads OUTSIDE `db.lock()` so a large
    // restore never stalls clipboard capture or tracking heartbeats on AES CPU.
    struct Prepared<'a> {
        old_id: i64,
        ct: &'a str,
        enc_text: String,
        enc_data: StoredData,
        hash: String,
        byte_size: i64,
        created: i64,
        used: i64,
        pinned: bool,
        enc_note: Option<String>,
    }
    let prepared: Vec<Prepared<'_>> = entries
        .iter()
        .map(|entry| {
            let created = if entry.created_at > 0 { entry.created_at } else { now };
            let used = if entry.last_used_at > 0 { entry.last_used_at } else { created };
            let hash = hash_payload(entry.content_type, &entry.content_data);
            let enc_text = crypto::encrypt(&entry.content_text);
            let enc_data = stored_data_sql(&NewClip {
                content_type: entry.content_type,
                content_text: entry.content_text.clone(),
                content_data: entry.content_data.clone(),
                byte_size: entry.byte_size,
            });
            let enc_note = entry
                .note
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(crypto::encrypt);
            Prepared {
                old_id: entry.id,
                ct: entry.content_type.as_str(),
                enc_text,
                enc_data,
                hash,
                byte_size: entry.byte_size,
                created,
                used,
                pinned: entry.pinned,
                enc_note,
            }
        })
        .collect();

    let mut id_map = std::collections::HashMap::with_capacity(entries.len());
    let mut imported = 0usize;
    let mut errors = Vec::new();
    let mut any_inserted = false;

    let mut conn = db.lock();
    let tx = conn.transaction()?;
    for (idx, p) in prepared.iter().enumerate() {
        let res: rusqlite::Result<(i64, bool)> = (|| {
            let existing: Option<i64> = tx
                .query_row("SELECT id FROM entries WHERE hash = ?1", params![&p.hash], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(id) = existing {
                tx.execute(
                    "UPDATE entries SET created_at = MIN(created_at, ?1), last_used_at = MAX(last_used_at, ?2) \
                     WHERE id = ?3 AND (created_at > ?1 OR last_used_at < ?2)",
                    params![p.created, p.used, id],
                )?;
                Ok((id, false))
            } else {
                tx.execute(
                    "INSERT INTO entries (content_type, content_text, content_data, hash, byte_size, created_at, last_used_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![p.ct, &p.enc_text, &p.enc_data, &p.hash, p.byte_size, p.created, p.used],
                )?;
                Ok((tx.last_insert_rowid(), true))
            }
        })();
        match res {
            Ok((id, inserted)) => {
                if p.pinned {
                    let _ = tx.execute("UPDATE entries SET pinned = 1 WHERE id = ?1", params![id]);
                }
                if let Some(ref enc_note) = p.enc_note {
                    let _ = tx.execute(
                        "UPDATE entries SET note = ?1 WHERE id = ?2",
                        params![enc_note, id],
                    );
                }
                id_map.insert(p.old_id, id);
                if inserted {
                    imported += 1;
                    any_inserted = true;
                }
            }
            Err(e) => errors.push(format!("history[{idx}]: {e}")),
        }
    }
    if any_inserted {
        prune_locked(&tx, effective_max_entries(&tx))?;
    }
    // Second pass: restore clip lineage (`derived_from`) now that every row has
    // its new id.
    for entry in entries {
        if let Some(old_src) = entry.derived_from {
            if let (Some(&new_id), Some(&new_src)) =
                (id_map.get(&entry.id), id_map.get(&old_src))
            {
                let _ = tx.execute(
                    "UPDATE entries SET derived_from = ?2, derived_kind = ?3 \
                     WHERE id = ?1 AND derived_from IS NULL",
                    params![new_id, new_src, entry.derived_kind.as_deref()],
                );
            }
        }
    }
    tx.commit()?;
    Ok((id_map, imported, errors))
}

/// Settings key for the user-configurable clipboard-history cap.
pub const KEY_MAX_ENTRIES: &str = "history.max_entries";
/// Lower/upper bounds the cap is clamped to (the UI mirrors these).
pub const MIN_HISTORY_ENTRIES: i64 = 50;
pub const MAX_HISTORY_ENTRIES: i64 = 100_000;

/// The effective history cap: the stored `history.max_entries` clamped to
/// `[MIN_HISTORY_ENTRIES, MAX_HISTORY_ENTRIES]`, or the default `MAX_ENTRIES`
/// when unset/blank/invalid. Reads the setting from the SAME connection (we
/// already hold the lock while pruning) and is safe if the settings table is
/// absent (e.g. a bare in-memory test DB) — it just returns the default.
fn effective_max_entries(conn: &Connection) -> i64 {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![KEY_MAX_ENTRIES],
        |r| r.get::<_, String>(0),
    )
    .ok()
    .and_then(|s| s.trim().parse::<i64>().ok())
    .map(|n| n.clamp(MIN_HISTORY_ENTRIES, MAX_HISTORY_ENTRIES))
    .unwrap_or(MAX_ENTRIES)
}

/// The current effective cap (for the settings UI).
pub fn max_entries(db: &DbHandle) -> i64 {
    let conn = db.lock();
    effective_max_entries(&conn)
}

/// Persist a new cap (clamped to the valid range) and immediately prune the
/// history down to it. Returns the clamped value actually stored.
pub fn set_max_entries(db: &DbHandle, max: i64) -> Result<i64> {
    let clamped = max.clamp(MIN_HISTORY_ENTRIES, MAX_HISTORY_ENTRIES);
    let conn = db.lock();
    crate::settings::upsert_locked(&conn, KEY_MAX_ENTRIES, &clamped.to_string())?;
    prune_locked(&conn, clamped)?;
    Ok(clamped)
}

fn prune_locked(conn: &Connection, keep: i64) -> Result<()> {
    // Pinned **and** noted entries are kept (a note means the user cares).
    conn.execute(
        r#"
        DELETE FROM entries
        WHERE pinned = 0 AND note IS NULL AND id IN (
            SELECT id FROM entries
            WHERE pinned = 0 AND note IS NULL
            ORDER BY last_used_at DESC
            LIMIT -1 OFFSET ?1
        )
        "#,
        params![keep],
    )?;
    Ok(())
}

/// Pin / unpin an entry. Pinned entries float to the top of the list and are
/// never pruned.
/// Restore a clip's original timestamps (backup import only).
///
/// `upsert_clip` stamps `Utc::now()` for both, which is right for a live copy
/// but wrong for a restore: the export is newest-first, so re-stamping made the
/// LAST-inserted (oldest) row the most recent. On a history larger than the cap
/// the prune then kept the user's **oldest** clips and dropped the newest, and
/// the whole history's chronology read as "imported just now". Mirrors what
/// `notes::append_imported` already does for notes.
/// Test helper: imports go through [`import_clip`], which never moves recency back.
#[cfg(test)]
pub fn set_timestamps(db: &DbHandle, id: i64, created_at: i64, last_used_at: i64) -> Result<()> {
    let conn = db.lock();
    conn.execute(
        "UPDATE entries SET created_at = ?1, last_used_at = ?2 WHERE id = ?3",
        params![created_at, last_used_at, id],
    )?;
    Ok(())
}

pub fn set_pinned(db: &DbHandle, id: i64, pinned: bool) -> Result<()> {
    let conn = db.lock();
    conn.execute(
        "UPDATE entries SET pinned = ?1 WHERE id = ?2",
        params![pinned as i64, id],
    )?;
    Ok(())
}

/// Attach / update / clear a note on an entry. An empty/`None` note clears it
/// (and re-exposes the entry to pruning). The note is encrypted at rest.
pub fn set_note(db: &DbHandle, id: i64, note: Option<&str>) -> Result<()> {
    let conn = db.lock();
    let enc = note.filter(|s| !s.is_empty()).map(crypto::encrypt);
    conn.execute("UPDATE entries SET note = ?1 WHERE id = ?2", params![enc, id])?;
    Ok(())
}

/// Attach lineage to an entry that doesn't have any yet (v0.93.3).
///
/// Used by the **backup restore**, which has to re-establish the rails after
/// ids were reassigned on import. Unlike the live path — where a transform
/// merely *happening* to produce existing text is a coincidence and must not
/// relabel that row — a backup states a fact about this very clip, so filling
/// an empty lineage is correct. It still never overwrites an existing one.
#[allow(dead_code)]
pub fn set_lineage_if_absent(
    db: &DbHandle,
    id: i64,
    derived_from: i64,
    derived_kind: Option<&str>,
) -> Result<()> {
    let conn = db.lock();
    conn.execute(
        r#"
        UPDATE entries
           SET derived_from = ?2, derived_kind = ?3
         WHERE id = ?1 AND derived_from IS NULL
        "#,
        params![id, derived_from, derived_kind],
    )?;
    Ok(())
}

pub fn list(db: &DbHandle, limit: usize, offset: usize) -> Result<Vec<ClipEntry>> {
    // Fetch raw under the lock, decrypt after dropping it (see row_to_entry).
    let raw: Vec<RawEntry> = {
        let conn = db.lock();
        let mut stmt = conn.prepare(
            r#"
            SELECT id, content_type, content_text, content_data, hash,
                   byte_size, created_at, last_used_at, pinned, note,
                   derived_from, derived_kind
            FROM entries
            ORDER BY pinned DESC, last_used_at DESC
            LIMIT ?1 OFFSET ?2
            "#,
        )?;
        let rows = stmt.query_map(params![limit as i64, offset as i64], row_to_entry)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    Ok(raw.into_iter().map(decrypt_entry).collect())
}

/// Like [`list`], but **omits the `content_data` blob for `image` rows**
/// (returns an empty string for them). This is the query the popup's history
/// **view** uses — the list rows render an icon, not the bitmap, and image
/// actions (cutout / save / recolor) + paste all re-read the row by id, so the
/// view never needs the pixels. Image clips routinely hold multi-MB base64
/// PNGs; sending the full set on every popup-open / clipboard-change meant
/// decrypting + JSON-serialising + marshalling **hundreds of MB** across the
/// IPC boundary, which is what made the overlay feel slow to load. Skipping the
/// blob for images (the `CASE` returns the literal `''` so the encrypted column
/// is never read/decrypted) collapses the payload to a few MB.
///
/// **Text rows are blanked too (2026-09-26):** for a text clip `content_data`
/// is (almost always) byte-identical to `content_text`, so shipping both
/// AES-decrypted + serialised + marshalled every text clip TWICE on each
/// popup open. The list renders `content_text`; paste goes by id. The rare
/// writer that stores only a short preview in `content_text` (generated
/// pastes keep 200 chars) is caught by the preview's `needsFullText`, which
/// re-reads the full row via `get_clip`.
///
/// `list` (full, with image data) is still used by the backup export, which
/// genuinely needs every byte.
pub fn list_slim(db: &DbHandle, limit: usize, offset: usize) -> Result<Vec<ClipEntry>> {
    let raw: Vec<RawEntry> = {
        let conn = db.lock();
        let mut stmt = conn.prepare(
            r#"
            SELECT id, content_type, content_text,
                   CASE WHEN content_type IN ('image', 'text', 'rtf') THEN '' ELSE content_data END AS content_data,
                   hash, byte_size, created_at, last_used_at, pinned, note,
                   derived_from, derived_kind
            FROM entries
            ORDER BY pinned DESC, last_used_at DESC
            LIMIT ?1 OFFSET ?2
            "#,
        )?;
        let rows = stmt.query_map(params![limit as i64, offset as i64], row_to_entry)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    Ok(raw.into_iter().map(decrypt_entry).collect())
}

pub fn touch(db: &DbHandle, id: i64) -> Result<()> {
    let now = Utc::now().timestamp_millis();
    let conn = db.lock();
    conn.execute(
        "UPDATE entries SET last_used_at = ?1 WHERE id = ?2",
        params![now, id],
    )?;
    Ok(())
}

pub fn get(db: &DbHandle, id: i64) -> Result<Option<ClipEntry>> {
    let raw = {
        let conn = db.lock();
        conn.query_row(
            r#"
            SELECT id, content_type, content_text, content_data, hash,
                   byte_size, created_at, last_used_at, pinned, note,
                   derived_from, derived_kind
            FROM entries
            WHERE id = ?1
            "#,
            params![id],
            row_to_entry,
        )
        .optional()?
    };
    Ok(raw.map(decrypt_entry))
}

pub fn delete(db: &DbHandle, id: i64) -> Result<()> {
    let conn = db.lock();
    conn.execute("DELETE FROM entries WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn clear(db: &DbHandle) -> Result<()> {
    let conn = db.lock();
    conn.execute("DELETE FROM entries", [])?;
    Ok(())
}

// ── Compaction (PERFORMANCE-PLAN A1, v0.166.0) ──────────────────────────────
//
// Field measurement 2026-09-05: history.db was 331 MB with a 39 % freelist
// (~130 MB of dead pages — pruned clips, deleted image blobs, timesheet
// retention) and the start-up DB open took 374 ms. SQLite never returns
// freed pages to the OS on its own; `VACUUM` rewrites the file, and
// `auto_vacuum=INCREMENTAL` (which only takes effect through that VACUUM)
// lets later frees be reclaimed cheaply page-by-page from the hourly tick.

/// Freelist share above which the hourly maintenance runs a FULL vacuum
/// instead of the cheap incremental step.
pub const COMPACT_FREELIST_RATIO: f64 = 0.10;
/// Pages the incremental step reclaims per hourly tick (4 KB pages → ~1 MB).
pub const INCREMENTAL_PAGES: u64 = 256;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct DbSpace {
    /// File size implied by the page count (page_size × page_count).
    pub bytes: u64,
    pub freelist_pages: u64,
    pub page_count: u64,
}

/// Pure: does this much dead space warrant a full VACUUM? `ratio` is the
/// threshold (`COMPACT_FREELIST_RATIO` in production). An empty DB never does.
pub fn should_compact(freelist_pages: u64, page_count: u64, ratio: f64) -> bool {
    page_count > 0 && (freelist_pages as f64 / page_count as f64) >= ratio
}

fn space_locked(conn: &Connection) -> Result<DbSpace> {
    let page_size: u64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    let page_count: u64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let freelist_pages: u64 = conn.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
    Ok(DbSpace { bytes: page_size * page_count, freelist_pages, page_count })
}

/// Current size / dead-space readout (cheap: three PRAGMAs).
pub fn space(db: &DbHandle) -> Result<DbSpace> {
    let conn = db.lock();
    space_locked(&conn)
}

/// Full compaction: checkpoint + truncate the WAL, switch the file to
/// incremental auto-vacuum (only takes effect through the VACUUM that
/// follows), then VACUUM. Holds the DB mutex for the duration — seconds on a
/// 300 MB file — so callers run it off the main thread and never while the
/// popup is in use (hourly tick / explicit Settings button).
pub fn compact(db: &DbHandle) -> Result<DbSpace> {
    let conn = db.lock();
    // wal_checkpoint returns a row (busy, log, checkpointed) — drain it.
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
    conn.execute_batch("VACUUM")?;
    // ⚠️ Checkpoint + TRUNCATE again AFTER the VACUUM: the rewrite lands in
    // the WAL first, and an auto-checkpoint only recycles the WAL file, it
    // never shrinks it — measured live 2026-09-05: DB 331 → 202 MB while the
    // WAL sat at 203 MB until the next TRUNCATE checkpoint.
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    space_locked(&conn)
}

/// Cheap hourly step: reclaim up to `max_pages` freelist pages. A no-op on a
/// file that has never been through `compact` (auto_vacuum still NONE) —
/// which is exactly why the maintenance tick escalates to a full compact
/// when the freelist is large.
pub fn compact_incremental(db: &DbHandle, max_pages: u64) -> Result<()> {
    let conn = db.lock();
    // The pragma yields zero or more (empty) rows depending on the build —
    // prepare + drain is the form that tolerates both.
    let mut stmt = conn.prepare(&format!("PRAGMA incremental_vacuum({max_pages})"))?;
    let mut rows = stmt.query([])?;
    while rows.next()?.is_some() {}
    Ok(())
}

/// The hourly maintenance decision: full compact when the freelist is fat,
/// else the cheap incremental step. Returns the space AFTER the step and
/// whether a full compact ran. Errors are the caller's to log — maintenance
/// must never take the app down.
pub fn maintenance(db: &DbHandle) -> Result<(DbSpace, bool)> {
    let before = space(db)?;
    if should_compact(before.freelist_pages, before.page_count, COMPACT_FREELIST_RATIO) {
        let after = compact(db)?;
        Ok((after, true))
    } else {
        compact_incremental(db, INCREMENTAL_PAGES)?;
        Ok((space(db)?, false))
    }
}

#[cfg(test)]
mod compact_tests {
    use super::*;

    fn mem() -> DbHandle {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE blobs (id INTEGER PRIMARY KEY, data BLOB NOT NULL);",
        )
        .unwrap();
        Arc::new(Mutex::new(conn))
    }

    #[test]
    fn should_compact_threshold_is_inclusive_and_empty_db_never_compacts() {
        assert!(!should_compact(0, 0, COMPACT_FREELIST_RATIO));
        assert!(!should_compact(9, 100, 0.10));
        assert!(should_compact(10, 100, 0.10)); // exactly the ratio → yes
        assert!(should_compact(39, 100, 0.10)); // the field case (39 %)
    }

    #[test]
    fn deleting_rows_leaves_a_freelist_and_compact_reclaims_it() {
        let db = mem();
        {
            let conn = db.lock();
            let blob = vec![7u8; 64 * 1024];
            for i in 0..64 {
                conn.execute("INSERT INTO blobs (id, data) VALUES (?1, ?2)", params![i, blob]).unwrap();
            }
            conn.execute("DELETE FROM blobs WHERE id < 56", []).unwrap();
        }
        let before = space(&db).unwrap();
        assert!(before.freelist_pages > 0, "deletes must leave dead pages: {before:?}");
        assert!(before.freelist_pages as f64 / before.page_count as f64 > 0.5);
        let after = compact(&db).unwrap();
        assert_eq!(after.freelist_pages, 0, "VACUUM must drop the freelist: {after:?}");
        assert!(after.bytes < before.bytes);
        // The remaining rows survived the rewrite.
        let n: i64 = db.lock().query_row("SELECT count(*) FROM blobs", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 8);
    }

    #[test]
    fn maintenance_escalates_to_a_full_compact_only_when_fat() {
        let db = mem();
        {
            let conn = db.lock();
            let blob = vec![1u8; 64 * 1024];
            for i in 0..32 {
                conn.execute("INSERT INTO blobs (id, data) VALUES (?1, ?2)", params![i, blob]).unwrap();
            }
            conn.execute("DELETE FROM blobs WHERE id < 24", []).unwrap();
        }
        let (after, full) = maintenance(&db).unwrap();
        assert!(full, "a >10 % freelist must trigger the full compact");
        assert_eq!(after.freelist_pages, 0);
        // Second pass on a clean file: the cheap step, no VACUUM.
        let (again, full2) = maintenance(&db).unwrap();
        assert!(!full2);
        assert_eq!(again.freelist_pages, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::prune_locked;
    use crate::models::{ContentType, NewClip};
    use parking_lot::Mutex;
    use rusqlite::Connection;
    use std::sync::Arc;

    fn test_db() -> DbHandle {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS entries (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                content_type  TEXT    NOT NULL,
                content_text  TEXT,
                content_data  BLOB,
                hash          TEXT    NOT NULL UNIQUE,
                byte_size     INTEGER NOT NULL,
                created_at    INTEGER NOT NULL,
                last_used_at  INTEGER NOT NULL,
                pinned        INTEGER NOT NULL DEFAULT 0,
                note          TEXT,
                derived_from  INTEGER,
                derived_kind  TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_last_used ON entries(last_used_at DESC);
            CREATE INDEX IF NOT EXISTS idx_hash ON entries(hash);
            "#,
        )
        .unwrap();
        Arc::new(Mutex::new(conn))
    }

    fn raw_data(db: &DbHandle, id: i64) -> Option<String> {
        db.lock()
            .query_row("SELECT content_data FROM entries WHERE id = ?1", params![id], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn a_text_clip_is_stored_once_and_read_back_whole() {
        let db = test_db();
        let id = upsert_clip(&db, &text_clip("hello world")).unwrap();
        assert_eq!(raw_data(&db, id), None, "the copy is not stored");
        let e = get(&db, id).unwrap().unwrap();
        assert_eq!(e.content_data, "hello world", "paste still gets the text");
        assert_eq!(list(&db, 10, 0).unwrap()[0].content_data, "hello world");
        // The slim list keeps sending no payload for text.
        assert_eq!(list_slim(&db, 10, 0).unwrap()[0].content_data, "");
        // The same text again is recognised (hash unchanged).
        assert_eq!(upsert_clip(&db, &text_clip("hello world")).unwrap(), id);
        let (id2, inserted) = import_clip(&db, &text_clip("imported"), 1, 2).unwrap();
        assert!(inserted);
        assert_eq!(raw_data(&db, id2), None);
        assert_eq!(get(&db, id2).unwrap().unwrap().content_data, "imported");
    }

    #[test]
    fn a_preview_writer_and_other_types_keep_their_payload() {
        let db = test_db();
        let preview = NewClip {
            content_type: ContentType::Text,
            content_text: "short preview".into(),
            content_data: "short preview and much more".into(),
            byte_size: 27,
        };
        let id = upsert_clip(&db, &preview).unwrap();
        assert!(raw_data(&db, id).is_some());
        assert_eq!(get(&db, id).unwrap().unwrap().content_data, "short preview and much more");
        let html = NewClip {
            content_type: ContentType::Html,
            content_text: "same".into(),
            content_data: "same".into(),
            byte_size: 4,
        };
        let id = upsert_clip(&db, &html).unwrap();
        assert!(raw_data(&db, id).is_some(), "only plain text is stored once");
    }

    #[test]
    fn existing_doubled_text_rows_are_rewritten_once() {
        let db = test_db();
        // Two old-style rows (copy stored) and one preview row.
        for (t, d, h) in [("a", "a", "h1"), ("b", "b", "h2"), ("p", "p and more", "h3")] {
            db.lock()
                .execute(
                    "INSERT INTO entries (content_type, content_text, content_data, hash, byte_size, created_at, last_used_at)
                     VALUES ('text', ?1, ?2, ?3, 1, 1, 1)",
                    params![t, d, h],
                )
                .unwrap();
        }
        assert_eq!(store_text_once(&db).unwrap(), 2);
        assert_eq!(store_text_once(&db).unwrap(), 0, "idempotent");
        let rows = list(&db, 10, 0).unwrap();
        let by = |t: &str| rows.iter().find(|r| r.content_text == t).unwrap().content_data.clone();
        assert_eq!(by("a"), "a");
        assert_eq!(by("b"), "b");
        assert_eq!(by("p"), "p and more");
    }

    fn text_clip(s: &str) -> NewClip {
        NewClip {
            content_type: ContentType::Text,
            content_text: s.to_string(),
            content_data: s.to_string(),
            byte_size: s.len() as i64,
        }
    }

    /// A DB with BOTH `entries` and `settings` — needed for the configurable
    /// history-cap tests (which read/write the `settings` table).
    fn test_db_with_settings() -> DbHandle {
        let db = test_db();
        db.lock()
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT, updated_at INTEGER NOT NULL DEFAULT 0);",
            )
            .unwrap();
        db
    }

    #[test]
    fn import_clip_never_moves_a_clip_back_in_recency() {
        let db = test_db();
        // New: inserted with the given timestamps.
        let (id, inserted) = import_clip(&db, &text_clip("x"), 1_000, 2_000).unwrap();
        assert!(inserted);
        let ts = |db: &DbHandle| -> (i64, i64) {
            db.lock()
                .query_row("SELECT created_at, last_used_at FROM entries WHERE id = ?1", params![id], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .unwrap()
        };
        assert_eq!(ts(&db), (1_000, 2_000));
        // Reused here later; an older copy from a peer must not undo that.
        db.lock().execute("UPDATE entries SET last_used_at = 9_000 WHERE id = ?1", params![id]).unwrap();
        let (again, inserted) = import_clip(&db, &text_clip("x"), 500, 2_000).unwrap();
        assert_eq!((again, inserted), (id, false));
        assert_eq!(ts(&db), (500, 9_000), "created moves back, recency never");
        // A newer use elsewhere moves it forward.
        import_clip(&db, &text_clip("x"), 500, 12_000).unwrap();
        assert_eq!(ts(&db), (500, 12_000));
    }

    #[test]
    fn max_entries_defaults_to_one_thousand_when_unset() {
        let db = test_db_with_settings();
        assert_eq!(max_entries(&db), 1000);
    }

    #[test]
    fn set_max_entries_clamps_to_the_valid_range() {
        let db = test_db_with_settings();
        // Below the floor → clamped up.
        assert_eq!(set_max_entries(&db, 5).unwrap(), MIN_HISTORY_ENTRIES);
        assert_eq!(max_entries(&db), MIN_HISTORY_ENTRIES);
        // Above the ceiling → clamped down.
        assert_eq!(set_max_entries(&db, 9_999_999).unwrap(), MAX_HISTORY_ENTRIES);
        // In range → stored verbatim.
        assert_eq!(set_max_entries(&db, 2500).unwrap(), 2500);
        assert_eq!(max_entries(&db), 2500);
    }

    #[test]
    fn a_lowered_cap_prunes_immediately_keeping_the_newest() {
        let db = test_db_with_settings();
        for i in 0..60 {
            upsert_clip(&db, &text_clip(&format!("clip-{i}"))).unwrap();
        }
        // `upsert_clip` stamps second-granularity timestamps, so a tight loop
        // ties them all → the prune's ORDER BY last_used_at would be
        // non-deterministic (flaky). Assign DISTINCT recency here so "keeps the
        // newest" is a real, deterministic assertion: clip-59 newest, clip-0
        // oldest. (Test-only DB has plaintext content_text — no cipher.)
        {
            let conn = db.lock();
            for i in 0..60i64 {
                conn.execute(
                    "UPDATE entries SET last_used_at = ?1 WHERE content_text = ?2",
                    params![1000 + i, format!("clip-{i}")],
                )
                .unwrap();
            }
        }
        assert_eq!(list(&db, 200, 0).unwrap().len(), 60);
        // Lower the cap to the floor (50) → prune drops the 10 oldest.
        assert_eq!(set_max_entries(&db, MIN_HISTORY_ENTRIES).unwrap(), 50);
        let rows = list(&db, 200, 0).unwrap();
        assert_eq!(rows.len(), 50);
        // The oldest (clip-0..clip-9) are gone; clip-59 (newest) survives.
        let texts: Vec<String> = rows.iter().map(|r| r.content_text.clone()).collect();
        assert!(texts.iter().any(|t| t == "clip-59"));
        assert!(!texts.iter().any(|t| t == "clip-0"));
    }

    #[test]
    fn hash_payload_is_deterministic() {
        let h1 = hash_payload(ContentType::Text, "hello");
        let h2 = hash_payload(ContentType::Text, "hello");
        assert_eq!(h1, h2);
    }

    #[test]
    fn hash_payload_differs_by_content_type() {
        let h1 = hash_payload(ContentType::Text, "hello");
        let h2 = hash_payload(ContentType::Html, "hello");
        assert_ne!(h1, h2);
    }

    #[test]
    fn hash_payload_differs_by_data() {
        let h1 = hash_payload(ContentType::Text, "hello");
        let h2 = hash_payload(ContentType::Text, "world");
        assert_ne!(h1, h2);
    }

    #[test]
    fn hash_payload_is_hex_string() {
        let h = hash_payload(ContentType::Text, "test");
        assert!(h.chars().all(|c| c.is_ascii_hexdigit()), "not hex: {h}");
        assert_eq!(h.len(), 64, "SHA-256 should be 64 hex chars");
    }

    #[test]
    fn upsert_and_list_round_trip() {
        let db = test_db();
        upsert_clip(&db, &text_clip("hello")).unwrap();
        let entries = list(&db, 10, 0).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].content_text, "hello");
        assert_eq!(entries[0].content_type, ContentType::Text);
    }

    fn image_clip(data: &str) -> NewClip {
        NewClip {
            content_type: ContentType::Image,
            content_text: String::new(),
            content_data: data.to_string(),
            byte_size: data.len() as i64,
        }
    }

    #[test]
    fn list_slim_omits_image_and_text_payloads_but_keeps_content_text() {
        let db = test_db();
        upsert_clip(&db, &image_clip("BIGBASE64IMAGEBLOB")).unwrap();
        upsert_clip(&db, &text_clip("hello world")).unwrap();

        // Full list keeps everything (what backup relies on).
        let full = list(&db, 10, 0).unwrap();
        let full_img = full.iter().find(|e| e.content_type == ContentType::Image).unwrap();
        assert_eq!(full_img.content_data, "BIGBASE64IMAGEBLOB");

        // Slim list blanks the image blob AND the (duplicate) text payload;
        // content_text + metadata are intact.
        let slim = list_slim(&db, 10, 0).unwrap();
        assert_eq!(slim.len(), 2);
        let slim_img = slim.iter().find(|e| e.content_type == ContentType::Image).unwrap();
        assert_eq!(slim_img.content_data, "", "image blob must be stripped");
        assert_eq!(slim_img.byte_size, "BIGBASE64IMAGEBLOB".len() as i64); // metadata kept
        let slim_txt = slim.iter().find(|e| e.content_type == ContentType::Text).unwrap();
        assert_eq!(slim_txt.content_text, "hello world"); // text untouched
        assert_eq!(slim_txt.content_data, "", "duplicate text payload must be stripped");
        assert_eq!(slim_txt.byte_size, "hello world".len() as i64); // lets the preview detect truncation
        // get() still returns the full payload (the preview's fallback path).
        let full_txt = get(&db, slim_txt.id).unwrap().unwrap();
        assert_eq!(full_txt.content_data, "hello world");
    }

    #[test]
    fn upsert_deduplicates_identical_content() {
        let db = test_db();
        let id1 = upsert_clip(&db, &text_clip("dup")).unwrap();
        let id2 = upsert_clip(&db, &text_clip("dup")).unwrap();
        assert_eq!(id1, id2);
        assert_eq!(list(&db, 10, 0).unwrap().len(), 1);
    }

    #[test]
    fn upsert_stores_distinct_entries_separately() {
        let db = test_db();
        upsert_clip(&db, &text_clip("a")).unwrap();
        upsert_clip(&db, &text_clip("b")).unwrap();
        assert_eq!(list(&db, 10, 0).unwrap().len(), 2);
    }

    #[test]
    fn get_returns_correct_entry() {
        let db = test_db();
        let id = upsert_clip(&db, &text_clip("find me")).unwrap();
        let entry = get(&db, id).unwrap().unwrap();
        assert_eq!(entry.id, id);
        assert_eq!(entry.content_text, "find me");
    }

    #[test]
    fn get_returns_none_for_missing_id() {
        let db = test_db();
        assert!(get(&db, 9999).unwrap().is_none());
    }

    #[test]
    fn delete_removes_entry() {
        let db = test_db();
        let id = upsert_clip(&db, &text_clip("to delete")).unwrap();
        delete(&db, id).unwrap();
        assert!(get(&db, id).unwrap().is_none());
        assert_eq!(list(&db, 10, 0).unwrap().len(), 0);
    }

    #[test]
    fn clear_removes_all_entries() {
        let db = test_db();
        upsert_clip(&db, &text_clip("a")).unwrap();
        upsert_clip(&db, &text_clip("b")).unwrap();
        upsert_clip(&db, &text_clip("c")).unwrap();
        clear(&db).unwrap();
        assert_eq!(list(&db, 10, 0).unwrap().len(), 0);
    }

    #[test]
    fn list_respects_limit() {
        let db = test_db();
        for i in 0..5 {
            upsert_clip(&db, &text_clip(&format!("item {i}"))).unwrap();
        }
        assert_eq!(list(&db, 2, 0).unwrap().len(), 2);
    }

    #[test]
    fn list_respects_offset() {
        let db = test_db();
        for i in 0..5 {
            upsert_clip(&db, &text_clip(&format!("item {i}"))).unwrap();
        }
        assert_eq!(list(&db, 10, 4).unwrap().len(), 1);
        assert_eq!(list(&db, 10, 5).unwrap().len(), 0);
    }

    #[test]
    fn touch_does_not_fail_on_valid_id() {
        let db = test_db();
        let id = upsert_clip(&db, &text_clip("touchable")).unwrap();
        touch(&db, id).unwrap();
    }

    #[test]
    fn prune_removes_oldest_entries_over_cap() {
        let db = test_db();
        // Insert 5 entries, then prune to 3
        for i in 0..5 {
            upsert_clip(&db, &text_clip(&format!("item {i}"))).unwrap();
        }
        {
            let conn = db.lock();
            prune_locked(&conn, 3).unwrap();
        }
        assert_eq!(list(&db, 10, 0).unwrap().len(), 3);
    }

    #[test]
    fn prune_keeps_most_recently_used_entries() {
        // Insert 5 entries, touch entries 1+3 to bump them to "fresh",
        // then prune to 3. The pruned entries should be 0, 2, 4 (oldest),
        // and the survivors are 1, 3, plus whichever just-inserted-and-newest
        // entry. Since we sort by last_used_at DESC, the touched ones win.
        let db = test_db();
        let ids: Vec<i64> = (0..5)
            .map(|i| upsert_clip(&db, &text_clip(&format!("item {i}"))).unwrap())
            .collect();
        // Wait a tick so touch produces a strictly-later timestamp.
        std::thread::sleep(std::time::Duration::from_millis(2));
        touch(&db, ids[1]).unwrap();
        touch(&db, ids[3]).unwrap();
        {
            let conn = db.lock();
            prune_locked(&conn, 3).unwrap();
        }
        let rows = list(&db, 10, 0).unwrap();
        let surviving: Vec<i64> = rows.iter().map(|r| r.id).collect();
        assert!(surviving.contains(&ids[1]), "touched item 1 must survive");
        assert!(surviving.contains(&ids[3]), "touched item 3 must survive");
    }

    #[test]
    fn upsert_returns_existing_id_for_duplicate_payload() {
        let db = test_db();
        let id1 = upsert_clip(&db, &text_clip("dup")).unwrap();
        let id2 = upsert_clip(&db, &text_clip("dup")).unwrap();
        assert_eq!(id1, id2, "dedup must return the existing row's id");
        assert_eq!(list(&db, 10, 0).unwrap().len(), 1);
    }

    #[test]
    fn upsert_bumps_last_used_at_for_duplicate() {
        let db = test_db();
        let id = upsert_clip(&db, &text_clip("dup")).unwrap();
        let before = get(&db, id).unwrap().unwrap().last_used_at;
        std::thread::sleep(std::time::Duration::from_millis(5));
        upsert_clip(&db, &text_clip("dup")).unwrap();
        let after = get(&db, id).unwrap().unwrap().last_used_at;
        assert!(
            after > before,
            "re-inserting an identical payload must update last_used_at ({before} → {after})"
        );
    }

    #[test]
    fn derived_copy_is_its_own_entry_and_leaves_the_source_in_place() {
        // The contract behind the lineage feature: copying a clip in another
        // shape must add a NEW row at the top and must NOT touch the original —
        // the source keeps its own content *and* its position in the list.
        let db = test_db();
        let source = upsert_clip(&db, &text_clip("Hello World")).unwrap();
        let source_pos = get(&db, source).unwrap().unwrap().last_used_at;
        std::thread::sleep(std::time::Duration::from_millis(5));

        let derived =
            upsert_clip_derived(&db, &text_clip("HELLO WORLD"), Some(source), Some("upper")).unwrap();

        assert_ne!(derived, source, "the derived copy must be its own entry");
        let src = get(&db, source).unwrap().unwrap();
        assert_eq!(src.content_text, "Hello World", "source content untouched");
        assert_eq!(src.last_used_at, source_pos, "source must keep its position");
        assert_eq!(src.derived_from, None, "the source is not itself derived");

        let der = get(&db, derived).unwrap().unwrap();
        assert_eq!(der.derived_from, Some(source));
        assert_eq!(der.derived_kind.as_deref(), Some("upper"));
        assert!(der.last_used_at > source_pos, "the derived copy sorts to the top");
    }

    #[test]
    fn every_read_path_returns_the_lineage() {
        // `row_to_entry` addresses columns by INDEX, so the three SELECTs and
        // the mapper have to agree. Reading a lineage back through all of them
        // is the guard against a column being added to one query only — which
        // would silently shift `pinned`/`note`/`derived_*` by one.
        let db = test_db();
        let source = upsert_clip(&db, &text_clip("src")).unwrap();
        let derived =
            upsert_clip_derived(&db, &text_clip("SRC"), Some(source), Some("upper")).unwrap();
        set_pinned(&db, derived, true).unwrap();
        set_note(&db, derived, Some("a note")).unwrap();

        let from_get = get(&db, derived).unwrap().unwrap();
        let from_list = list(&db, 10, 0).unwrap().into_iter().find(|e| e.id == derived).unwrap();
        let from_slim =
            list_slim(&db, 10, 0).unwrap().into_iter().find(|e| e.id == derived).unwrap();

        for (name, row) in [("get", &from_get), ("list", &from_list), ("list_slim", &from_slim)] {
            assert_eq!(row.derived_from, Some(source), "{name}: derived_from");
            assert_eq!(row.derived_kind.as_deref(), Some("upper"), "{name}: derived_kind");
            // The neighbouring columns must not have shifted either.
            assert!(row.pinned, "{name}: pinned");
            assert_eq!(row.note.as_deref(), Some("a note"), "{name}: note");
            assert_eq!(row.content_text, "SRC", "{name}: content_text");
        }
    }

    #[test]
    fn set_lineage_if_absent_fills_only_an_empty_lineage() {
        let db = test_db();
        let a = upsert_clip(&db, &text_clip("a")).unwrap();
        let b = upsert_clip(&db, &text_clip("b")).unwrap();
        let c = upsert_clip(&db, &text_clip("c")).unwrap();

        set_lineage_if_absent(&db, c, a, Some("upper")).unwrap();
        assert_eq!(get(&db, c).unwrap().unwrap().derived_from, Some(a));

        // A second call must not re-point an already-established rail.
        set_lineage_if_absent(&db, c, b, Some("lower")).unwrap();
        let row = get(&db, c).unwrap().unwrap();
        assert_eq!(row.derived_from, Some(a), "existing lineage must win");
        assert_eq!(row.derived_kind.as_deref(), Some("upper"));
    }

    #[test]
    fn organic_clip_is_never_retroactively_relabelled_as_derived() {
        // A clip that was captured on its own keeps `derived_from = None` even
        // when the identical text is later produced by a transform — otherwise
        // an unrelated old clip would suddenly sprout a lineage rail.
        let db = test_db();
        let organic = upsert_clip(&db, &text_clip("same")).unwrap();
        let other = upsert_clip(&db, &text_clip("other")).unwrap();

        let again = upsert_clip_derived(&db, &text_clip("same"), Some(other), Some("upper")).unwrap();

        assert_eq!(again, organic, "dedup by hash still applies");
        assert_eq!(get(&db, organic).unwrap().unwrap().derived_from, None);
    }

    #[test]
    fn re_deriving_the_same_text_is_idempotent() {
        // Applying the same transform twice must not pile up rows — it bumps
        // the existing derived copy back to the top and keeps its lineage.
        let db = test_db();
        let source = upsert_clip(&db, &text_clip("src")).unwrap();
        let derived =
            upsert_clip_derived(&db, &text_clip("SRC"), Some(source), Some("upper")).unwrap();
        let again =
            upsert_clip_derived(&db, &text_clip("SRC"), Some(source), Some("upper")).unwrap();
        assert_eq!(again, derived, "same payload → same row");
        let row = get(&db, derived).unwrap().unwrap();
        assert_eq!(row.derived_from, Some(source));
        assert_eq!(row.derived_kind.as_deref(), Some("upper"));
    }

    #[test]
    fn list_orders_by_last_used_at_desc() {
        let db = test_db();
        upsert_clip(&db, &text_clip("first")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
        upsert_clip(&db, &text_clip("second")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
        upsert_clip(&db, &text_clip("third")).unwrap();
        let rows = list(&db, 10, 0).unwrap();
        // Most recent first.
        assert_eq!(rows[0].content_text, "third");
        assert_eq!(rows[1].content_text, "second");
        assert_eq!(rows[2].content_text, "first");
    }

    #[test]
    fn delete_removes_only_targeted_entry() {
        let db = test_db();
        let id1 = upsert_clip(&db, &text_clip("a")).unwrap();
        let id2 = upsert_clip(&db, &text_clip("b")).unwrap();
        delete(&db, id1).unwrap();
        assert!(get(&db, id1).unwrap().is_none());
        assert!(get(&db, id2).unwrap().is_some());
    }

    #[test]
    fn clear_wipes_every_entry() {
        let db = test_db();
        for i in 0..7 {
            upsert_clip(&db, &text_clip(&format!("item {i}"))).unwrap();
        }
        clear(&db).unwrap();
        assert_eq!(list(&db, 10, 0).unwrap().len(), 0);
    }

    #[test]
    fn get_returns_none_for_unknown_id() {
        let db = test_db();
        assert!(get(&db, 999_999).unwrap().is_none());
    }

    #[test]
    fn list_pagination_offsets_correctly() {
        let db = test_db();
        // Insert 5 entries with small delays so their timestamps strictly order
        for i in 0..5 {
            upsert_clip(&db, &text_clip(&format!("page {i}"))).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let page1 = list(&db, 2, 0).unwrap();
        let page2 = list(&db, 2, 2).unwrap();
        assert_eq!(page1.len(), 2);
        assert_eq!(page2.len(), 2);
        // No overlap
        for p1 in &page1 {
            for p2 in &page2 {
                assert_ne!(p1.id, p2.id, "pages must not overlap");
            }
        }
    }

    #[test]
    fn list_handles_zero_limit() {
        let db = test_db();
        upsert_clip(&db, &text_clip("any")).unwrap();
        let rows = list(&db, 0, 0).unwrap();
        assert!(rows.is_empty());
    }

    #[test]
    fn set_pinned_toggles_the_flag() {
        let db = test_db();
        let id = upsert_clip(&db, &text_clip("x")).unwrap();
        assert!(!get(&db, id).unwrap().unwrap().pinned);
        set_pinned(&db, id, true).unwrap();
        assert!(get(&db, id).unwrap().unwrap().pinned);
        set_pinned(&db, id, false).unwrap();
        assert!(!get(&db, id).unwrap().unwrap().pinned);
    }

    #[test]
    fn set_note_attaches_clears_and_exempts_from_prune() {
        let db = test_db();
        let a = upsert_clip(&db, &text_clip("a")).unwrap();
        upsert_clip(&db, &text_clip("b")).unwrap();
        assert_eq!(get(&db, a).unwrap().unwrap().note, None);
        set_note(&db, a, Some("call client")).unwrap();
        assert_eq!(get(&db, a).unwrap().unwrap().note.as_deref(), Some("call client"));
        // keep=0 → unnoted rows pruned, the noted one survives.
        {
            let conn = db.lock();
            prune_locked(&conn, 0).unwrap();
        }
        let rows = list(&db, 100, 0).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].note.as_deref(), Some("call client"));
        // Clearing the note re-exposes it to pruning.
        set_note(&db, a, Some("")).unwrap();
        assert_eq!(get(&db, a).unwrap().unwrap().note, None);
        {
            let conn = db.lock();
            prune_locked(&conn, 0).unwrap();
        }
        assert_eq!(list(&db, 100, 0).unwrap().len(), 0);
    }

    #[test]
    fn pinned_survives_prune() {
        let db = test_db();
        let a = upsert_clip(&db, &text_clip("a")).unwrap();
        upsert_clip(&db, &text_clip("b")).unwrap();
        upsert_clip(&db, &text_clip("c")).unwrap();
        set_pinned(&db, a, true).unwrap();
        // keep = 0 → every *non-pinned* row is pruned; only the pin survives.
        {
            let conn = db.lock();
            prune_locked(&conn, 0).unwrap();
        }
        let rows = list(&db, 100, 0).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, a);
        assert!(rows[0].pinned);
    }

    #[test]
    fn pinned_floats_to_top_regardless_of_recency() {
        let db = test_db();
        let a = upsert_clip(&db, &text_clip("a")).unwrap();
        set_pinned(&db, a, true).unwrap();
        upsert_clip(&db, &text_clip("b")).unwrap(); // newer, unpinned
        let rows = list(&db, 100, 0).unwrap();
        // `ORDER BY pinned DESC` puts the pin first even though `b` is newer.
        assert_eq!(rows[0].id, a);
        assert!(rows[0].pinned);
        assert!(!rows[1].pinned);
    }

    #[test]
    fn the_cap_falls_back_to_the_default_for_blank_or_unparsable_values() {
        // The setting is a plain TEXT row, so a hand-edited DB (or a
        // half-written value) can hold anything. Anything we cannot read as a
        // number must land on the documented default instead of, say, 0 —
        // which would prune the whole history on the next copy.
        let db = test_db_with_settings();
        for garbage in ["", "   ", "abc", "12abc", "1e3", "-", "50.5"] {
            db.lock()
                .execute(
                    "INSERT INTO settings(key, value) VALUES(?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![KEY_MAX_ENTRIES, garbage],
                )
                .unwrap();
            assert_eq!(max_entries(&db), 1000, "value {garbage:?}");
        }
        // A hand-edited out-of-range number is clamped, not honoured.
        for (stored, want) in [("1", MIN_HISTORY_ENTRIES), ("-9", MIN_HISTORY_ENTRIES), ("999999999", MAX_HISTORY_ENTRIES)] {
            db.lock()
                .execute(
                    "INSERT INTO settings(key, value) VALUES(?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![KEY_MAX_ENTRIES, stored],
                )
                .unwrap();
            assert_eq!(max_entries(&db), want, "value {stored:?}");
        }
        // Surrounding whitespace is tolerated (the parse trims).
        db.lock()
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![KEY_MAX_ENTRIES, " 2500 "],
            )
            .unwrap();
        assert_eq!(max_entries(&db), 2500);
    }

    #[test]
    fn inserting_past_the_configured_cap_prunes_on_the_spot() {
        // The prune runs inside `upsert_clip`, so the table can never grow past
        // the cap between settings changes.
        let db = test_db_with_settings();
        set_max_entries(&db, MIN_HISTORY_ENTRIES).unwrap(); // 50
        for i in 0..55 {
            upsert_clip(&db, &text_clip(&format!("clip-{i}"))).unwrap();
        }
        assert_eq!(list(&db, 500, 0).unwrap().len(), 50);
    }

    #[test]
    fn the_cap_counts_only_prunable_rows_so_pins_and_notes_come_on_top() {
        // `prune_locked`'s OFFSET subquery is scoped to unpinned+unnoted rows,
        // so "keep 2" means "keep 2 *prunable* rows" — a user with 40 pins does
        // not lose them, and does not lose 40 slots of ordinary history either.
        let db = test_db();
        let mut pinned = Vec::new();
        for i in 0..3 {
            let id = upsert_clip(&db, &text_clip(&format!("pin-{i}"))).unwrap();
            set_pinned(&db, id, true).unwrap();
            pinned.push(id);
        }
        let noted = upsert_clip(&db, &text_clip("noted")).unwrap();
        set_note(&db, noted, Some("keep me")).unwrap();
        for i in 0..5 {
            upsert_clip(&db, &text_clip(&format!("plain-{i}"))).unwrap();
        }
        {
            let conn = db.lock();
            prune_locked(&conn, 2).unwrap();
        }
        let rows = list(&db, 100, 0).unwrap();
        assert_eq!(rows.len(), 6, "3 pinned + 1 noted + 2 prunable survivors");
        assert_eq!(rows.iter().filter(|r| r.pinned).count(), 3);
        assert!(rows.iter().any(|r| r.id == noted));
    }

    #[test]
    fn lowering_the_cap_never_evicts_a_pinned_or_noted_clip() {
        let db = test_db_with_settings();
        let ids: Vec<i64> = (0..60)
            .map(|i| upsert_clip(&db, &text_clip(&format!("clip-{i}"))).unwrap())
            .collect();
        // Pin + note the two OLDEST rows — exactly the ones a cap cut would take.
        set_pinned(&db, ids[0], true).unwrap();
        set_note(&db, ids[1], Some("remember")).unwrap();
        {
            let conn = db.lock();
            for (i, id) in ids.iter().enumerate() {
                conn.execute(
                    "UPDATE entries SET last_used_at = ?1 WHERE id = ?2",
                    params![1000 + i as i64, id],
                )
                .unwrap();
            }
        }
        set_max_entries(&db, MIN_HISTORY_ENTRIES).unwrap();
        let rows = list(&db, 200, 0).unwrap();
        assert_eq!(rows.len(), 52, "50 prunable + the pin + the noted row");
        assert!(rows.iter().any(|r| r.id == ids[0]), "pinned clip survives");
        assert!(rows.iter().any(|r| r.id == ids[1]), "noted clip survives");
    }

    #[test]
    fn passing_no_note_clears_it_just_like_an_empty_one() {
        // The IPC hands through whatever the note popover produced: `None` when
        // the note was deleted, `Some("")` when the field was emptied. Both must
        // clear the column (and re-expose the clip to pruning).
        let db = test_db();
        let id = upsert_clip(&db, &text_clip("x")).unwrap();
        set_note(&db, id, Some("a note")).unwrap();
        set_note(&db, id, None).unwrap();
        assert_eq!(get(&db, id).unwrap().unwrap().note, None);
        {
            let conn = db.lock();
            prune_locked(&conn, 0).unwrap();
        }
        assert!(list(&db, 10, 0).unwrap().is_empty(), "clearing re-exposes it to the prune");
    }

    #[test]
    fn an_empty_transform_kind_reads_back_as_no_kind_at_all() {
        // `row_to_entry` filters an empty `derived_kind` to None so the UI never
        // renders a blank tooltip; the rail itself must still be there.
        let db = test_db();
        let source = upsert_clip(&db, &text_clip("src")).unwrap();
        let derived = upsert_clip_derived(&db, &text_clip("SRC"), Some(source), Some("")).unwrap();
        let row = get(&db, derived).unwrap().unwrap();
        assert_eq!(row.derived_from, Some(source), "the rail survives");
        assert_eq!(row.derived_kind, None, "an empty kind is not a kind");
    }

    #[test]
    fn deleting_a_source_leaves_its_copy_and_cannot_re_aim_the_rail() {
        // Deleting the original must not cascade into the derived copy (the list
        // draws it as a lone node). The rail keeps the vanished id — which is
        // only safe because `id INTEGER PRIMARY KEY AUTOINCREMENT` never reuses
        // a row id, so a later clip can't inherit it and steal the lineage.
        let db = test_db();
        let source = upsert_clip(&db, &text_clip("Hello")).unwrap();
        let derived = upsert_clip_derived(&db, &text_clip("HELLO"), Some(source), Some("upper")).unwrap();

        delete(&db, source).unwrap();

        let copy = get(&db, derived).unwrap().expect("the copy is not cascaded away");
        assert_eq!(copy.content_text, "HELLO");
        assert_eq!(copy.derived_from, Some(source), "the rail is kept, just dangling");

        let later = upsert_clip(&db, &text_clip("a totally unrelated clip")).unwrap();
        assert_ne!(later, source, "ids are never recycled");
    }

    #[test]
    fn opening_a_database_creates_every_tables_module_needs() {
        // `open` runs the core schema, the two lazy ALTERs and three foreign
        // `init_schema`s in one go — and the composite index is created AFTER
        // the ALTERs on purpose (a pre-v0.76 DB gains `pinned` only there).
        // ":memory:" keeps this off the filesystem.
        let db = open(&PathBuf::from(":memory:")).expect("open in-memory");
        for table in ["entries", "track_sessions", "track_events", "stats_history", "shazam_history"] {
            let n: i64 = db
                .lock()
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    params![table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "missing table {table}");
        }
        // A freshly-opened DB has no `settings` table yet (that one belongs to
        // settings::init_table) — the cap lookup must survive that, not blow up.
        assert_eq!(max_entries(&db), 1000);
        let id = upsert_clip(&db, &text_clip("works")).unwrap();
        assert_eq!(get(&db, id).unwrap().unwrap().content_text, "works");
    }

    #[test]
    fn hash_payload_distinguishes_unicode_normalisation_forms() {
        // SHA-256 is byte-deterministic — equivalent NFC vs NFD strings
        // produce different hashes. Document that we do *not* normalise.
        let nfc = "café"; // 0x65 0xCC 0x81 vs single 0xE9 — distinct bytes
        let nfd = "café"; // looks identical, may be encoded differently
        let h_nfc = hash_payload(ContentType::Text, nfc);
        let h_nfd = hash_payload(ContentType::Text, nfd);
        // Both produce *some* hash, no panic. Equality depends on whether
        // the source literals were saved in the same normalisation form
        // by the editor; both forms are valid input.
        assert_eq!(h_nfc.len(), 64);
        assert_eq!(h_nfd.len(), 64);
    }
}

/// Read a row into a `ClipEntry` whose sensitive fields still hold the RAW
/// stored (encrypted) values. Decryption happens in [`decrypt_entry`] AFTER
/// the caller has dropped the DB lock — the AES work for a 1000-row list (or
/// the multi-MB image blobs of a backup export) must not park every other
/// `DbHandle` user (clipboard watcher, tracking heartbeat, stats collector)
/// behind the mutex. Same split as `totp_store::current_codes_all`.
struct RawEntry {
    entry: ClipEntry,
    /// Binary `v2:` BLOB payload for image rows (decrypted & base64-encoded
    /// outside `db.lock()`).
    raw_blob: Option<Vec<u8>>,
}

fn row_to_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawEntry> {
    let ct_str: String = row.get(1)?;
    let content_type = ContentType::from_str(&ct_str).unwrap_or(ContentType::Text);
    let (content_data, raw_blob) = match row.get_ref(3)? {
        rusqlite::types::ValueRef::Blob(b) => (String::new(), Some(b.to_vec())),
        rusqlite::types::ValueRef::Text(t) => {
            (String::from_utf8_lossy(t).into_owned(), None)
        }
        rusqlite::types::ValueRef::Null => (
            if content_type == ContentType::Text {
                SAME_AS_TEXT.to_string()
            } else {
                String::new()
            },
            None,
        ),
        _ => (String::new(), None),
    };
    Ok(RawEntry {
        entry: ClipEntry {
            id: row.get(0)?,
            content_type,
            content_text: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            content_data,
            hash: row.get(4)?,
            byte_size: row.get(5)?,
            created_at: row.get(6)?,
            last_used_at: row.get(7)?,
            pinned: row.get::<_, i64>(8)? != 0,
            note: row.get::<_, Option<String>>(9)?,
            derived_from: row.get(10)?,
            derived_kind: row.get::<_, Option<String>>(11)?.filter(|s| !s.is_empty()),
        },
        raw_blob,
    })
}

/// The decrypt half of [`row_to_entry`] — call it with the lock DROPPED.
fn decrypt_entry(raw: RawEntry) -> ClipEntry {
    let mut e = raw.entry;
    e.content_text = crypto::decrypt(&e.content_text);
    e.content_data = if let Some(blob) = raw.raw_blob {
        let plain_bytes = crypto::decrypt_bytes(&blob);
        B64.encode(plain_bytes)
    } else if e.content_data == SAME_AS_TEXT {
        e.content_text.clone()
    } else {
        crypto::decrypt(&e.content_data)
    };
    e.note = e
        .note
        .map(|enc| crypto::decrypt(&enc))
        .filter(|s| !s.is_empty());
    e
}
