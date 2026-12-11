//! German or English? Decided per paragraph from three cheap signals:
//! stop words, German letters (ä ö ü ß) and common letter trigrams. A tie —
//! a heading, a name, a line of code — falls back to the app language.
//!
//! Pure; no allocation beyond the lowercase copy.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TtsLang {
    De,
    En,
}

impl TtsLang {
    pub fn code(self) -> &'static str {
        match self {
            TtsLang::De => "de",
            TtsLang::En => "en",
        }
    }

    /// "de" / "en" (any case) — the language a `vorlesen --de` / `--en`
    /// forces. Anything else is no language.
    pub fn from_code(code: &str) -> Option<TtsLang> {
        match code.trim().to_ascii_lowercase().as_str() {
            "de" => Some(TtsLang::De),
            "en" => Some(TtsLang::En),
            _ => None,
        }
    }

    pub fn from_app(l: crate::i18n::Lang) -> TtsLang {
        match l {
            crate::i18n::Lang::De => TtsLang::De,
            crate::i18n::Lang::En => TtsLang::En,
        }
    }
}

/// Frequent function words. Words that are common in BOTH languages (`in`,
/// `so`, `was`, `will`, `man`, `hat`…) are left out on purpose.
const DE_WORDS: &[&str] = &[
    "der", "die", "das", "und", "ist", "nicht", "ein", "eine", "einen", "einem", "einer", "den", "dem", "des",
    "mit", "sich", "auf", "für", "von", "zu", "zum", "zur", "auch", "als", "noch", "nach", "wie", "bei", "aus",
    "wird", "werden", "wurde", "sind", "sein", "kann", "können", "haben", "ich", "du", "wir", "ihr", "sie", "es",
    "mir", "mich", "dir", "dich", "uns", "euch", "aber", "oder", "wenn", "dass", "weil", "nur", "schon", "sehr",
    "mehr", "über", "unter", "durch", "gegen", "ohne", "um", "jetzt", "hier", "dort", "heute", "keine", "kein",
    "diese", "dieser", "dieses", "alle", "immer", "doch", "mal", "ja", "nein", "bitte", "danke", "gibt", "geht",
];

const EN_WORDS: &[&str] = &[
    "the", "and", "is", "are", "of", "to", "a", "an", "that", "this", "it", "for", "with", "on", "as", "be",
    "by", "from", "at", "not", "or", "but", "you", "we", "they", "he", "she", "his", "her", "their", "our", "your",
    "have", "has", "had", "do", "does", "did", "can", "could", "would", "should", "there", "what", "which",
    "who", "when", "where", "why", "how", "all", "if", "then", "than", "been", "were", "about", "into", "just",
    "only", "also", "very", "more", "some", "any", "no", "yes", "please", "thanks", "these", "those", "its",
    "my", "me", "us", "them", "out", "up", "over", "after", "before", "because", "while", "here", "now",
];

const DE_TRIGRAMS: &[&str] = &[
    "sch", "ich", "ein", "der", "die", "und", "che", "gen", "ung", "ten", "cht", "nde", "ende", "ber", "eit",
    "ige", "lic", "auf", "ver", "zei", "ste", "hen", "nge",
];

const EN_TRIGRAMS: &[&str] = &[
    "the", "ing", "and", "ion", "tio", "ent", "her", "tha", "hat", "for", "thi", "ati", "ver", "ere", "ter",
    "his", "you", "was", "all", "ith", "wit", "ough", "ght",
];

/// (German score, English score). Higher is more likely.
pub fn scores(text: &str) -> (f32, f32) {
    let lower = text.to_lowercase();
    let mut de = 0.0f32;
    let mut en = 0.0f32;
    for word in lower.split(|c: char| !c.is_alphabetic()) {
        if word.is_empty() {
            continue;
        }
        if DE_WORDS.contains(&word) {
            de += 1.0;
        }
        if EN_WORDS.contains(&word) {
            en += 1.0;
        }
        if word.contains(['ä', 'ö', 'ü', 'ß']) {
            de += 1.5;
        }
        let chars: Vec<char> = word.chars().collect();
        if chars.len() >= 3 {
            for w in chars.windows(3) {
                let tri: String = w.iter().collect();
                if DE_TRIGRAMS.contains(&tri.as_str()) {
                    de += 0.25;
                }
                if EN_TRIGRAMS.contains(&tri.as_str()) {
                    en += 0.25;
                }
            }
        }
    }
    (de, en)
}

/// The paragraph's language; `fallback` when the evidence doesn't separate.
pub fn detect(text: &str, fallback: TtsLang) -> TtsLang {
    let (de, en) = scores(text);
    if (de - en).abs() < 0.75 {
        fallback
    } else if de > en {
        TtsLang::De
    } else {
        TtsLang::En
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TtsLang::{De, En};

    fn check(cases: &[(&str, TtsLang)]) {
        for (text, want) in cases {
            // Both fallbacks: a clear text must not depend on the app language.
            assert_eq!(detect(text, De), *want, "fallback de: {text}");
            assert_eq!(detect(text, En), *want, "fallback en: {text}");
        }
    }

    #[test]
    fn clear_german_texts() {
        check(&[
            ("Das ist ein Test.", De),
            ("Ich gehe heute nicht mehr in die Stadt.", De),
            ("Können wir uns morgen treffen?", De),
            ("Der Server antwortet nicht, bitte prüfe die Verbindung.", De),
            ("Grüße aus Berlin", De),
            ("Für die Anmeldung brauchst du eine E-Mail-Adresse und ein Passwort.", De),
            ("Wir haben das Update gestern ausgerollt und es läuft stabil.", De),
            ("Die Datenbank wird jede Nacht gesichert.", De),
            ("Schön, dass du da bist!", De),
            ("Öffne die Einstellungen über das Menü.", De),
            ("Es gibt keine neuen Nachrichten.", De),
            ("Bitte schick mir die Rechnung bis Freitag.", De),
            ("Mit freundlichen Grüßen", De),
            ("Der Kubernetes-Cluster skaliert automatisch über drei Nodes.", De),
            ("Das Meeting wurde auf nächste Woche verschoben.", De),
        ]);
    }

    #[test]
    fn clear_english_texts() {
        check(&[
            ("This is a test.", En),
            ("The server is not responding, please check the connection.", En),
            ("Can we meet tomorrow?", En),
            ("We rolled out the update yesterday and it has been stable.", En),
            ("Thanks for your help with the release.", En),
            ("What do you think about this idea?", En),
            ("The database is backed up every night.", En),
            ("Please send me the invoice by Friday.", En),
            ("Kind regards and thank you", En),
            ("The Kubernetes cluster scales automatically across three nodes.", En),
            ("There are no new messages.", En),
            ("Open the settings from the menu.", En),
            ("I would like to know which option is better.", En),
            ("The meeting has been moved to next week.", En),
            ("Running the tests takes about two minutes.", En),
        ]);
    }

    #[test]
    fn ties_take_the_fallback() {
        for text in ["", "Kubernetes", "OK", "42", "Berlin", "fn main() {}", "README.md", "API v2"] {
            assert_eq!(detect(text, De), De, "{text}");
            assert_eq!(detect(text, En), En, "{text}");
        }
    }

    #[test]
    fn umlauts_tip_a_short_line() {
        assert_eq!(detect("Grüße", En), De);
        assert_eq!(detect("Straße", En), De);
    }

    #[test]
    fn scores_point_the_right_way() {
        let (de, en) = scores("Das ist nicht gut, aber es geht.");
        assert!(de > en);
        let (de, en) = scores("That is not good, but it works.");
        assert!(en > de);
    }
}
