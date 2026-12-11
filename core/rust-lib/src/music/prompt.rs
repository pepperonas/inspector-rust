//! The prompt built from a template's analysis — editable in the panel.
//! Pure.
//!
//! Only **measured numbers turned into words** reach the prompt: tempo, key,
//! an energy word, a brightness word and (mode "like") the section structure.
//! Never the template's name, path or anything it carries — the caption goes
//! into a `GenerateJob`, and a file name can say more than the file (an
//! artist, a title). The pin `the_template_name_never_reaches_the_caption`
//! checks that with a name that would be easy to leak.
//!
//! Genre and mood come from the user (spec decision 5: no tagging model), so
//! the user's style words lead the caption.

use super::sections::{merged, Section};
use music_protocol::{Analysis, MAX_CAPTION_CHARS};

/// What a template analysis is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// "Similar to": tempo, key, energy, brightness and structure.
    Like,
    /// "Only key figures": tempo, key, energy, brightness.
    Meta,
}

/// Mean RMS in dBFS → an energy phrase.
pub fn energy_words(rms_dbfs: f32) -> &'static str {
    if rms_dbfs >= -12.0 {
        "high energy, driving"
    } else if rms_dbfs >= -18.0 {
        "medium energy"
    } else {
        "low energy, calm"
    }
}

/// Median spectral centroid → a brightness word.
pub fn brightness_words(centroid_hz: f32) -> &'static str {
    if centroid_hz >= 2800.0 {
        "bright"
    } else if centroid_hz >= 1500.0 {
        "warm"
    } else {
        "dark, mellow"
    }
}

/// `intro 16 bars, build 8 bars, drop 32 bars, outro 16 bars`.
pub fn structure_line(sections: &[Section]) -> String {
    merged(sections)
        .iter()
        .filter(|s| s.bars > 0)
        .map(|s| format!("{} {} bars", s.label.word(), s.bars))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Plain text only: control characters become spaces, runs of spaces one.
fn clean(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The caption for a template, under `MAX_CAPTION_CHARS`. The structure goes
/// first when space runs out, then the user's style is shortened.
pub fn build_caption(user_style: &str, a: &Analysis, sections: &[Section], mode: Mode) -> String {
    let style = clean(user_style);
    let mut facts = vec!["instrumental".to_string()];
    if a.bpm.is_finite() && a.bpm > 0.0 {
        facts.push(format!("{} bpm", a.bpm.round() as i32));
    }
    if let Some(k) = a.key {
        facts.push(k.as_acestep());
    }
    facts.push(energy_words(a.energy).to_string());
    facts.push(brightness_words(a.brightness_hz).to_string());
    let mut tail = facts.join(", ");
    if mode == Mode::Like {
        let st = structure_line(sections);
        if !st.is_empty() {
            let with = format!("{tail}, structure: {st}");
            if with.chars().count() + style.chars().count() + 2 <= MAX_CAPTION_CHARS {
                tail = with;
            }
        }
    }
    if style.is_empty() {
        return tail.chars().take(MAX_CAPTION_CHARS).collect();
    }
    let room = MAX_CAPTION_CHARS.saturating_sub(tail.chars().count() + 2);
    let style: String = style.chars().take(room).collect();
    let style = style.trim_end_matches([',', ' ']);
    if style.is_empty() {
        return tail.chars().take(MAX_CAPTION_CHARS).collect();
    }
    format!("{style}, {tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::sections::{label_sections, Label};
    use music_protocol::Key;

    fn analysis() -> Analysis {
        Analysis {
            duration_s: 120.0,
            bpm: 121.7,
            bpm_confidence: 0.8,
            key: Some(Key::AMinor),
            key_confidence: 0.6,
            lufs: -9.0,
            energy: -11.0,
            brightness_hz: 2100.0,
            beats_s: vec![],
            downbeat_phase: 0,
            boundaries_s: vec![0.0, 32.0, 48.0, 112.0],
            section_energy: vec![0.2, 0.5, 0.9, 0.2],
            features: None,
        }
    }

    fn sections(a: &Analysis) -> Vec<Section> {
        label_sections(&a.boundaries_s, &a.section_energy, a.duration_s, a.bpm)
    }

    #[test]
    fn like_mode_names_tempo_key_words_and_structure() {
        let a = analysis();
        let c = build_caption("deep house, rhodes", &a, &sections(&a), Mode::Like);
        assert!(c.starts_with("deep house, rhodes, instrumental, 122 bpm, A minor, high energy, driving, warm"), "{c}");
        assert!(c.contains("structure: intro 16 bars, build 8 bars, drop 32 bars, outro 4 bars"), "{c}");
        assert!(sections(&a).iter().any(|s| s.label == Label::Drop));
    }

    #[test]
    fn meta_mode_has_no_structure_line() {
        let a = analysis();
        let c = build_caption("lofi", &a, &sections(&a), Mode::Meta);
        assert!(!c.contains("structure") && !c.contains("bars"), "{c}");
        assert!(c.contains("122 bpm") && c.contains("A minor"));
    }

    #[test]
    fn the_caption_stays_under_the_cap() {
        let a = analysis();
        let long = "very long style words ".repeat(60);
        let c = build_caption(&long, &a, &sections(&a), Mode::Like);
        assert!(c.chars().count() <= MAX_CAPTION_CHARS, "{}", c.chars().count());
        assert!(c.contains("instrumental, 122 bpm"), "the measured part survives: {c}");
        assert!(!c.chars().any(|ch| ch.is_control()));
        let c = build_caption("a\nb\tc", &a, &[], Mode::Meta);
        assert!(c.starts_with("a b c, instrumental"), "{c}");
        let c = build_caption("", &a, &[], Mode::Meta);
        assert!(c.starts_with("instrumental"), "{c}");
    }

    #[test]
    fn words_follow_the_thresholds() {
        assert_eq!(energy_words(-8.0), "high energy, driving");
        assert_eq!(energy_words(-15.0), "medium energy");
        assert_eq!(energy_words(-30.0), "low energy, calm");
        assert_eq!(brightness_words(3500.0), "bright");
        assert_eq!(brightness_words(800.0), "dark, mellow");
    }

    /// A template's name never reaches the caption — the caption goes into
    /// the generation job (see also `ipc::caption_for`).
    #[test]
    fn the_template_name_never_reaches_the_caption() {
        let a = analysis();
        let t = crate::music::template::Template::for_test("secret-song.wav", a.clone());
        for mode in [Mode::Like, Mode::Meta] {
            for style in ["", "deep house"] {
                let c = crate::music::template::caption_for(&t, style, mode);
                assert!(!c.to_lowercase().contains("secret"), "{c}");
                assert!(!c.contains(".wav") && !c.contains('/'), "{c}");
            }
        }
    }
}
