//! All bindings in one place (stage 7 of the BetterTouchTool programme):
//! a file that carries gestures, keyboard rules, mouse rules and modifier
//! keys to another Mac, and a printable cheat sheet.
//!
//! **Importing never approves a script.** Shell commands, AppleScript,
//! pasted text and menu clicks that arrive in a file stay unapproved until
//! the user reads them on this Mac — the same rule as for a sync.

use serde::{Deserialize, Serialize};

use crate::db::DbHandle;
use crate::gestures::bindings::GestureBinding;
use crate::i18n::{t, tf};
use crate::keys::KeyRule;
use crate::modkeys::ModKeysConfig;
use crate::mouse::MouseRule;

pub const FORMAT: &str = "inspector-rust-bindings";
pub const VERSION: u32 = 1;
/// A bindings file larger than this is not read.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BindingsFile {
    pub format: String,
    pub version: u32,
    /// Missing = leave this part as it is on this Mac.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gestures: Option<Vec<GestureBinding>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<Vec<KeyRule>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse: Option<Vec<MouseRule>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modkeys: Option<ModKeysConfig>,
}

/// What an import changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ImportSummary {
    pub gestures: usize,
    pub keys: usize,
    pub mouse: usize,
    pub modkey_taps: usize,
    /// Rules whose script waits for approval on this Mac.
    pub unapproved: usize,
    /// Rules that open a file or program on this Mac: imported switched off.
    pub switched_off: usize,
}

/// An action that opens something local (a program, a script file, a
/// folder) — sequence steps included. From a foreign file that is as
/// dangerous as a script, so such a rule arrives switched off.
pub fn opens_local(action: &crate::gestures::bindings::BindingAction) -> bool {
    use crate::gestures::bindings::BindingAction as A;
    match action {
        A::Open { target } => {
            let t = target.trim().to_ascii_lowercase();
            !(t.starts_with("http://") || t.starts_with("https://") || t.starts_with("mailto:"))
        }
        A::Sequence { steps, .. } => steps.iter().any(opens_local),
        _ => false,
    }
}

fn switch_off(enabled: &mut bool, action: &crate::gestures::bindings::BindingAction, count: &mut usize) {
    if *enabled && opens_local(action) {
        *enabled = false;
        *count += 1;
    }
}

pub fn export(db: &DbHandle) -> BindingsFile {
    BindingsFile {
        format: FORMAT.into(),
        version: VERSION,
        gestures: Some(crate::gestures::bindings::load(db)),
        keys: Some(crate::keys::load(db)),
        mouse: Some(crate::mouse::load(db)),
        modkeys: Some(crate::modkeys::load(db)),
    }
}

/// Read a bindings file: our format, a version this app knows.
pub fn parse(text: &str) -> Result<BindingsFile, String> {
    let file: BindingsFile = serde_json::from_str(text).map_err(|_| t("cheat.err.not_a_file"))?;
    if file.format != FORMAT {
        return Err(t("cheat.err.not_a_file"));
    }
    if file.version > VERSION {
        return Err(tf("cheat.err.newer", &[("v", &file.version.to_string())]));
    }
    Ok(file)
}

/// Every part checked before anything is written; then saved. A part that
/// fails stops the whole import (nothing half-imported).
pub fn validate(file: BindingsFile, taken_keys: &[(tauri_plugin_global_shortcut::Shortcut, String)]) -> Result<BindingsFile, String> {
    let prefix = |part: &str, e: String| tf("cheat.err.part", &[("part", part), ("why", &e)]);
    Ok(BindingsFile {
        gestures: file.gestures.map(crate::gestures::bindings::validate).transpose().map_err(|e| prefix("gestures", e))?,
        keys: file.keys.map(|k| crate::keys::validate(k, taken_keys)).transpose().map_err(|e| prefix("keys", e))?,
        mouse: file.mouse.map(crate::mouse::validate).transpose().map_err(|e| prefix("mouse", e))?,
        modkeys: file.modkeys.map(crate::modkeys::validate).transpose().map_err(|e| prefix("modkeys", e))?,
        ..file
    })
}

/// Save the checked parts. Approves nothing; rules that open something
/// local arrive switched off (see [`opens_local`]).
pub fn save(db: &DbHandle, mut file: BindingsFile) -> Result<ImportSummary, String> {
    let mut s = ImportSummary::default();
    for b in file.gestures.iter_mut().flatten() {
        switch_off(&mut b.enabled, &b.action, &mut s.switched_off);
    }
    for r in file.keys.iter_mut().flatten() {
        switch_off(&mut r.enabled, &r.action, &mut s.switched_off);
    }
    for r in file.mouse.iter_mut().flatten() {
        switch_off(&mut r.enabled, &r.action, &mut s.switched_off);
    }
    for r in file.modkeys.iter_mut().flat_map(|c| c.taps.iter_mut()) {
        switch_off(&mut r.enabled, &r.action, &mut s.switched_off);
    }
    let mut hashes: Vec<String> = Vec::new();
    if let Some(list) = file.gestures {
        s.gestures = list.len();
        hashes.extend(list.iter().flat_map(|b| b.action.script_hashes()));
        crate::gestures::bindings::save(db, list)?;
    }
    if let Some(list) = file.keys {
        s.keys = list.len();
        hashes.extend(list.iter().flat_map(|r| r.action.script_hashes()));
        crate::keys::save(db, list, &[])?;
    }
    if let Some(list) = file.mouse {
        s.mouse = list.len();
        hashes.extend(list.iter().flat_map(|r| r.action.script_hashes()));
        crate::mouse::save(db, list)?;
    }
    if let Some(cfg) = file.modkeys {
        s.modkey_taps = cfg.taps.len();
        hashes.extend(cfg.taps.iter().flat_map(|r| r.action.script_hashes()));
        crate::modkeys::save(db, cfg)?;
    }
    s.unapproved = usize::from(crate::actions::unapproved(db, &hashes));
    Ok(s)
}

/// `stem.ext` in `dir`, or the first free `stem N.ext` from 2 (the Finder's
/// "keep both" naming) — never overwrites.
pub fn free_name(dir: &std::path::Path, stem: &str, ext: &str, exists: impl Fn(&std::path::Path) -> bool) -> std::path::PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !exists(&first) {
        return first;
    }
    (2..10_000).map(|n| dir.join(format!("{stem} {n}.{ext}"))).find(|p| !exists(p)).unwrap_or(first)
}

/// One line of the printed cheat sheet (labels come from the panel, in the
/// app language).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheatRow {
    pub group: String,
    pub trigger: String,
    pub action: String,
    #[serde(rename = "where")]
    pub place: String,
    pub enabled: bool,
}

/// The cheat sheet as one self-contained HTML page (report style).
pub fn cheat_html(rows: &[CheatRow], title: &str, subject: &str) -> String {
    use crate::loc_export::esc;
    let mut body = String::new();
    let mut groups: Vec<&str> = Vec::new();
    for r in rows {
        if !groups.contains(&r.group.as_str()) {
            groups.push(&r.group);
        }
    }
    for g in groups {
        body.push_str(&format!("<h2>{}</h2>\n<table><tbody>\n", esc(g)));
        for r in rows.iter().filter(|r| r.group == g) {
            let off = if r.enabled { "" } else { " style=\"opacity:.5\"" };
            body.push_str(&format!(
                "<tr{off}><td class=\"rp-text\"><strong>{}</strong></td><td class=\"rp-text\">{}</td><td class=\"rp-text\">{}</td></tr>\n",
                esc(&r.trigger),
                esc(&r.action),
                esc(&r.place)
            ));
        }
        body.push_str("</tbody></table>\n");
    }
    if rows.is_empty() {
        body.push_str(&format!("<p class=\"rp-lede\">{}</p>", esc(&t("cheat.empty"))));
    }
    crate::report_style::shell(&esc(&t("cheat.kicker")), &esc(title), &esc(subject), &body, "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gestures::bindings::BindingAction;
    use crate::mouse::{MouseTrigger, RuleMods};

    fn sample() -> BindingsFile {
        BindingsFile {
            format: FORMAT.into(),
            version: VERSION,
            gestures: None,
            keys: Some(vec![KeyRule {
                id: String::new(),
                keys: "Ctrl+Alt+KeyM".into(),
                action: BindingAction::MuteToggle,
                app: None,
                app_name: None,
                enabled: true,
            }]),
            mouse: Some(vec![MouseRule {
                id: String::new(),
                trigger: MouseTrigger::Button { button: 2 },
                mods: RuleMods::default(),
                action: BindingAction::Shell { command: "say hi".into() },
                app: None,
                app_name: None,
                enabled: true,
            }]),
            modkeys: None,
        }
    }

    #[test]
    fn a_file_survives_the_trip_and_missing_parts_stay_missing() {
        let text = serde_json::to_string(&sample()).unwrap();
        assert!(!text.contains("\"gestures\""), "a part that is not exported is left out");
        let back = parse(&text).unwrap();
        assert_eq!(back, sample());
        assert!(back.gestures.is_none() && back.modkeys.is_none());
    }

    #[test]
    fn a_foreign_or_newer_file_is_refused() {
        assert!(parse("{}").is_err());
        assert!(parse("not json").is_err());
        assert!(parse(r#"{"format":"something-else","version":1}"#).is_err());
        let newer = format!(r#"{{"format":"{FORMAT}","version":{}}}"#, VERSION + 1);
        assert!(parse(&newer).is_err());
        assert!(parse(&format!(r#"{{"format":"{FORMAT}","version":{VERSION}}}"#)).is_ok());
    }

    #[test]
    fn validation_checks_every_part_and_names_the_bad_one() {
        assert!(validate(sample(), &[]).is_ok());
        let mut bad = sample();
        bad.mouse.as_mut().unwrap()[0].trigger = MouseTrigger::Button { button: 0 };
        let err = validate(bad, &[]).unwrap_err();
        assert!(err.contains("mouse"), "{err}");
        let mut bad = sample();
        bad.keys.as_mut().unwrap()[0].keys = "KeyM".into();
        assert!(validate(bad, &[]).unwrap_err().contains("keys"));
    }

    #[test]
    fn importing_saves_the_parts_and_approves_no_script() {
        let db: DbHandle = std::sync::Arc::new(parking_lot::Mutex::new(rusqlite::Connection::open_in_memory().unwrap()));
        crate::settings::init_table(&db).unwrap();
        let file = validate(sample(), &[]).unwrap();
        let s = save(&db, file).unwrap();
        assert_eq!((s.keys, s.mouse, s.gestures, s.modkey_taps), (1, 1, 0, 0));
        assert_eq!(s.unapproved, 1, "the shell command waits for approval");
        assert_eq!(crate::mouse::load(&db).len(), 1);
        assert!(crate::actions::unapproved(&db, &crate::mouse::load(&db)[0].action.script_hashes()));
        // The export carries what is stored.
        let out = export(&db);
        assert_eq!(out.keys.unwrap()[0].keys, "Ctrl+Alt+KeyM");
    }

    #[test]
    fn a_rule_that_opens_something_local_arrives_switched_off() {
        let open = |t: &str| BindingAction::Open { target: t.into() };
        assert!(opens_local(&open("/Applications/Calculator.app")));
        assert!(opens_local(&open("/Users/x/run.command")));
        assert!(opens_local(&open("smb://host/share")));
        assert!(!opens_local(&open("https://celox.io")));
        assert!(!opens_local(&open("MAILTO:a@b.example")));
        assert!(opens_local(&BindingAction::Sequence { steps: vec![BindingAction::MuteToggle, open("/bin")], pause_ms: 0 }));
        assert!(!opens_local(&BindingAction::MuteToggle));

        let db: DbHandle = std::sync::Arc::new(parking_lot::Mutex::new(rusqlite::Connection::open_in_memory().unwrap()));
        crate::settings::init_table(&db).unwrap();
        let mut file = sample();
        file.keys.as_mut().unwrap()[0].action = open("/Applications/Calculator.app");
        let s = save(&db, validate(file, &[]).unwrap()).unwrap();
        assert_eq!(s.switched_off, 1);
        assert!(!crate::keys::load(&db)[0].enabled, "stored switched off");
        assert!(crate::mouse::load(&db)[0].enabled, "a rule without a local target stays on");
    }

    #[test]
    fn a_free_name_never_overwrites() {
        let dir = std::path::Path::new("/d");
        let taken = ["/d/x.json", "/d/x 2.json"];
        let out = free_name(dir, "x", "json", |p| taken.contains(&p.to_str().unwrap()));
        assert_eq!(out, std::path::PathBuf::from("/d/x 3.json"));
        assert_eq!(free_name(dir, "y", "pdf", |_| false), std::path::PathBuf::from("/d/y.pdf"));
    }

    #[test]
    fn the_cheat_sheet_groups_rows_and_escapes_text() {
        let row = |g: &str, tr: &str| CheatRow { group: g.into(), trigger: tr.into(), action: "<b>x</b>".into(), place: "everywhere".into(), enabled: true };
        let html = cheat_html(&[row("Keys", "⌃⌥M"), row("Mouse", "Middle"), row("Keys", "⌃⌥N")], "Cheat sheet", "Mac");
        assert_eq!(html.matches("<h2>").count(), 2);
        assert!(html.find("⌃⌥N").unwrap() < html.find("<h2>Mouse").unwrap(), "rows stay in their group");
        assert!(!html.contains("<b>x</b>") && html.contains("&lt;b&gt;x&lt;/b&gt;"));
    }
}
