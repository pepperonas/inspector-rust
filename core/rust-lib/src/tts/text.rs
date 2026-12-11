//! Turning a clipboard text into something a voice can read: Markdown and
//! code removed, links named instead of spelled, abbreviations written out,
//! the result split per language and into pieces the engines accept.
//!
//! All pure.

use super::lang::{self, TtsLang};
use serde::Serialize;

/// The most characters one request may carry (OpenAI's limit is 4096).
pub const MAX_CHUNK: usize = 4000;

/// One piece in one language, ready for an engine. Paragraph breaks inside
/// are kept as `\n\n` (the local engine turns them into a pause).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Segment {
    pub lang: TtsLang,
    pub text: String,
}

fn is_url_start(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://") || s.starts_with("www.")
}

/// Inline Markdown of one line: links keep their text, images their alt
/// text, bare URLs become `link_word`, markers (`**`, `_`, `` ` ``, `~~`) and
/// HTML tags go.
pub fn clean_inline(line: &str, link_word: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // [text](url) and ![alt](url)
        if c == '[' || (c == '!' && chars.get(i + 1) == Some(&'[')) {
            let start = if c == '!' { i + 2 } else { i + 1 };
            if let Some(close) = (start..chars.len()).find(|&j| chars[j] == ']') {
                if chars.get(close + 1) == Some(&'(') {
                    if let Some(end) = (close + 2..chars.len()).find(|&j| chars[j] == ')') {
                        let label: String = chars[start..close].iter().collect();
                        out.push_str(&clean_inline(&label, link_word));
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        // <tag> — HTML; a lone `<` (a comparison) stays.
        if c == '<' {
            if let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == '>') {
                let inner: String = chars[i + 1..end].iter().collect();
                let looks_like_tag = inner.chars().next().is_some_and(|f| f.is_ascii_alphabetic() || f == '/')
                    && (!inner.contains(' ') || inner.contains('='));
                if looks_like_tag {
                    i = end + 1;
                    continue;
                }
            }
        }
        // Bare URL at a word start.
        if (i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(') && is_url_start(&chars[i..].iter().take(8).collect::<String>()) {
            let mut end = i;
            while end < chars.len() && !chars[end].is_whitespace() {
                end += 1;
            }
            // Keep a sentence's final punctuation.
            let mut keep = end;
            while keep > i && matches!(chars[keep - 1], '.' | ',' | ';' | ':' | '!' | '?' | ')') {
                keep -= 1;
            }
            out.push_str(link_word);
            out.extend(&chars[keep..end]);
            i = end;
            continue;
        }
        match c {
            '`' | '~' => {}
            '*' => {}
            // `_` as emphasis only at a word edge (snake_case keeps it).
            '_' if i == 0
                || i + 1 == chars.len()
                || !chars[i - 1].is_alphanumeric()
                || !chars[i + 1].is_alphanumeric() => {}
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

/// A list item reads as a sentence: give it an end if it has none.
fn as_sentence(s: &str) -> String {
    let t = s.trim_end();
    match t.chars().last() {
        Some('.' | '!' | '?' | ':' | ';' | '…') | None => t.to_string(),
        _ => format!("{t}."),
    }
}

/// Strip a list marker (`- `, `* `, `+ `, `1. `, `1) `), if any.
fn list_item(line: &str) -> Option<&str> {
    let t = line.trim_start();
    for m in ["- ", "* ", "+ ", "• "] {
        if let Some(rest) = t.strip_prefix(m) {
            return Some(rest.trim_start_matches("[ ] ").trim_start_matches("[x] "));
        }
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && digits < 4 {
        let rest = &t[digits..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(r);
        }
    }
    None
}

/// The text as paragraphs of plain prose. Code blocks are left out, a
/// heading becomes its own paragraph, list items become sentences.
pub fn paragraphs(input: &str, link_word: &str) -> Vec<String> {
    let mut paras: Vec<String> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut in_code = false;
    let flush = |cur: &mut Vec<String>, paras: &mut Vec<String>| {
        let joined = cur.join(" ");
        let joined = joined.split_whitespace().collect::<Vec<_>>().join(" ");
        if joined.chars().any(|c| c.is_alphanumeric()) {
            paras.push(joined);
        }
        cur.clear();
    };
    for raw in input.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_code = !in_code;
            flush(&mut cur, &mut paras);
            continue;
        }
        if in_code {
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut cur, &mut paras);
            continue;
        }
        // Horizontal rules and table separator rows say nothing.
        if trimmed.chars().all(|c| matches!(c, '-' | '*' | '_' | '=' | '|' | ':' | ' ')) {
            // A table's separator row keeps the table one paragraph.
            if !trimmed.contains('|') {
                flush(&mut cur, &mut paras);
            }
            continue;
        }
        if trimmed.starts_with('#') {
            flush(&mut cur, &mut paras);
            let h = trimmed.trim_start_matches('#').trim();
            cur.push(as_sentence(&clean_inline(h, link_word)));
            flush(&mut cur, &mut paras);
            continue;
        }
        let body = trimmed.trim_start_matches('>').trim_start();
        if let Some(item) = list_item(body) {
            cur.push(as_sentence(&clean_inline(item, link_word)));
            continue;
        }
        // A table row: its cells, comma-separated.
        if body.starts_with('|') {
            let cells: Vec<String> = body
                .trim_matches('|')
                .split('|')
                .map(|c| clean_inline(c.trim(), link_word))
                .filter(|c| !c.is_empty())
                .collect();
            cur.push(as_sentence(&cells.join(", ")));
            continue;
        }
        cur.push(clean_inline(body, link_word));
    }
    flush(&mut cur, &mut paras);
    paras
}

const DE_ABBREV: &[(&str, &str)] = &[
    ("z. B.", "zum Beispiel"),
    ("z.B.", "zum Beispiel"),
    ("d. h.", "das heißt"),
    ("d.h.", "das heißt"),
    ("u. a.", "unter anderem"),
    ("u.a.", "unter anderem"),
    ("usw.", "und so weiter"),
    ("bzw.", "beziehungsweise"),
    ("ca.", "circa"),
    ("evtl.", "eventuell"),
    ("ggf.", "gegebenenfalls"),
    ("inkl.", "inklusive"),
    ("vgl.", "vergleiche"),
    ("Nr.", "Nummer"),
    ("etc.", "et cetera"),
];

const EN_ABBREV: &[(&str, &str)] = &[
    ("e.g.", "for example"),
    ("i.e.", "that is"),
    ("etc.", "et cetera"),
    ("vs.", "versus"),
    ("approx.", "approximately"),
    ("incl.", "including"),
    ("No.", "number"),
];

/// Abbreviations written out, only where they stand as a word.
pub fn expand_abbreviations(text: &str, l: TtsLang) -> String {
    let table = match l {
        TtsLang::De => DE_ABBREV,
        TtsLang::En => EN_ABBREV,
    };
    let mut out = text.to_string();
    for (abbr, full) in table {
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(pos) = rest.find(abbr) {
            let before_ok = rest[..pos].chars().last().is_none_or(|c| !c.is_alphanumeric());
            let after = &rest[pos + abbr.len()..];
            // "z.B." followed by a letter is part of something else ("z.B.de").
            let after_ok = after.chars().next().is_none_or(|c| !c.is_alphanumeric());
            result.push_str(&rest[..pos]);
            if before_ok && after_ok {
                result.push_str(full);
                // The abbreviation's own dot ended a sentence? Keep a stop.
                if after.trim_start().is_empty() {
                    result.push('.');
                }
            } else {
                result.push_str(abbr);
            }
            rest = after;
        }
        result.push_str(rest);
        out = result;
    }
    out
}

/// Split at sentence ends so no piece exceeds `max` characters. A sentence
/// longer than `max` splits at spaces, a word longer than `max` hard.
pub fn chunk(text: &str, max: usize) -> Vec<String> {
    let max = max.max(1);
    // Sentences, each keeping its trailing whitespace.
    let mut sentences: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        let ends = matches!(c, '.' | '!' | '?' | '…') && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        let para = c == '\n' && chars.get(i + 1) == Some(&'\n');
        if ends || para {
            sentences.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        sentences.push(cur);
    }
    let mut out: Vec<String> = Vec::new();
    let mut piece = String::new();
    let push_piece = |piece: &mut String, out: &mut Vec<String>| {
        let t = piece.trim();
        if !t.is_empty() {
            out.push(t.to_string());
        }
        piece.clear();
    };
    for s in sentences {
        if piece.chars().count() + s.chars().count() <= max {
            piece.push_str(&s);
            continue;
        }
        push_piece(&mut piece, &mut out);
        if s.chars().count() <= max {
            piece.push_str(&s);
            continue;
        }
        // An over-long sentence: by words.
        for word in s.split_inclusive(char::is_whitespace) {
            if piece.chars().count() + word.chars().count() > max {
                push_piece(&mut piece, &mut out);
            }
            if word.chars().count() > max {
                let wc: Vec<char> = word.chars().collect();
                for part in wc.chunks(max) {
                    out.push(part.iter().collect::<String>().trim().to_string());
                }
                continue;
            }
            piece.push_str(word);
        }
    }
    push_piece(&mut piece, &mut out);
    out.retain(|s| !s.is_empty());
    out
}

/// The whole preparation: paragraphs → language per paragraph →
/// abbreviations → runs of one language → pieces of at most `max`.
/// Without a forced language (tests); the app calls `plan_with`.
#[cfg(test)]
pub fn plan(input: &str, fallback: TtsLang, max: usize, link_word: impl Fn(TtsLang) -> &'static str) -> Vec<Segment> {
    plan_with(input, fallback, None, max, link_word)
}

/// `plan` with an optional forced language (`vorlesen --de` / `--en`): every
/// paragraph is read in that language — abbreviations, the link word and the
/// voice follow it — and detection is skipped.
pub fn plan_with(
    input: &str,
    fallback: TtsLang,
    forced: Option<TtsLang>,
    max: usize,
    link_word: impl Fn(TtsLang) -> &'static str,
) -> Vec<Segment> {
    // Clean once with a neutral placeholder; the word is set per language.
    const MARK: &str = "\u{1}LINK\u{1}";
    let mut runs: Vec<(TtsLang, Vec<String>)> = Vec::new();
    for p in paragraphs(input, MARK) {
        let l = forced.unwrap_or_else(|| lang::detect(&p.replace(MARK, ""), fallback));
        let text = expand_abbreviations(&p.replace(MARK, link_word(l)), l);
        match runs.last_mut() {
            Some((last, v)) if *last == l => v.push(text),
            _ => runs.push((l, vec![text])),
        }
    }
    let mut out = Vec::new();
    for (l, paras) in runs {
        for piece in chunk(&paras.join("\n\n"), max) {
            out.push(Segment { lang: l, text: piece });
        }
    }
    out
}

pub fn link_word(l: TtsLang) -> &'static str {
    match l {
        TtsLang::De => "Link",
        TtsLang::En => "link",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_goes_text_stays() {
        let md = "# Titel\n\nDas ist **fett** und _kursiv_ mit `code`.\n\n```rust\nfn main() {}\n```\n\n- erster Punkt\n- zweiter Punkt!\n\n> Zitat hier";
        let p = paragraphs(md, "Link");
        assert_eq!(p, vec![
            "Titel.".to_string(),
            "Das ist fett und kursiv mit code.".to_string(),
            "erster Punkt. zweiter Punkt!".to_string(),
            "Zitat hier".to_string(),
        ]);
    }

    #[test]
    fn links_keep_their_text_urls_are_named() {
        assert_eq!(clean_inline("Siehe [die Doku](https://x.io/a) hier", "Link"), "Siehe die Doku hier");
        assert_eq!(clean_inline("Mehr unter https://example.com/x?y=1.", "Link"), "Mehr unter Link.");
        assert_eq!(clean_inline("www.celox.io ist online", "link"), "link ist online");
        assert_eq!(clean_inline("![Logo](a.png) oben", "Link"), "Logo oben");
    }

    #[test]
    fn snake_case_and_comparisons_survive() {
        assert_eq!(clean_inline("set max_entries to 5", "Link"), "set max_entries to 5");
        assert_eq!(clean_inline("a < b and <b>bold</b>", "Link"), "a < b and bold");
    }

    #[test]
    fn numbered_lists_and_tables() {
        let p = paragraphs("1. Eins\n2) Zwei\n\n| Name | Wert |\n|---|---|\n| a | 1 |", "Link");
        assert_eq!(p, vec!["Eins. Zwei.".to_string(), "Name, Wert. a, 1.".to_string()]);
    }

    #[test]
    fn abbreviations_per_language() {
        assert_eq!(expand_abbreviations("Obst, z. B. Äpfel usw.", TtsLang::De), "Obst, zum Beispiel Äpfel und so weiter.");
        assert_eq!(expand_abbreviations("fruit, e.g. apples etc.", TtsLang::En), "fruit, for example apples et cetera.");
        // Not inside a word, and English rules don't touch German text.
        assert_eq!(expand_abbreviations("Inkassonr. bleibt", TtsLang::De), "Inkassonr. bleibt");
        assert_eq!(expand_abbreviations("z. B. hier", TtsLang::En), "z. B. hier");
    }

    #[test]
    fn chunks_respect_the_limit_and_sentence_ends() {
        let text = "Eins zwei drei. Vier fünf sechs. Sieben acht neun.";
        let c = chunk(text, 20);
        assert_eq!(c, vec!["Eins zwei drei.", "Vier fünf sechs.", "Sieben acht neun."]);
        for piece in chunk(&"Wort ".repeat(3000), MAX_CHUNK) {
            assert!(piece.chars().count() <= MAX_CHUNK);
        }
        // Nothing is lost.
        let long = "Satz nummer eins. ".repeat(500);
        let joined: String = chunk(&long, 1000).join(" ");
        assert_eq!(joined.split_whitespace().count(), long.split_whitespace().count());
        // One giant word.
        let w = "x".repeat(25);
        assert_eq!(chunk(&w, 10), vec!["x".repeat(10), "x".repeat(10), "x".repeat(5)]);
    }

    #[test]
    fn plan_splits_mixed_text_by_language() {
        let text = "Das ist der erste Absatz auf Deutsch und er ist nicht kurz.\n\nThis is the second paragraph and it is in English.\n\nUnd hier geht es wieder auf Deutsch weiter, siehe https://x.io.";
        let segs = plan(text, TtsLang::En, MAX_CHUNK, link_word);
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].lang, TtsLang::De);
        assert_eq!(segs[1].lang, TtsLang::En);
        assert_eq!(segs[2].lang, TtsLang::De);
        assert!(segs[2].text.ends_with("siehe Link."), "{}", segs[2].text);
    }

    #[test]
    fn a_forced_language_wins_over_detection() {
        let text = "Das ist ein deutscher Absatz, der nicht kurz ist.\n\nThis is an English paragraph and it is long enough. https://x.io";
        let auto = plan(text, TtsLang::De, MAX_CHUNK, link_word);
        assert_eq!(auto.iter().map(|s| s.lang).collect::<Vec<_>>(), vec![TtsLang::De, TtsLang::En]);
        for (forced, word) in [(TtsLang::De, "Link"), (TtsLang::En, "link")] {
            let segs = plan_with(text, TtsLang::De, Some(forced), MAX_CHUNK, link_word);
            assert_eq!(segs.len(), 1, "one language, one run");
            assert_eq!(segs[0].lang, forced);
            assert!(segs[0].text.contains("deutscher") && segs[0].text.contains("English"));
            assert!(segs[0].text.ends_with(&format!("{word}.")) || segs[0].text.contains(word), "{}", segs[0].text);
        }
        assert_eq!(TtsLang::from_code("DE"), Some(TtsLang::De));
        assert_eq!(TtsLang::from_code(" en "), Some(TtsLang::En));
        assert_eq!(TtsLang::from_code("fr"), None);
    }

    #[test]
    fn plan_merges_paragraphs_of_one_language() {
        let segs = plan("Das ist gut.\n\nDas ist auch gut.", TtsLang::En, MAX_CHUNK, link_word);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].text, "Das ist gut.\n\nDas ist auch gut.");
    }

    #[test]
    fn code_only_text_has_nothing_to_read() {
        assert!(plan("```\nlet x = 1;\n```", TtsLang::De, MAX_CHUNK, link_word).is_empty());
        assert!(plan("   \n\n  ", TtsLang::De, MAX_CHUNK, link_word).is_empty());
    }
}
