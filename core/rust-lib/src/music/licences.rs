//! Licence audit of the locked music environment.
//!
//! `music-helper/licenses.json` is produced by `tools/license_audit.py` from
//! the real environment; the tests here keep it honest against
//! `requirements.lock`: every locked package has an entry, every licence is
//! permissive (or LGPL as an unmodified library), and the non-commercial
//! music models (MusicGen/audiocraft, Essentia) never appear.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)] // version/source/note document the row; the checks read name + licence
pub struct LicenceRow {
    pub name: String,
    pub version: String,
    pub licence: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub note: Option<String>,
}

/// SPDX ids allowed in the chain. LGPL only as an unmodified, dynamically
/// loaded library (`frozendict`, `soxr`, libsndfile in `soundfile`).
pub const ALLOWED: &[&str] = &[
    "MIT",
    "MIT-0",
    "MIT-CMU",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Apache-2.0",
    "PSF-2.0",
    "CNRI-Python",
    "MPL-2.0",
    "Unlicense",
    "0BSD",
    "CC0-1.0",
    "HPND",
    "LGPL-2.1-only",
    "LGPL-2.1-or-later",
    "LGPL-3.0-only",
    "LGPL-3.0-or-later",
];

/// Exceptions allowed after `WITH`.
pub const ALLOWED_EXCEPTIONS: &[&str] = &["LLVM-exception"];

/// Package names that must never be installed: non-commercial music models
/// and the DCW wavelet package we deliberately leave out.
pub const FORBIDDEN: &[&str] = &["audiocraft", "musicgen", "essentia", "essentia-tensorflow", "pytorch-wavelets"];

/// Normalised package name (PEP 503).
pub fn norm(name: &str) -> String {
    name.to_ascii_lowercase().replace(['_', '.'], "-")
}

/// `(name, version)` of every package pinned in a `uv pip compile` lock.
pub fn lock_packages(lock: &str) -> Vec<(String, String)> {
    lock.lines()
        .filter(|l| !l.starts_with(' ') && !l.starts_with('#'))
        .filter_map(|l| {
            let (n, rest) = l.split_once("==")?;
            let v = rest.split_whitespace().next()?.trim_end_matches('\\').trim();
            Some((norm(n.trim()), v.to_string()))
        })
        .collect()
}

/// Whether an SPDX expression only uses allowed licences. Every operand of
/// `AND`/`OR` must be allowed (stricter than needed for `OR`, on purpose).
pub fn expression_allowed(expr: &str) -> bool {
    let cleaned = expr.replace(['(', ')'], " ");
    let mut any = false;
    for part in cleaned.split(" AND ").flat_map(|p| p.split(" OR ")) {
        let part = part.trim();
        if part.is_empty() {
            return false;
        }
        let (id, exc) = match part.split_once(" WITH ") {
            Some((a, b)) => (a.trim(), Some(b.trim())),
            None => (part, None),
        };
        if !ALLOWED.contains(&id) {
            return false;
        }
        if let Some(e) = exc {
            if !ALLOWED_EXCEPTIONS.contains(&e) {
                return false;
            }
        }
        any = true;
    }
    any
}

/// All problems of an audit against a lock (empty = clean).
pub fn audit(lock: &str, rows: &[LicenceRow]) -> Vec<String> {
    let mut problems = Vec::new();
    let locked = lock_packages(lock);
    for (name, _) in &locked {
        if FORBIDDEN.contains(&name.as_str()) {
            problems.push(format!("forbidden package in lock: {name}"));
        }
        if !rows.iter().any(|r| norm(&r.name) == *name) {
            problems.push(format!("no licence entry for {name}"));
        }
    }
    for r in rows {
        let n = norm(&r.name);
        if FORBIDDEN.contains(&n.as_str()) {
            problems.push(format!("forbidden package in audit: {n}"));
        }
        if r.licence.trim().eq_ignore_ascii_case("UNKNOWN") || !expression_allowed(r.licence.trim()) {
            problems.push(format!("{n}: licence `{}` not allowed", r.licence));
        }
    }
    problems
}

pub fn rows(json: &str) -> Result<Vec<LicenceRow>, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::{LICENSES_JSON, REQUIREMENTS_LOCK};

    fn shipped() -> Vec<LicenceRow> {
        rows(LICENSES_JSON).expect("licenses.json parses")
    }

    #[test]
    fn the_shipped_audit_is_clean() {
        let problems = audit(REQUIREMENTS_LOCK, &shipped());
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn every_locked_package_has_an_entry() {
        let locked = lock_packages(REQUIREMENTS_LOCK);
        assert!(locked.len() > 40, "lock parse found {} packages", locked.len());
        let rows = shipped();
        for (n, _) in locked {
            assert!(rows.iter().any(|r| norm(&r.name) == n), "{n} missing in licenses.json");
        }
    }

    #[test]
    fn forbidden_names_are_absent_from_the_lock() {
        let locked = lock_packages(REQUIREMENTS_LOCK);
        for f in FORBIDDEN {
            assert!(!locked.iter().any(|(n, _)| n == f), "{f} is in the lock");
        }
        assert!(locked.iter().any(|(n, v)| n == "torch" && v == "2.10.0"));
    }

    #[test]
    fn non_commercial_and_gpl_licences_are_red() {
        for bad in ["CC-BY-NC-4.0", "CC-BY-NC-SA-4.0", "GPL-3.0-only", "AGPL-3.0", "UNKNOWN", "", "Research only"] {
            assert!(!expression_allowed(bad), "`{bad}` must not pass");
        }
        assert!(!expression_allowed("MIT AND CC-BY-NC-4.0"));
        assert!(!expression_allowed("MIT OR GPL-2.0-only"));
        assert!(!expression_allowed("Apache-2.0 WITH Classpath-exception-2.0"));
        for good in ["MIT", "BSD-2-Clause AND Apache-2.0 WITH LLVM-exception", "(Apache-2.0 OR BSD-2-Clause)", "LGPL-3.0-only"] {
            assert!(expression_allowed(good), "`{good}` must pass");
        }
    }

    #[test]
    fn a_planted_nc_entry_or_wavelets_turn_the_audit_red() {
        let mut rows = shipped();
        rows.push(LicenceRow {
            name: "x".into(),
            version: "1".into(),
            licence: "CC-BY-NC-4.0".into(),
            source: String::new(),
            note: None,
        });
        assert!(!audit(REQUIREMENTS_LOCK, &rows).is_empty());
        let lock = format!("{REQUIREMENTS_LOCK}pytorch-wavelets==1.3.0 \\\n    --hash=sha256:00\n");
        assert!(audit(&lock, &shipped()).iter().any(|p| p.contains("pytorch-wavelets")));
    }
}
