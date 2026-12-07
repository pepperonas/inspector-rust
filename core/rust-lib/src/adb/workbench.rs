//! The "Android-Werkbank" window (v0.286.0): everything that needs room or
//! runs for a while (logcat now; files, shell, settings, performance,
//! Bluetooth in later stages). Built like the record editor: on the main
//! thread, survives the popup's `app.hide()`, one window.

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::logcat::{self, LogLine, LogcatState, LogcatStatus};

pub const LABEL: &str = "android-workbench";
/// Sent to an open window to switch its tab.
pub const EVENT_TAB: &str = "adb-workbench-tab";
/// Tabs the window knows (the frontend keeps the same list).
pub const TABS: [&str; 1] = ["logcat"];

#[cfg(target_os = "macos")]
fn keep_on_app_hide(win: &tauri::WebviewWindow) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    if let Ok(ns) = win.ns_window() {
        let w = ns as *mut AnyObject;
        if !w.is_null() {
            // SAFETY: `w` is this window's live NSWindow; we are on the main thread.
            unsafe {
                let _: () = msg_send![w, setCanHide: false];
            }
        }
    }
}

/// Builds or re-shows the window on the main thread; `tab` is switched to.
pub fn show(app: &AppHandle, tab: &str) {
    let tab = if TABS.contains(&tab) { tab.to_string() } else { TABS[0].to_string() };
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(LABEL) {
            let _ = w.show();
            let _ = w.set_focus();
            let _ = w.emit(EVENT_TAB, tab);
            return;
        }
        let url = tauri::WebviewUrl::App(format!("index.html#{tab}").into());
        let built = tauri::WebviewWindowBuilder::new(&handle, LABEL, url)
            .title(crate::i18n::t("adb.wb.window_title"))
            .inner_size(1100.0, 720.0)
            .min_inner_size(720.0, 460.0)
            .resizable(true)
            .decorations(true)
            .visible(true)
            .focused(true)
            .center()
            .build();
        match built {
            Ok(win) => {
                #[cfg(target_os = "macos")]
                keep_on_app_hide(&win);
                let app = handle.clone();
                win.on_window_event(move |ev| {
                    if matches!(ev, tauri::WindowEvent::Destroyed) {
                        // A closed window takes its streams along.
                        if let Some(s) = app.try_state::<LogcatState>() {
                            s.stop();
                        }
                    }
                });
            }
            Err(e) => tracing::warn!("android workbench window: {e}"),
        }
    });
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| format!("adb task: {e}"))?
}

/// Open the window (from the popup: close the popup first, as the record
/// editor does, so the window keeps focus).
#[tauri::command]
pub async fn adb_open_workbench(app: AppHandle, tab: String, from_popup: bool) -> Result<(), String> {
    blocking(move || {
        if from_popup {
            crate::hotkey::hide_popup(&app);
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        show(&app, &tab);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn adb_logcat_start(
    app: AppHandle,
    state: State<'_, LogcatState>,
    serial: String,
    buffers: Vec<String>,
) -> Result<u64, String> {
    state.start(&app, &serial, &buffers)
}

#[tauri::command]
pub fn adb_logcat_stop(state: State<'_, LogcatState>) {
    state.stop();
}

#[tauri::command]
pub fn adb_logcat_status(state: State<'_, LogcatState>) -> LogcatStatus {
    state.status()
}

#[tauri::command]
pub async fn adb_logcat_clear(app: AppHandle, serial: String) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<LogcatState>();
        logcat::clear_device(&state, &serial)
    })
    .await
}

#[tauri::command]
pub async fn adb_logcat_pids(serial: String, package: String) -> Result<Vec<u32>, String> {
    blocking(move || logcat::pids_of(&serial, &package)).await
}

#[derive(Serialize)]
pub struct Saved {
    pub path: String,
}

/// Pure: lines → the text of a `.log` file (threadtime layout).
pub fn lines_text(lines: &[LogLine]) -> String {
    let mut s = String::new();
    for l in lines {
        if l.level == '-' {
            s.push_str(&l.msg);
        } else {
            s.push_str(&format!("{} {:>5} {:>5} {} {}: {}", l.time, l.pid, l.tid, l.level, l.tag, l.msg));
        }
        s.push('\n');
    }
    s
}

/// Write the given (filtered) lines to ~/Downloads and show the file.
#[tauri::command]
pub async fn adb_logcat_save(lines: Vec<LogLine>) -> Result<Saved, String> {
    blocking(move || {
        let dir = dirs::download_dir().ok_or("no Downloads dir")?;
        let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let path: PathBuf = super::apps::free_path(&dir, &format!("logcat-{ts}"), Some("log"));
        std::fs::write(&path, lines_text(&lines)).map_err(|e| e.to_string())?;
        crate::commands::reveal_in_file_manager(&path);
        Ok(Saved { path: path.to_string_lossy().into_owned() })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_text_keeps_the_threadtime_layout() {
        let l = logcat::parse_line("12-07 19:49:19.021  2427  2427 I cnss-daemon: hello", 0).unwrap();
        let odd = logcat::parse_line("\tat Foo.bar(Foo.java:1)", 1).unwrap();
        let t = lines_text(&[l, odd]);
        assert_eq!(t, "12-07 19:49:19.021  2427  2427 I cnss-daemon: hello\n\tat Foo.bar(Foo.java:1)\n");
        // Round trip: the saved line parses back to the same fields.
        let back = logcat::parse_line(t.lines().next().unwrap(), 0).unwrap();
        assert_eq!((back.tag.as_str(), back.msg.as_str(), back.pid), ("cnss-daemon", "hello", 2427));
    }
}
