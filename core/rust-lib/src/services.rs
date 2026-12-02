//! macOS services: "IR: …" entries in the Finder's context menu and in the
//! Services menu of every app.
//!
//! [`SERVICES`] is the one list. The `NSServices` block in
//! `macos/src-tauri/Info.plist`, the German menu titles in
//! `macos/src-tauri/resources/de.lproj/ServicesMenu.strings` and the list in
//! Settings are checked against it by tests.
//!
//! What a service receives comes from another program's pasteboard, so every
//! action checks the files itself — the type filter of the menu is only what
//! macOS shows, not a guarantee.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::AppHandle;

use crate::i18n::{t, tf};
use crate::status_toast::StatusToast;

/// The name the app registers its services under (`NSPortName`).
pub const PORT_NAME: &str = "InspectorRust";
/// Files handled per call; more are ignored (and said so).
pub const MAX_FILES: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Files of these uniform types (`NSSendFileTypes`).
    Files(&'static [&'static str]),
    /// Folders (`NSSendFileTypes` = `public.folder`).
    Folders,
    /// Text selected in any app (`NSSendTypes`).
    Text,
}

/// The pasteboard type of a folder and of plain text in the plist.
#[cfg(test)]
pub const FOLDER_TYPE: &str = "public.folder";
#[cfg(test)]
pub const TEXT_TYPE: &str = "NSStringPboardType";
/// Selected text handled per call; longer text is cut.
pub const MAX_TEXT_CHARS: usize = 100_000;
/// Text that goes into the search field (translate, QR code).
pub const MAX_QUERY_CHARS: usize = 4_000;

#[derive(Debug, Clone, Copy)]
pub struct ServiceSpec {
    pub id: &'static str,
    /// `NSMessage`: the provider method is `<message>:userData:error:`.
    pub message: &'static str,
    /// Menu title (English, the key of `ServicesMenu.strings`).
    pub title_en: &'static str,
    pub title_de: &'static str,
    pub input: Input,
}

pub const SERVICES: &[ServiceSpec] = &[
    ServiceSpec {
        id: "pdf",
        message: "irPdf",
        title_en: "IR: Create PDF",
        title_de: "IR: PDF erzeugen",
        input: Input::Files(&[
            "public.text",
            "org.openxmlformats.wordprocessingml.document",
            "com.microsoft.word.doc",
            "org.openxmlformats.spreadsheetml.sheet",
            "com.microsoft.excel.xls",
            "org.oasis-open.opendocument.spreadsheet",
        ]),
    },
    ServiceSpec {
        id: "lyrics",
        message: "irLyrics",
        title_en: "IR: Get Lyrics",
        title_de: "IR: Lyrics holen",
        input: Input::Files(&["public.audio"]),
    },
    ServiceSpec {
        id: "transcribe",
        message: "irTranscribe",
        title_en: "IR: Transcribe",
        title_de: "IR: Transkribieren",
        input: Input::Files(&["public.audio", "public.movie"]),
    },
    ServiceSpec {
        id: "song",
        message: "irSong",
        title_en: "IR: Identify Song",
        title_de: "IR: Song erkennen",
        input: Input::Files(&["public.audio", "public.movie"]),
    },
    ServiceSpec {
        id: "audioswap",
        message: "irAudioSwap",
        title_en: "IR: Replace Audio",
        title_de: "IR: Ton ersetzen",
        input: Input::Files(&["public.movie"]),
    },
    ServiceSpec {
        id: "trim",
        message: "irTrim",
        title_en: "IR: Trim",
        title_de: "IR: Schneiden",
        input: Input::Files(&["public.audio", "public.movie"]),
    },
    ServiceSpec {
        id: "optimize",
        message: "irOptimize",
        title_en: "IR: Optimise Image",
        title_de: "IR: Bild optimieren",
        input: Input::Files(&["public.png", "public.jpeg"]),
    },
    ServiceSpec {
        id: "png",
        message: "irPng",
        title_en: "IR: Convert to PNG",
        title_de: "IR: In PNG umwandeln",
        input: Input::Files(&[
            "org.webmproject.webp",
            "public.svg-image",
            "public.jpeg",
            "com.compuserve.gif",
            "com.microsoft.bmp",
        ]),
    },
    ServiceSpec {
        id: "half",
        message: "irHalf",
        title_en: "IR: Halve Image",
        title_de: "IR: Bild halbieren",
        input: Input::Files(&["public.image"]),
    },
    ServiceSpec {
        id: "cutout",
        message: "irCutout",
        title_en: "IR: Cut Out Subject",
        title_de: "IR: Freistellen",
        input: Input::Files(&["public.image"]),
    },
    ServiceSpec {
        id: "ocr",
        message: "irOcr",
        title_en: "IR: Recognise Text",
        title_de: "IR: Text erkennen",
        input: Input::Files(&["public.image"]),
    },
    ServiceSpec {
        id: "editor",
        message: "irEdit",
        title_en: "IR: Open in Editor",
        title_de: "IR: Im Editor öffnen",
        input: Input::Files(&["public.image"]),
    },
    ServiceSpec {
        id: "loc",
        message: "irLoc",
        title_en: "IR: Count Lines of Code",
        title_de: "IR: Codezeilen zählen",
        input: Input::Folders,
    },
    ServiceSpec {
        id: "disk",
        message: "irDisk",
        title_en: "IR: Disk Usage",
        title_de: "IR: Speicherbelegung",
        input: Input::Folders,
    },
    ServiceSpec {
        id: "repo",
        message: "irRepo",
        title_en: "IR: Repository Statistics",
        title_de: "IR: Repo-Statistik",
        input: Input::Folders,
    },
    ServiceSpec {
        id: "terminal",
        message: "irTerminal",
        title_en: "IR: Terminal Here",
        title_de: "IR: Terminal hier",
        input: Input::Folders,
    },
    ServiceSpec {
        id: "translate",
        message: "irTranslate",
        title_en: "IR: Translate",
        title_de: "IR: Übersetzen",
        input: Input::Text,
    },
    ServiceSpec {
        id: "qr",
        message: "irQr",
        title_en: "IR: QR Code",
        title_de: "IR: QR-Code",
        input: Input::Text,
    },
    ServiceSpec {
        id: "snippet",
        message: "irSnippet",
        title_en: "IR: Save as Snippet",
        title_de: "IR: Als Snippet speichern",
        input: Input::Text,
    },
    ServiceSpec {
        id: "note",
        message: "irNote",
        title_en: "IR: Save as Note",
        title_de: "IR: Als Notiz speichern",
        input: Input::Text,
    },
];

pub fn by_id(id: &str) -> Option<&'static ServiceSpec> {
    SERVICES.iter().find(|s| s.id == id)
}

pub fn by_message(message: &str) -> Option<&'static ServiceSpec> {
    SERVICES.iter().find(|s| s.message == message)
}

/// Does this service take that file? Decided by the file itself.
pub fn takes(id: &str, path: &Path) -> bool {
    match id {
        "pdf" => crate::to_pdf::kind_of(path).is_some(),
        "lyrics" => crate::lyrics_file::is_audio(path),
        "transcribe" => crate::transcribe::supported(path),
        "song" | "trim" => crate::lyrics_file::is_audio(path) || crate::audio_swap::is_video_path(path),
        "audioswap" => crate::audio_swap::is_video_path(path),
        "optimize" => has_ext(path, &["png", "jpg", "jpeg"]),
        "png" => crate::image_ops::is_convertible_to_png(path),
        "half" | "cutout" | "ocr" | "editor" => has_ext(path, IMAGE_EXTS),
        // Folder services take any folder (that it is one is checked apart).
        "loc" | "disk" | "repo" | "terminal" => true,
        _ => false,
    }
}

/// Picture formats the image services read.
const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];

fn has_ext(path: &Path, exts: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Services that open a window work on one file: the first.
pub fn single_file(id: &str) -> bool {
    matches!(id, "audioswap" | "trim" | "editor" | "loc" | "disk" | "repo" | "terminal")
}

/// Half of a picture's size, never below one pixel.
pub fn half_size(width: u32, height: u32) -> (u32, u32) {
    ((width / 2).max(1), (height / 2).max(1))
}

/// The files of a call that the service will work on, and how many were left
/// out (wrong type, not a file, over the limit).
///
/// `is_file` answers "is this the kind of thing the service works on": a
/// file, or a folder for the folder services.
pub fn accept(id: &str, paths: &[PathBuf], is_file: impl Fn(&Path) -> bool) -> (Vec<PathBuf>, usize) {
    let mut seen = std::collections::HashSet::new();
    let good: Vec<PathBuf> = paths
        .iter()
        .filter(|p| p.is_absolute() && is_file(p) && takes(id, p) && seen.insert((*p).clone()))
        .cloned()
        .collect();
    let taken: Vec<PathBuf> = good.into_iter().take(MAX_FILES).collect();
    let left = paths.len() - taken.len();
    (taken, left)
}

/// One row of the list in Settings.
#[derive(Debug, Clone, Serialize)]
pub struct ServiceView {
    pub id: String,
    pub title: String,
    pub description: String,
}

pub fn views() -> Vec<ServiceView> {
    let german = crate::i18n::current().code() == "de";
    SERVICES
        .iter()
        .map(|s| ServiceView {
            id: s.id.into(),
            title: if german { s.title_de } else { s.title_en }.into(),
            description: t(&format!("services.desc.{}", s.id)),
        })
        .collect()
}

fn toast(app: &AppHandle, kind: &str, on: bool, title: String, subtitle: String) {
    crate::status_toast::announce_keeping_popup(app, StatusToast { kind: kind.into(), on, title, subtitle });
}

/// Run a service on files. Returns at once; the work happens on a worker.
pub fn run_files(app: &AppHandle, id: &'static str, paths: Vec<PathBuf>) {
    let folders = by_id(id).is_some_and(|s| s.input == Input::Folders);
    let (mut files, left) = accept(id, &paths, |p| if folders { p.is_dir() } else { p.is_file() });
    if single_file(id) {
        files.truncate(1);
    }
    tracing::info!("service {id}: {} file(s), {left} left out", files.len());
    if files.is_empty() {
        toast(app, "file", false, t("services.nothing"), t(&format!("services.wants.{id}")));
        return;
    }
    let app = app.clone();
    match id {
        "pdf" => {
            let opts = crate::commands::md2pdf_opts(&app, false, false, None);
            crate::commands::md2pdf_convert(app, files, opts);
        }
        "lyrics" => {
            std::thread::spawn(move || {
                for file in files {
                    lyrics(&app, &file);
                }
            });
        }
        _ => {
            std::thread::spawn(move || act(&app, id, files));
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn title_of(id: &str) -> String {
    let german = crate::i18n::current().code() == "de";
    SERVICES.iter().find(|s| s.id == id).map(|s| if german { s.title_de } else { s.title_en }).unwrap_or(id).trim_start_matches("IR: ").to_string()
}

/// "3 done" / "2 done, 1 failed".
fn outcome(ok: usize, failed: usize) -> String {
    if failed == 0 {
        tf("services.done", &[("n", &ok.to_string())])
    } else {
        tf("services.done_failed", &[("n", &ok.to_string()), ("failed", &failed.to_string())])
    }
}

/// The services of stage 2, on a worker thread.
fn act(app: &AppHandle, id: &'static str, files: Vec<PathBuf>) {
    let per_file = |work: &dyn Fn(&Path) -> Result<(), String>| {
        let mut failed = 0;
        for f in &files {
            if let Err(e) = work(f) {
                tracing::warn!("service {id}: {} failed: {e}", f.display());
                failed += 1;
            }
        }
        let ok = files.len() - failed;
        toast(app, "file", ok > 0, title_of(id), outcome(ok, failed));
    };
    match id {
        "transcribe" => {
            if crate::commands::transcription_busy() {
                toast(app, "file", false, title_of(id), t("services.transcribe.busy"));
                return;
            }
            let model = crate::commands::transcription_model(app);
            let n = files.len();
            match crate::transcribe::start(app.clone(), files, None, model) {
                Ok(_) => toast(app, "transcribe", true, title_of(id), tf("services.transcribe.started", &[("n", &n.to_string())])),
                Err(e) => toast(app, "file", false, title_of(id), e),
            }
        }
        "song" => {
            for f in &files {
                song(app, f);
            }
        }
        "audioswap" => {
            let Some(file) = files.into_iter().next() else { return };
            let app2 = app.clone();
            let _ = app.run_on_main_thread(move || {
                use tauri::Manager;
                if let Some(state) = app2.try_state::<crate::commands::AudioSwapState>() {
                    *state.video.lock() = Some(file);
                }
                if let Err(e) = crate::commands::build_audio_swap_overlay(&app2) {
                    tracing::warn!("service audioswap: {e}");
                }
            });
        }
        "trim" => {
            let Some(file) = files.into_iter().next() else { return };
            let app2 = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Err(e) = crate::commands::trim_open_with(app2, file.to_string_lossy().into_owned()) {
                    tracing::warn!("service trim: {e}");
                }
            });
        }
        "editor" => {
            let Some(file) = files.into_iter().next() else { return };
            let opened = tauri::async_runtime::block_on(crate::editor_project::editor_open_file(app.clone(), file.to_string_lossy().into_owned()));
            if let Err(e) = opened {
                toast(app, "file", false, title_of(id), e);
            }
        }
        "optimize" => per_file(&|f| crate::image_ops::optimize_file_to_neighbor(f).map(|_| ()).map_err(|e| e.to_string())),
        "png" => per_file(&|f| crate::image_ops::convert_file_to_png_neighbor(f).map(|_| ()).map_err(|e| e.to_string())),
        "half" => per_file(&|f| {
            let info = crate::image_ops::probe_image(f);
            let (Some(w), Some(h)) = (info.width, info.height) else {
                return Err("size unreadable".into());
            };
            let (w, h) = half_size(w, h);
            crate::image_ops::resize_file_to_neighbor(f, w, h).map(|_| ()).map_err(|e| e.to_string())
        }),
        "cutout" => per_file(&|f| crate::commands::cut_out_image_file_blocking(f.to_string_lossy().into_owned()).map(|_| ())),
        "loc" | "disk" | "repo" => {
            let Some(dir) = files.into_iter().next() else { return };
            open_command(app, Handoff { query: format!("{id} {}", dir.display()), run: true, ..Handoff::default() });
        }
        "terminal" => {
            let Some(dir) = files.into_iter().next() else { return };
            #[cfg(target_os = "macos")]
            if let Err(e) = crate::finder_selection::open_terminal_at(dir) {
                toast(app, "file", false, title_of(id), e);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = dir;
        }
        "ocr" => {
            let mut texts = Vec::new();
            let mut failed = 0;
            for f in &files {
                match read_text(f) {
                    Ok(t) if !t.trim().is_empty() => texts.push(t.trim().to_string()),
                    Ok(_) => {}
                    Err(e) => {
                        tracing::warn!("service ocr: {} failed: {e}", f.display());
                        failed += 1;
                    }
                }
            }
            let text = texts.join("\n\n");
            if text.is_empty() {
                let why = if failed > 0 { outcome(0, failed) } else { t("services.ocr.none") };
                toast(app, "file", false, title_of(id), why);
                return;
            }
            let chars = text.chars().count();
            let _ = crate::commands::commit_transformed_text(app.clone(), text, None, None);
            toast(app, "copy", true, title_of(id), tf("services.ocr.copied", &[("n", &chars.to_string())]));
        }
        _ => {}
    }
}

/// What a service hands to the popup: a command for the search field, or
/// text for a new snippet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Handoff {
    /// Goes into the search field.
    pub query: String,
    /// Run it (as Enter would) instead of only showing it.
    pub run: bool,
    /// Body of a new snippet: opens the Snippets tab with the editor.
    pub snippet: Option<String>,
}

static HANDOFF: parking_lot::Mutex<Option<Handoff>> = parking_lot::Mutex::new(None);

/// The waiting handoff, once (the popup asks when it is told and when it starts).
pub fn take_handoff() -> Option<Handoff> {
    HANDOFF.lock().take()
}

/// Show the popup and give it this handoff.
fn open_command(app: &AppHandle, handoff: Handoff) {
    use tauri::Emitter;
    *HANDOFF.lock() = Some(handoff);
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Err(e) = crate::hotkey::show_popup(&app2) {
            tracing::warn!("service: popup not shown: {e:#}");
        }
        let _ = app2.emit("service-handoff", ());
    });
}

/// Selected text as it goes into the search field: one line (line breaks
/// become the marker the field shows for them, or spaces), cut to a length
/// the field can hold.
pub fn query_text(text: &str, keep_breaks: bool) -> String {
    let lines: Vec<&str> = text.trim().lines().map(str::trim_end).collect();
    let joined = lines.join(if keep_breaks { "↵" } else { " " });
    joined.chars().take(MAX_QUERY_CHARS).collect()
}

/// A note's title: the first line that says something, shortened.
pub fn note_title(text: &str) -> String {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    let mut title: String = first.chars().take(60).collect();
    if first.chars().count() > 60 {
        title.push('…');
    }
    title
}

/// Run a service on selected text.
pub fn run_text(app: &AppHandle, id: &'static str, text: String) {
    let text: String = text.chars().take(MAX_TEXT_CHARS).collect();
    tracing::info!("service {id}: {} character(s)", text.chars().count());
    if text.trim().is_empty() {
        toast(app, "file", false, t("services.nothing"), t("services.wants.text"));
        return;
    }
    match id {
        "translate" => open_command(app, Handoff { query: format!("tr {}", query_text(&text, true)), ..Handoff::default() }),
        "qr" => open_command(app, Handoff { query: format!("qr {}", query_text(&text, false)), ..Handoff::default() }),
        "snippet" => open_command(app, Handoff { snippet: Some(text.trim().to_string()), ..Handoff::default() }),
        "note" => {
            use tauri::Manager;
            let Some(db) = app.try_state::<crate::db::DbHandle>() else { return };
            match crate::notes::create_text(&db, &note_title(&text), text.trim(), "") {
                Ok(_) => {
                    toast(app, "copy", true, title_of(id), note_title(&text));
                }
                Err(e) => toast(app, "file", false, title_of(id), e.to_string()),
            }
        }
        _ => {}
    }
}

/// The text in a picture file.
fn read_text(file: &Path) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    // The recogniser takes PNG.
    let png = if bytes.starts_with(b"\x89PNG") {
        bytes
    } else {
        let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        out.into_inner()
    };
    crate::ocr::recognize(&png).map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn song(app: &AppHandle, file: &Path) {
    use tauri::Manager;
    let name = file_name(file);
    toast(app, "shazam", true, t("services.lyrics.listening"), name.clone());
    let found = crate::lyrics_file::decode(file)
        .and_then(|samples| crate::shazam::recognize(&samples[crate::lyrics_file::excerpt(samples.len())]));
    match found {
        Ok(Some(m)) => {
            if let Some(db) = app.try_state::<crate::db::DbHandle>() {
                let _ = crate::shazam::history_insert(&db, &m);
            }
            toast(app, "shazam", true, m.title.clone(), m.artist.clone());
        }
        Ok(None) => toast(app, "shazam", false, t("services.song.none"), name),
        Err(e) => {
            tracing::warn!("service song: {name}: {e}");
            toast(app, "shazam", false, t("services.song.none"), name);
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn song(_app: &AppHandle, _file: &Path) {}

#[cfg(target_os = "macos")]
fn lyrics(app: &AppHandle, file: &Path) {
    use crate::lyrics_file as lf;
    use tauri::Manager;

    let name = file_name(file);
    let tags = lf::read_tags(file);
    let app_r = app.clone();
    let found = lf::find(
        &tags,
        |artist, title| crate::shazam::fetch_lyrics(artist, title).ok().flatten(),
        || {
            toast(&app_r, "shazam", true, t("services.lyrics.listening"), name.clone());
            let samples = lf::decode(file).map_err(|e| tracing::warn!("service lyrics: decode failed: {e}")).ok()?;
            let m = crate::shazam::recognize(&samples[lf::excerpt(samples.len())])
                .map_err(|e| tracing::warn!("service lyrics: recognition failed: {e}"))
                .ok()??;
            if let Some(db) = app_r.try_state::<crate::db::DbHandle>() {
                let _ = crate::shazam::history_insert(&db, &m);
            }
            Some((m.title, m.artist))
        },
    );
    match found {
        Ok(l) => {
            let text = crate::shazam::lyrics_clip_text(&l.title, &l.artist, &l.text);
            let out = lf::lyrics_path(file, |p| p.exists());
            let saved = write_new(&out, &text);
            let _ = crate::commands::commit_transformed_text(app.clone(), text, None, None);
            let label = match (l.title.is_empty(), l.artist.is_empty()) {
                (false, false) => format!("{} – {}", l.title, l.artist),
                (false, true) => l.title.clone(),
                _ => name.clone(),
            };
            let sub = match saved {
                Ok(()) => tf("services.lyrics.saved", &[("file", &out.file_name().unwrap_or_default().to_string_lossy())]),
                Err(e) => {
                    tracing::warn!("service lyrics: {} not written: {e}", out.display());
                    t("services.lyrics.copied_only")
                }
            };
            tracing::info!("service lyrics: found ({:?}) for {name}", l.source);
            toast(app, "shazam", true, label, sub);
        }
        Err(nf) => {
            let who = if nf.title.is_empty() { name } else { format!("{} – {}", nf.title, nf.artist).trim_end_matches(" – ").to_string() };
            toast(app, "shazam", false, t("services.lyrics.none"), tf("services.lyrics.none_hint", &[("song", &who)]));
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn lyrics(_app: &AppHandle, _file: &Path) {}

/// Write a file that must not exist yet.
fn write_new(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(text.as_bytes())?;
    f.write_all(b"\n")
}

/// Ask macOS to read the services of every app again.
#[cfg(target_os = "macos")]
pub fn refresh() {
    let _ = std::process::Command::new("/System/Library/CoreServices/pbs").arg("-update").status();
}

#[cfg(target_os = "macos")]
pub mod macos {
    use super::*;
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
    use std::ffi::{CStr, CString};
    use std::sync::OnceLock;

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {
        fn NSRegisterServicesProvider(provider: *mut AnyObject, name: *mut AnyObject);
        fn NSUpdateDynamicServices();
    }

    static APP: OnceLock<AppHandle> = OnceLock::new();

    unsafe fn nsstring(s: &str) -> *mut AnyObject {
        let c = CString::new(s.replace('\0', "")).unwrap_or_default();
        msg_send![objc2::class!(NSString), stringWithUTF8String: c.as_ptr()]
    }

    unsafe fn text(s: *mut AnyObject) -> Option<String> {
        if s.is_null() {
            return None;
        }
        let c: *const std::ffi::c_char = msg_send![s, UTF8String];
        (!c.is_null()).then(|| CStr::from_ptr(c).to_string_lossy().into_owned())
    }

    /// The file paths on a service call's pasteboard.
    unsafe fn files_on(pboard: *mut AnyObject) -> Vec<PathBuf> {
        let mut out = Vec::new();
        if pboard.is_null() {
            return out;
        }
        let items: *mut AnyObject = msg_send![pboard, pasteboardItems];
        if items.is_null() {
            return out;
        }
        let count: usize = msg_send![items, count];
        let kind = nsstring("public.file-url");
        for i in 0..count {
            let item: *mut AnyObject = msg_send![items, objectAtIndex: i];
            let s: *mut AnyObject = msg_send![item, stringForType: kind];
            if s.is_null() {
                continue;
            }
            let url: *mut AnyObject = msg_send![objc2::class!(NSURL), URLWithString: s];
            if url.is_null() {
                continue;
            }
            let path: *mut AnyObject = msg_send![url, path];
            if let Some(p) = text(path) {
                out.push(PathBuf::from(p));
            }
        }
        out
    }

    /// The plain text on a service call's pasteboard.
    unsafe fn text_on(pboard: *mut AnyObject) -> Option<String> {
        if pboard.is_null() {
            return None;
        }
        let s: *mut AnyObject = msg_send![pboard, stringForType: nsstring("public.utf8-plain-text")];
        text(s)
    }

    /// Every service method: which one was called is in the selector.
    extern "C-unwind" fn handle(
        _this: &AnyObject,
        cmd: Sel,
        pboard: *mut AnyObject,
        _user_data: *mut AnyObject,
        _error: *mut *mut AnyObject,
    ) {
        let name = cmd.name().to_string_lossy();
        let message = name.split(':').next().unwrap_or_default();
        let (Some(spec), Some(app)) = (by_message(message), APP.get()) else {
            return;
        };
        // SAFETY (both reads below): `pboard` is the pasteboard AppKit hands
        // to a service method, valid for this call; it is only read, on the
        // main thread.
        match spec.input {
            Input::Files(_) | Input::Folders => {
                let files = objc2::rc::autoreleasepool(|_| unsafe { files_on(pboard) });
                run_files(app, spec.id, files);
            }
            Input::Text => {
                let text = objc2::rc::autoreleasepool(|_| unsafe { text_on(pboard) });
                run_text(app, spec.id, text.unwrap_or_default());
            }
        }
    }

    fn provider_class() -> &'static AnyClass {
        static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
        CLASS.get_or_init(|| {
            let mut b = ClassBuilder::new(c"IRServicesProvider", objc2::class!(NSObject)).expect("IRServicesProvider registered twice");
            for s in SERVICES {
                let sel = CString::new(format!("{}:userData:error:", s.message)).expect("selector");
                // SAFETY: the signature is the one AppKit calls service
                // methods with: (NSPasteboard *, NSString *, NSString **).
                unsafe {
                    b.add_method(Sel::register(&sel), handle as extern "C-unwind" fn(_, _, _, _, _));
                }
            }
            b.register()
        })
    }

    /// Register the provider. Call once, on the main thread.
    pub fn register(app: &AppHandle) {
        if APP.set(app.clone()).is_err() {
            return;
        }
        // SAFETY: plain AppKit calls on the main thread; the provider lives
        // for the whole run (never released).
        unsafe {
            let provider: *mut AnyObject = msg_send![provider_class(), new];
            NSRegisterServicesProvider(provider, nsstring(PORT_NAME));
            NSUpdateDynamicServices();
        }
        tracing::info!("services: {} registered as {PORT_NAME}", SERVICES.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLIST: &str = include_str!("../../../macos/src-tauri/Info.plist");
    const DE: &str = include_str!("../../../macos/src-tauri/resources/de.lproj/ServicesMenu.strings");
    const EN: &str = include_str!("../../../macos/src-tauri/resources/en.lproj/ServicesMenu.strings");

    /// The `<dict>` of each service in the plist, in order.
    fn plist_services() -> Vec<&'static str> {
        let block = PLIST.split("<key>NSServices</key>").nth(1).expect("NSServices in Info.plist");
        block.split("<key>NSMessage</key>").skip(1).collect()
    }

    fn strings_after<'a>(chunk: &'a str, key: &str) -> Vec<&'a str> {
        let Some(rest) = chunk.split(&format!("<key>{key}</key>")).nth(1) else {
            return Vec::new();
        };
        let end = rest.find("</array>").or_else(|| rest.find("</dict>")).unwrap_or(rest.len());
        rest[..end].split("<string>").skip(1).filter_map(|s| s.split("</string>").next()).collect()
    }

    #[test]
    fn the_plist_declares_exactly_the_services_of_the_list() {
        let chunks = plist_services();
        assert_eq!(chunks.len(), SERVICES.len());
        for (chunk, s) in chunks.iter().zip(SERVICES) {
            assert!(chunk.trim_start().starts_with(&format!("<string>{}</string>", s.message)), "{}", s.id);
            assert!(chunk.contains(&format!("<string>{PORT_NAME}</string>")), "{}: port name", s.id);
            match s.input {
                Input::Files(types) => assert_eq!(strings_after(chunk, "NSSendFileTypes"), types, "{}", s.id),
                Input::Folders => assert_eq!(strings_after(chunk, "NSSendFileTypes"), [FOLDER_TYPE], "{}", s.id),
                Input::Text => {
                    assert_eq!(strings_after(chunk, "NSSendTypes"), [TEXT_TYPE], "{}", s.id);
                    assert!(!chunk.contains("NSSendFileTypes"), "{}: text only", s.id);
                }
            }
        }
        // Each title stands in the plist once, as the menu item.
        for s in SERVICES {
            assert_eq!(PLIST.matches(&format!("<string>{}</string>", s.title_en)).count(), 1, "{}", s.id);
        }
    }

    #[test]
    fn every_title_has_its_german_and_english_menu_entry() {
        for s in SERVICES {
            assert!(DE.contains(&format!("\"{}\" = \"{}\";", s.title_en, s.title_de)), "{}", s.id);
            assert!(EN.contains(&format!("\"{}\" = \"{}\";", s.title_en, s.title_en)), "{}", s.id);
            assert!(s.title_en.starts_with("IR: ") && s.title_de.starts_with("IR: "), "{}", s.id);
        }
        assert_eq!(DE.matches("\" = \"").count(), SERVICES.len());
        assert_eq!(EN.matches("\" = \"").count(), SERVICES.len());
    }

    #[test]
    fn ids_and_messages_are_unique_and_have_their_texts() {
        let mut ids = std::collections::HashSet::new();
        let mut messages = std::collections::HashSet::new();
        for s in SERVICES {
            assert!(ids.insert(s.id) && messages.insert(s.message), "{}", s.id);
            assert!(s.message.starts_with("ir") && s.message.chars().all(|c| c.is_ascii_alphanumeric()));
            let wants = if s.input == Input::Text { "services.wants.text".to_string() } else { format!("services.wants.{}", s.id) };
            for key in [format!("services.desc.{}", s.id), wants] {
                for lang in [crate::i18n::Lang::En, crate::i18n::Lang::De] {
                    assert_ne!(crate::i18n::t_in(lang, &key), key, "{key} missing");
                }
            }
            assert_eq!(by_message(s.message).unwrap().id, s.id);
        }
        assert!(by_message("irNope").is_none());
    }

    #[test]
    fn a_service_only_takes_files_it_can_work_on() {
        let paths: Vec<PathBuf> = ["/a/plan.md", "/a/song.mp3", "/a/gone.md", "relative.md", "/a/plan.md", "/a/photo.heic"]
            .iter()
            .map(PathBuf::from)
            .collect();
        let exists = |p: &Path| !p.ends_with("gone.md");
        let (pdf, left) = accept("pdf", &paths, exists);
        assert_eq!(pdf, vec![PathBuf::from("/a/plan.md")], "no audio, no missing file, no relative path, no duplicate");
        assert_eq!(left, 5);
        let (lyr, _) = accept("lyrics", &paths, exists);
        assert_eq!(lyr, vec![PathBuf::from("/a/song.mp3")]);
        assert!(accept("unknown", &paths, exists).0.is_empty());
    }

    #[test]
    fn each_service_takes_its_own_kind_of_file() {
        let take = |id: &str, name: &str| takes(id, Path::new(name));
        assert!(take("transcribe", "/a/talk.mp4") && take("transcribe", "/a/talk.m4a") && !take("transcribe", "/a/x.png"));
        assert!(take("song", "/a/s.mp3") && take("song", "/a/clip.mov") && !take("song", "/a/x.txt"));
        assert!(take("audioswap", "/a/clip.MP4") && !take("audioswap", "/a/s.mp3"));
        assert!(take("trim", "/a/s.wav") && take("trim", "/a/clip.mkv") && !take("trim", "/a/x.pdf"));
        assert!(take("optimize", "/a/p.PNG") && take("optimize", "/a/p.jpeg") && !take("optimize", "/a/p.webp"));
        assert!(take("png", "/a/p.webp") && take("png", "/a/icon.SVG") && take("png", "/a/p.jpg") && !take("png", "/a/p.png") && !take("png", "/a/doc.pdf"));
        for id in ["half", "cutout", "ocr", "editor"] {
            assert!(take(id, "/a/p.webp") && take(id, "/a/p.jpg"), "{id}");
            assert!(!take(id, "/a/p.heic") && !take(id, "/a/p.pdf") && !take(id, "/a/p"), "{id}");
        }
        // Every service in the list has a rule (none falls through to "nothing").
        for s in SERVICES.iter().filter(|s| matches!(s.input, Input::Files(_))) {
            let samples = ["/a/x.md", "/a/x.mp3", "/a/x.mp4", "/a/x.png", "/a/x.webp", "/a/x.svg"];
            assert!(samples.iter().any(|f| take(s.id, f)), "{} takes no file at all", s.id);
        }
    }

    #[test]
    fn window_services_work_on_one_file_and_half_never_reaches_zero() {
        assert!(single_file("trim") && single_file("audioswap") && single_file("editor"));
        assert!(!single_file("pdf") && !single_file("ocr") && !single_file("optimize"));
        assert_eq!(half_size(800, 601), (400, 300));
        assert_eq!(half_size(1, 1), (1, 1));
        assert_eq!(half_size(3, 1), (1, 1));
    }

    #[test]
    fn folder_services_take_folders_and_only_one() {
        let paths = vec![PathBuf::from("/code/app"), PathBuf::from("/code/notes.md")];
        let is_dir = |p: &Path| p.ends_with("app");
        for id in ["loc", "disk", "repo", "terminal"] {
            assert_eq!(by_id(id).unwrap().input, Input::Folders, "{id}");
            assert_eq!(accept(id, &paths, is_dir).0, vec![PathBuf::from("/code/app")], "{id}");
            assert!(single_file(id), "{id}");
        }
    }

    #[test]
    fn selected_text_becomes_one_line_for_the_search_field() {
        assert_eq!(query_text("  Hallo\n\nWelt  \n", true), "Hallo↵↵Welt");
        assert_eq!(query_text("https://a.example\nzwei", false), "https://a.example zwei");
        let long = "x".repeat(MAX_QUERY_CHARS + 50);
        assert_eq!(query_text(&long, false).chars().count(), MAX_QUERY_CHARS);
        // Cut on characters, not bytes.
        assert_eq!(query_text(&"ä".repeat(MAX_QUERY_CHARS + 1), true).chars().count(), MAX_QUERY_CHARS);
    }

    #[test]
    fn a_note_is_titled_by_its_first_line() {
        assert_eq!(note_title("\n  Einkauf  \nMilch"), "Einkauf");
        assert_eq!(note_title(&"a".repeat(80)), format!("{}…", "a".repeat(60)));
        assert_eq!(note_title("   "), "");
    }

    #[test]
    fn a_handoff_is_taken_once() {
        *HANDOFF.lock() = Some(Handoff { query: "loc /x".into(), run: true, snippet: None });
        assert_eq!(take_handoff().unwrap().query, "loc /x");
        assert!(take_handoff().is_none());
    }

    #[test]
    fn one_call_handles_at_most_fifty_files() {
        let paths: Vec<PathBuf> = (0..70).map(|i| PathBuf::from(format!("/a/{i}.md"))).collect();
        let (taken, left) = accept("pdf", &paths, |_| true);
        assert_eq!((taken.len(), left), (MAX_FILES, 20));
    }

    #[test]
    fn a_lyrics_file_is_never_written_over_another() {
        let dir = std::env::temp_dir().join(format!("ir-services-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.lyrics.txt");
        let _ = std::fs::remove_file(&f);
        write_new(&f, "one").unwrap();
        assert!(write_new(&f, "two").is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn png_service_filters_supported_files_and_supports_batch_mode() {
        let spec = by_id("png").expect("png service registered");
        assert_eq!(spec.message, "irPng");
        assert_eq!(spec.title_en, "IR: Convert to PNG");
        assert_eq!(spec.title_de, "IR: In PNG umwandeln");
        assert!(!single_file("png"), "png service converts multiple files in one call");

        let paths: Vec<PathBuf> = [
            "/a/hero.webp",
            "/a/logo.svg",
            "/a/photo.JPG",
            "/a/already.png",
            "/a/doc.pdf",
            "relative.webp",
            "/a/hero.webp",
            "/a/missing.svg",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        let (taken, left) = accept("png", &paths, |p| !p.ends_with("missing.svg"));
        assert_eq!(
            taken,
            vec![
                PathBuf::from("/a/hero.webp"),
                PathBuf::from("/a/logo.svg"),
                PathBuf::from("/a/photo.JPG"),
            ]
        );
        assert_eq!(left, 5);
    }
}
