//! The macOS voices `say` knows, and the best one per language.
//!
//! `say -v ?` prints one line per voice: `Name   locale   # sample`. Older
//! macOS versions mark quality in the name (`Anna (Premium)`, `Ava
//! (Enhanced)`), macOS 27 adds the language in brackets
//! (`Anna (German (Germany))`). Ranking: Premium > Enhanced > a natural
//! standard voice > anything else; novelty and Eloquence voices only when
//! nothing else exists.

use super::lang::TtsLang;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Voice {
    /// What `say -v` takes.
    pub name: String,
    /// The name without bracketed suffixes (`Anna`).
    pub base: String,
    /// `de_DE`, `en_US`, …
    pub locale: String,
    /// 3 premium, 2 enhanced, 1 standard.
    pub quality: u8,
}

impl Voice {
    pub fn lang(&self) -> Option<TtsLang> {
        if self.locale.starts_with("de") {
            Some(TtsLang::De)
        } else if self.locale.starts_with("en") {
            Some(TtsLang::En)
        } else {
            None
        }
    }
}

/// Joke voices and the old Eloquence voices — usable, never the first pick.
const NOVELTY: &[&str] = &[
    "Albert", "Bad News", "Bahh", "Bells", "Boing", "Bubbles", "Cellos", "Wobble", "Deranged", "Fred", "Good News",
    "Hysterical", "Jester", "Junior", "Organ", "Superstar", "Princess", "Ralph", "Trinoids", "Whisper", "Zarvox",
    "Eddy", "Flo", "Grandma", "Grandpa", "Reed", "Rocko", "Sandy", "Shelley",
];

/// Natural standard voices, best first.
const PREFERRED_DE: &[&str] = &["Anna", "Petra", "Markus", "Yannick", "Helena", "Martin"];
const PREFERRED_EN: &[&str] = &[
    "Ava", "Zoe", "Evan", "Allison", "Nathan", "Samantha", "Alex", "Tom", "Susan", "Daniel", "Serena", "Kate",
    "Oliver", "Karen", "Moira", "Tessa",
];

fn quality_of(name: &str) -> u8 {
    let n = name.to_lowercase();
    if n.contains("premium") {
        3
    } else if n.contains("enhanced") || n.contains("erweitert") || n.contains("verbessert") {
        2
    } else {
        1
    }
}

/// `say -v ?` → voices, duplicates (same name and locale) removed.
pub fn parse_say_voices(out: &str) -> Vec<Voice> {
    let mut voices: Vec<Voice> = Vec::new();
    for line in out.lines() {
        let head = line.split(" #").next().unwrap_or("").trim_end();
        // The locale is the last whitespace-separated token of the head.
        let Some(pos) = head.rfind(char::is_whitespace) else { continue };
        let locale = head[pos..].trim();
        let name = head[..pos].trim();
        let ok_locale = locale.len() >= 5
            && locale.as_bytes()[2] == b'_'
            && locale[..2].chars().all(|c| c.is_ascii_lowercase());
        if name.is_empty() || !ok_locale {
            continue;
        }
        let base = name.split(" (").next().unwrap_or(name).trim().to_string();
        let v = Voice { name: name.to_string(), base, locale: locale.to_string(), quality: quality_of(name) };
        if !voices.iter().any(|o| o.name == v.name && o.locale == v.locale) {
            voices.push(v);
        }
    }
    voices
}

fn locale_rank(l: TtsLang, locale: &str) -> u8 {
    match (l, locale) {
        (TtsLang::De, "de_DE") | (TtsLang::En, "en_US") => 2,
        (TtsLang::En, "en_GB") => 1,
        _ => 0,
    }
}

/// Bigger is better.
fn rank(l: TtsLang, v: &Voice) -> (u8, u8, u8, u8) {
    let preferred = match l {
        TtsLang::De => PREFERRED_DE,
        TtsLang::En => PREFERRED_EN,
    };
    let natural = u8::from(!NOVELTY.contains(&v.base.as_str()));
    let curated = preferred.iter().position(|p| *p == v.base).map(|i| 100 - i as u8).unwrap_or(0);
    (natural, v.quality, curated, locale_rank(l, &v.locale))
}

/// The voice for `l`: the user's pick when it exists for that language,
/// else the best ranked one.
pub fn pick<'a>(voices: &'a [Voice], l: TtsLang, preferred: &str) -> Option<&'a Voice> {
    let preferred = preferred.trim();
    if !preferred.is_empty() {
        if let Some(v) = voices.iter().find(|v| v.name == preferred && v.lang() == Some(l)) {
            return Some(v);
        }
    }
    voices.iter().filter(|v| v.lang() == Some(l)).max_by_key(|v| rank(l, v))
}

/// Is a Premium or Enhanced voice installed for `l`?
pub fn has_quality_voice(voices: &[Voice], l: TtsLang) -> bool {
    voices.iter().any(|v| v.lang() == Some(l) && v.quality >= 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("fixtures/say-voices.txt");

    #[test]
    fn parses_the_real_macos_output() {
        let v = parse_say_voices(REAL);
        assert!(v.len() > 100, "{}", v.len());
        let anna = v.iter().find(|v| v.base == "Anna").expect("Anna");
        assert_eq!(anna.locale, "de_DE");
        assert_eq!(anna.name, "Anna (German (Germany))");
        assert_eq!(anna.quality, 1);
        // The duplicate line collapses.
        assert_eq!(v.iter().filter(|x| x.name == anna.name).count(), 1);
        let bad = v.iter().find(|v| v.base == "Bad News").expect("Bad News");
        assert_eq!(bad.locale, "en_US");
    }

    #[test]
    fn picks_natural_voices_on_the_real_list() {
        let v = parse_say_voices(REAL);
        assert_eq!(pick(&v, TtsLang::De, "").unwrap().base, "Anna");
        let en = pick(&v, TtsLang::En, "").unwrap();
        assert!(!NOVELTY.contains(&en.base.as_str()), "{}", en.name);
        assert_eq!(en.locale, "en_US");
        assert!(!has_quality_voice(&v, TtsLang::De));
    }

    #[test]
    fn premium_beats_enhanced_beats_standard() {
        let out = "Anna                de_DE    # Hallo\n\
                   Markus (Enhanced)   de_DE    # Hallo\n\
                   Petra (Premium)     de_DE    # Hallo\n\
                   Zarvox (Premium)    en_US    # Hello\n\
                   Ava (Enhanced)      en_US    # Hello\n\
                   Samantha            en_US    # Hello\n";
        let v = parse_say_voices(out);
        assert_eq!(pick(&v, TtsLang::De, "").unwrap().name, "Petra (Premium)");
        // A premium joke voice still loses to a natural one.
        assert_eq!(pick(&v, TtsLang::En, "").unwrap().name, "Ava (Enhanced)");
        assert!(has_quality_voice(&v, TtsLang::De));
        // German quality words count too.
        assert_eq!(quality_of("Anna (Erweitert)"), 2);
    }

    #[test]
    fn a_users_choice_wins_only_for_its_language() {
        let v = parse_say_voices(REAL);
        assert_eq!(pick(&v, TtsLang::De, "Rocko (German (Germany))").unwrap().base, "Rocko");
        // An English voice picked for German is ignored.
        assert_eq!(pick(&v, TtsLang::De, "Daniel (English (UK))").unwrap().base, "Anna");
        // A voice that isn't installed falls back.
        assert_eq!(pick(&v, TtsLang::De, "Nobody").unwrap().base, "Anna");
    }

    #[test]
    fn nothing_for_a_missing_language() {
        assert!(pick(&[], TtsLang::De, "").is_none());
        assert!(parse_say_voices("garbage\n\n# only a comment").is_empty());
    }
}
