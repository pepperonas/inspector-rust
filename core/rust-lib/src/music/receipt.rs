//! The licence receipt next to every export: `<stem>.license.json`
//! (schema `ir.music.receipt/1`), optionally rendered as HTML/PDF.
//!
//! What the receipt may say about a template: its **file name and hash** —
//! never its path, never audio. No value in the receipt is an absolute path
//! (pinned). Both notices are written in English and German regardless of the
//! UI language, because the file outlives the app's setting.

use super::loudness::Normalised;
use super::similarity::{Similarity, Verdict};
use crate::i18n::{t_in, Lang};
use serde::Serialize;

pub const SCHEMA: &str = "ir.music.receipt/1";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Model {
    pub name: &'static str,
    pub code: String,
    pub code_licence: &'static str,
    pub weights: String,
    pub weights_licence: &'static str,
    pub text_encoder: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Engine {
    pub torch: String,
    pub device: &'static str,
    pub dtype: &'static str,
    pub steps: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TemplateRef {
    pub file_name: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SimilarityRef {
    pub score: f32,
    pub threshold: f32,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LoudnessRef {
    pub target_lufs: f64,
    pub achieved_lufs: Option<f64>,
    pub true_peak_dbtp: f64,
    /// Largest gain reduction of the limiter (0 = none).
    pub limiter_db: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LoopRef {
    pub bars: u32,
    pub start_s: f64,
    pub crossfade_ms: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Receipt {
    pub schema: &'static str,
    pub file: String,
    pub sha256: String,
    pub created: String,
    pub app_version: String,
    pub model: Model,
    pub engine: Engine,
    pub mode: String,
    pub prompt: String,
    pub bpm: Option<u16>,
    pub key: Option<String>,
    pub duration_s: f64,
    pub seed: u32,
    pub template: Option<TemplateRef>,
    pub similarity: Option<SimilarityRef>,
    pub loudness: LoudnessRef,
    #[serde(rename = "loop")]
    pub loop_: Option<LoopRef>,
    pub notice_en: String,
    pub notice_de: String,
}

/// Everything the builder needs from the export.
pub struct Input<'a> {
    /// The exported file's name (no folder).
    pub file: &'a str,
    pub sha256: &'a str,
    pub created: chrono::DateTime<chrono::FixedOffset>,
    pub mode: &'a str,
    pub prompt: &'a str,
    pub bpm: Option<u16>,
    /// Serde name of the key (`a_minor`).
    pub key: Option<&'a str>,
    pub duration_s: f64,
    pub seed: u32,
    pub steps: u8,
    pub template_name: Option<&'a str>,
    pub template_sha256: Option<&'a str>,
    pub similarity: Option<&'a Similarity>,
    pub loudness: Normalised,
    pub loop_: Option<LoopRef>,
}

/// The notice in one language: copyright always; text mode adds the
/// residual risk (no copy check), a file mode the note that a check ran.
pub fn notice(lang: Lang, mode: &str) -> String {
    let second = if mode == "text" { "music.notice.text_risk" } else { "music.notice.checked" };
    format!("{} {}", t_in(lang, "music.notice.copyright"), t_in(lang, second))
}

/// The model as the pins say (commit, revision, torch).
pub fn model() -> Model {
    let commit = super::pin_value(super::ACESTEP_PIN, "commit").unwrap_or_default();
    let revision = serde_json::from_str::<serde_json::Value>(super::WEIGHTS_MANIFEST)
        .ok()
        .and_then(|v| v["revision"].as_str().map(str::to_string))
        .unwrap_or_default();
    Model {
        name: "ACE-Step 1.5 (acestep-v15-turbo)",
        code: format!("github.com/ACE-Step/ACE-Step-1.5@{commit}"),
        code_licence: "MIT",
        weights: format!("huggingface.co/ACE-Step/Ace-Step1.5@{revision}"),
        weights_licence: "MIT",
        text_encoder: "Qwen3-Embedding-0.6B (Apache-2.0)",
    }
}

/// ACE-Step's spelling of a serde key name (`a_minor` → `A minor`).
pub fn key_label(serde_name: &str) -> Option<String> {
    serde_json::from_value::<music_protocol::Key>(serde_json::Value::String(serde_name.to_string()))
        .ok()
        .map(|k| k.as_acestep())
}

fn round(v: f64, places: i32) -> f64 {
    let f = 10f64.powi(places);
    (v * f).round() / f
}

pub fn build(i: &Input) -> Receipt {
    let file_mode = i.mode != "text";
    Receipt {
        schema: SCHEMA,
        file: i.file.to_string(),
        sha256: i.sha256.to_string(),
        created: i.created.to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        model: model(),
        engine: Engine {
            torch: super::locked_torch().unwrap_or_default(),
            device: "mps",
            dtype: "bfloat16",
            steps: i.steps,
        },
        mode: i.mode.to_string(),
        prompt: i.prompt.to_string(),
        bpm: i.bpm,
        key: i.key.and_then(key_label),
        duration_s: round(i.duration_s, 3),
        seed: i.seed,
        template: match (file_mode, i.template_name, i.template_sha256) {
            (true, Some(n), Some(h)) => Some(TemplateRef {
                // A name only — never a folder, even if one slipped in.
                file_name: n.rsplit(['/', '\\']).next().unwrap_or(n).to_string(),
                sha256: h.to_string(),
            }),
            _ => None,
        },
        similarity: i
            .similarity
            .filter(|_| file_mode)
            .map(|s| SimilarityRef { score: round(s.score as f64, 3) as f32, threshold: s.threshold, verdict: s.verdict }),
        loudness: LoudnessRef {
            target_lufs: i.loudness.target_lufs,
            achieved_lufs: i.loudness.achieved_lufs.map(|v| round(v, 2)),
            true_peak_dbtp: round(i.loudness.true_peak_dbtp, 2),
            limiter_db: round(i.loudness.limited_db, 2),
        },
        loop_: i.loop_.clone(),
        notice_en: notice(Lang::En, i.mode),
        notice_de: notice(Lang::De, i.mode),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The receipt as a report page (the app language), rendered by
/// `report_style::shell` — the same look and signature as every export.
pub fn html(r: &Receipt) -> String {
    use crate::i18n::t;
    use crate::report_style::{stats, Stat};
    let num = |v: f64, d: usize| format!("{v:.d$}");
    let strip = stats(&[
        Stat { label: &t("music.receipt.mode"), value: esc(&t(&format!("music.mode.{}", r.mode))), unit: None },
        Stat { label: &t("music.receipt.length"), value: num(r.duration_s, 1), unit: Some("s") },
        Stat {
            label: &t("music.receipt.loudness"),
            value: r.loudness.achieved_lufs.map(|v| num(v, 1)).unwrap_or_else(|| "—".into()),
            unit: Some("LUFS"),
        },
        Stat { label: &t("music.receipt.peak"), value: num(r.loudness.true_peak_dbtp, 1), unit: Some("dBTP") },
        Stat { label: &t("music.receipt.limiter"), value: num(0.0 - r.loudness.limiter_db, 1), unit: Some("dB") },
    ]);
    let mut rows: Vec<(String, String)> = vec![
        (t("music.receipt.file"), r.file.clone()),
        ("SHA-256".into(), r.sha256.clone()),
        (t("music.receipt.created"), r.created.clone()),
        (t("music.receipt.prompt"), r.prompt.clone()),
        (t("music.receipt.seed"), r.seed.to_string()),
        ("BPM".into(), r.bpm.map(|b| b.to_string()).unwrap_or_else(|| "—".into())),
        (t("music.receipt.key"), r.key.clone().unwrap_or_else(|| "—".into())),
        (t("music.receipt.model"), format!("{} · {}", r.model.name, r.model.code)),
        (t("music.receipt.weights"), format!("{} ({})", r.model.weights, r.model.weights_licence)),
        (t("music.receipt.engine"), format!("torch {} · {} · {} · {} steps", r.engine.torch, r.engine.device, r.engine.dtype, r.engine.steps)),
    ];
    if let Some(tp) = &r.template {
        rows.push((t("music.receipt.template"), format!("{} · {}", tp.file_name, tp.sha256)));
    }
    if let Some(s) = &r.similarity {
        rows.push((t("music.receipt.similarity"), format!("{:.2} / {:.2}", s.score, s.threshold)));
    }
    if let Some(l) = &r.loop_ {
        rows.push((t("music.receipt.loop"), format!("{} bars · {:.2} s · {} ms", l.bars, l.start_s, l.crossfade_ms)));
    }
    let table: String = rows
        .iter()
        .map(|(k, v)| format!("<tr><td>{}</td><td class=\"rp-text\">{}</td></tr>", esc(k), esc(v)))
        .collect();
    let body = format!(
        "{strip}<table><tbody>{table}</tbody></table><p class=\"rp-lede\">{}</p><p class=\"rp-lede\">{}</p>",
        esc(&r.notice_en),
        esc(&r.notice_de)
    );
    crate::report_style::shell(
        "Inspector Rust · music",
        &esc(&t("music.receipt.title")),
        &esc(&r.file),
        &body,
        &format!("Inspector Rust {}", esc(&r.app_version)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudness() -> Normalised {
        Normalised { target_lufs: -14.0, achieved_lufs: Some(-14.004), true_peak_dbtp: -1.3, gain_db: -3.0, limited_db: 1.234 }
    }

    fn input<'a>(mode: &'a str, sim: Option<&'a Similarity>) -> Input<'a> {
        Input {
            file: "deep-house-418230.wav",
            sha256: "ab",
            created: chrono::DateTime::parse_from_rfc3339("2026-12-11T14:03:22+01:00").unwrap(),
            mode,
            prompt: "deep house, warm, instrumental",
            bpm: Some(122),
            key: Some("a_minor"),
            duration_s: 90.0,
            seed: 418230,
            steps: 8,
            template_name: Some("/Users/someone/Music/secret song.wav"),
            template_sha256: Some("cd"),
            similarity: sim,
            loudness: loudness(),
            loop_: None,
        }
    }

    fn sim() -> Similarity {
        Similarity { score: 0.41, threshold: 1.0, melody: 0.2, harmony: 0.3, window_beat: 0, verdict: Verdict::Clear, calibrated: true }
    }

    fn strings(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(s) => out.push(s.clone()),
            serde_json::Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
            serde_json::Value::Object(o) => o.values().for_each(|x| strings(x, out)),
            _ => {}
        }
    }

    #[test]
    fn required_fields_are_present() {
        let v = serde_json::to_value(build(&input("text", None))).unwrap();
        for k in [
            "schema", "file", "sha256", "created", "app_version", "model", "engine", "mode", "prompt", "bpm", "key",
            "duration_s", "seed", "template", "similarity", "loudness", "loop", "notice_en", "notice_de",
        ] {
            assert!(v.get(k).is_some(), "missing {k}");
        }
        assert_eq!(v["schema"], SCHEMA);
        assert_eq!(v["key"], "A minor");
        assert_eq!(v["created"], "2026-12-11T14:03:22+01:00");
        assert_eq!(v["engine"]["steps"], 8);
        assert_eq!(v["loudness"]["achieved_lufs"], -14.0);
        assert_eq!(v["loudness"]["limiter_db"], 1.23);
        assert!(v["model"]["code"].as_str().unwrap().contains("@ca1e85fe"));
        assert!(v["model"]["weights"].as_str().unwrap().contains("@19671f40"));
        assert_eq!(v["engine"]["torch"], "2.10.0");
    }

    #[test]
    fn the_template_is_only_a_name_and_a_hash() {
        let s = sim();
        let v = serde_json::to_value(build(&input("like", Some(&s)))).unwrap();
        let t = v["template"].as_object().unwrap();
        let mut keys: Vec<&str> = t.keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["file_name", "sha256"]);
        assert_eq!(t["file_name"], "secret song.wav");
    }

    #[test]
    fn no_value_is_an_absolute_path() {
        let s = sim();
        for r in [build(&input("like", Some(&s))), build(&input("text", None))] {
            let v = serde_json::to_value(&r).unwrap();
            let mut all = Vec::new();
            strings(&v, &mut all);
            for s in all {
                assert!(!s.starts_with('/') && !s.contains("/Users/"), "path in receipt: {s}");
            }
        }
    }

    #[test]
    fn both_notices_regardless_of_the_ui_language() {
        let r = build(&input("text", None));
        assert!(r.notice_en.contains(&t_in(Lang::En, "music.notice.copyright")));
        assert!(r.notice_de.contains(&t_in(Lang::De, "music.notice.copyright")));
        assert_ne!(r.notice_en, r.notice_de);
    }

    #[test]
    fn text_mode_carries_the_risk_file_mode_the_check() {
        let text = build(&input("text", None));
        assert!(text.notice_en.contains(&t_in(Lang::En, "music.notice.text_risk")));
        assert!(text.notice_de.contains(&t_in(Lang::De, "music.notice.text_risk")));
        assert!(text.template.is_none() && text.similarity.is_none());
        let s = sim();
        let like = build(&input("like", Some(&s)));
        assert!(!like.notice_en.contains(&t_in(Lang::En, "music.notice.text_risk")));
        let si = like.similarity.unwrap();
        assert_eq!((si.score, si.verdict), (0.41, Verdict::Clear));
    }

    #[test]
    fn the_report_page_escapes_and_signs() {
        let mut i = input("text", None);
        i.prompt = "<script>x</script>";
        let h = html(&build(&i));
        assert!(!h.contains("<script>x"));
        assert!(h.contains("&lt;script&gt;"));
        assert!(h.contains("<div class=\"rp-sign\""), "signature block missing");
    }
}
