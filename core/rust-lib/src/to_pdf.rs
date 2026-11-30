//! `2pdf` — any supported file to PDF.
//!
//! Every format ends in the same document shell as Markdown
//! (`md_to_pdf::assemble`): same stylesheet, page numbers, `--dark`,
//! `--sign`, `--smart`. What differs is how the body is built:
//!
//! * Markdown — `md_to_pdf::build_document_with` (unchanged).
//! * Source code, JSON, logs, plain text — a highlighted listing with line
//!   numbers.
//! * CSV / TSV — a table (delimiter detected, numbers right-aligned).
//! * Excel / OpenDocument spreadsheets — one table per sheet (`calamine`).
//! * Word and other text documents — through `pandoc` to Markdown when it is
//!   installed, else through macOS' `textutil` to HTML.
//! * HTML — the page as it is, made self-contained (local images and
//!   stylesheets inlined) and locked down: no scripts, no network.
//! * Images — the picture on a page.
//!
//! The format rules and the builders are pure and tested; only `pandoc`,
//! `textutil` and reading the files touch the machine.

use crate::md_to_pdf::{assemble, build_document_with, esc, slugify, Document, Heading, Parts, RenderOpts};
use std::path::{Path, PathBuf};

/// What kind of file an input is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Markdown,
    Html,
    /// Delimited text; `tab` = TSV.
    Table { tab: bool },
    /// Excel / OpenDocument spreadsheet.
    Sheet,
    /// Word processor document (and what pandoc reads besides).
    Word,
    /// A listing; the highlight.js language (`plaintext` = none).
    Code(&'static str),
    Json,
    Log,
    Image,
}

/// Extension → highlight.js language, for the languages the bundled
/// highlight.js knows; everything else listed is shown without colours.
const CODE_EXTENSIONS: &[(&str, &str)] = &[
    ("rs", "rust"),
    ("py", "python"),
    ("pyw", "python"),
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("jsx", "javascript"),
    ("ts", "typescript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("tsx", "typescript"),
    ("java", "java"),
    ("kt", "kotlin"),
    ("kts", "kotlin"),
    ("swift", "swift"),
    ("c", "c"),
    ("h", "c"),
    ("cpp", "cpp"),
    ("cc", "cpp"),
    ("cxx", "cpp"),
    ("hpp", "cpp"),
    ("hh", "cpp"),
    ("cs", "csharp"),
    ("go", "go"),
    ("rb", "ruby"),
    ("php", "php"),
    ("pl", "perl"),
    ("pm", "perl"),
    ("lua", "lua"),
    ("r", "r"),
    ("sql", "sql"),
    ("sh", "bash"),
    ("bash", "bash"),
    ("zsh", "bash"),
    ("fish", "bash"),
    ("command", "bash"),
    ("css", "css"),
    ("scss", "scss"),
    ("less", "less"),
    ("xml", "xml"),
    ("svg", "xml"),
    ("plist", "xml"),
    ("xsd", "xml"),
    ("xsl", "xml"),
    ("vue", "xml"),
    ("svelte", "xml"),
    ("yaml", "yaml"),
    ("yml", "yaml"),
    ("toml", "ini"),
    ("ini", "ini"),
    ("cfg", "ini"),
    ("conf", "ini"),
    ("properties", "ini"),
    ("env", "ini"),
    ("diff", "diff"),
    ("patch", "diff"),
    ("mk", "makefile"),
    ("m", "objectivec"),
    ("mm", "objectivec"),
    ("vb", "vbnet"),
    ("graphql", "graphql"),
    ("gql", "graphql"),
    ("wat", "wasm"),
    // Known source files the bundled highlighter has no grammar for.
    ("ps1", "plaintext"),
    ("psm1", "plaintext"),
    ("psd1", "plaintext"),
    ("bat", "plaintext"),
    ("cmd", "plaintext"),
    ("dart", "plaintext"),
    ("scala", "plaintext"),
    ("ex", "plaintext"),
    ("exs", "plaintext"),
    ("erl", "plaintext"),
    ("hs", "plaintext"),
    ("clj", "plaintext"),
    ("zig", "plaintext"),
    ("nim", "plaintext"),
    ("gradle", "plaintext"),
    ("tf", "plaintext"),
    ("proto", "plaintext"),
    ("tex", "plaintext"),
    ("txt", "plaintext"),
    ("text", "plaintext"),
];

const WORD_EXTENSIONS: &[&str] = &["docx", "doc", "odt", "rtf", "rtfd", "epub", "rst", "org", "ipynb"];
const SHEET_EXTENSIONS: &[&str] = &["xlsx", "xlsm", "xlsb", "xls", "ods"];
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];

/// File names without an extension that are source files.
const CODE_NAMES: &[(&str, &str)] = &[
    ("makefile", "makefile"),
    ("gnumakefile", "makefile"),
    ("dockerfile", "bash"),
    ("gemfile", "ruby"),
    ("rakefile", "ruby"),
    ("brewfile", "ruby"),
    ("justfile", "makefile"),
    (".gitignore", "plaintext"),
    (".zshrc", "bash"),
    (".bashrc", "bash"),
    (".env", "ini"),
];

/// The kind of `path`, by its name alone. `None` = not a format `2pdf`
/// converts. Pure.
pub fn kind_of(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    if let Some((_, lang)) = CODE_NAMES.iter().find(|(n, _)| *n == name) {
        return Some(Kind::Code(lang));
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let ext = ext.as_str();
    Some(match ext {
        "md" | "markdown" => Kind::Markdown,
        "html" | "htm" | "xhtml" => Kind::Html,
        "csv" => Kind::Table { tab: false },
        "tsv" | "tab" => Kind::Table { tab: true },
        "json" | "jsonc" | "json5" | "geojson" | "webmanifest" => Kind::Json,
        "log" => Kind::Log,
        _ if SHEET_EXTENSIONS.contains(&ext) => Kind::Sheet,
        _ if WORD_EXTENSIONS.contains(&ext) => Kind::Word,
        _ if IMAGE_EXTENSIONS.contains(&ext) => Kind::Image,
        _ => Kind::Code(CODE_EXTENSIONS.iter().find(|(e, _)| *e == ext)?.1),
    })
}

/// Whether `2pdf` converts `path` (by name).
pub fn is_supported(path: &Path) -> bool {
    kind_of(path).is_some()
}

/// A file with an unknown name that is plain text can still be listed.
/// Reads the first 8 KiB: valid UTF-8 (a cut-off last character allowed)
/// without NUL bytes.
pub fn looks_like_text(head: &[u8]) -> bool {
    if head.is_empty() || head.contains(&0) {
        return false;
    }
    match std::str::from_utf8(head) {
        Ok(_) => true,
        // Only a character cut off by the read may be invalid.
        Err(e) => e.error_len().is_none() && head.len() - e.valid_up_to() < 4,
    }
}

/// Largest text input (source, CSV, JSON, log).
pub const MAX_TEXT_BYTES: u64 = 4 * 1024 * 1024;
/// Largest spreadsheet file.
pub const MAX_SHEET_BYTES: u64 = 25 * 1024 * 1024;
/// Rows of a table that are printed; the rest is counted in a note.
pub const MAX_TABLE_ROWS: usize = 5000;
/// Columns of a table that are printed.
pub const MAX_TABLE_COLS: usize = 60;

// ── Listings ─────────────────────────────────────────────────────────────────

fn file_name(path: &Path) -> String {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("document").to_string()
}

/// The title block every converted file starts with, and its outline entry.
fn title_block(name: &str, detail: &str) -> (String, Vec<Heading>) {
    let id = {
        let s = slugify(name);
        if s.is_empty() {
            "document".to_string()
        } else {
            s
        }
    };
    let mut html = format!("<h1 id=\"{}\">{}</h1>\n", esc(&id), esc(name));
    if !detail.is_empty() {
        html.push_str(&format!("<p class=\"ir-file\">{}</p>\n", esc(detail)));
    }
    (html, vec![Heading { level: 1, title: name.to_string(), id }])
}

fn count_lines(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        text.lines().count()
    }
}

/// A source listing: highlighted in the page by highlight.js, then split
/// into numbered lines (`READY_JS`). Pure.
pub fn code_parts(name: &str, text: &str, lang: &str) -> Parts {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines = count_lines(text);
    let detail = format!("{} · {}", lang_label(lang), crate::i18n::tf("topdf.lines", &[("n", &lines.to_string())]));
    let (mut body, headings) = title_block(name, &detail);
    // Without a grammar the lines are numbered here; nothing needs a script.
    if lang == "plaintext" {
        body.push_str("<pre class=\"ir-src\"><code>");
        for line in text.lines() {
            body.push_str(&format!("<span class=\"ir-line\">{}</span>", if line.is_empty() { " ".to_string() } else { esc(line) }));
        }
        body.push_str("</code></pre>\n");
        return Parts { body, headings, ..Default::default() };
    }
    body.push_str(&format!(
        "<pre class=\"ir-src\"><code class=\"language-{}\">{}</code></pre>\n",
        esc(lang),
        esc(text.trim_end_matches(['\n', '\r']))
    ));
    Parts { body, headings, has_code: true, ..Default::default() }
}

fn lang_label(lang: &str) -> String {
    let known = match lang {
        "plaintext" => "Text",
        "javascript" => "JavaScript",
        "typescript" => "TypeScript",
        "csharp" => "C#",
        "cpp" => "C++",
        "objectivec" => "Objective-C",
        "vbnet" => "VB.NET",
        "ini" => "INI / TOML",
        "xml" => "XML",
        "json" => "JSON",
        "yaml" => "YAML",
        "sql" => "SQL",
        "css" => "CSS",
        "scss" => "SCSS",
        "php" => "PHP",
        "bash" => "Shell",
        "r" => "R",
        // The grammar's name with a capital: rust → Rust.
        other => {
            let mut c = other.chars();
            return c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        }
    };
    known.to_string()
}

/// JSON, re-indented when it parses (a file with comments or a syntax error
/// is listed as it is). Pure.
pub fn json_parts(name: &str, text: &str) -> Parts {
    let pretty = serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| serde_json::to_string_pretty(&v).ok());
    code_parts(name, pretty.as_deref().unwrap_or(text), "json")
}

/// How serious a log line is, from the usual level words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Debug,
    Plain,
}

/// The level of one log line: the first level word that stands alone
/// (`ERROR`, `[warn]`, `level=debug`). Pure.
pub fn log_level(line: &str) -> LogLevel {
    let upper = line.to_ascii_uppercase();
    let has = |word: &str| {
        upper.match_indices(word).any(|(i, _)| {
            let before = upper[..i].chars().next_back();
            let after = upper[i + word.len()..].chars().next();
            !before.is_some_and(|c| c.is_ascii_alphanumeric()) && !after.is_some_and(|c| c.is_ascii_alphanumeric())
        })
    };
    if ["ERROR", "FATAL", "CRITICAL", "PANIC", "SEVERE", "ERR"].iter().any(|w| has(w)) {
        LogLevel::Error
    } else if ["WARN", "WARNING"].iter().any(|w| has(w)) {
        LogLevel::Warn
    } else if ["DEBUG", "TRACE", "VERBOSE"].iter().any(|w| has(w)) {
        LogLevel::Debug
    } else {
        LogLevel::Plain
    }
}

/// A log file: numbered lines, errors and warnings coloured. Pure.
pub fn log_parts(name: &str, text: &str) -> Parts {
    let lines = count_lines(text);
    let detail = format!("Log · {}", crate::i18n::tf("topdf.lines", &[("n", &lines.to_string())]));
    let (mut body, headings) = title_block(name, &detail);
    body.push_str("<pre class=\"ir-src\"><code>");
    for line in text.lines() {
        let class = match log_level(line) {
            LogLevel::Error => " ir-log-error",
            LogLevel::Warn => " ir-log-warn",
            LogLevel::Debug => " ir-log-debug",
            LogLevel::Plain => "",
        };
        body.push_str(&format!(
            "<span class=\"ir-line{class}\">{}</span>",
            if line.is_empty() { " ".to_string() } else { esc(line) }
        ));
    }
    body.push_str("</code></pre>\n");
    Parts { body, headings, ..Default::default() }
}

// ── Tables ───────────────────────────────────────────────────────────────────

/// The delimiter of a CSV file: whichever of `,` `;` tab `|` splits the first
/// lines into the most columns, the same number in each. Quoted text is
/// skipped. Pure.
pub fn sniff_delimiter(text: &str) -> char {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(10).collect();
    let count = |line: &str, d: char| {
        let (mut n, mut quoted) = (0usize, false);
        for c in line.chars() {
            if c == '"' {
                quoted = !quoted;
            } else if c == d && !quoted {
                n += 1;
            }
        }
        n
    };
    let mut best = (',', 0usize, false);
    for d in [',', ';', '\t', '|'] {
        let counts: Vec<usize> = lines.iter().map(|l| count(l, d)).collect();
        let first = counts.first().copied().unwrap_or(0);
        if first == 0 {
            continue;
        }
        let steady = counts.iter().all(|c| *c == first);
        // A steady count beats an unsteady one; then more columns win.
        if (steady, first) > (best.2, best.1) {
            best = (d, first, steady);
        }
    }
    best.0
}

/// RFC 4180 with any delimiter: quoted fields may hold the delimiter, line
/// breaks and doubled quotes. A last line without a line break counts; a
/// trailing line break adds no empty row. Pure.
pub fn parse_delimited(text: &str, delim: char) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    // Something of the current row was read (so an empty last line is no row).
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => {
                quoted = true;
                started = true;
            }
            '\r' => {}
            '\n' => {
                if started || !row.is_empty() {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                started = false;
            }
            c if c == delim => {
                row.push(std::mem::take(&mut field));
                started = true;
            }
            c => {
                field.push(c);
                started = true;
            }
        }
    }
    if started || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// A cell that reads as a number: digits with an optional sign, thousands
/// separators, a decimal part, a percent sign or a currency sign. Pure.
pub fn is_numeric(cell: &str) -> bool {
    let t = cell.trim().trim_end_matches('%').trim_end_matches(['€', '$', '£']).trim_start_matches(['€', '$', '£']).trim();
    let t = t.strip_prefix(['-', '+', '−']).unwrap_or(t);
    !t.is_empty()
        && t.chars().any(|c| c.is_ascii_digit())
        && t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' ' | '\u{a0}' | '\'' | '_'))
        && t.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// Whether the first row is a header: it has no number while the rows below
/// do, or the table has only text and more than one row. Pure.
pub fn has_header(rows: &[Vec<String>]) -> bool {
    let Some(first) = rows.first() else { return false };
    if rows.len() < 2 || first.iter().any(|c| c.trim().is_empty()) {
        return false;
    }
    !first.iter().any(|c| is_numeric(c))
}

/// One table as HTML. Columns whose cells are all numbers (below the
/// header) are right-aligned; rows and columns beyond the limits are left out
/// and counted in a note. Pure.
pub fn table_html(rows: &[Vec<String>], header: bool) -> String {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 {
        return format!("<p class=\"ir-note\">{}</p>\n", esc(&crate::i18n::t("topdf.empty_table")));
    }
    let shown_cols = cols.min(MAX_TABLE_COLS);
    let body_rows = &rows[usize::from(header).min(rows.len())..];
    let shown_rows = body_rows.len().min(MAX_TABLE_ROWS);
    let numeric: Vec<bool> = (0..shown_cols)
        .map(|c| {
            let mut any = false;
            let all = body_rows.iter().take(shown_rows).all(|r| match r.get(c).map(|s| s.trim()) {
                None | Some("") => true,
                Some(v) => {
                    any = true;
                    is_numeric(v)
                }
            });
            all && any
        })
        .collect();
    let cell = |tag: &str, r: &[String], out: &mut String| {
        out.push_str("<tr>");
        for (c, num) in numeric.iter().enumerate() {
            let v = r.get(c).map(String::as_str).unwrap_or("");
            let class = if *num { " class=\"n\"" } else { "" };
            out.push_str(&format!("<{tag}{class}>{}</{tag}>", esc(v).replace('\n', "<br>")));
        }
        out.push_str("</tr>\n");
    };
    let mut out = String::from("<table class=\"ir-data\">\n");
    if header {
        out.push_str("<thead>");
        cell("th", &rows[0], &mut out);
        out.push_str("</thead>\n");
    }
    out.push_str("<tbody>\n");
    for r in body_rows.iter().take(shown_rows) {
        cell("td", r, &mut out);
    }
    out.push_str("</tbody>\n</table>\n");
    if body_rows.len() > shown_rows || cols > shown_cols {
        out.push_str(&format!(
            "<p class=\"ir-note\">{}</p>\n",
            esc(&crate::i18n::tf(
                "topdf.cut",
                &[
                    ("rows", &(body_rows.len() - shown_rows).to_string()),
                    ("cols", &(cols - shown_cols).to_string()),
                ]
            ))
        ));
    }
    out
}

fn table_detail(rows: usize, cols: usize) -> String {
    crate::i18n::tf("topdf.table_size", &[("rows", &rows.to_string()), ("cols", &cols.to_string())])
}

/// A CSV / TSV file as a document. Pure.
pub fn delimited_parts(name: &str, text: &str, tab: bool) -> Parts {
    let delim = if tab { '\t' } else { sniff_delimiter(text) };
    let rows = parse_delimited(text, delim);
    let header = has_header(&rows);
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let (mut body, headings) = title_block(name, &table_detail(rows.len().saturating_sub(usize::from(header)), cols));
    body.push_str(&table_html(&rows, header));
    Parts { body, headings, ..Default::default() }
}

/// One sheet of a workbook: its name and its cells as text.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

/// A workbook as a document: one section per sheet that holds anything. Pure.
pub fn sheets_parts(name: &str, sheets: &[Sheet]) -> Parts {
    let filled: Vec<&Sheet> = sheets.iter().filter(|s| s.rows.iter().any(|r| r.iter().any(|c| !c.trim().is_empty()))).collect();
    let detail = crate::i18n::tf("topdf.sheets", &[("n", &filled.len().to_string())]);
    let (mut body, mut headings) = title_block(name, &detail);
    let mut seen = std::collections::HashSet::new();
    seen.insert(headings[0].id.clone());
    if filled.is_empty() {
        body.push_str(&format!("<p class=\"ir-note\">{}</p>\n", esc(&crate::i18n::t("topdf.empty_table"))));
    }
    for s in filled {
        let id = crate::md_to_pdf::unique_slug(&mut seen, {
            let slug = slugify(&s.name);
            if slug.is_empty() {
                "sheet".to_string()
            } else {
                slug
            }
        });
        body.push_str(&format!("<h2 id=\"{}\">{}</h2>\n", esc(&id), esc(&s.name)));
        headings.push(Heading { level: 2, title: s.name.clone(), id });
        body.push_str(&table_html(&s.rows, has_header(&s.rows)));
    }
    Parts { body, headings, ..Default::default() }
}

/// A number the way a spreadsheet shows it: no trailing `.0`, at most ten
/// decimals, no float noise. Pure.
pub fn format_number(f: f64) -> String {
    if !f.is_finite() {
        return f.to_string();
    }
    if f.fract() == 0.0 && f.abs() < 1e15 {
        return format!("{f:.0}");
    }
    // Twelve significant digits: what a sheet shows, and short of where
    // binary fractions start to show (0.1 + 0.2).
    let whole_digits = if f.abs() < 1.0 { 0 } else { f.abs().log10().floor() as usize + 1 };
    let decimals = 12usize.saturating_sub(whole_digits).min(10);
    let s = format!("{f:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

/// An Excel date serial (days since 1899-12-30, the fraction is the time of
/// day) as `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS`. Out of range → the number.
/// Pure.
pub fn excel_date(serial: f64) -> String {
    let secs = (serial * 86_400.0).round();
    if !serial.is_finite() || !(0.0..=3_000_000.0 * 86_400.0).contains(&secs) {
        return format_number(serial);
    }
    let secs = secs as i64;
    let Some(day) = chrono::NaiveDate::from_ymd_opt(1899, 12, 30).and_then(|d| d.checked_add_signed(chrono::Duration::days(secs / 86_400))) else {
        return format_number(serial);
    };
    let t = secs % 86_400;
    if t == 0 {
        day.format("%Y-%m-%d").to_string()
    } else {
        format!("{} {:02}:{:02}:{:02}", day.format("%Y-%m-%d"), t / 3600, t % 3600 / 60, t % 60)
    }
}

/// Read a workbook's sheets. Cells past the table limits are not read; the
/// used range of each sheet is cut to its last filled row and column.
pub fn read_workbook(path: &Path) -> Result<Vec<Sheet>, String> {
    use calamine::{Data, Reader};
    // The reader loads a sheet whole; a file this large is refused first.
    if std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) > MAX_SHEET_BYTES {
        return Err(crate::i18n::tf("topdf.too_large", &[("mb", &(MAX_SHEET_BYTES / 1024 / 1024).to_string())]));
    }
    let mut book = calamine::open_workbook_auto(path).map_err(|e| crate::i18n::tf("topdf.unreadable", &[("reason", &e.to_string())]))?;
    let mut out = Vec::new();
    for name in book.sheet_names().to_vec() {
        let Ok(range) = book.worksheet_range(&name) else { continue };
        let mut rows: Vec<Vec<String>> = Vec::new();
        // One row over the limit, so the "left out" note counts honestly for
        // normal sheets while a huge one is not read in full.
        for r in range.rows().take(MAX_TABLE_ROWS + 2) {
            let mut row: Vec<String> = r
                .iter()
                .take(MAX_TABLE_COLS + 1)
                .map(|c| match c {
                    Data::Empty => String::new(),
                    Data::String(s) => s.clone(),
                    Data::Float(f) => format_number(*f),
                    Data::Int(i) => i.to_string(),
                    Data::Bool(b) => b.to_string(),
                    Data::DateTime(d) if d.is_duration() => format_number(d.as_f64()),
                    Data::DateTime(d) => excel_date(d.as_f64()),
                    Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
                    Data::Error(e) => format!("{e}"),
                })
                .collect();
            while row.last().is_some_and(|c| c.is_empty()) {
                row.pop();
            }
            rows.push(row);
        }
        while rows.last().is_some_and(|r| r.is_empty()) {
            rows.pop();
        }
        out.push(Sheet { name, rows });
    }
    Ok(out)
}

// ── HTML ─────────────────────────────────────────────────────────────────────

/// Largest stylesheet that is inlined.
const MAX_CSS_BYTES: u64 = 2 * 1024 * 1024;

/// Byte index just past the first tag named `name` (`<head …>`), if any.
fn after_open_tag(lower: &str, name: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = lower[from..].find(&format!("<{name}")) {
        let at = from + i;
        let rest = &lower[at + 1 + name.len()..];
        match rest.chars().next() {
            Some(c) if c == '>' || c.is_whitespace() => return rest.find('>').map(|j| at + 1 + name.len() + j + 1),
            _ => from = at + 1,
        }
    }
    None
}

/// Index of the `>` that ends the markup starting at `tail[0]` (`<`), read
/// with the states of the HTML tokenizer: a comment runs to `-->` or `--!>`
/// (`<!-->` and `<!--->` are empty comments), `<!…` and `<?…` are bogus
/// comments ending at the first `>`, and inside a tag a quote opens a value
/// only after `name=` — anywhere else it is an ordinary character.
/// `None` = it never ends.
fn tag_end(tail: &str) -> Option<usize> {
    if let Some(body) = tail.strip_prefix("<!--") {
        if body.starts_with('>') {
            return Some(4);
        }
        if body.starts_with("->") {
            return Some(5);
        }
        let plain = tail.find("-->").map(|i| i + 2);
        let bang = tail.find("--!>").map(|i| i + 3);
        return match (plain, bang) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }
    // `<!…`, `<?…` and `</` before anything but a letter are bogus comments.
    let bogus_end_tag = tail.strip_prefix("</").is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()));
    if tail.starts_with("<!") || tail.starts_with("<?") || bogus_end_tag {
        return tail.find('>');
    }
    #[derive(PartialEq)]
    enum St {
        TagName,
        BeforeName,
        Name,
        AfterName,
        BeforeValue,
        Quoted(char),
        Unquoted,
    }
    let mut st = St::TagName;
    for (i, c) in tail.char_indices().skip(1) {
        if let St::Quoted(q) = st {
            if c == q {
                st = St::BeforeName;
            }
            continue;
        }
        if c == '>' {
            return Some(i);
        }
        let ws = c.is_whitespace();
        st = match st {
            St::TagName | St::Unquoted if ws => St::BeforeName,
            St::TagName if c == '/' => St::BeforeName,
            St::TagName => St::TagName,
            St::Unquoted => St::Unquoted,
            St::BeforeName | St::AfterName if ws => st,
            St::BeforeName | St::AfterName if c == '/' => St::BeforeName,
            // A `=` before any name starts a name; it opens no value.
            St::BeforeName => St::Name,
            St::AfterName if c == '=' => St::BeforeValue,
            St::AfterName => St::Name,
            St::Name if ws => St::AfterName,
            St::Name if c == '/' => St::BeforeName,
            St::Name if c == '=' => St::BeforeValue,
            St::Name => St::Name,
            St::BeforeValue if ws => St::BeforeValue,
            St::BeforeValue if c == '"' || c == '\'' => St::Quoted(c),
            St::BeforeValue => St::Unquoted,
            St::Quoted(_) => unreachable!(),
        };
    }
    None
}

/// The value of attribute `attr` inside one tag's text (`<img src="…">`).
fn attr_value<'a>(tag: &'a str, attr: &str) -> Option<(usize, usize, &'a str)> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(attr) {
        let at = from + i;
        // `/` separates attributes too (`<meta/http-equiv=…>`).
        let before_ok = lower[..at].chars().next_back().is_some_and(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '/'));
        let rest = &tag[at + attr.len()..];
        let trimmed = rest.trim_start();
        if before_ok && trimmed.starts_with('=') {
            let v = trimmed[1..].trim_start();
            let start = tag.len() - v.len();
            return match v.chars().next() {
                Some(q @ ('"' | '\'')) => v[1..].find(q).map(|end| (start + 1, start + 1 + end, &v[1..1 + end])),
                Some(_) => {
                    let end = v.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(v.len());
                    Some((start, start + end, &v[..end]))
                }
                None => None,
            };
        }
        from = at + attr.len();
    }
    None
}

/// The text of `<title>`, if the page has one.
pub fn html_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = after_open_tag(&lower, "title")?;
    let end = lower[start..].find("</title")? + start;
    let t = html[start..end].split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    (!t.is_empty()).then_some(t)
}

/// A foreign HTML page made printable offline and harmless: local images
/// become data URIs, local stylesheets become `<style>`, and a Content
/// Security Policy placed first forbids every script but our own "ready"
/// signal and every network request. `read` loads a local file relative to
/// the page (injected, so the rule is testable). Pure.
pub fn self_contained_html(
    html: &str,
    nonce: &str,
    embed_image: impl Fn(&str) -> Option<String>,
    read_css: impl Fn(&str) -> Option<String>,
) -> String {
    let mut out = String::with_capacity(html.len() + 1024);
    let mut rest = html;
    // Tag by tag: only `<img>` and `<link rel=stylesheet>` are touched.
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let tail = &rest[lt..];
        // A `<` only opens a tag before a letter, `/`, `!` or `?` — the way
        // a browser reads it. Anything else is text, and the next `<` is
        // looked at on its own (`<<meta …>` hides no tag from us).
        if !tail[1..].starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            out.push('<');
            rest = &tail[1..];
            continue;
        }
        let Some(gt) = tag_end(tail) else {
            out.push_str(tail);
            rest = "";
            break;
        };
        let tag = &tail[..=gt];
        let lower = tag.to_ascii_lowercase();
        let named = |n: &str| lower[1..].starts_with(n) && lower[1 + n.len()..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/');
        // Nothing may send the print view elsewhere or bring a second
        // document in: a refresh redirect is not stopped by the policy.
        // Every `http-equiv` but the charset declaration goes (a refresh, a
        // second policy, a cookie).
        // Fail closed: the tag is kept only when it names `http-equiv` once,
        // as the charset declaration, and nothing in it looks like a redirect.
        let refresh = named("meta")
            && lower.contains("http-equiv")
            && !(lower.matches("http-equiv").count() == 1
                && attr_value(tag, "http-equiv").is_some_and(|(_, _, v)| v.trim().eq_ignore_ascii_case("content-type"))
                && !lower.contains("refresh")
                && !lower.contains("url="));
        if refresh || ["base", "iframe", "frame", "object", "embed"].iter().any(|n| named(n)) {
            // dropped
        } else if named("img") {
            match attr_value(tag, "src").and_then(|(s, e, v)| embed_image(v).map(|data| (s, e, data))) {
                Some((s, e, data)) => {
                    out.push_str(&tag[..s]);
                    out.push_str(&data);
                    out.push_str(&tag[e..]);
                }
                None => out.push_str(tag),
            }
        } else if named("link") && attr_value(tag, "rel").is_some_and(|(_, _, v)| v.to_ascii_lowercase().split_whitespace().any(|w| w == "stylesheet")) {
            match attr_value(tag, "href").and_then(|(_, _, v)| read_css(v)) {
                Some(css) => out.push_str(&format!("<style>{}</style>", css.replace("</style", "<\\/style"))),
                None => out.push_str(tag),
            }
        } else {
            out.push_str(tag);
        }
        rest = &tail[gt + 1..];
    }
    out.push_str(rest);

    let csp = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:; script-src 'nonce-{nonce}'; base-uri 'none'; form-action 'none'\">"
    );
    // The policy only binds what comes after it, so it goes where nothing can
    // stand before it: at the very start, or right behind a doctype the
    // document BEGINS with. Never "after the first <head>" — that text can
    // sit in a comment behind a script.
    let lead = out.len() - out.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}').len();
    let at = if out[lead..].to_ascii_lowercase().starts_with("<!doctype") {
        out[lead..].find('>').map(|j| lead + j + 1).unwrap_or(0)
    } else {
        0
    };
    out.insert_str(at, &csp);
    let ready = format!(
        "<style>@media print {{ * {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; }} }}</style><script nonce=\"{nonce}\">{}</script>",
        crate::md_to_pdf::READY_JS.replace("</script", "<\\/script")
    );
    let lower = out.to_ascii_lowercase();
    match lower.rfind("</body") {
        Some(i) => out.insert_str(i, &ready),
        None => out.push_str(&ready),
    }
    out
}

fn nonce() -> String {
    use rand::Rng;
    let n: u128 = rand::thread_rng().gen();
    format!("{n:032x}")
}

/// A file an HTML page refers to, when it lies inside the page's own folder:
/// the reference is resolved, symlinks included, and must stay below `base`.
/// A page can not pull in files from elsewhere on the disk.
fn confined(reference: &str, base: Option<&Path>) -> Option<PathBuf> {
    let raw = reference.trim();
    if raw.contains("://") || raw.starts_with("//") || raw.starts_with("data:") {
        return None;
    }
    let raw = raw.split(['?', '#']).next().unwrap_or(raw);
    let base = std::fs::canonicalize(base?).ok()?;
    let target = std::fs::canonicalize(base.join(crate::md_to_pdf::percent_decode(raw))).ok()?;
    (target.starts_with(&base) && target.is_file()).then_some(target)
}

/// A stylesheet next to an HTML page (`.css` only), as text.
fn read_local_css(reference: &str, base: Option<&Path>, max: u64) -> Option<String> {
    let p = confined(reference, base)?;
    if !p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("css")) {
        return None;
    }
    if std::fs::metadata(&p).ok()?.len() > max {
        return None;
    }
    std::fs::read_to_string(&p).ok()
}

/// An HTML file (or HTML made by `textutil`) as a document. It keeps its own
/// look: no dark theme, no planned page breaks.
fn html_document(html: &str, base: Option<&Path>, fallback_title: &str, opts: &RenderOpts) -> Document {
    let page = self_contained_html(
        html,
        &nonce(),
        |src| {
            let p = confined(src, base)?;
            crate::md_to_pdf::embed_image(&p.display().to_string().replace('%', "%25"), None)
        },
        |href| read_local_css(href, base, MAX_CSS_BYTES),
    );
    let title = html_title(html).unwrap_or_else(|| fallback_title.to_string());
    let footer = opts
        .footer
        .as_deref()
        .map(|t| crate::md_to_pdf::resolve_footer(t, opts.year, &opts.user, Some(&title)))
        .filter(|f| !f.is_empty());
    Document { html: page, title: Some(title), author: None, headings: Vec::new(), dark: false, footer, smart: false }
}

// ── Word and friends ─────────────────────────────────────────────────────────

fn find_tool(name: &str) -> Option<PathBuf> {
    let fixed = [format!("/opt/homebrew/bin/{name}"), format!("/usr/local/bin/{name}"), format!("/usr/bin/{name}")];
    fixed.iter().map(PathBuf::from).find(|p| p.is_file()).or_else(|| {
        std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.is_file()))
    })
}

/// pandoc's reader for a file extension. `None` = pandoc does not read it
/// (old `.doc`, `.rtfd`). Pure.
pub fn pandoc_reader(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "docx" => "docx",
        "odt" => "odt",
        "rtf" => "rtf",
        "epub" => "epub",
        "rst" => "rst",
        "org" => "org",
        "ipynb" => "ipynb",
        _ => return None,
    })
}

/// A private folder for one conversion's intermediate files (extracted
/// pictures), removed when dropped.
struct WorkDir(PathBuf);

impl WorkDir {
    fn new() -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("inspector-rust-2pdf-{}-{}", std::process::id(), nonce()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        }
        Ok(Self(dir))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(cmd: &mut std::process::Command) -> Result<Vec<u8>, String> {
    let out = cmd.stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().last().unwrap_or("conversion failed").trim().to_string())
    }
}

fn word_document(input: &Path, opts: &RenderOpts) -> Result<Document, String> {
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let work = WorkDir::new()?;
    if let (Some(reader), Some(pandoc)) = (pandoc_reader(&ext), find_tool("pandoc")) {
        let md = run(std::process::Command::new(pandoc)
            .arg("--from")
            .arg(reader)
            .arg("--to")
            // Without raw HTML: pictures come as Markdown images, which is
            // what gets embedded (an `<img>` tag would stay a blocked path).
            .arg("gfm-raw_html+tex_math_dollars")
            .arg("--wrap=none")
            // Readers may touch nothing but the input file: no include
            // directives (rst, org) reading other files, no network.
            .arg("--sandbox")
            .arg(format!("--extract-media={}", work.0.display()))
            .arg("--")
            .arg(input));
        match md {
            Ok(md) => {
                let md = String::from_utf8_lossy(&md);
                // Pictures were extracted into the work folder; they are
                // embedded while it still exists.
                return Ok(build_document_with(&md, Some(&work.0), opts));
            }
            Err(e) => tracing::warn!("2pdf: pandoc failed ({e}) — trying textutil"),
        }
    }
    if !cfg!(target_os = "macos") || !matches!(ext.as_str(), "docx" | "doc" | "odt" | "rtf" | "rtfd") {
        return Err(crate::i18n::t("topdf.need_pandoc"));
    }
    let html_path = work.0.join("document.html");
    run(std::process::Command::new("/usr/bin/textutil")
        .arg("-convert")
        .arg("html")
        .arg("-output")
        .arg(&html_path)
        .arg("--")
        .arg(input))
    .map_err(|e| crate::i18n::tf("topdf.unreadable", &[("reason", &e)]))?;
    let html = std::fs::read_to_string(&html_path).map_err(|e| e.to_string())?;
    Ok(html_document(&html, Some(&work.0), &file_name(input), opts))
}

// ── Entry point ──────────────────────────────────────────────────────────────

fn read_text(input: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(input).map_err(|e| format!("can't read {input:?}: {e}"))?;
    if meta.len() > MAX_TEXT_BYTES {
        return Err(crate::i18n::tf("topdf.too_large", &[("mb", &(MAX_TEXT_BYTES / 1024 / 1024).to_string())]));
    }
    let bytes = std::fs::read(input).map_err(|e| format!("can't read {input:?}: {e}"))?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        // Latin-1 and friends: every byte is a character, nothing is lost.
        Err(e) => e.into_bytes().iter().map(|b| *b as char).collect(),
    })
}

/// The kind of an input: by name, else — for a file that is plain text — a
/// listing without colours.
pub fn resolve_kind(input: &Path) -> Option<Kind> {
    kind_of(input).or_else(|| {
        use std::io::Read;
        let mut head = vec![0u8; 8192];
        let n = std::fs::File::open(input).ok()?.read(&mut head).ok()?;
        looks_like_text(&head[..n]).then_some(Kind::Code("plaintext"))
    })
}

/// Build the document for `input`.
pub fn build(input: &Path, opts: &RenderOpts) -> Result<Document, String> {
    let kind = resolve_kind(input).ok_or_else(|| crate::i18n::tf("topdf.unsupported", &[("path", &file_name(input))]))?;
    let name = file_name(input);
    Ok(match kind {
        Kind::Markdown => build_document_with(&read_text(input)?, input.parent(), opts),
        Kind::Html => html_document(&read_text(input)?, input.parent(), &name, opts),
        Kind::Table { tab } => assemble(delimited_parts(&name, &read_text(input)?, tab), opts),
        Kind::Sheet => assemble(sheets_parts(&name, &read_workbook(input)?), opts),
        Kind::Word => word_document(input, opts)?,
        Kind::Code(lang) => assemble(code_parts(&name, &read_text(input)?, lang), opts),
        Kind::Json => assemble(json_parts(&name, &read_text(input)?), opts),
        Kind::Log => assemble(log_parts(&name, &read_text(input)?), opts),
        Kind::Image => {
            let data = crate::md_to_pdf::embed_image(&input.display().to_string().replace('%', "%25"), None)
                .ok_or_else(|| crate::i18n::tf("topdf.unreadable", &[("reason", &name)]))?;
            let (mut body, headings) = title_block(&name, "");
            body.push_str(&format!("<p><img src=\"{data}\" alt=\"{}\" style=\"max-width:100%\"></p>\n", esc(&name)));
            assemble(Parts { body, headings, ..Default::default() }, opts)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> RenderOpts {
        RenderOpts::default()
    }

    #[test]
    fn kinds_come_from_the_name() {
        let k = |n: &str| kind_of(Path::new(n));
        assert_eq!(k("a.md"), Some(Kind::Markdown));
        assert_eq!(k("A.MARKDOWN"), Some(Kind::Markdown));
        assert_eq!(k("page.html"), Some(Kind::Html));
        assert_eq!(k("data.csv"), Some(Kind::Table { tab: false }));
        assert_eq!(k("data.TSV"), Some(Kind::Table { tab: true }));
        assert_eq!(k("book.xlsx"), Some(Kind::Sheet));
        assert_eq!(k("old.xls"), Some(Kind::Sheet));
        assert_eq!(k("letter.docx"), Some(Kind::Word));
        assert_eq!(k("letter.doc"), Some(Kind::Word));
        assert_eq!(k("main.rs"), Some(Kind::Code("rust")));
        assert_eq!(k("App.tsx"), Some(Kind::Code("typescript")));
        assert_eq!(k("notes.txt"), Some(Kind::Code("plaintext")));
        assert_eq!(k("package.json"), Some(Kind::Json));
        assert_eq!(k("app.log"), Some(Kind::Log));
        assert_eq!(k("shot.PNG"), Some(Kind::Image));
        assert_eq!(k("Makefile"), Some(Kind::Code("makefile")));
        assert_eq!(k("/x/Dockerfile"), Some(Kind::Code("bash")));
    }

    #[test]
    fn what_is_not_a_document_is_not_converted() {
        for n in ["a.pdf", "a.zip", "a.app", "a.mp4", "a.dmg", "folder", "a.md.bak", "a.pages"] {
            assert_eq!(kind_of(Path::new(n)), None, "{n}");
        }
    }

    #[test]
    fn every_listed_language_is_one_the_bundled_highlighter_knows() {
        let js = include_str!("../assets/md2pdf/highlight.min.js");
        let known = |lang: &str| js.contains(&format!("registerLanguage(\"{lang}\""));
        for (ext, lang) in CODE_EXTENSIONS.iter().chain(CODE_NAMES) {
            assert!(*lang == "plaintext" || known(lang), "{ext} → {lang} has no grammar in highlight.min.js");
        }
        assert!(known("json"));
        // Each extension is listed once.
        let mut seen = std::collections::HashSet::new();
        for (ext, _) in CODE_EXTENSIONS {
            assert!(seen.insert(ext), "{ext} twice");
            assert!(!WORD_EXTENSIONS.contains(ext) && !SHEET_EXTENSIONS.contains(ext) && !IMAGE_EXTENSIONS.contains(ext), "{ext}");
        }
    }

    #[test]
    fn text_is_told_from_binary() {
        assert!(looks_like_text(b"hello\nworld"));
        assert!(looks_like_text("Größe: 5 €".as_bytes()));
        assert!(!looks_like_text(b""));
        assert!(!looks_like_text(b"PK\x03\x04\x00\x00"));
        assert!(!looks_like_text(&[0xff, 0xfe, 0x41, 0x80, 0x80, 0x80, 0x41]));
        // A multi-byte character cut off by the read is still text.
        let cut = "aä".as_bytes();
        assert!(looks_like_text(&cut[..cut.len() - 1]));
    }

    #[test]
    fn a_listing_carries_the_language_and_escapes_the_source() {
        let p = code_parts("main.rs", "fn main() {\n    let a = 1 < 2 && true;\n}\n", "rust");
        assert!(p.has_code, "highlight.js is shipped");
        assert!(p.body.contains("<pre class=\"ir-src\"><code class=\"language-rust\">"));
        assert!(p.body.contains("1 &lt; 2 &amp;&amp; true"));
        assert!(!p.body.contains("1 < 2"));
        assert!(p.body.contains("<h1 id=\"mainrs\">main.rs</h1>"), "{}", p.body);
        assert_eq!(p.headings.len(), 1);
        assert!(p.body.contains("3 lines"));
        // The whole document: the listing is in, and the highlighter with it.
        let doc = assemble(p, &opts());
        assert!(doc.html.contains("hljs"));
        assert_eq!(doc.title.as_deref(), Some("main.rs"));
    }

    #[test]
    fn a_closing_tag_in_the_source_cannot_end_the_listing() {
        let p = code_parts("x.html.txt", "</code></pre><script>alert(1)</script>", "plaintext");
        assert!(!p.body.contains("<script>"));
        assert_eq!(p.body.matches("</pre>").count(), 1);
    }

    #[test]
    fn plain_text_is_numbered_without_a_script() {
        let p = code_parts("notes.txt", "one\n\nthree", "plaintext");
        assert!(!p.has_code);
        assert_eq!(p.body.matches("<span class=\"ir-line\">").count(), 3);
        assert!(p.body.contains("<span class=\"ir-line\"> </span>"), "an empty line keeps its height");
    }

    #[test]
    fn json_is_reindented_only_when_it_parses() {
        let p = json_parts("a.json", "{\"b\":[1,2],\"a\":\"x\"}");
        assert!(p.body.contains("\n  &quot;a&quot;: &quot;x&quot;"), "{}", p.body);
        let broken = json_parts("a.json", "{ // comment\n \"a\": 1 }");
        assert!(broken.body.contains("// comment"));
    }

    #[test]
    fn log_levels_need_a_whole_word() {
        assert_eq!(log_level("2026-01-01 ERROR db down"), LogLevel::Error);
        assert_eq!(log_level("[warn] slow"), LogLevel::Warn);
        assert_eq!(log_level("level=debug msg=x"), LogLevel::Debug);
        assert_eq!(log_level("INFO started"), LogLevel::Plain);
        assert_eq!(log_level("terrorist"), LogLevel::Plain, "'ERR' inside a word");
        assert_eq!(log_level("no errors found"), LogLevel::Plain);
        assert_eq!(log_level("forwarned"), LogLevel::Plain);
        let p = log_parts("a.log", "INFO a\nERROR b <x>\nWARN c");
        assert!(p.body.contains("<span class=\"ir-line ir-log-error\">ERROR b &lt;x&gt;</span>"));
        assert!(p.body.contains("ir-log-warn"));
    }

    #[test]
    fn the_delimiter_is_found() {
        assert_eq!(sniff_delimiter("a,b,c\n1,2,3\n"), ',');
        assert_eq!(sniff_delimiter("a;b;c\n1,5;2;3\n"), ';');
        assert_eq!(sniff_delimiter("a\tb\n1\t2\n"), '\t');
        assert_eq!(sniff_delimiter("a|b|c\n1|2|3\n"), '|');
        // A comma inside quotes is no column.
        assert_eq!(sniff_delimiter("\"a,b\";c\n\"d,e\";f\n"), ';');
        assert_eq!(sniff_delimiter("one column\nonly\n"), ',');
    }

    #[test]
    fn delimited_text_is_parsed_like_rfc_4180() {
        let rows = parse_delimited("a,b,c\r\n1,\"x, y\",\"he said \"\"hi\"\"\"\n,,\nlast,\"two\nlines\",z", ',');
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], ["a", "b", "c"]);
        assert_eq!(rows[1], ["1", "x, y", "he said \"hi\""]);
        assert_eq!(rows[2], ["", "", ""]);
        assert_eq!(rows[3], ["last", "two\nlines", "z"]);
        // A trailing line break adds no row; a BOM is no data.
        assert_eq!(parse_delimited("\u{feff}a;b\n1;2\n", ';'), vec![vec!["a", "b"], vec!["1", "2"]]);
        assert!(parse_delimited("", ',').is_empty());
        // An empty quoted field is a field.
        assert_eq!(parse_delimited("\"\"\n", ','), vec![vec![""]]);
    }

    #[test]
    fn numbers_are_recognised() {
        for n in ["1", "-3.5", "1.234,56", "12 %", "€ 5", "5 €", "+7", "1'000", "0,5"] {
            assert!(is_numeric(n), "{n}");
        }
        for n in ["", "abc", "1a", "2026-01-01", "-", "..", "A1", ",5x"] {
            assert!(!is_numeric(n), "{n}");
        }
    }

    #[test]
    fn a_header_row_is_text_above_data() {
        let rows = |r: &[&[&str]]| r.iter().map(|x| x.iter().map(|s| s.to_string()).collect()).collect::<Vec<Vec<String>>>();
        assert!(has_header(&rows(&[&["name", "age"], &["Ana", "31"]])));
        assert!(!has_header(&rows(&[&["1", "2"], &["3", "4"]])));
        assert!(!has_header(&rows(&[&["name", ""], &["Ana", "31"]])), "a gap in the first row");
        assert!(!has_header(&rows(&[&["only", "row"]])));
    }

    #[test]
    fn a_table_aligns_numbers_and_escapes_cells() {
        let p = delimited_parts("people.csv", "name,age,note\nAna,31,<b>x</b>\nBo,7,\n", false);
        assert!(p.body.contains("<thead><tr><th>name</th><th class=\"n\">age</th><th>note</th></tr>"), "{}", p.body);
        assert!(p.body.contains("<td class=\"n\">31</td>"));
        assert!(p.body.contains("&lt;b&gt;x&lt;/b&gt;"));
        assert!(p.body.contains("2 rows · 3 columns"));
        assert!(!p.body.contains("Not shown"));
    }

    #[test]
    fn a_huge_table_is_cut_and_says_so() {
        let mut text = String::from("a,b\n");
        for i in 0..MAX_TABLE_ROWS + 25 {
            text.push_str(&format!("{i},x\n"));
        }
        let p = delimited_parts("big.csv", &text, false);
        assert_eq!(p.body.matches("<tr>").count(), MAX_TABLE_ROWS + 1);
        assert!(p.body.contains("Not shown: 25 more rows, 0 more columns."), "the note counts what is missing");
    }

    #[test]
    fn a_workbook_gets_a_section_per_filled_sheet() {
        let sheet = |name: &str, rows: &[&[&str]]| Sheet {
            name: name.into(),
            rows: rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect(),
        };
        let p = sheets_parts(
            "plan.xlsx",
            &[sheet("Costs", &[&["item", "eur"], &["a", "5"]]), sheet("Empty", &[]), sheet("Costs", &[&["x", "y"], &["1", "2"]])],
        );
        assert_eq!(p.headings.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), ["plan.xlsx", "Costs", "Costs"]);
        // Two sheets of one name still get two different anchors.
        assert_ne!(p.headings[1].id, p.headings[2].id);
        assert!(!p.body.contains("Empty"));
        assert_eq!(p.body.matches("<table").count(), 2);
        assert!(p.body.contains("2 sheets"));
        let doc = assemble(p, &opts());
        assert!(doc.html.contains("class=\"ir-outline\""), "the sheets are in the PDF outline");
    }

    #[test]
    fn spreadsheet_numbers_and_dates_read_like_in_the_sheet() {
        assert_eq!(format_number(5.0), "5");
        assert_eq!(format_number(-0.5), "-0.5");
        assert_eq!(format_number(0.1 + 0.2), "0.3");
        assert_eq!(format_number(1234567.891), "1234567.891");
        assert_eq!(excel_date(45292.0), "2024-01-01");
        assert_eq!(excel_date(45292.5), "2024-01-01 12:00:00");
        assert_eq!(excel_date(45292.75 + 1.0 / 86_400.0), "2024-01-01 18:00:01");
        assert_eq!(excel_date(-5.0), "-5");
    }

    #[test]
    fn a_foreign_page_is_locked_down_first_thing() {
        let page = "<!DOCTYPE html><html><head><title>My  Report</title><script>evil()</script></head><body><p>hi</p></body></html>";
        let out = self_contained_html(page, "abc", |_| None, |_| None);
        let csp = out.find("Content-Security-Policy").unwrap();
        assert!(out.starts_with("<!DOCTYPE html><meta http-equiv"), "right behind the doctype");
        assert!(csp < out.find("<title>").unwrap(), "the policy stands before everything in the head");
        assert!(csp < out.find("<script>evil").unwrap());
        assert!(out.contains("default-src 'none'"));
        assert!(out.contains("script-src 'nonce-abc'"), "only our own script may run");
        assert!(!out.contains("unsafe-eval") && !out.contains("script-src 'unsafe-inline'"));
        // Our ready signal is the one script with the nonce.
        assert_eq!(out.matches("nonce=\"abc\"").count(), 1);
        assert!(out.find("window.__irDone").unwrap() < out.rfind("</body>").unwrap());
        assert_eq!(html_title(page).as_deref(), Some("My Report"));
    }

    #[test]
    fn a_page_without_a_head_still_gets_the_policy_first() {
        let out = self_contained_html("<p>bare</p><script>x()</script>", "n", |_| None, |_| None);
        assert!(out.starts_with("<meta http-equiv=\"Content-Security-Policy\""));
        assert!(out.contains("window.__irDone"));
        let out = self_contained_html("<!doctype html><p>x</p>", "n", |_| None, |_| None);
        assert!(out.starts_with("<!doctype html><meta http-equiv"));
        assert_eq!(html_title("<p>none</p>"), None);
    }

    #[test]
    fn a_head_in_a_comment_cannot_move_the_policy_behind_a_script() {
        let out = self_contained_html("<script>evil()</script><!-- <head> --><html><head></head><body>x</body></html>", "n", |_| None, |_| None);
        assert!(out.starts_with("<meta http-equiv=\"Content-Security-Policy\""));
        assert!(out.find("Content-Security-Policy").unwrap() < out.find("evil()").unwrap());
    }

    #[test]
    fn redirects_and_embedded_documents_are_taken_out() {
        let page = r#"<head><meta http-equiv="Refresh" content="0;url=https://x.invalid/"><meta charset="utf-8"><base href="https://x.invalid/"></head><body><iframe src="file:///etc/passwd"></iframe><object data="x"></object><embed src="y"><p>kept</p></body>"#;
        let out = self_contained_html(page, "n", |_| None, |_| None);
        for gone in ["Refresh", "<base", "<iframe", "<object", "<embed"] {
            assert!(!out.contains(gone), "{gone} survived: {out}");
        }
        assert!(out.contains("<meta charset=\"utf-8\">") && out.contains("<p>kept</p>"));
    }

    #[test]
    fn a_tag_cannot_hide_from_the_filter() {
        for page in [
            "<<meta http-equiv=refresh content='0;url=https://x.invalid/'>",
            "<meta/http-equiv=refresh/content='0;url=https://x.invalid/'>",
            "< x><META HTTP-EQUIV = 'refresh' content=0>",
            "<meta http-equiv=\"set-cookie\" content=\"a=b\">",
            "a < b <iframe src=x></iframe>",
        ] {
            let out = self_contained_html(page, "n", |_| None, |_| None);
            let body = out.split_once("\">").map(|(_, rest)| rest).unwrap_or(&out).to_ascii_lowercase();
            assert!(!body.contains("refresh") && !body.contains("set-cookie") && !body.contains("<iframe"), "{page} → {out}");
        }
        // A `>` in a quoted value does not end the tag, so what follows it
        // inside the same tag cannot slip through as text.
        for page in [
            "<meta name=\"a>\" http-equiv=\"refresh\" content=\"0;url=https://x.invalid/\">",
            "<meta data-x='http-equiv=\"content-type\"' http-equiv=refresh content='0;url=https://x.invalid/'>",
            "<meta http-equiv=content-type http-equiv=refresh content='0;url=https://x.invalid/'>",
        ] {
            let out = self_contained_html(page, "n", |_| None, |_| None);
            let body = out.split_once("\">").map(|(_, rest)| rest).unwrap_or(&out).to_ascii_lowercase();
            assert!(!body.contains("x.invalid"), "{page} → {out}");
        }
        assert_eq!(tag_end("<a title=\"x>y\" href=z>rest"), Some(21));
        assert_eq!(tag_end("<!-- a > b -->x"), Some(13));
        assert_eq!(tag_end("<p class=it's>x"), Some(13), "a quote inside an unquoted value opens nothing");
        assert_eq!(tag_end("<p never"), None);
        // A quote opens a value only after `name=`.
        assert_eq!(tag_end("<a =\"x>y"), Some(6));
        assert_eq!(tag_end("<a \"x>y\">"), Some(5));
        assert_eq!(tag_end("<a b = 'x>y' c>z"), Some(14));
        assert_eq!(tag_end("<a b='1'c=\"2>\">"), Some(14));
        // Comments as the browser ends them.
        assert_eq!(tag_end("<!-->x-->"), Some(4));
        assert_eq!(tag_end("<!--->x-->"), Some(5));
        assert_eq!(tag_end("<!-- a --!>x-->"), Some(10));
        assert_eq!(tag_end("<!doctype x='>'>"), Some(13));
        assert_eq!(tag_end("<?php '>' ?>"), Some(7));
        assert_eq!(tag_end("</ a='>'>"), Some(6));
        assert_eq!(tag_end("</p a='>'>x"), Some(9));
        let out = self_contained_html("<meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\"><p>1 < 2</p>", "n", |_| None, |_| None);
        assert!(out.contains("http-equiv=\"Content-Type\"") && out.contains("<p>1 < 2</p>"));
        assert!(out.contains("base-uri 'none'"));
    }

    #[test]
    fn a_page_only_reaches_files_in_its_own_folder() {
        let root = std::env::temp_dir().join(format!("ir-2pdf-conf-{}-{}", std::process::id(), nonce()));
        let site = root.join("site");
        std::fs::create_dir_all(site.join("css")).unwrap();
        std::fs::write(site.join("css/a.css"), "p{}").unwrap();
        std::fs::write(site.join("notes.txt"), "secret").unwrap();
        std::fs::write(root.join("outside.css"), "x{}").unwrap();
        let base = Some(site.as_path());
        assert_eq!(read_local_css("css/a.css?v=3", base, 1000).as_deref(), Some("p{}"));
        assert!(read_local_css("../outside.css", base, 1000).is_none(), "above the folder");
        assert!(read_local_css(&root.join("outside.css").display().to_string(), base, 1000).is_none(), "absolute path elsewhere");
        assert!(read_local_css("notes.txt", base, 1000).is_none(), "not a stylesheet");
        assert!(read_local_css("https://x.invalid/a.css", base, 1000).is_none());
        assert!(read_local_css("css/a.css", base, 2).is_none(), "over the size limit");
        assert!(confined("../outside.css", base).is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("outside.css"), site.join("link.css")).unwrap();
            assert!(read_local_css("link.css", base, 1000).is_none(), "a link out of the folder");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn local_images_and_stylesheets_are_inlined_others_left_alone() {
        let page = r#"<head><link rel="stylesheet" href="a.css"><link rel="icon" href="i.png"><link href='https://x.invalid/b.css' rel='stylesheet'></head>
<img alt="one" src="pic.png" width=10><IMG SRC='https://x.invalid/t.gif'><img src=bare.png><imgx src="no.png">"#;
        let out = self_contained_html(
            page,
            "n",
            |src| (!src.contains("://")).then(|| format!("data:image/png;base64,{}", src.len())),
            |href| (href == "a.css").then(|| "p { color: red } </style><script>".to_string()),
        );
        assert!(out.contains("<style>p { color: red } <\\/style><script></style>"), "{out}");
        assert!(out.contains("<link rel=\"icon\" href=\"i.png\">"), "only stylesheets are inlined");
        assert!(out.contains("href='https://x.invalid/b.css'"), "a remote sheet stays (and is blocked)");
        assert!(out.contains("<img alt=\"one\" src=\"data:image/png;base64,7\" width=10>"));
        assert!(out.contains("<IMG SRC='https://x.invalid/t.gif'>"));
        assert!(out.contains("<img src=data:image/png;base64,8>"));
        assert!(out.contains("<imgx src=\"no.png\">"), "another tag is not an image");
    }

    #[test]
    fn pandoc_reads_what_it_can() {
        assert_eq!(pandoc_reader("docx"), Some("docx"));
        assert_eq!(pandoc_reader("odt"), Some("odt"));
        assert_eq!(pandoc_reader("doc"), None, "the old binary format needs textutil");
        for ext in WORD_EXTENSIONS {
            assert!(pandoc_reader(ext).is_some() || matches!(*ext, "doc" | "rtfd"), "{ext}");
        }
    }

    #[test]
    fn files_are_built_from_disk() {
        let dir = std::env::temp_dir().join(format!("ir-2pdf-test-{}-{}", std::process::id(), nonce()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let p = dir.join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        let doc = build(&write("a.csv", b"k;v\nx;1\n"), &opts()).unwrap();
        assert!(doc.html.contains("<table class=\"ir-data\">"));
        let doc = build(&write("b.py", b"print('hi')\n"), &opts()).unwrap();
        assert!(doc.html.contains("language-python"));
        // Latin-1 text is read, not refused.
        let doc = build(&write("c.txt", &[b'G', b'r', 0xf6, 0xdf, b'e']), &opts()).unwrap();
        assert!(doc.html.contains("Größe"));
        // An unknown name that is text is listed; binary is refused with a reason.
        assert!(build(&write("README", b"plain words\n"), &opts()).is_ok());
        let e = build(&write("blob.bin", &[0, 1, 2, 3]), &opts()).unwrap_err();
        assert!(e.contains("blob.bin"), "{e}");
        let doc = build(&write("p.html", b"<html><head><title>T</title></head><body>x</body></html>"), &RenderOpts { dark: true, smart: true, ..opts() }).unwrap();
        assert_eq!(doc.title.as_deref(), Some("T"));
        assert!(!doc.dark && !doc.smart, "a page keeps its own look");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
