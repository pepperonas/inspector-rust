//! The music library: every generated variant stays in
//! `music/library/<job_id>/v<i>.wav` and has a row in `music_variants`
//! (history.db). The folder is capped at 1.5 GB: the oldest jobs without a
//! star are removed when a new job lands — never a starred job, never the job
//! that just ran, never anything outside `music/library` (exports are never
//! touched).

use music_protocol::{GenerateJob, Key};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Library size cap.
pub const CAP_BYTES: u64 = 1_500_000_000;

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS music_variants (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            job_id TEXT NOT NULL,
            created_ms INTEGER NOT NULL,
            mode TEXT NOT NULL,
            caption TEXT NOT NULL,
            bpm INTEGER,
            key TEXT,
            duration_s REAL NOT NULL,
            seed INTEGER NOT NULL,
            steps INTEGER NOT NULL,
            variant INTEGER NOT NULL,
            file TEXT NOT NULL,
            gen_ms INTEGER NOT NULL,
            analysis_json TEXT,
            similarity_json TEXT,
            template_name TEXT,
            template_sha256 TEXT,
            starred INTEGER NOT NULL DEFAULT 0,
            UNIQUE(job_id, variant)
        );
        CREATE INDEX IF NOT EXISTS idx_music_variants_job ON music_variants(job_id);",
    )?;
    // Stage 4: the variant's own beats (loop export), measured on demand.
    let has_beats = conn
        .prepare("SELECT 1 FROM pragma_table_info('music_variants') WHERE name = 'beats_json'")?
        .exists([])?;
    if !has_beats {
        conn.execute("ALTER TABLE music_variants ADD COLUMN beats_json TEXT", [])?;
    }
    Ok(())
}

/// One stored variant.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LibraryRow {
    pub id: i64,
    pub job_id: String,
    pub created_ms: i64,
    pub mode: String,
    pub caption: String,
    pub bpm: Option<u16>,
    /// Serde name of `music_protocol::Key` (`a_minor`).
    pub key: Option<String>,
    pub duration_s: f32,
    pub seed: u32,
    pub steps: u8,
    pub variant: u8,
    pub file: String,
    pub gen_ms: u64,
    pub starred: bool,
    /// Absolute path of the WAV (filled by the IPC, not stored).
    pub path: Option<String>,
    /// File-mode jobs: the template's name (never its path) and the check.
    pub template_name: Option<String>,
    pub template_sha256: Option<String>,
    pub similarity: Option<super::similarity::Similarity>,
}

pub struct NewVariant<'a> {
    pub job_id: &'a str,
    pub created_ms: i64,
    pub mode: &'a str,
    pub caption: &'a str,
    pub bpm: Option<u16>,
    pub key: Option<String>,
    pub duration_s: f32,
    pub seed: u32,
    pub steps: u8,
    pub variant: u8,
    pub file: &'a str,
    pub gen_ms: u64,
    pub template_name: Option<&'a str>,
    pub template_sha256: Option<&'a str>,
    /// The template's analysis (numbers and features — never audio).
    pub analysis_json: Option<&'a str>,
}

pub fn insert(conn: &Connection, v: &NewVariant) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO music_variants
            (job_id, created_ms, mode, caption, bpm, key, duration_s, seed, steps, variant, file, gen_ms,
             template_name, template_sha256, analysis_json, starred)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
            COALESCE((SELECT MAX(starred) FROM music_variants WHERE job_id = ?1), 0))",
        params![
            v.job_id,
            v.created_ms,
            v.mode,
            v.caption,
            v.bpm,
            v.key,
            v.duration_s,
            v.seed,
            v.steps,
            v.variant,
            v.file,
            v.gen_ms as i64,
            v.template_name,
            v.template_sha256,
            v.analysis_json
        ],
    )?;
    Ok(())
}

/// Stores a variant's similarity result.
pub fn set_similarity(conn: &Connection, job_id: &str, variant: u8, json: &str) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE music_variants SET similarity_json = ?3 WHERE job_id = ?1 AND variant = ?2",
        params![job_id, variant, json],
    )
}

const ROW_COLS: &str = "id, job_id, created_ms, mode, caption, bpm, key, duration_s, seed, steps, variant, file, gen_ms, starred,
                template_name, similarity_json, template_sha256";

fn row_of(r: &rusqlite::Row) -> rusqlite::Result<LibraryRow> {
    Ok(LibraryRow {
        id: r.get(0)?,
        job_id: r.get(1)?,
        created_ms: r.get(2)?,
        mode: r.get(3)?,
        caption: r.get(4)?,
        bpm: r.get::<_, Option<i64>>(5)?.map(|b| b.clamp(0, u16::MAX as i64) as u16),
        key: r.get(6)?,
        duration_s: r.get::<_, f64>(7)? as f32,
        seed: r.get::<_, i64>(8)?.clamp(0, u32::MAX as i64) as u32,
        steps: r.get::<_, i64>(9)?.clamp(0, 255) as u8,
        variant: r.get::<_, i64>(10)?.clamp(0, 255) as u8,
        file: r.get(11)?,
        gen_ms: r.get::<_, i64>(12)?.max(0) as u64,
        starred: r.get::<_, i64>(13)? != 0,
        path: None,
        template_name: r.get(14)?,
        similarity: r.get::<_, Option<String>>(15)?.and_then(|j| serde_json::from_str(&j).ok()),
        template_sha256: r.get(16)?,
    })
}

/// Newest jobs first, variants in order; at most `limit` rows.
pub fn list(conn: &Connection, limit: usize) -> rusqlite::Result<Vec<LibraryRow>> {
    let mut st = conn.prepare(&format!(
        "SELECT {ROW_COLS} FROM music_variants ORDER BY created_ms DESC, job_id DESC, variant ASC LIMIT ?1"
    ))?;
    let rows = st.query_map(params![limit as i64], row_of)?;
    rows.collect()
}

/// The variants of one job, in order.
pub fn job_rows(conn: &Connection, job_id: &str) -> rusqlite::Result<Vec<LibraryRow>> {
    let mut st = conn.prepare(&format!("SELECT {ROW_COLS} FROM music_variants WHERE job_id = ?1 ORDER BY variant ASC"))?;
    let rows = st.query_map(params![job_id], row_of)?;
    rows.collect()
}

/// One variant.
pub fn get(conn: &Connection, job_id: &str, variant: u8) -> rusqlite::Result<Option<LibraryRow>> {
    Ok(job_rows(conn, job_id)?.into_iter().find(|r| r.variant == variant))
}

/// The template a file-mode job was made from: its name, hash and analysis
/// (numbers and features — never audio, never a path).
pub fn template_of(conn: &Connection, job_id: &str) -> rusqlite::Result<Option<(String, String, String)>> {
    let mut st = conn.prepare(
        "SELECT template_name, template_sha256, analysis_json FROM music_variants
         WHERE job_id = ?1 AND template_name IS NOT NULL AND template_sha256 IS NOT NULL AND analysis_json IS NOT NULL
         ORDER BY variant ASC LIMIT 1",
    )?;
    let mut rows = st.query(params![job_id])?;
    Ok(match rows.next()? {
        Some(r) => Some((r.get(0)?, r.get(1)?, r.get(2)?)),
        None => None,
    })
}

/// The variant's own beats, measured for the loop export.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Beats {
    pub bpm: f32,
    pub beats_s: Vec<f32>,
    pub downbeat_phase: u8,
}

pub fn beats(conn: &Connection, job_id: &str, variant: u8) -> Option<Beats> {
    conn.query_row(
        "SELECT beats_json FROM music_variants WHERE job_id = ?1 AND variant = ?2",
        params![job_id, variant],
        |r| r.get::<_, Option<String>>(0),
    )
    .ok()
    .flatten()
    .and_then(|j| serde_json::from_str(&j).ok())
}

pub fn set_beats(conn: &Connection, job_id: &str, variant: u8, b: &Beats) -> rusqlite::Result<usize> {
    let json = serde_json::to_string(b).unwrap_or_default();
    conn.execute(
        "UPDATE music_variants SET beats_json = ?3 WHERE job_id = ?1 AND variant = ?2",
        params![job_id, variant, json],
    )
}

/// "Same seed again": the job's exact parameters under a new id — caption,
/// tempo, key, length, steps and every variant's seed in order. The time
/// signature is not stored; the panel always sends 4/4.
pub fn same_seed_job(rows: &[LibraryRow], job_id: String) -> Result<GenerateJob, &'static str> {
    let first = rows.first().ok_or("music.no_job")?;
    if rows.iter().any(|r| r.job_id != first.job_id) {
        return Err("music.no_job");
    }
    let mut ordered: Vec<&LibraryRow> = rows.iter().collect();
    ordered.sort_by_key(|r| r.variant);
    let key = match &first.key {
        Some(k) => Some(serde_json::from_value::<Key>(serde_json::Value::String(k.clone())).map_err(|_| "music.no_job")?),
        None => None,
    };
    let job = GenerateJob {
        job_id,
        caption: first.caption.clone(),
        bpm: first.bpm,
        key,
        time_signature: 4,
        duration_s: first.duration_s,
        seeds: ordered.iter().map(|r| r.seed).collect(),
        steps: first.steps,
    };
    job.validate()?;
    Ok(job)
}

pub fn set_starred(conn: &Connection, job_id: &str, on: bool) -> rusqlite::Result<usize> {
    conn.execute("UPDATE music_variants SET starred = ?2 WHERE job_id = ?1", params![job_id, on as i64])
}

pub fn delete_rows(conn: &Connection, job_id: &str) -> rusqlite::Result<usize> {
    conn.execute("DELETE FROM music_variants WHERE job_id = ?1", params![job_id])
}

/// Job ids are generated by the app (`[A-Za-z0-9_-]`, ≤ 64). Anything else is
/// never joined to a path.
pub fn valid_job_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `music/library/<job_id>` — `None` for an id that is not ours.
pub fn job_dir(library: &Path, job_id: &str) -> Option<PathBuf> {
    valid_job_id(job_id).then(|| library.join(job_id))
}

/// A job folder as the pruner sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub job_id: String,
    pub bytes: u64,
    pub created_ms: i64,
    pub starred: bool,
}

/// Which job folders to remove so the library fits `cap`: oldest first,
/// never a starred job, never `keep` (the job that just ran). May leave the
/// library over the cap when only protected jobs remain.
pub fn prune_plan(entries: &[Entry], cap: u64, keep: &str) -> Vec<String> {
    let mut total: u64 = entries.iter().map(|e| e.bytes).sum();
    if total <= cap {
        return Vec::new();
    }
    let mut candidates: Vec<&Entry> = entries.iter().filter(|e| !e.starred && e.job_id != keep).collect();
    candidates.sort_by(|a, b| a.created_ms.cmp(&b.created_ms).then_with(|| a.job_id.cmp(&b.job_id)));
    let mut out = Vec::new();
    for e in candidates {
        if total <= cap {
            break;
        }
        total = total.saturating_sub(e.bytes);
        out.push(e.job_id.clone());
    }
    out
}

/// The entries of the library folder (sizes from disk, dates and stars from
/// the table; a folder without rows counts as old and unstarred).
pub fn entries(conn: &Connection, library: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(library) else { return Vec::new() };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !valid_job_id(&name) || !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let (created_ms, starred) = conn
            .query_row(
                "SELECT MIN(created_ms), MAX(starred) FROM music_variants WHERE job_id = ?1",
                params![name],
                |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?)),
            )
            .unwrap_or((None, None));
        out.push(Entry {
            job_id: name,
            bytes: super::setup::dir_size(&e.path()),
            created_ms: created_ms.unwrap_or(0),
            starred: starred.unwrap_or(0) != 0,
        });
    }
    out
}

/// Removes one job: its rows and its folder.
pub fn delete_job(conn: &Connection, library: &Path, job_id: &str) -> Result<(), String> {
    let dir = job_dir(library, job_id).ok_or_else(|| "music.bad_job_id".to_string())?;
    delete_rows(conn, job_id).map_err(|_| "music.library_failed".to_string())?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|_| "music.library_failed".to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(id: &str, bytes: u64, created: i64, starred: bool) -> Entry {
        Entry { job_id: id.into(), bytes, created_ms: created, starred }
    }

    #[test]
    fn under_the_cap_nothing_goes() {
        assert!(prune_plan(&[e("a", 10, 1, false)], 100, "z").is_empty());
    }

    #[test]
    fn oldest_unstarred_go_first_until_it_fits() {
        let es = [e("a", 60, 1, false), e("b", 60, 2, false), e("c", 60, 3, false)];
        assert_eq!(prune_plan(&es, 100, "c"), ["a", "b"]);
        assert_eq!(prune_plan(&es, 130, "c"), ["a"]);
    }

    #[test]
    fn starred_and_current_jobs_are_never_pruned() {
        let es = [e("old", 100, 1, true), e("mid", 100, 2, false), e("cur", 100, 3, false)];
        assert_eq!(prune_plan(&es, 50, "cur"), ["mid"]);
        // Only protected jobs left: the library stays over the cap.
        let es = [e("old", 100, 1, true), e("cur", 100, 3, false)];
        assert!(prune_plan(&es, 50, "cur").is_empty());
    }

    #[test]
    fn job_ids_never_reach_a_path_unless_they_are_ours() {
        let lib = Path::new("/lib");
        assert_eq!(job_dir(lib, "m20261211-abc"), Some(PathBuf::from("/lib/m20261211-abc")));
        for bad in ["", "..", "../x", "a/b", "a b", "x\u{0}"] {
            assert_eq!(job_dir(lib, bad), None, "{bad:?}");
        }
    }

    #[test]
    fn rows_round_trip_and_stars_follow_the_job() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        for i in 0..2u8 {
            insert(
                &conn,
                &NewVariant {
                    job_id: "j1",
                    created_ms: 5,
                    mode: "text",
                    caption: "deep house",
                    bpm: Some(122),
                    key: Some("a_minor".into()),
                    duration_s: 10.0,
                    seed: 7 + i as u32,
                    steps: 8,
                    variant: i,
                    file: &format!("v{i}.wav"),
                    gen_ms: 9000,
                    template_name: (i == 1).then_some("ref.wav"),
                    template_sha256: None,
                    analysis_json: None,
                },
            )
            .unwrap();
        }
        let rows = list(&conn, 10).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].variant, 0);
        assert_eq!(rows[1].seed, 8);
        assert_eq!(rows[0].key.as_deref(), Some("a_minor"));
        assert_eq!(rows[1].template_name.as_deref(), Some("ref.wav"));
        assert!(rows[0].similarity.is_none());
        let sim = crate::music::similarity::Similarity {
            score: 1.2,
            threshold: 1.0,
            melody: 0.6,
            harmony: 0.3,
            window_beat: 8,
            verdict: crate::music::similarity::Verdict::TooClose,
            calibrated: false,
        };
        set_similarity(&conn, "j1", 1, &serde_json::to_string(&sim).unwrap()).unwrap();
        assert_eq!(list(&conn, 10).unwrap()[1].similarity, Some(sim));
        set_starred(&conn, "j1", true).unwrap();
        assert!(list(&conn, 10).unwrap().iter().all(|r| r.starred));
        assert_eq!(delete_rows(&conn, "j1").unwrap(), 2);
    }

    fn insert_job(conn: &Connection, job: &str, seeds: &[u32], mode: &str) {
        for (i, seed) in seeds.iter().enumerate() {
            insert(
                conn,
                &NewVariant {
                    job_id: job,
                    created_ms: 9,
                    mode,
                    caption: "lofi hip hop, dusty piano",
                    bpm: Some(84),
                    key: Some("f_sharp_minor".into()),
                    duration_s: 45.0,
                    seed: *seed,
                    steps: 8,
                    variant: i as u8,
                    file: &format!("v{i}.wav"),
                    gen_ms: 30_000,
                    template_name: (mode != "text").then_some("ref.wav"),
                    template_sha256: (mode != "text").then_some("ab12"),
                    analysis_json: (mode != "text").then_some("{\"bpm\":84}"),
                },
            )
            .unwrap();
        }
    }

    #[test]
    fn same_seed_again_repeats_every_parameter_under_a_new_id() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        insert_job(&conn, "j9", &[41, 7, 1999], "text");
        let rows = job_rows(&conn, "j9").unwrap();
        let again = same_seed_job(&rows, "j10".into()).unwrap();
        let original = GenerateJob {
            job_id: "j9".into(),
            caption: "lofi hip hop, dusty piano".into(),
            bpm: Some(84),
            key: Some(Key::FSharpMinor),
            time_signature: 4,
            duration_s: 45.0,
            seeds: vec![41, 7, 1999],
            steps: 8,
        };
        assert_eq!(GenerateJob { job_id: "j9".into(), ..again.clone() }, original);
        assert_eq!(again.job_id, "j10");
        // Rows of two jobs, or none, are refused.
        assert_eq!(same_seed_job(&[], "x".into()), Err("music.no_job"));
        insert_job(&conn, "j8", &[1, 2], "text");
        let mut mixed = job_rows(&conn, "j9").unwrap();
        mixed.extend(job_rows(&conn, "j8").unwrap());
        assert_eq!(same_seed_job(&mixed, "x".into()), Err("music.no_job"));
    }

    #[test]
    fn beats_are_cached_per_variant_and_the_schema_upgrade_is_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();
        insert_job(&conn, "j1", &[1, 2], "like");
        assert_eq!(beats(&conn, "j1", 0), None);
        let b = Beats { bpm: 84.2, beats_s: vec![0.1, 0.8], downbeat_phase: 2 };
        set_beats(&conn, "j1", 0, &b).unwrap();
        assert_eq!(beats(&conn, "j1", 0), Some(b));
        assert_eq!(beats(&conn, "j1", 1), None);
        assert_eq!(get(&conn, "j1", 1).unwrap().unwrap().template_sha256.as_deref(), Some("ab12"));
        let t = template_of(&conn, "j1").unwrap().unwrap();
        assert_eq!((t.0.as_str(), t.1.as_str()), ("ref.wav", "ab12"));
        insert_job(&conn, "j2", &[1, 2], "text");
        assert_eq!(template_of(&conn, "j2").unwrap(), None);
    }
}
