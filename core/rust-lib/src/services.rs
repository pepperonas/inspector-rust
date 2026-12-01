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
}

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
];

pub fn by_message(message: &str) -> Option<&'static ServiceSpec> {
    SERVICES.iter().find(|s| s.message == message)
}

/// Does this service take that file? Decided by the file itself.
pub fn takes(id: &str, path: &Path) -> bool {
    match id {
        "pdf" => crate::to_pdf::kind_of(path).is_some(),
        "lyrics" => crate::lyrics_file::is_audio(path),
        _ => false,
    }
}

/// The files of a call that the service will work on, and how many were left
/// out (wrong type, not a file, over the limit).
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
    let (files, left) = accept(id, &paths, |p| p.is_file());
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
        _ => {}
    }
}

#[cfg(target_os = "macos")]
fn lyrics(app: &AppHandle, file: &Path) {
    use crate::lyrics_file as lf;
    use tauri::Manager;

    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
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
        // SAFETY: `pboard` is the pasteboard AppKit hands to a service method,
        // valid for this call; it is only read, on the main thread.
        let files = objc2::rc::autoreleasepool(|_| unsafe { files_on(pboard) });
        match spec.input {
            Input::Files(_) => run_files(app, spec.id, files),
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
            let Input::Files(types) = s.input;
            assert_eq!(strings_after(chunk, "NSSendFileTypes"), types, "{}", s.id);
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
            for key in [format!("services.desc.{}", s.id), format!("services.wants.{}", s.id)] {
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
}
