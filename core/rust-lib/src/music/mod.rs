//! `music` — licence-safe music generation (ACE-Step 1.5, local, Apple
//! Silicon). Spec: `docs/superpowers/specs/2026-12-11-music-design.md`,
//! reference: `docs/music.md`.
//!
//! Stage 1 (this version): the environment — uv, Python 3.12.11, the
//! hash-pinned packages, the pinned ACE-Step source, the `ir_music` helper and
//! the weights — is set up on first use and probed (MPS). Generation arrives in
//! the next version.
//!
//! **The legal core:** a template file never reaches a generation process.
//! `music_protocol::GenerateJob` can carry only text, numbers and seeds (pinned
//! by the protocol crate's tests); a generate process accepts nothing else.
//!
//! Everything the helper downloads is pinned in `music-helper/`
//! (`requirements.lock`, `acestep.pin`, `uv.pin`, `weights.manifest.json`) and
//! embedded here with `include_str!`, so an installed app can't be pointed at
//! other packages by editing files in its bundle.

pub mod client;
pub mod export;
pub mod guards;
pub mod ipc;
pub mod job;
pub mod library;
pub mod loops;
pub mod loudness;
pub mod queue;
/// Only tests read it (the audit is checked, not shown).
#[cfg(test)]
pub mod licences;
pub mod setup;
pub mod prompt;
pub mod receipt;
pub mod sections;
pub mod similarity;
pub mod template;
pub mod wav_io;

use std::path::PathBuf;

/// The pinned files, embedded.
pub const REQUIREMENTS_LOCK: &str = include_str!("../../../../music-helper/requirements.lock");
pub const ACESTEP_PIN: &str = include_str!("../../../../music-helper/acestep.pin");
pub const UV_PIN: &str = include_str!("../../../../music-helper/uv.pin");
pub const WEIGHTS_MANIFEST: &str = include_str!("../../../../music-helper/weights.manifest.json");
#[cfg(test)]
pub const LICENSES_JSON: &str = include_str!("../../../../music-helper/licenses.json");
/// `__version__` of the helper this app ships.
pub const HELPER_INIT_PY: &str = include_str!("../../../../music-helper/ir_music/__init__.py");

/// Free space a job or setup step must leave over its own need.
pub const MIN_FREE_RESERVE: u64 = 4_500_000_000;
/// Below this, running downloads stop.
pub const ABORT_FREE: u64 = 3_000_000_000;

/// Music generation runs only on macOS on Apple Silicon (MPS).
pub fn supported() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
}

/// `~/Library/Application Support/InspectorRust/music`.
pub fn music_root() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("InspectorRust").join("music"))
}

/// The weights live next to the transcription models:
/// `~/Library/Application Support/InspectorRust/models/music/checkpoints`.
pub fn checkpoints() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("InspectorRust").join("models").join("music").join("checkpoints"))
}

/// The helper sources: `IR_MUSIC_HELPER_DIR` (development) or
/// `Contents/Resources/music-helper` in the app bundle.
pub fn helper_dir() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("IR_MUSIC_HELPER_DIR") {
        if !p.trim().is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    let exe = std::env::current_exe().ok()?;
    let resources = exe.parent()?.parent()?.join("Resources").join("music-helper");
    resources.is_dir().then_some(resources)
}

/// The helper version this app ships (`__version__` in `ir_music/__init__.py`).
pub fn helper_version() -> String {
    pin_value(HELPER_INIT_PY.replace(" = ", "=").replace('"', "").as_str(), "__version__").unwrap_or_default()
}

/// `key=value` lookup in a pin file (`#` comments ignored).
pub fn pin_value(text: &str, key: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()))
}

/// The torch version the lock pins (`torch==X`).
pub fn locked_torch() -> Option<String> {
    REQUIREMENTS_LOCK
        .lines()
        .find_map(|l| l.strip_prefix("torch==").map(|v| v.split_whitespace().next().unwrap_or("").to_string()))
}

/// Memory pressure: 1 normal, 2 warn, 4 critical (macOS), `None` elsewhere.
pub fn pressure() -> Option<u8> {
    #[cfg(target_os = "macos")]
    {
        crate::pulse::macos::pressure_level()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Bytes free on the volume of the home folder.
pub fn free_bytes() -> Option<u64> {
    crate::free_space::current().map(|f| f.available)
}

/// A `music.*` sentinel → the sentence for it (`music.err.<name>`). The part
/// after a `:` (e.g. an exception type) is detail and does not pick the key.
pub fn user_error(error: &str) -> String {
    let e = error.trim();
    if let Some(rest) = e.strip_prefix("music.") {
        let name = rest.split(':').next().unwrap_or("");
        let key = format!("music.err.{name}");
        let s = crate::i18n::t(&key);
        if s != key {
            return s;
        }
    }
    crate::i18n::t("music.err.unknown")
}

#[cfg(test)]
mod tests {
    use super::*;
    use music_protocol::{Event, GenerateJob};

    const PROTOCOL_PY: &str = include_str!("../../../../music-helper/ir_music/protocol.py");
    const MAIN_PY: &str = include_str!("../../../../music-helper/ir_music/__main__.py");
    const PROBE_PY: &str = include_str!("../../../../music-helper/ir_music/probe.py");
    const GENERATE_PY: &str = include_str!("../../../../music-helper/ir_music/generate.py");
    const ANALYZE_PY: &str = include_str!("../../../../music-helper/ir_music/analyze.py");

    /// A Rust source without its test module (the tests quote what they forbid).
    fn non_test(src: &str) -> &str {
        src.rfind("\n#[cfg(test)]\nmod tests").map(|i| &src[..i]).unwrap_or(src)
    }

    /// The music sources outside their tests, with names.
    fn music_sources() -> Vec<(&'static str, &'static str)> {
        vec![
            ("mod.rs", non_test(include_str!("mod.rs"))),
            ("client.rs", non_test(include_str!("client.rs"))),
            ("export.rs", non_test(include_str!("export.rs"))),
            ("guards.rs", non_test(include_str!("guards.rs"))),
            ("ipc.rs", non_test(include_str!("ipc.rs"))),
            ("job.rs", non_test(include_str!("job.rs"))),
            ("library.rs", non_test(include_str!("library.rs"))),
            ("prompt.rs", non_test(include_str!("prompt.rs"))),
            ("queue.rs", non_test(include_str!("queue.rs"))),
            ("sections.rs", non_test(include_str!("sections.rs"))),
            ("setup.rs", non_test(include_str!("setup.rs"))),
            ("similarity.rs", non_test(include_str!("similarity.rs"))),
            ("template.rs", non_test(include_str!("template.rs"))),
        ]
    }

    /// The legal core, app side: a template path is handed to a helper in
    /// exactly one place (`client::spawn_analyze`, an analyze process); the
    /// only generate start is the queue's, with the job and its library
    /// folder — never the template, its path or its analysis.
    #[test]
    fn template_paths_reach_only_the_analyzer() {
        let mut generate_calls = Vec::new();
        let mut analyze_cmds = Vec::new();
        let mut analyze_calls = Vec::new();
        for (name, src) in music_sources() {
            for (i, _) in src.match_indices("spawn_generate(") {
                if !src[..i].ends_with("fn ") {
                    let end = i + src[i..].find(')').unwrap();
                    generate_calls.push((name, src[i..=end].to_string()));
                }
            }
            if src.contains("HelperCommand::Analyze") {
                analyze_cmds.push(name);
            }
            for (i, _) in src.match_indices("spawn_analyze(") {
                if !src[..i].ends_with("fn ") {
                    analyze_calls.push(name);
                }
            }
        }
        assert_eq!(
            generate_calls,
            [("queue.rs", "spawn_generate(&l, &job.job, &dir, &CONTROL)".to_string())],
            "a generate process is started only by the queue, with the job"
        );
        assert_eq!(analyze_cmds, ["client.rs"], "only spawn_analyze builds an Analyze command");
        assert_eq!(analyze_calls, ["template.rs"], "templates and variants are measured through template.rs only");
        // The client's analyze entry runs the analyze mode, the generate entry the generate mode.
        let client = non_test(include_str!("client.rs"));
        let a = client.find("pub fn spawn_analyze(").unwrap();
        let body = &client[a..a + client[a..].find("\n}\n").unwrap()];
        assert!(body.contains("Mode::Analyze") && !body.contains("Mode::Generate"));
    }

    /// An analysis process only measures: no torch, no ACE-Step.
    #[test]
    fn analyze_py_never_loads_the_model() {
        let c = code(ANALYZE_PY);
        for bad in ["import torch", "from torch", "acestep", "generate", "GenerationParams"] {
            assert!(!c.contains(bad), "analyze.py contains `{bad}`");
        }
        assert!(c.contains("music.template_unreadable"));
        // ...and an analyze process accepts only the analyze command.
        assert!(MAIN_PY.contains("\"analyze\": protocol.CMD_ANALYZE"));
    }

    /// The analysis writes the melody encoding the Rust check understands
    /// (MIDI notes from the contour tracker), and every feature dict it
    /// returns carries that version — data without it reads as the old
    /// pitch-class encoding and is never cleared.
    #[test]
    fn analyze_py_writes_the_current_melody_encoding() {
        let c = code(ANALYZE_PY);
        let want = format!("FEATURES_VERSION = {}", music_protocol::FEATURES_VERSION);
        assert!(c.contains(&want), "analyze.py lacks `{want}`");
        let returns: Vec<&str> = c.lines().filter(|l| l.trim_start().starts_with("return {\"chroma\"")).collect();
        assert_eq!(returns.len(), 2, "{returns:?}");
        for r in returns {
            assert!(r.contains("\"version\": FEATURES_VERSION"), "{r}");
        }
        assert!(c.contains("melody_per_beat(melody_contour(cqt)"), "the melody comes from the contour tracker");
    }

    /// Code lines only (comments and the docstring would otherwise satisfy or
    /// trip the pins with prose).
    fn code(src: &str) -> String {
        let mut out = String::new();
        let mut in_doc = false;
        for line in src.lines() {
            let t = line.trim();
            if in_doc {
                // A docstring ends on the line that ends with the quotes
                // (also when the text runs up to them).
                if t.ends_with("\"\"\"") {
                    in_doc = false;
                }
                continue;
            }
            if t.starts_with("\"\"\"") {
                let closes = t.len() > 3 && t.ends_with("\"\"\"");
                in_doc = !closes;
                continue;
            }
            if t.starts_with('#') {
                continue;
            }
            out.push_str(line.split(" #").next().unwrap_or(""));
            out.push('\n');
        }
        out
    }

    /// The legal core on the Python side: text to music only, no reference or
    /// source audio, no audio codes, no language model, DCW off, offline.
    #[test]
    fn generate_py_is_text_to_music_only() {
        let c = code(GENERATE_PY);
        for line in [
            "task_type=\"text2music\",",
            "reference_audio=None,",
            "src_audio=None,",
            "audio_codes=\"\",",
            "lyrics=\"[Instrumental]\",",
            "instrumental=True,",
            "thinking=False,",
            "use_cot_metas=False,",
            "use_cot_caption=False,",
            "use_cot_language=False,",
            "dcw_enabled=False,",
            "assert p.task_type == \"text2music\" and p.reference_audio is None and p.src_audio is None and not p.audio_codes",
            "assert p.dcw_enabled is False",
            "use_mlx_dit=False",
            "save_dir=None",
            "HF_HUB_OFFLINE",
        ] {
            assert!(c.contains(line), "generate.py lacks `{line}`");
        }
        for field in ["reference_audio=", "src_audio="] {
            for (i, _) in c.match_indices(field) {
                assert!(c[i + field.len()..].starts_with("None"), "generate.py passes a non-None {field}");
            }
        }
        for bad in [
            "\"cover\"",
            "\"repaint\"",
            "\"lego\"",
            "\"extract\"",
            "\"complete\"",
            "use_mlx_dit=True",
            "dcw_enabled=True",
            "dcw_enabled=None",
            "audio_cover_strength",
            "thinking=True",
        ] {
            assert!(!c.contains(bad), "generate.py contains `{bad}`");
        }
        assert_eq!(c.matches("task_type=").count(), 1, "one task_type assignment");
        // The job is read only through the allowed field names.
        let allowed = ["job_id", "caption", "bpm", "key", "time_signature", "duration_s", "seeds", "steps"];
        for (i, _) in c.match_indices("job[\"") {
            let rest = &c[i + 5..];
            let name = &rest[..rest.find('"').unwrap()];
            assert!(allowed.contains(&name), "generate.py reads job field `{name}`");
        }
        assert!(c.contains("protocol.GENERATE_JOB_FIELDS"), "the job must be checked against the allowed set");
    }

    /// `Key::as_acestep` and the helper's KEYS table agree for all 24 keys,
    /// and every spelling is one ACE-Step accepts (`VALID_KEYSCALES`).
    #[test]
    fn keys_match_the_helper_table_and_acestep_spelling() {
        let mut seen = 0;
        for k in music_protocol::Key::ALL {
            let name = serde_json::to_value(k).unwrap().as_str().unwrap().to_string();
            let spelled = k.as_acestep();
            assert!(
                GENERATE_PY.contains(&format!("\"{name}\": \"{spelled}\"")),
                "generate.py KEYS lacks {name} -> {spelled}"
            );
            let (note, mode) = spelled.split_once(' ').unwrap();
            assert!(["major", "minor"].contains(&mode));
            let mut ch = note.chars();
            assert!("ABCDEFG".contains(ch.next().unwrap()));
            assert!(matches!(ch.as_str(), "" | "#"), "{spelled}");
            seen += 1;
        }
        assert_eq!(seen, 24);
        assert_eq!(music_protocol::Key::FSharpMinor.as_acestep(), "F# minor");
        assert_eq!(music_protocol::Key::ASharpMajor.as_acestep(), "A# major");
    }
    const EN: &str = include_str!("../../../frontend/src/locales/en.json");
    const DE: &str = include_str!("../../../frontend/src/locales/de.json");

    /// Every `"music.<name>` literal (not followed by another `.`) in a source.
    fn sentinels(src: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = src;
        while let Some(i) = rest.find("\"music.") {
            let after = &rest[i + 7..];
            let name: String = after.chars().take_while(|c| c.is_ascii_lowercase() || *c == '_').collect();
            let next = after[name.len()..].chars().next();
            if !name.is_empty() && next != Some('.') {
                out.push(name);
            }
            rest = &rest[i + 7..];
        }
        out
    }

    #[test]
    fn the_python_mirror_knows_every_event_and_job_field() {
        // Event variants as the protocol serialises them.
        let samples = [
            music_protocol::encode(&Event::Done),
            music_protocol::encode(&Event::Error { error: String::new() }),
            music_protocol::encode(&Event::Ready {
                helper_version: String::new(),
                torch: String::new(),
                mps: true,
                cuda: false,
                python: String::new(),
            }),
        ];
        for s in samples {
            let v: serde_json::Value = serde_json::from_str(&s).unwrap();
            let tag = v["event"].as_str().unwrap().to_string();
            assert!(PROTOCOL_PY.contains(&format!("\"{tag}\"")), "protocol.py lacks event `{tag}`");
            for k in v.as_object().unwrap().keys() {
                assert!(PROTOCOL_PY.contains(&format!("\"{k}\"")), "protocol.py lacks field `{k}`");
            }
        }
        for tag in ["ready", "progress", "variant", "analysis", "done", "error"] {
            assert!(PROTOCOL_PY.contains(&format!("\"{tag}\"")), "protocol.py lacks event `{tag}`");
        }
        let analyze = music_protocol::encode(&music_protocol::Command::Analyze {
            path: "/x.wav".into(),
            want_features: true,
            tempo_hint: Some(120.0),
        });
        let v: serde_json::Value = serde_json::from_str(&analyze).unwrap();
        let start = PROTOCOL_PY.find("ANALYZE_FIELDS = (").expect("analyze field tuple");
        let tuple = &PROTOCOL_PY[start..start + PROTOCOL_PY[start..].find(')').unwrap()];
        for k in v.as_object().unwrap().keys().filter(|k| *k != "cmd") {
            assert!(tuple.contains(&format!("\"{k}\"")), "protocol.py lacks analyze field `{k}`");
        }
        for f in ["phase", "variant", "of", "done", "total", "index", "seed", "file_name", "duration_s", "gen_ms", "peaks"] {
            assert!(PROTOCOL_PY.contains(&format!("\"{f}\"")), "protocol.py lacks field `{f}`");
        }
        let job = GenerateJob {
            job_id: "a".into(),
            caption: "c".into(),
            bpm: None,
            key: None,
            time_signature: 4,
            duration_s: 10.0,
            seeds: vec![1, 2],
            steps: music_protocol::STEPS,
        };
        let v = serde_json::to_value(job).unwrap();
        let start = PROTOCOL_PY.find("GENERATE_JOB_FIELDS = (").expect("field tuple");
        let tuple = &PROTOCOL_PY[start..start + PROTOCOL_PY[start..].find(')').unwrap()];
        let listed = tuple.matches('"').count() / 2;
        assert_eq!(listed, v.as_object().unwrap().len(), "protocol.py lists a different field set");
        for k in v.as_object().unwrap().keys() {
            assert!(tuple.contains(&format!("\"{k}\"")), "protocol.py lacks job field `{k}`");
        }
    }

    #[test]
    fn the_helper_starts_offline_and_keeps_stdout_for_the_protocol() {
        let offline = MAIN_PY.find("HF_HUB_OFFLINE").expect("offline env set");
        let first_import = MAIN_PY.find("import argparse").expect("imports");
        assert!(offline < first_import, "offline env must be set before library imports");
        assert!(MAIN_PY.contains("sys.stdout = sys.stderr"), "library prints must not reach the protocol");
        assert!(MAIN_PY.contains("music.wrong_command"));
        // A generate process accepts only the generate command.
        assert!(MAIN_PY.contains("\"generate\": protocol.CMD_GENERATE"));
        assert!(!PROBE_PY.contains("acestep"), "the probe never loads the model");
    }

    #[test]
    fn every_music_sentinel_has_a_sentence_in_both_languages() {
        let mut names = Vec::new();
        for src in [
            include_str!("mod.rs"),
            include_str!("setup.rs"),
            include_str!("ipc.rs"),
            include_str!("licences.rs"),
            include_str!("../../../../music-protocol/src/lib.rs"),
            include_str!("client.rs"),
            include_str!("guards.rs"),
            include_str!("job.rs"),
            include_str!("library.rs"),
            include_str!("queue.rs"),
            include_str!("export.rs"),
            include_str!("prompt.rs"),
            include_str!("sections.rs"),
            include_str!("similarity.rs"),
            include_str!("template.rs"),
            include_str!("wav_io.rs"),
            include_str!("loudness.rs"),
            include_str!("loops.rs"),
            include_str!("receipt.rs"),
            MAIN_PY,
            PROBE_PY,
            GENERATE_PY,
            ANALYZE_PY,
        ] {
            names.extend(sentinels(src));
        }
        names.sort();
        names.dedup();
        assert!(names.len() > 15, "the scan found too few sentinels — broken scan?");
        let en: serde_json::Value = serde_json::from_str(EN).unwrap();
        let de: serde_json::Value = serde_json::from_str(DE).unwrap();
        for n in names {
            let key = format!("music.err.{n}");
            assert!(en.get(&key).is_some(), "en.json lacks {key}");
            assert!(de.get(&key).is_some(), "de.json lacks {key}");
        }
    }

    #[test]
    fn user_error_picks_the_key_before_the_detail() {
        // The test catalogue is English (see i18n tests).
        assert_eq!(user_error("music.internal:KeyError"), crate::i18n::t("music.err.internal"));
        assert_ne!(user_error("music.mps_unavailable"), "music.err.mps_unavailable");
        assert_eq!(user_error("nonsense"), crate::i18n::t("music.err.unknown"));
    }

    #[test]
    fn pins_read_back() {
        assert_eq!(pin_value(UV_PIN, "version").as_deref(), Some("0.7.15"));
        assert_eq!(pin_value(UV_PIN, "python").as_deref(), Some("3.12.11"));
        assert_eq!(
            pin_value(ACESTEP_PIN, "commit").as_deref(),
            Some("ca1e85fe9430179831e6bc6be790c332190a3866")
        );
        assert_eq!(locked_torch().as_deref(), Some("2.10.0"));
        let v = helper_version();
        assert!(v.split('.').count() == 3, "helper version `{v}`");
        // The helper ships with the app: its version is the app version.
        assert_eq!(v, env!("CARGO_PKG_VERSION"));
    }
}
