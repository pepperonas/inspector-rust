//! `inspector-rust-core` — shared, OS-independent app logic for Inspector Rust.

mod adb;
mod alarm;
mod ambient_light;
mod app_launcher;
mod display_wake;
pub mod i18n;
mod audio;
mod audio_swap;
mod ai_tasks;
mod auto_backup;
mod auto_expand;
mod automation;
mod backup;
mod beat;
mod bench;
mod bench_export;
mod bluetooth;
mod bluetooth_capture;
mod boom;
mod brightness;
mod bruno;
mod bruno_export;
mod cleaner;
mod cli_dispatch;
mod clipboard_watcher;
mod color_loupe;
mod commands;
mod control;
mod crypto;
mod cursor_wrap;
mod logi;
mod cutout;
#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
mod cutout_ml;
// Intel Macs: ONNX Runtime has no x86_64-macOS binary → stub (see the file).
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
#[path = "cutout_ml_unavailable.rs"]
mod cutout_ml;
mod db;
#[cfg(target_os = "linux")]
mod desktop_shortcuts;
mod device_sync;
mod disk_usage;
mod edr;
#[cfg(target_os = "macos")]
mod esc_watch;
mod expander;
mod faker;
mod figlet;
mod finder_selection;
mod frontmost_app;
mod gestures;
mod hotkey;
mod hue;
mod image_ops;
mod input_lock;
mod ip;
mod free_space;
mod fx_rates;
mod limits_forecast;
mod iris;
mod keepalive;
mod keys;
mod cheatsheet;
mod modkeys;
mod mouse;
mod lyrics_file;
mod services;
mod loc;
mod loc_export;
mod logging;
mod mailcheck;
mod md_paginate;
mod md_to_pdf;
mod to_pdf;
mod actions;
mod transcribe;
mod transcribe_out;
mod tts;
mod music;
mod dictation;
mod dictation_overlay;
mod live_transcribe;
mod meeting;
mod meeting_ui;
mod ticker;
mod transcribe_client;
mod transcript_fix;
mod media_name;
mod media_trim;
mod meme;
mod mic_capture;
mod models;
mod nosleep;
mod nospeaker;
mod notes;
mod ocr;
#[cfg(target_os = "macos")]
mod osascript_util;
mod pagespeed;
mod pagespeed_export;
mod paste;
mod path_arg;
mod qr;
mod record;
mod recolor;
mod region_picker;
mod repo_stats;
mod repo_activity;
mod repo_url;
mod repo_clone;
mod github_api;
mod report_style;
mod screen_picker;
mod ffmpeg_util;
#[cfg(target_os = "macos")]
mod display_rects;
mod screen_recording;
mod screenshot_editor;
mod editor_project;
mod screenshot_preview;
mod sec;
mod seed;
mod settings;
mod secrets;
mod settings_sync;
mod shazam;
mod shell_alias;
mod sleep_status;
mod snippet_template;
mod snippets;
#[cfg(target_os = "macos")]
mod snitch;
mod pulse;
mod speedtest;
mod github;
mod spotify;
mod social_dl;
mod sound;
mod stats_history;
mod status_toast;
mod sync;
mod system_commands;
mod system_stats;
mod text_field;
mod timer;
mod token_usage;
mod claude_limits;
mod agent_limits;
mod retro;
mod totp_import;
mod totp_store;
mod tracking;
mod translate;
mod ui_state;
mod wakelock;
mod weather;
mod window_palette;
mod window_snap;
mod xhype;

pub use ui_state::UiState;
#[doc(hidden)]
#[cfg(target_os = "macos")]
pub use md_to_pdf::dev_main as md2pdf_dev_main;

use std::sync::atomic::Ordering;

use tauri::{
    menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder, PredefinedMenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, WindowEvent, Wry,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::clipboard_watcher::WatcherState;

pub fn run(context: tauri::Context<Wry>) {
    if cli_dispatch::exit_if_help_requested() {
        return;
    }

    // Persistent logging: stderr + a daily-rolling file in the data dir, plus a
    // panic hook that captures crashes. `_log_guard` MUST stay alive for the
    // whole process (its drop flushes the async writer) — it lives until `run`
    // returns, i.e. until the blocking `.run(...)` below exits.
    let _log_guard = logging::init();
    logging::install_panic_hook();
    tracing::info!(
        "Inspector Rust v{} starting (logs: {:?})",
        env!("CARGO_PKG_VERSION"),
        logging::log_dir()
    );

    // `mut` is used only by the macOS-gated `set_activation_policy` on the
    // built app below; on Linux/Windows that call is cfg'd out, so allow the
    // otherwise-unused `mut` there (clippy runs with -D warnings).
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(action) = cli_dispatch::parse_args(argv) {
                tracing::info!("CLI action (second instance): {action:?}");
                cli_dispatch::dispatch(app, action);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let db_path = db::default_db_path()?;
            tracing::info!("db at {}", db_path.display());

            // Initialise at-rest encryption *before* opening the DB so
            // every subsequent insert/select runs through the cipher.
            // The data dir is the same parent as the DB file.
            if let Some(data_dir) = db_path.parent() {
                // HARD failure, deliberately (2026-08-16). This used to warn and
                // carry on — which meant a machine that could not read its own
                // key silently wrote every new clip, snippet body and TOTP
                // secret to disk IN THE CLEAR while showing the existing rows
                // as `v1:…` garbage. Both halves of that are worse than not
                // starting: the user is not told, and the damage accumulates.
                // `crypto::init` now only errors when a key store failed to
                // answer (never on a genuine first run), so refusing to start
                // is the safe reading of "something is wrong with your key".
                secrets::init(data_dir);
                if let Err(e) = crypto::init(data_dir) {
                    // An Accessory app (no dock icon) that aborts launch shows
                    // the user NOTHING — the refusal to start must be visible,
                    // or "the app is broken" is indistinguishable from "your
                    // key needs attention". Blocking native dialog, then abort.
                    app.dialog()
                        .message(format!(
                            "Inspector Rust will not start: {e:#}\n\nYour data is safe — \
                             nothing was changed. Grant keychain access (or restore the \
                             .dbkey file) and launch again."
                        ))
                        .title("Encryption key unavailable")
                        .kind(MessageDialogKind::Error)
                        .blocking_show();
                    return Err(
                        format!("at-rest encryption could not be initialised: {e:#}").into()
                    );
                }
            }

            let db_t0 = std::time::Instant::now();
            let db_handle = db::open(&db_path)?;

            snippets::init_table(&db_handle)?;
            notes::init_table(&db_handle)?;
            settings::init_table(&db_handle)?;
            // Language first: everything Rust shows from here on (tray,
            // toasts, dialogs) is built in it.
            i18n::set_current(i18n::resolve(
                &settings::get_or(&db_handle, i18n::KEY_LANGUAGE, "system").unwrap_or_default(),
                i18n::system_lang(),
            ));
            totp_store::init_table(&db_handle)?;
            // Measured marker for scripts/perf-probe.sh (`db_ready_ms`): the
            // "db at" line above fires BEFORE crypto init + open, so it only
            // dates the start of setup, not the DB.
            tracing::info!("db ready in {} ms", db_t0.elapsed().as_millis());

            // One-shot migration: rewrite any pre-encryption rows in place so
            // the next read paths through the cipher cleanly. Idempotent —
            // already-encrypted rows are skipped. Runs on a WORKER, not the
            // setup path (v0.84.228): the scan is a per-row/per-column N+1
            // over entries+snippets+notes and used to block tray + hotkey
            // readiness on every launch; nothing downstream needs it done
            // synchronously because `crypto::decrypt` is permissive toward
            // legacy plaintext. A settings flag skips the scan entirely once
            // a pass completed cleanly (rows can only be legacy-plaintext if
            // written by a pre-v0.47 build — every current write encrypts).
            {
                let db = db_handle.clone();
                std::thread::spawn(move || {
                    const FLAG: &str = "crypto.migrated_v1";
                    if settings::get_bool(&db, FLAG, false).unwrap_or(false) {
                        return;
                    }
                    let mut total = 0usize;
                    let mut clean = true;
                    for (table, cols) in &[
                        ("entries", &["content_text", "content_data"][..]),
                        ("snippets", &["body"][..]),
                        ("notes", &["content_text", "content_data"][..]),
                    ] {
                        // Lock per table so the scan never monopolises the DB
                        // mutex against interactive use.
                        let conn = db.lock();
                        match crypto::migrate_table(&conn, table, cols) {
                            Ok(n) => total += n,
                            Err(e) => {
                                clean = false;
                                tracing::warn!("crypto migrate {table}: {e:#}");
                            }
                        }
                    }
                    if total > 0 {
                        tracing::info!("encrypted {total} legacy plaintext field(s)");
                    }
                    if clean {
                        let _ = settings::set(&db, FLAG, "true");
                    }
                });
            }

            // v0.243.0: store each text clip once (the copy in content_data
            // was byte-identical). Background, batched, once per database.
            {
                let db = db_handle.clone();
                std::thread::spawn(move || {
                    if settings::get_bool(&db, db::KEY_TEXT_ONCE, false).unwrap_or(false) {
                        return;
                    }
                    match db::store_text_once(&db) {
                        Ok(n) => {
                            if n > 0 {
                                tracing::info!("text clips: {n} stored once instead of twice");
                            }
                            let _ = settings::set(&db, db::KEY_TEXT_ONCE, "true");
                        }
                        Err(e) => tracing::warn!("text clip cleanup: {e:#}"),
                    }
                });
            }

            // First-run: seed the curated default AI-prompt snippets.
            // Idempotent — runs once per database lifetime, then the
            // settings flag prevents re-import. User-deleted snippets
            // stay deleted.
            if let Err(e) = seed::maybe_seed_defaults(&db_handle) {
                tracing::warn!("default snippet seed failed: {e:#}");
            }

            let watcher_state = WatcherState::new();
            let paused = watcher_state.paused.clone();
            let self_written = watcher_state.self_written.clone();

            let ui_state = UiState::default();
            let suppress_hide = ui_state.suppress_hide.clone();
            let close_on_blur = ui_state.close_on_blur.clone();
            // Seed the persisted click-outside preference (default: close).
            close_on_blur.store(
                settings::get_bool(&db_handle, "popup.close_on_blur", true).unwrap_or(true),
                Ordering::SeqCst,
            );

            let expander_state = hotkey::ExpanderShortcutState::default();
            let popup_state = hotkey::PopupShortcutState::default();

            app.manage(db_handle.clone());
            app.manage(watcher_state);
            app.manage(ui_state);
            app.manage(expander_state);
            app.manage(popup_state);
            app.manage(screenshot_preview::PendingScreenshot::default());
            app.manage(editor_project::ReopenState::default());
            app.manage(wakelock::WakelockState::default());
            app.manage(cleaner::PlanStore::default());
            #[cfg(target_os = "macos")]
            app.manage(record::session::RecordState::default());
            // A take still marked `recording` was cut off by a crash/quit.
            {
                let db_clone = db_handle.clone();
                std::thread::Builder::new()
                    .name("ir-record-recover".into())
                    .spawn(move || {
                        let root = record::RecordConfig::load(&db_clone).root();
                        record::session::mark_interrupted(&root);
                    })
                    .ok();
            }
            app.manage(color_loupe::LoupeState::default());
            app.manage(adb::AdbRecordState::default());
            app.manage(adb::mirror::MirrorState::default());
            app.manage(adb::logcat::LogcatState::default());
            app.manage(std::sync::Arc::new(adb::files::TransferState::default()));
            app.manage(adb::shell::ShellState::default());
            app.manage(adb::pair::AdbPairState::default());
            adb::ipc::start_reconnect(app.handle().clone());
            app.manage(alarm::AlarmState::default());
            app.manage(commands::MicCaptureState::default());
            app.manage(iris::IrisState::default());
            app.manage(bluetooth_capture::BtSniffState::default());
            app.manage(tracking::TrackerState::default());
            // Restore the last tracking state: if a session was still active
            // when the app last closed (crash / quit / update), resume it so
            // recording continues across the restart.
            {
                let ts = app.state::<tracking::TrackerState>();
                tracking::resume_if_active(app.handle(), &db_handle, ts.inner());
            }
            // Seed the curated default private-app filter list on first run
            // (music/messengers/streaming/… excluded from slots + exports).
            tracking::seed_private_apps(&db_handle);
            app.manage(commands::AudioSwapState::default());
            // Reap any caffeinate orphaned by a pre-v0.78.0 crash/reinstall off
            // the main thread so startup doesn't pay two full sysinfo scans.
            std::thread::Builder::new()
                .name("ir-wakelock-reap".into())
                .spawn(wakelock::cleanup_orphans)
                .ok();
            app.manage(timer::TimerRegistry::default());
            // Timers/alarms are stored in the DB and survive a restart; one
            // scheduler fires them against the wall clock.
            timer::attach_db(app.state::<timer::TimerRegistry>().inner(), db_handle.clone());
            timer::start_scheduler(app.handle().clone());
            app.manage(status_toast::LatestToast::default());
            app.manage(auto_expand::AutoExpandState::default());
            app.manage(gestures::GestureState::default());
            app.manage(window_snap::WindowSnapState);
            app.manage(window_palette::WindowPaletteState);
            app.manage(cursor_wrap::CursorWrapState);
            app.manage(hotkey::ActionShortcutState::default());
            app.manage(keys::KeyRuleState::default());

            // App-launcher cache. Manage an empty index immediately, then fill
            // it from a background thread — scanning ~200-400 .app bundles (or
            // walking the XDG / Start-Menu dirs) is ~20-100 ms and was blocking
            // the whole `setup` closure (and therefore the first hotkey's
            // readiness). The list is briefly empty after launch; the Settings
            // → Apps Refresh button re-triggers `refresh_apps` if needed.
            {
                app.manage(app_launcher::AppIndex::default());
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    let apps = app_launcher::scan();
                    if let Some(index) = handle.try_state::<app_launcher::AppIndex>() {
                        let n = apps.len();
                        *index.apps.lock() = apps;
                        tracing::info!("app launcher: indexed {n} apps");
                    }
                });
            }

            // Apply the persisted popup-size preset so the window opens at
            // the user's chosen size from the first show (default: medium,
            // the 700×500 it ships with). Resize is queued on the main
            // thread; the window is hidden at this point, so the next
            // show_and_position recentres it with the new dimensions.
            commands::apply_window_size(app.handle(), &db_handle);

            // Seed the in-process feedback-sound toggle from settings (default
            // on) so the hot path never has to read the DB.
            sound::set_enabled(settings::get_bool(&db_handle, "sound.enabled", true).unwrap_or(true));
            sound::set_screenshot_style(
                &settings::get_or(&db_handle, "sound.screenshot_style", "camera")
                    .unwrap_or_else(|_| "camera".into()),
            );
            for set in [&sound::OCR_STYLES, &sound::EXPAND_STYLES] {
                set.set(&settings::get_or(&db_handle, set.key, "").unwrap_or_default());
            }

            if let Err(e) = hotkey::register(app.handle()) {
                tracing::warn!(
                    "global shortcut registration failed: {e:#} — use tray menu or CLI flags (linux/README.md)"
                );
            }

            // Popup hotkey — read user-configured string from settings,
            // fall back to default (Ctrl+Space). Separate from
            // `hotkey::register` because it's user-configurable + needs
            // re-registration at runtime from the settings panel. A one-time
            // migration bumps the pre-0.67 `Ctrl+Shift+V` default to
            // `Ctrl+Space` for un-customised installs (idempotent).
            {
                let stored = hotkey::migrate_legacy_popup_default(&db_handle);
                let popup_state = app.state::<hotkey::PopupShortcutState>();
                if let Err(e) = hotkey::register_popup(app.handle(), &popup_state, &stored) {
                    tracing::warn!(
                        "popup hotkey {stored:?} register failed: {e:#} — \
                         falling back to default {default}",
                        default = hotkey::DEFAULT_POPUP_HOTKEY,
                    );
                    // Best-effort fallback so the user can still open the popup.
                    let _ = hotkey::register_popup(
                        app.handle(),
                        &popup_state,
                        hotkey::DEFAULT_POPUP_HOTKEY,
                    );
                }
                // Second, optional clipboard-history hotkey (default Ctrl+Shift+V).
                let hist = settings::get_or(
                    &db_handle,
                    hotkey::KEY_HISTORY_HOTKEY,
                    hotkey::DEFAULT_HISTORY_HOTKEY,
                )
                .unwrap_or_else(|_| hotkey::DEFAULT_HISTORY_HOTKEY.to_string());
                if let Err(e) =
                    hotkey::register_history_hotkey(app.handle(), &popup_state, &hist)
                {
                    tracing::warn!("clipboard-history hotkey {hist:?} register failed: {e:#}");
                }
            }

            // Restore the expander hotkey from settings if it was enabled
            // last time the app ran. Default is disabled — opt-in. One-time
            // migration bumps the pre-0.12 `Alt+Backquote` default (broken
            // on German ISO Macs) to the layout-stable `Alt+Digit1`.
            {
                let enabled = settings::get_bool(&db_handle, expander::KEY_ENABLED, false)
                    .unwrap_or(false);
                let hotkey_str = expander::migrate_legacy_default(&db_handle);
                let state = app
                    .state::<hotkey::ExpanderShortcutState>();
                if let Err(e) = hotkey::register_expander(
                    app.handle(),
                    &state,
                    &hotkey_str,
                    enabled,
                ) {
                    tracing::warn!("expander hotkey register failed at startup: {e:#}");
                }

                // Direct hotkey→snippet slots (independent of the
                // abbreviation expander; the only mode that works in
                // terminals, since it pastes without reading anything).
                //
                // Before reading + arming the slots, sweep any whose
                // referenced snippet has been deleted — otherwise the
                // hotkey would silently no-op + spam the log. (v0.35.0+)
                match expander::prune_stale_direct_slots(&db_handle) {
                    Ok(n) if n > 0 => tracing::info!("pruned {n} stale direct slot(s) at startup"),
                    Ok(_) => {}
                    Err(e) => tracing::warn!("direct-slot prune at startup: {e:#}"),
                }
                match expander::get_direct_slots(&db_handle) {
                    Ok(slots) if !slots.is_empty() => {
                        if let Err(e) =
                            hotkey::register_direct_slots(app.handle(), &state, &slots)
                        {
                            tracing::warn!("direct-slot register failed at startup: {e:#}");
                        }
                    }
                    Ok(_) => {}
                    Err(e) => tracing::warn!("reading direct slots at startup: {e:#}"),
                }
            }

            // Passive auto-expansion (aText-style). Loads its config + builds
            // the abbreviation table; arms the platform key monitor only when
            // the setting is on (and, on macOS, Accessibility is granted —
            // otherwise it waits until the user enables it from Settings).
            {
                let ae_state = app.state::<auto_expand::AutoExpandState>();
                auto_expand::apply(app.handle(), &db_handle, &ae_state);
            }
            // Keyboard rules (shortcut → action): after every built-in
            // shortcut is registered, so those win a collision; re-arms the
            // tap when a rule for a single app exists.
            keys::apply(app.handle());
            mouse::apply(app.handle());
            modkeys::apply(app.handle());
            // macOS services ("IR: …" in the Finder and the Services menu).
            #[cfg(target_os = "macos")]
            services::macos::register(app.handle());

            // Touchpad gestures (opt-in; off by default). Starts the OS capture
            // source only when enabled + supported on this platform.
            {
                let g_state = app.state::<gestures::GestureState>();
                gestures::migrate_tiptap_optin(&db_handle);
                gestures::migrate_volume_step_default(&db_handle);
                gestures::apply(app.handle(), &db_handle, g_state.inner());
                gestures::spawn_wake_watchdog(app.handle());
            }

            // GitHub analytics: background refresher (gated, opt-out in Settings).
            github::service::start(app.handle(), &db_handle);

            // Spotify play history: notification observer + recorder thread.
            #[cfg(target_os = "macos")]
            spotify::macos::start(app.handle(), &db_handle);

            // Retro overlay: stop on sleep / lock, rebuild on display changes.
            #[cfg(target_os = "macos")]
            retro::macos::install_lifecycle(app.handle());

            // Seed the faker expander's default locale from settings.
            faker::init_process_default(&db_handle);

            // Window snapping (opt-in; off by default). macOS-only monitor.
            {
                let ws = app.state::<window_snap::WindowSnapState>();
                window_snap::apply(app.handle(), &db_handle, ws.inner());
            }

            // System-stats history: always-on lightweight background sampler so
            // the Stats panel can show a "last hours / days" view.
            stats_history::start_collector(db_handle.clone());
            pulse::sampler::start(db_handle.clone());

            // Cloud sync with cue (snippets, opt-in via Settings).
            sync::start(app.handle().clone(), db_handle.clone());
            device_sync::start(app.handle().clone(), db_handle.clone());
            auto_backup::start(app.handle().clone(), db_handle.clone());
            // Live transcription: events from the helper, and sessions a
            // previous run left open (kill -9, crash) marked aborted.
            meeting::init(app.handle());
            {
                let app = app.handle().clone();
                let db = db_handle.clone();
                std::thread::spawn(move || meeting::recover_at_start(&app, &db));
            }
            // AI tasks: approved scripts on their intervals/schedules/events.
            ai_tasks::scheduler::start(app.handle().clone(), db_handle.clone());

            // Re-apply the last-chosen brightness/EDR levels (gamma dies with
            // the process; without this every restart resets to 100 %).
            brightness::restore_saved(app.handle(), &db_handle);
            // Display wake / system wake / display changes: macOS resets the
            // gamma tables and can deafen the touchpad capture — re-apply both.
            display_wake::install(app.handle());
            // OCR: load the text model once the launch has settled, so the
            // first Ctrl+Shift+O doesn't pay for it.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(20));
                ocr::prewarm();
            });

            // Window palette (opt-in; off by default). macOS-only hover monitor.
            {
                let wp = app.state::<window_palette::WindowPaletteState>();
                window_palette::apply(app.handle(), &db_handle, wp.inner());
            }

            // Cursor wrap-around ("Infinity Monitor"). macOS-only monitor,
            // ON by default — `apply` starts it unless the user turned it off.
            {
                let cw = app.state::<cursor_wrap::CursorWrapState>();
                cursor_wrap::apply(app.handle(), &db_handle, cw.inner());
            }

            // Logitech mouse settings: one thread that sleeps until a
            // Logitech Bluetooth mouse connects or the panel asks.
            logi::start(app.handle());

            // boom audio engine — (re)start if it was left enabled (off by default).
            // The handle first: the idle gate talks to the webview's warm
            // AudioContext via the warm-audio-suspend/-resume events.
            boom::set_app_handle(app.handle());
            record::register_control();
            if let Err(e) = control::start(app.handle().clone()) {
                tracing::warn!("control socket not started: {e}");
            }
            boom::apply(&db_handle);

            #[cfg(target_os = "macos")]
            clipboard_watcher::log_pasteboard_access();
            clipboard_watcher::spawn(
                app.handle().clone(),
                db_handle.clone(),
                paused,
                self_written,
            );

            build_tray(app.handle())?;

            #[cfg(target_os = "linux")]
            {
                cli_dispatch::log_wayland_shortcut_hint();
                if let Err(e) = desktop_shortcuts::try_auto_install(&db_handle) {
                    tracing::warn!("desktop shortcut auto-setup: {e:#}");
                }
            }

            if let Some(action) = cli_dispatch::parse_args(std::env::args()) {
                tracing::info!("CLI action (startup): {action:?}");
                cli_dispatch::dispatch(app.handle(), action);
            }

            // Belt-and-braces re-assertion of the accessory (Dock-hidden) policy.
            // The FLASH-FREE call is the one on the built app *before* `run()`
            // (see the tail of `run()`); this one runs at the later `Ready`
            // event, so it can't prevent the launch flash on its own — it just
            // keeps the policy pinned if anything perturbed it during setup.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            if let Some(window) = app.get_webview_window(hotkey::POPUP_LABEL) {
                let app_handle = app.handle().clone();
                #[cfg(target_os = "macos")]
                let win_for_events = window.clone();
                window.on_window_event(move |ev| {
                    match ev {
                        WindowEvent::Focused(true) => {
                            // Focus regained → the unfocused-Esc watcher is
                            // no longer needed.
                            #[cfg(target_os = "macos")]
                            esc_watch::disarm();
                            // Record that the popup genuinely received focus.
                            // The auto-hide guard uses this to distinguish a
                            // real click-away (Focused(false) after Focused(true))
                            // from a spurious OS message that arrives before the
                            // window ever had focus (Windows SetForegroundWindow
                            // race / z-order perturbation).
                            hotkey::mark_popup_focused();
                        }
                        WindowEvent::Focused(false) => {
                            // Windows: never decide synchronously — the WebView2
                            // focus bounce makes the instant state unreliable
                            // (it fires Focused(false) 700–900 ms post-show, past
                            // any fixed grace; the foreground PID snapshot is racy).
                            // Instead **confirm after a short settle**: a transient
                            // bounce resolves (foreground returns to us / Focused
                            // (true) re-fires, bumping SHOW_GEN) and cancels the
                            // hide; a real click-away keeps a foreign window
                            // foreground past the settle and proceeds. A
                            // Focused(false) before the first Focused(true) is the
                            // SetForegroundWindow-failed show-race → ignored.
                            // User preference (Settings → Popup behavior):
                            // click-outside must NOT close → skip every
                            // auto-hide path; Esc / the toggle hotkey remain
                            // the only ways to dismiss.
                            // macOS: whenever the popup is VISIBLE but just lost
                            // focus, arm the Esc watcher so the dismissing Esc
                            // closes IR and is CONSUMED (never leaks to the app
                            // underneath). This is done for BOTH close_on_blur
                            // states — consistency: "if IR is on screen, Esc
                            // kills IR, not the app behind it." When close_on_blur
                            // is ON the popup also auto-hides below, and
                            // `hide_popup` disarms the watcher again, so the arm
                            // only bites while the popup LINGERS visible (post-show
                            // grace, or a modal/overlay keeping it open). Never
                            // armed while focused — `Focused(true)` disarms — so the
                            // webview keeps its own Esc semantics (inline-panel
                            // "back" etc.) when IR has focus.
                            #[cfg(target_os = "macos")]
                            if win_for_events.is_visible().unwrap_or(false)
                                && !hotkey::CAPTURE_KEEPS_POPUP.load(Ordering::Relaxed)
                            {
                                // Only linger-mode (close_on_blur OFF) also lets
                                // Enter paste the selected row; in ON mode the
                                // popup auto-hides on blur, so Enter during the
                                // brief post-show grace must never be swallowed.
                                let lingers = !close_on_blur.load(Ordering::Relaxed);
                                esc_watch::arm(&app_handle, lingers);
                            }
                            if !close_on_blur.load(Ordering::Relaxed) {
                                // The popup stays open while unfocused — the
                                // webview gets no key events now, so the armed
                                // watcher above is what closes it on Esc.
                                return;
                            }
                            #[cfg(target_os = "windows")]
                            {
                                // `suppress_hide` is used on the macOS/Linux arm
                                // below (cfg'd out here) + read inside the settle
                                // re-check from state; touch it so the capture
                                // isn't flagged unused on Windows.
                                let _ = &suppress_hide;
                                if hotkey::popup_was_focused() {
                                    hotkey::schedule_settle_hide(&app_handle);
                                }
                            }
                            // macOS / Linux: no focus bounce — keep the immediate
                            // hide, gated by the modal-suppress flag + post-show
                            // grace window.
                            #[cfg(not(target_os = "windows"))]
                            #[allow(clippy::collapsible_match)]
                            if !suppress_hide.load(Ordering::Relaxed)
                                && !hotkey::within_show_grace()
                            {
                                hotkey::hide_popup(&app_handle);
                            }
                        }
                        _ => {}
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_history,
            commands::app_version,
            commands::get_clip,
            commands::search_history,
            commands::paste_entry,
            commands::paste_entry_formatted,
            commands::get_paste_plain_text_only,
            commands::get_lineage_highlight,
            commands::set_lineage_highlight,
            commands::set_paste_plain_text_only,
            commands::get_ocr_save_source_image,
            commands::set_ocr_save_source_image,
            commands::get_input_lock_chord,
            commands::set_input_lock_chord,
            commands::start_input_lock,
            commands::delete_entry,
            commands::set_clip_pinned,
            commands::set_clip_note,
            commands::clear_history,
            commands::toggle_capture,
            commands::get_capture_state,
            commands::hide_popup,
            commands::paste_text,
            commands::list_snippets,
            commands::get_snippet_storage,
            commands::find_snippets,
            commands::upsert_snippet,
            commands::list_snippet_categories,
            commands::create_snippet_category,
            commands::rename_snippet_category,
            commands::delete_snippet_category,
            commands::reorder_snippet_categories,
            commands::set_snippet_category,
            commands::delete_snippet,
            commands::paste_snippet,
            commands::paste_note_formatted,
            commands::import_snippets,
            commands::import_snippets_from_file,
            commands::export_snippets_to_file,
            commands::restore_default_prompts,
            commands::set_suppress_hide,
            commands::get_popup_close_on_blur,
            commands::set_popup_close_on_blur,
            commands::list_notes,
            commands::list_note_categories,
            commands::save_clip_as_note,
            commands::create_note,
            commands::update_note,
            commands::delete_note,
            commands::clear_notes,
            commands::paste_note,
            commands::export_backup,
            commands::save_backup_to_file,
            commands::import_backup,
            commands::is_backup_encrypted,
            commands::get_expander_config,
            commands::set_expander_config,
            commands::get_auto_expand_config,
            commands::set_auto_expand_config,
            commands::get_sync_config,
            commands::set_sync_config,
            commands::get_sync_status,
            commands::get_device_sync_config,
            commands::set_device_sync_config,
            commands::get_device_sync_status,
            commands::set_device_sync_passphrase,
            commands::device_sync_now,
            commands::get_auto_backup_config,
            commands::set_auto_backup_config,
            commands::get_auto_backup_status,
            commands::set_auto_backup_password,
            commands::auto_backup_list_snapshots,
            commands::auto_backup_now,
            ai_tasks::ipc::ai_provider_status,
            tts::ipc::tts_prepare,
            tts::ipc::tts_play,
            tts::ipc::tts_stop,
            tts::ipc::tts_status,
            tts::ipc::tts_save,
            tts::ipc::get_tts_config,
            tts::ipc::set_tts_config,
            tts::ipc::tts_voices,
            tts::ipc::tts_open_voice_settings,
            music::ipc::music_status,
            music::ipc::music_setup_start,
            music::ipc::music_setup_cancel,
            music::ipc::music_env_remove,
            music::ipc::music_weights_remove,
            music::ipc::music_generate,
            music::ipc::music_cancel,
            music::ipc::music_jobs,
            music::ipc::music_analyze,
            music::ipc::music_analyze_cancel,
            music::ipc::music_library,
            music::ipc::music_library_delete,
            music::ipc::music_library_star,
            music::ipc::music_export_info,
            music::ipc::music_loop_grid,
            music::ipc::music_export,
            music::ipc::music_again,
            ai_tasks::ipc::ai_set_key,
            ai_tasks::ipc::ai_test_provider,
            ai_tasks::ipc::ai_get_config,
            ai_tasks::ipc::ai_set_config,
            ai_tasks::ipc::ai_tasks_state,
            ai_tasks::ipc::ai_task_generate,
            ai_tasks::ipc::ai_task_save,
            ai_tasks::ipc::ai_task_approve,
            ai_tasks::ipc::ai_task_revoke,
            ai_tasks::ipc::ai_task_set_enabled,
            ai_tasks::ipc::ai_task_delete,
            ai_tasks::ipc::ai_tasks_set_paused,
            ai_tasks::ipc::ai_task_run_now,
            ai_tasks::ipc::ai_task_runs,
            commands::auto_backup_restore,

            commands::sync_now,
            commands::sync_test_connection,
            commands::get_gesture_config,
            commands::set_gesture_config,
            commands::gesture_record_start,
            commands::gesture_record_status,
            commands::gesture_trace_list,
            commands::gesture_trace_replay,
            commands::gesture_live,
            commands::gesture_bindings_get,
            commands::gesture_bindings_set,
            commands::gesture_bindings_reset,
            commands::gesture_capture,
            commands::app_bundle_id,
            commands::gesture_set_guard,
            commands::gesture_live_clear,
            commands::gesture_default_guard,
            commands::gesture_trace_delete,
            commands::gesture_trace_delete_all,
            commands::gesture_calibrate_start,
            commands::gesture_calibrate_cancel,
            commands::gesture_calibrate_apply,
            commands::get_keepalive_enabled,
            commands::set_keepalive_enabled,
            commands::get_window_snap_config,
            commands::set_window_snap_config,
            commands::get_cursor_wrap_config,
            commands::set_cursor_wrap_config,
            commands::get_window_palette_config,
            commands::set_window_palette_config,
            commands::window_palette_context,
            commands::window_palette_apply,
            commands::window_palette_cancel,
            commands::window_palette_preview,
            commands::window_palette_preview_hide,
            commands::boom_available,
            commands::boom_presets,
            commands::boom_driver_installed,
            commands::boom_install_driver,
            commands::boom_uninstall_driver,
            commands::boom_levels,
            commands::boom_unmute,
            commands::get_boom_config,
            commands::set_boom_config,
            commands::list_action_hotkeys,
            commands::set_action_hotkey,
            commands::reset_action_hotkey,
            commands::get_popup_hotkey,
            commands::set_popup_hotkey,
            commands::get_popup_hotkey_default,
            commands::get_history_hotkey,
            commands::set_history_hotkey,
            commands::get_history_hotkey_default,
            commands::totp_list,
            commands::totp_add,
            commands::totp_delete,
            commands::totp_current_code,
            commands::totp_current_codes_all,
            commands::totp_import,
            commands::totp_import_file,
            commands::totp_set_order,
            commands::totp_update,
            commands::totp_remove_duplicates,
            commands::totp_delete_all,
            commands::totp_export,
            commands::trigger_expand_at_cursor,
            commands::diagnose_expand_at_cursor,
            commands::get_direct_slots,
            commands::set_direct_slots,
            commands::get_accessibility_status,
            commands::request_accessibility_grant,
            commands::open_accessibility_settings,
            commands::force_reset_and_request_grant,
            commands::quit_app,
            commands::relaunch_app,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
            commands::pick_screen_color,
            commands::recolor_image_entry,
            commands::image_chromaticity,
            commands::qr_copy_png,
            commands::qr_save,
            commands::figlet_copy_png,
            commands::figlet_save_png,
            commands::cut_out_image_entry,
            commands::cut_out_image_file,
            commands::save_image_entry_to_downloads,
            commands::ocr_region,
            commands::screenshot_region,
            commands::screenshot_capture,
            commands::screenshot_repeat_last,
            screenshot_preview::get_pending_screenshot_path,
            screenshot_preview::get_pending_screenshot_info,
            screenshot_preview::get_pending_screenshot_data_url,
            screenshot_preview::set_screenshot_pinned,
            screenshot_preview::screenshot_preview_save,
            screenshot_preview::screenshot_preview_copy,
            screenshot_preview::screenshot_preview_discard,
            screenshot_preview::screenshot_preview_edit,
            screenshot_preview::reposition_preview_to_cursor,
            screenshot_preview::pin_current_screenshot,
            screenshot_preview::get_pin_image,
            screenshot_preview::close_pin,
            screenshot_editor::editor_save,
            editor_project::editor_open_clip,
            editor_project::editor_open_file,
            editor_project::editor_take_project,
            editor_project::editor_insert_image_file,
            editor_project::editor_clipboard_image,
            screenshot_editor::editor_copy,
            screenshot_editor::editor_cancel,
            screenshot_editor::set_editor_size,
            screenshot_editor::get_editor_prefs,
            screenshot_editor::set_editor_prefs,
            screenshot_editor::editor_ocr_words,
            commands::eyedropper_to_clipboard,
            commands::resize_clipboard_image,
            commands::optimize_clipboard_image,
            commands::remove_vowels_to_clipboard,
            commands::list_processes,
            commands::kill_process,
            commands::system_reboot,
            commands::system_shutdown,
            commands::system_lock,
            commands::adjust_volume,
            commands::get_system_volume,
            commands::set_system_volume,
            commands::toggle_mute,
            commands::wakelock_set,
            commands::wakelock_get,
            commands::bruno_get_defaults,
            commands::bruno_set_defaults,
            commands::faker_catalog,
            commands::faker_generate,
            commands::faker_locales,
            commands::faker_get_defaults,
            commands::faker_set_defaults,
            commands::figlet_fonts,
            commands::figlet_render,
            commands::figlet_gallery,
            commands::figlet_get_defaults,
            commands::figlet_set_defaults,
            commands::paste_generated,
            commands::sec_catalog,
            commands::sec_get_defaults,
            commands::sec_set_defaults,
            commands::sec_open_in_terminal,
            commands::sec_path_exists,
            commands::list_apps,
            commands::refresh_apps,
            commands::launch_app,
            commands::get_app_icon,
            commands::start_timer,
            commands::start_timer_at,
            commands::cancel_timer,
            commands::list_timers,
            commands::get_finder_selection,
            commands::resize_file,
            commands::image_sizes,
            commands::clipboard_image_size,
            commands::optimize_file,
            commands::convert_to_png_file,
            commands::nospeaker_status,
            commands::nospeaker_play,
            commands::nospeaker_stop,
            commands::finder_touch,
            commands::finder_context,
            commands::finder_mkdir,
            commands::finder_open_terminal,
            commands::md_to_pdf_run,
            commands::transcribe_run,
            commands::transcribe_run_paths,
            commands::transcribe_copy_text,
            commands::transcribe_status,
            commands::transcribe_cancel,
            commands::show_status_toast,
            commands::get_finder_automation_status,
            commands::get_pasteboard_access_denied,
            commands::open_finder_automation_settings,
            commands::open_full_disk_access_settings,
            commands::force_reset_finder_automation_grant,
            commands::commit_transformed_text,
            commands::get_theme_preference,
            commands::set_theme_preference,
            commands::get_highlight_colors,
            commands::set_highlight_colors,
            commands::get_language,
            commands::set_language,
            commands::get_sound_enabled,
            commands::set_sound_enabled,
            commands::get_screenshot_sound,
            commands::set_screenshot_sound,
            commands::get_cue_sound,
            commands::set_cue_sound,
            commands::get_clipboard_privacy,
            commands::set_clipboard_privacy,
            commands::get_window_size_preference,
            commands::set_window_size_preference,
            commands::get_crt_animation,
            commands::set_crt_animation,
            commands::get_animation_stage,
            commands::set_animation_stage,
            commands::get_sleep_status,
            commands::get_free_space,
            commands::loc_count,
            commands::loc_export,
            commands::bruno_export,
            commands::logi_view,
            commands::logi_refresh,
            commands::logi_set_config,
            commands::actions_approve,
            commands::trim_take_preset,
            commands::services_take_handoff,
            commands::services_list,
            commands::services_refresh,
            commands::bindings_export,
            commands::bindings_import,
            commands::cheatsheet_export,
            commands::modkeys_get,
            commands::modkeys_set,
            commands::mouse_rules_get,
            commands::mouse_rules_set,
            commands::keys_get,
            commands::keys_set,
            commands::logi_request_access,
            #[cfg(target_os = "macos")]
            commands::bluetooth_list,
            #[cfg(target_os = "macos")]
            commands::bluetooth_connect,
            #[cfg(target_os = "macos")]
            commands::bluetooth_disconnect,
            #[cfg(target_os = "macos")]
            commands::bluetooth_unpair,
            commands::pagespeed_analyze,
            commands::pagespeed_export,
            commands::get_pagespeed_key,
            commands::set_pagespeed_key,
            commands::disk_scan,
            commands::disk_trash,
            commands::disk_trash_many,
            commands::get_clock_zones,
            commands::set_clock_zones,
            commands::repo_analyze,
            commands::repo_export,
            commands::repo_clone,
            commands::repo_github_activity,
            commands::get_repo_config,
            commands::set_repo_clone_dir,
            commands::set_github_token,
            commands::github_status,
            commands::github_device_start,
            commands::github_device_cancel,
            commands::github_disconnect,
            commands::github_refresh,
            commands::github_dashboard,
            commands::github_repo,
            commands::github_repo_extras,
            commands::github_export,
            commands::get_github_config,
            commands::set_github_config,
            commands::nosleep_status,
            commands::nosleep_set,
            commands::alias_create,
            commands::x_overlay_open,
            commands::x_overlay_payload,
            commands::x_overlay_close,
            commands::alias_list,
            commands::alias_delete,
            commands::adb_status,
            commands::adb_dashboard,
            commands::adb_set,
            commands::adb_key,
            commands::adb_text,
            commands::adb_tap,
            commands::adb_swipe,
            commands::adb_screenshot,
            commands::adb_record_start,
            commands::adb_record_stop,
            commands::adb_packages,
            commands::adb_app_action,
            commands::adb_wifi_tcpip,
            commands::adb_wifi_connect,
            commands::adb_wifi_disconnect,
            transcript_fix::transcript_fix_status,
            transcript_fix::set_transcript_fix,
            dictation::dictation_config,
            dictation::set_dictation_config,
            dictation_overlay::dictation_overlay_view,
            dictation_overlay::dictation_overlay_draft,
            dictation_overlay::dictation_overlay_accept,
            dictation_overlay::dictation_overlay_discard,
            adb::ipc::adb_overview,
            adb::tools_ipc::adb_controls,
            adb::tools_ipc::adb_control_set,
            adb::tools_ipc::adb_reboot,
            adb::tools_ipc::adb_open_url,
            adb::tools_ipc::adb_app_details,
            adb::tools_ipc::adb_permissions,
            adb::tools_ipc::adb_permission_set,
            adb::tools_ipc::adb_app_extra,
            adb::tools_ipc::adb_bg_restricted,
            adb::tools_ipc::adb_apk_backup,
            adb::tools_ipc::adb_install,
            adb::tools_ipc::adb_mirror_info,
            adb::tools_ipc::adb_mirror_start,
            adb::tools_ipc::adb_mirror_stop,
            adb::workbench::adb_open_workbench,
            adb::workbench::adb_logcat_start,
            adb::workbench::adb_logcat_stop,
            adb::workbench::adb_logcat_status,
            adb::workbench::adb_logcat_clear,
            adb::workbench::adb_logcat_pids,
            adb::workbench::adb_logcat_save,
            adb::workbench::adb_files_list,
            adb::workbench::adb_files_root,
            adb::workbench::adb_files_mkdir,
            adb::workbench::adb_files_rename,
            adb::workbench::adb_files_delete,
            adb::workbench::adb_files_download,
            adb::workbench::adb_files_upload,
            adb::workbench::adb_files_cancel,
            adb::workbench::adb_shell_start,
            adb::workbench::adb_shell_send,
            adb::workbench::adb_shell_stop,
            adb::workbench::adb_shell_status,
            adb::workbench::adb_settings_list,
            adb::workbench::adb_settings_put,
            adb::workbench::adb_ports_info,
            adb::workbench::adb_ports_add,
            adb::workbench::adb_ports_remove,
            adb::ipc::adb_select,
            adb::ipc::adb_pair_qr_start,
            adb::ipc::adb_pair_code,
            adb::ipc::adb_pair_cancel,
            adb::ipc::adb_mdns_ok,
            adb::ipc::adb_forget,
            adb::ipc::adb_rename,
            adb::ipc::get_adb_auto_reconnect,
            adb::ipc::set_adb_auto_reconnect,
            commands::get_status_toast,
            commands::hide_status_toast,
            commands::status_toast_hit_rect,
            commands::status_toast_release_focus,
            commands::cleaner_status,
            commands::cleaner_scan,
            commands::cleaner_execute,
            commands::cleaner_categories,
            commands::get_cleaner_config,
            commands::set_cleaner_config,
            #[cfg(target_os = "macos")]
            commands::spotify_now,
            #[cfg(target_os = "macos")]
            commands::spotify_control,
            #[cfg(target_os = "macos")]
            commands::spotify_history,
            #[cfg(target_os = "macos")]
            commands::spotify_history_export,
            #[cfg(target_os = "macos")]
            commands::spotify_top_artists,
            #[cfg(target_os = "macos")]
            commands::spotify_history_delete,
            #[cfg(target_os = "macos")]
            commands::spotify_history_clear,
            #[cfg(target_os = "macos")]
            commands::get_spotify_config,
            #[cfg(target_os = "macos")]
            commands::set_spotify_config,
            #[cfg(target_os = "macos")]
            commands::spotify_open_automation_settings,
            #[cfg(target_os = "macos")]
            commands::snitch_list_apps,
            #[cfg(target_os = "macos")]
            commands::snitch_connections,
            #[cfg(target_os = "macos")]
            commands::snitch_geolocate,
            #[cfg(target_os = "macos")]
            commands::snitch_activity,
            #[cfg(target_os = "macos")]
            commands::snitch_home,
            #[cfg(target_os = "macos")]
            commands::snitch_set_blocked,
            #[cfg(target_os = "macos")]
            commands::snitch_is_armed,
            #[cfg(target_os = "macos")]
            commands::snitch_arm,
            #[cfg(target_os = "macos")]
            commands::snitch_disarm,
            commands::mic_capture_start,
            commands::mic_capture_stop,
            commands::shazam_recognize,
            commands::shazam_listen,
            commands::lyrics_capture,
            commands::shazam_is_listening,
            commands::open_spotify,
            commands::shazam_history_list,
            commands::shazam_history_delete,
            commands::shazam_history_clear,
            commands::shazam_lyrics,
            commands::shazam_lyrics_translated,
            commands::translate_text,
            commands::list_memes,
            commands::copy_meme,
            commands::get_meme_dir,
            commands::get_md2pdf_footer,
            commands::set_md2pdf_footer,
            commands::get_md2pdf_smart,
            commands::set_md2pdf_smart,
            commands::set_meme_dir,
            commands::list_brightness_monitors,
            commands::get_monitor_brightness,
            commands::set_monitor_brightness,
            commands::set_edr_level,
            commands::get_ambient_light,
            commands::list_audio_outputs,
            commands::set_audio_output,
            commands::audio_route,
            commands::get_system_stats,
            commands::stats_top_processes,
            commands::get_stats_history,
            commands::get_uptime_secs,
            commands::color_loupe_data,
            commands::color_loupe_pick,
            commands::color_loupe_cancel,
            commands::color_loupe_pick_point,
            commands::automation_pick_point,
            commands::automation_list,
            commands::automation_save,
            commands::automation_delete,
            commands::automation_run,
            commands::automation_stop,
            commands::automation_status,
            commands::get_alarm_style,
            commands::set_alarm_style,
            commands::alarm_overlay_label,
            commands::stop_alarm,
            commands::track_start,
            commands::track_stop,
            commands::track_status,
            commands::track_set_paused,
            commands::track_get_day,
            commands::track_get_range,
            commands::track_slots,
            commands::track_bcsbook_preview,
            commands::track_push_bcsbook,
            commands::track_slots_range,
            commands::get_slot_config,
            commands::set_slot_config,
            commands::track_update_event,
            commands::track_delete_event,
            commands::track_merge_events,
            commands::track_set_category,
            commands::track_category_rules,
            commands::track_delete_category_rule,
            commands::track_distinct_categories,
            commands::track_set_project,
            commands::track_distinct_projects,
            commands::track_add_event,
            commands::track_cleanup_day,
            commands::track_cleanup_range,
            commands::track_clear_all,
            commands::track_export,
            commands::track_export_projects,
            commands::track_bridge_info,
            commands::track_bridge_regenerate,
            commands::track_export_extension,
            commands::get_timesheet_config,
            commands::set_timesheet_config,
            commands::hue_status,
            commands::hue_discover,
            commands::hue_set_bridge_ip,
            commands::hue_pair,
            commands::hue_forget,
            commands::hue_list_lights,
            commands::hue_set_light,
            commands::hue_set_all,
            commands::weather_fetch,
            commands::ip_fetch,
            commands::speedtest_run,
            commands::speedtest_running,
            commands::speedtest_history,
            commands::speedtest_clear_history,
            commands::pulse_live,
            commands::pulse_history,
            commands::get_pulse_config,
            commands::set_pulse_config,
            commands::fx_rates,
            commands::mailcheck_run,
            commands::btsniff_open_file,
            commands::btsniff_packet,
            commands::btsniff_stats,
            commands::btsniff_export_json,
            commands::btsniff_default_filename,
            commands::btsniff_sanitize_filename,
            commands::btsniff_setup_status,
            commands::btsniff_live_start,
            commands::btsniff_live_stop,
            commands::btsniff_live_pause,
            commands::btsniff_live_resume,
            commands::btsniff_live_clear,
            commands::btsniff_live_status,
            commands::btsniff_live_packet,
            commands::btsniff_live_export_json,
            commands::token_usage_fetch,
            commands::claude_limits_status,
            commands::set_claude_limits_poll,
            commands::get_limits_forecast_open,
            commands::set_limits_forecast_open,
            commands::retro_palettes,
            commands::retro_get_config,
            commands::retro_set_config,
            commands::retro_reset,
            commands::retro_presets,
            commands::retro_preset_save,
            commands::retro_preset_delete,
            commands::retro_preset_apply,
            commands::retro_select_palette,
            commands::retro_status,
            commands::retro_run,
            commands::retro_toggle_focus,
            commands::retro_toggle_lens,
            commands::retro_preview_start,
            commands::retro_preview_stop,
            commands::retro_open_permission,
            commands::iris_start,
            commands::iris_stop,
            commands::iris_status,
            commands::iris_set_threshold,
            commands::get_weather_config,
            commands::set_weather_config,
            commands::get_history_max,
            commands::db_space,
            commands::db_compact,
            commands::set_history_max,
            #[cfg(target_os = "macos")]
            commands::record_status,
            #[cfg(target_os = "macos")]
            commands::record_cli_path,
            #[cfg(target_os = "macos")]
            commands::record_open_hud,
            #[cfg(target_os = "macos")]
            commands::record_open_notes,
            #[cfg(target_os = "macos")]
            commands::record_close_notes,
            #[cfg(target_os = "macos")]
            commands::get_record_notes,
            #[cfg(target_os = "macos")]
            commands::set_record_notes,
            #[cfg(target_os = "macos")]
            commands::record_pick_source,
            #[cfg(target_os = "macos")]
            commands::record_pick_region,
            #[cfg(target_os = "macos")]
            commands::record_region_chosen,
            #[cfg(target_os = "macos")]
            commands::record_region_cancel,
            #[cfg(target_os = "macos")]
            commands::record_start,
            #[cfg(target_os = "macos")]
            commands::record_pause,
            #[cfg(target_os = "macos")]
            commands::record_resume,
            #[cfg(target_os = "macos")]
            commands::record_stop,
            #[cfg(target_os = "macos")]
            commands::record_cancel,
            #[cfg(target_os = "macos")]
            commands::record_list_projects,
            #[cfg(target_os = "macos")]
            commands::record_reveal_project,
            #[cfg(target_os = "macos")]
            commands::record_delete_project,
            #[cfg(target_os = "macos")]
            commands::record_rename_project,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::record_open_dialog,
            #[cfg(target_os = "macos")]
            commands::record_camera_devices,
            commands::record_mic_devices,
            commands::record_mic_meter_start,
            commands::record_mic_meter_stop,
            commands::record_mic_level,
            #[cfg(target_os = "macos")]
            commands::record_camera_preview_start,
            #[cfg(target_os = "macos")]
            commands::record_camera_preview_stop,
            #[cfg(target_os = "macos")]
            commands::record_camera_preview_frame,
            #[cfg(target_os = "macos")]
            commands::record_camera_auth,
            #[cfg(target_os = "macos")]
            commands::record_camera_request,
            #[cfg(target_os = "macos")]
            commands::record_open_camera_settings,
            #[cfg(target_os = "macos")]
            commands::get_record_config,
            #[cfg(target_os = "macos")]
            commands::set_record_config,
            #[cfg(target_os = "macos")]
            commands::get_record_shortcuts,
            #[cfg(target_os = "macos")]
            commands::set_record_shortcuts,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_open,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_current,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_update,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_seek,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_to_source,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_track_edge,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_to_programme,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_play,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_position,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_frame,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_resize,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_thumbs,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_auto_zoom,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_denoise,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_variant,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_autocut_suggest,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_transcribe,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_transcribe_cancel,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_segmentation_available,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_move_clip,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_duplicate_clip,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_import_take,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_voiceover_start,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_voiceover_stop,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_voiceover_cancel,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_assets,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_import_asset,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::record_presets_list,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::record_preset_save,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::record_preset_apply,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::record_preset_rename,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::record_preset_delete,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::record_preset_set_default,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::record_presets_reveal,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_export,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_export_info,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_export_cover,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_platform_presets,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_cancel_export,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_restart,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            commands::editor_close,
            commands::open_audio_swap_overlay,
            commands::audio_swap_get_selected_video,
            commands::audio_swap_probe,
            commands::audio_swap_ytdlp_available,
            commands::audio_swap_download_youtube,
            commands::audio_swap_apply,
            commands::audio_swap_cancel_overlay,
            commands::social_ytdlp_available,
            commands::social_download,
            commands::social_audio_proxy,
            commands::social_metadata,
            commands::zdf_page_videos,
            commands::transcribe_live_start,
            commands::meeting_start,
            commands::meeting_stop,
            commands::meeting_status,
            commands::meeting_set_source,
            commands::meeting_sessions,
            commands::get_meeting_config,
            commands::set_meeting_config,
            commands::ticker_update,
            commands::active_transcription,
            commands::transcribe_live_set_lang,
            commands::meeting_model_status,
            commands::meeting_model_download,
            commands::meeting_model_cancel,
            commands::meeting_input_devices,
            commands::meeting_displays,
            commands::transcribe_live_stop,
            commands::transcribe_live_status,
            commands::transcribe_live_cancel,
            commands::bench_plan,
            commands::bench_run,
            commands::bench_history,
            commands::bench_delete,
            commands::bench_import,
            commands::bench_export,
            commands::reveal_path,
            commands::trim_open_overlay,
            commands::trim_cancel_overlay,
            commands::trim_file_info,
            commands::trim_prepare_preview,
            commands::trim_apply,
            commands::brightness_open,
            commands::brightness_close,
            commands::get_screen_recording_status,
            commands::request_screen_recording_grant,
            commands::open_screen_recording_settings,
            commands::force_reset_screen_recording_grant,
            #[cfg(target_os = "linux")]
            commands::linux_scan_desktop_shortcuts,
            #[cfg(target_os = "linux")]
            commands::linux_apply_desktop_shortcuts,
            #[cfg(target_os = "linux")]
            commands::linux_web_hotkey_to_gsettings,
        ])
        .build(context)
        .expect("error while building Inspector Rust");

    // Hide from the Dock BEFORE the event loop starts — this is the call that
    // makes the launch flash-free. tao applies its DEFAULT activation policy
    // (Regular) at `applicationDidFinishLaunching`, and `set_activation_policy`
    // from inside `.setup()` lands only at the later `Ready` event (the runtime
    // is already taken by `run()`, so it's deferred) — one beat too late, so the
    // Dock icon flashes for a frame. Setting it on the BUILT app, while the
    // runtime is still present, writes tao's aux state before launch, so tao
    // applies Accessory directly and the icon never appears. Paired with
    // `LSUIElement` (the pre-launch bundle declaration) this is a truly
    // flash-free menu-bar-only start; the `.setup()` call remains as a
    // belt-and-braces re-assertion.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    app.run(|_app, event| {
        // Tear the boom audio engine down on quit so the system output is
        // never left muted (muted tap = our IOProc is the only path).
        if matches!(event, tauri::RunEvent::Exit) {
            automation::runner::cancel();
            // A text being read aloud stops with the app.
            tts::stop();
            // A running `record` take is finalised so its files stay usable.
            #[cfg(target_os = "macos")]
            record::session::shutdown(_app);
            // The editor: save pending edits, stop the render helper (a running export is
            // cancelled and its partial file removed).
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            record::editor_ipc::shutdown(_app);
            control::stop();
            if let Some(m) = _app.try_state::<adb::mirror::MirrorState>() {
                m.stop();
            }
            if let Some(l) = _app.try_state::<adb::logcat::LogcatState>() {
                l.stop();
            }
            if let Some(sh) = _app.try_state::<adb::shell::ShellState>() {
                sh.stop();
            }
            boom::shutdown();
            modkeys::shutdown();
            live_transcribe::restore_output();
            transcribe_client::shutdown();
        }
    });
}


/// Tray handle for "Retro-Overlay beenden" (enabled while the overlay runs).
pub struct RetroTrayItem(pub tauri::menu::MenuItem<tauri::Wry>);

/// The tray items whose text follows the app language, with their catalogue
/// key and an optional hotkey suffix. Rebuilt text is applied in place via
/// `set_text` ([`retranslate_tray`]), so the menu, its handler and the
/// managed item handles survive a language switch.
pub struct TrayTexts {
    items: Vec<(tauri::menu::MenuItem<tauri::Wry>, &'static str, Option<&'static str>)>,
    autostart: tauri::menu::CheckMenuItem<tauri::Wry>,
}

fn tray_hotkey(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

fn tray_text(key: &str, hotkey: Option<&str>) -> String {
    match hotkey {
        Some(h) => i18n::tf(key, &[("hotkey", h)]),
        None => i18n::t(key),
    }
}

fn autostart_key() -> &'static str {
    if cfg!(target_os = "windows") {
        "tray.autostart_windows"
    } else {
        "tray.autostart_login"
    }
}

/// Re-apply every tray label in the current language.
pub fn retranslate_tray(app: &tauri::AppHandle) {
    if let Some(texts) = app.try_state::<TrayTexts>() {
        for (item, key, hotkey) in &texts.items {
            let _ = item.set_text(tray_text(key, *hotkey));
        }
        let _ = texts.autostart.set_text(i18n::t(autostart_key()));
    }
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    // Both global shortcuts use literal Control on every OS since
    // v0.14.1 — the macOS glyph for Control is ⌃ (not ⌘).
    let mut texts: Vec<(tauri::menu::MenuItem<tauri::Wry>, &'static str, Option<&'static str>)> = Vec::new();
    let mut item = |id: &str, key: &'static str, hotkey: Option<&'static str>| -> tauri::Result<tauri::menu::MenuItem<tauri::Wry>> {
        let it = MenuItemBuilder::with_id(id, tray_text(key, hotkey)).build(app)?;
        texts.push((it.clone(), key, hotkey));
        Ok(it)
    };
    let open_item = item("open", "tray.open", Some("Ctrl+Space"))?;
    let settings_item = item("settings", "tray.settings", None)?;
    let snippets_item = item("snippets", "tray.snippets", None)?;
    let notes_item = item("notes", "tray.notes", None)?;
    let timesheet_item = item("timesheet", "tray.timesheet", None)?;
    let ocr_item = item("ocr", "tray.ocr", Some(tray_hotkey("⌃⇧O", "Ctrl+Shift+O")))?;
    let screenshot_item = item("screenshot", "tray.screenshot", Some(tray_hotkey("⌃⇧S", "Ctrl+Shift+S")))?;
    let color_item = item("color", "tray.color", Some(tray_hotkey("⌃⇧C", "Ctrl+Shift+C")))?;
    let record_item = item("record", "tray.record", Some(tray_hotkey("⌃⇧⌥S", "Ctrl+Shift+Alt+S")))?;
    // Finder/Explorer selection actions — macOS only (Automation-backed).
    #[cfg(target_os = "macos")]
    let finder_item = item("finder", "tray.finder", Some("⌃⇧F"))?;
    let pause_item = item("pause", "tray.pause", None)?;
    // Retro overlay emergency exit — only enabled while the overlay runs
    // (`retro::macos::emit_state` toggles it through the managed handle).
    let retro_item = MenuItemBuilder::with_id("retro_stop", i18n::t("tray.retro_stop"))
        .enabled(false)
        .build(app)?;
    texts.push((retro_item.clone(), "tray.retro_stop", None));
    app.manage(RetroTrayItem(retro_item.clone()));
    let clear_item = MenuItemBuilder::with_id("clear", i18n::t("tray.clear")).build(app)?;
    texts.push((clear_item.clone(), "tray.clear", None));
    // Live transcription (Apple Silicon): start/stop, sources, ticker. The
    // items are kept in a managed handle so `meeting_ui` can relabel them.
    let meeting = meeting_ui::build_tray_items(app)?;
    // Probe the current state on tray build so the checkmark reflects
    // reality at launch — including the case where the plist / registry
    // entry was created outside the app.
    let autostart_state = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart_item = CheckMenuItemBuilder::with_id("autostart", i18n::t(autostart_key()))
        .checked(autostart_state)
        .build(app)?;
    // The click handler needs to update the checkmark after toggling, so
    // keep a clone for the closure. `CheckMenuItem<R>` is a cheap handle.
    let autostart_item_for_handler = autostart_item.clone();
    let sep = PredefinedMenuItem::separator(app)?;
    let sep_ocr = PredefinedMenuItem::separator(app)?;
    let sep_manage = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", i18n::t("tray.quit")).build(app)?;
    texts.push((quit_item.clone(), "tray.quit", None));
    app.manage(TrayTexts { items: texts, autostart: autostart_item.clone() });

    let menu = MenuBuilder::new(app);
    // Top: open + navigate to tabs.
    let menu = menu.items(&[
        &open_item,
        &settings_item,
        &sep_manage,
        &snippets_item,
        &notes_item,
        &timesheet_item,
        &sep_ocr,
        // Capture / one-shot actions.
        &ocr_item,
        &screenshot_item,
        &color_item,
        &record_item,
    ]);
    #[cfg(target_os = "macos")]
    let menu = menu.item(&finder_item);
    let menu = match &meeting {
        Some(m) => menu.items(&[&m.sep, &m.toggle, &m.mic, &m.sys, &m.ticker, &m.open]),
        None => menu,
    };
    let menu = menu
        .items(&[
            &sep,
            &pause_item,
            &retro_item,
            &autostart_item,
            &clear_item,
            &sep2,
            &quit_item,
        ])
        .build()?;

    let mut tray_builder = TrayIconBuilder::with_id("main")
        .tooltip("Inspector Rust")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => cli_dispatch::dispatch(app, cli_dispatch::CliAction::TogglePopup),
            "settings" => {
                if let Err(e) = hotkey::show_popup(app) {
                    tracing::warn!("show popup for settings: {e:#}");
                }
                let _ = app.emit("open-settings-tab", ());
            }
            "timesheet" => hotkey::dispatch_action(app, hotkey::ActionId::Timesheet),
            "record" => hotkey::dispatch_action(app, hotkey::ActionId::Record),
            "finder" => hotkey::dispatch_action(app, hotkey::ActionId::Finder),
            "snippets" => {
                if let Err(e) = hotkey::show_popup(app) {
                    tracing::warn!("show popup for snippets: {e:#}");
                }
                let _ = app.emit("open-snippets-tab", ());
            }
            "notes" => {
                if let Err(e) = hotkey::show_popup(app) {
                    tracing::warn!("show popup for notes: {e:#}");
                }
                let _ = app.emit("open-notes-tab", ());
            }
            "ocr" => cli_dispatch::dispatch(app, cli_dispatch::CliAction::Ocr),
            "screenshot" => cli_dispatch::dispatch(app, cli_dispatch::CliAction::Screenshot),
            "color" => cli_dispatch::dispatch(app, cli_dispatch::CliAction::PickColor),
            "retro_stop" => crate::retro::control::stop_async(app),
            id if id.starts_with("meeting_") => meeting_ui::on_tray(app, id),
            "pause" => {
                if let Some(state) = app.try_state::<WatcherState>() {
                    let now = state.paused.load(Ordering::Relaxed);
                    state.paused.store(!now, Ordering::Relaxed);
                    let _ = app.emit("capture-state-changed", !now);
                }
            }
            "clear" => {
                // Native confirm — the tray menu has no UI surface of its own,
                // so we can't reuse the popup's `window.confirm` flow without
                // first showing the popup. A modal dialog keeps the user where
                // they are; the OK button is destructive on macOS / labeled
                // "Yes" on Windows.
                let app2 = app.clone();
                app.dialog()
                    .message(i18n::t("tray.clear_confirm"))
                    .title("Inspector Rust")
                    .kind(MessageDialogKind::Warning)
                    .buttons(MessageDialogButtons::OkCancelCustom(
                        i18n::t("tray.clear_confirm_ok"),
                        i18n::t("tray.clear_confirm_cancel"),
                    ))
                    .show(move |confirmed| {
                        if !confirmed {
                            return;
                        }
                        if let Some(db) = app2.try_state::<db::DbHandle>() {
                            if let Err(e) = db::clear(&db) {
                                tracing::warn!("clear: {e:#}");
                            }
                            let _ = app2.emit("clipboard-changed", ());
                        }
                    });
            }
            "autostart" => {
                let am = app.autolaunch();
                let was_enabled = am.is_enabled().unwrap_or(false);
                let res = if was_enabled {
                    am.disable()
                } else {
                    am.enable()
                };
                match res {
                    Ok(()) => {
                        // Read back what the OS now reports (rather than
                        // trusting `!was_enabled` — guards against the
                        // toggle silently failing without an Err return).
                        let now = am.is_enabled().unwrap_or(!was_enabled);
                        let _ = autostart_item_for_handler.set_checked(now);
                        let _ = app.emit("autostart-changed", now);
                    }
                    Err(e) => tracing::warn!("autostart toggle: {e:#}"),
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        });
    // Monochrome fedora tray icon. On **macOS** it's set as a *template* image,
    // so the system inverts it for light/dark menu bars automatically (the
    // silhouette is the alpha channel). On Windows/Linux it shows as-is. Falls
    // back to the bundled app icon if the embedded PNG can't be decoded —
    // never panic at startup over a cosmetic tray icon.
    match tauri::image::Image::from_bytes(include_bytes!("../assets/tray-hat.png")) {
        Ok(icon) => {
            tray_builder = tray_builder.icon(icon);
            #[cfg(target_os = "macos")]
            {
                tray_builder = tray_builder.icon_as_template(true);
            }
        }
        Err(e) => {
            tracing::warn!("tray hat icon failed to load ({e}); using the app icon");
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
        }
    }
    let _tray = tray_builder.build(app)?;

    Ok(())
}

#[cfg(test)]
mod tray_icon_tests {
    //! The menu-bar hat is an ASSET, so nothing else can catch a bad one: a
    //! coloured or edge-to-edge icon still decodes and still ships. These pin
    //! the properties that make it a correct macOS template image.
    const ICON: &[u8] = include_bytes!("../assets/tray-hat.png");

    fn decoded() -> image::RgbaImage {
        image::load_from_memory(ICON)
            .expect("tray icon must decode")
            .to_rgba8()
    }

    #[test]
    fn the_icon_is_one_menu_bar_square_at_2x() {
        // Measured on the machine, not guessed: NSStatusBar.system.thickness
        // is 22.0 pt, so the icon square is 22 pt → 44 px at @2x.
        let img = decoded();
        assert_eq!(img.dimensions(), (44, 44));
    }

    #[test]
    fn the_shape_lives_in_the_alpha_channel_only() {
        // ⚠️ This is what "template image" MEANS: macOS ignores the colour and
        // renders the alpha, tinting it for the light/dark bar and the
        // highlighted state. A colourful icon would come out as a flat blob,
        // and hard-coding a light/dark colour here could never work.
        let img = decoded();
        let mut seen = std::collections::HashSet::new();
        for p in img.pixels() {
            if p.0[3] > 0 {
                seen.insert((p.0[0], p.0[1], p.0[2]));
            }
        }
        assert_eq!(seen.len(), 1, "every visible pixel must share one colour");
        assert!(img.pixels().any(|p| p.0[3] == 0), "needs transparent area");
        assert!(img.pixels().any(|p| p.0[3] == 255), "needs opaque area");
    }

    #[test]
    fn the_glyph_keeps_air_around_it_and_does_not_touch_the_edge() {
        // A menu-bar glyph sits INSIDE its square. The previous hat spanned
        // 21 of the 22 pt — one pixel of air a side — and looked cramped
        // between its neighbours.
        let img = decoded();
        let (w, h) = img.dimensions();
        let solid = |x: u32, y: u32| img.get_pixel(x, y).0[3] > 128;
        let mut min_x = w;
        let mut max_x = 0;
        for y in 0..h {
            for x in 0..w {
                if solid(x, y) {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
        assert!(min_x >= 3, "left padding too small: {min_x} px");
        assert!(w - 1 - max_x >= 3, "right padding too small");
        let width_pt = (max_x - min_x + 1) as f32 / 2.0;
        assert!(
            (17.0..=19.0).contains(&width_pt),
            "glyph should be ~18 pt wide, is {width_pt}"
        );
    }
}

/// The macOS shell must declare itself a **menu-bar agent** (`LSUIElement`), or
/// macOS gives it a Dock icon and a launch-time Dock flash — the app is
/// tray-only, so that is a regression. The key is merged into the bundle's
/// `Info.plist` by the Tauri v2 bundler from `macos/src-tauri/Info.plist`
/// (both the install script's build and `pnpm build:macos` DMGs go through it),
/// which is why the runtime `set_activation_policy(Accessory)` alone is not
/// enough — that only takes effect at the Ready event, after the flash.
///
/// macOS-only on purpose: the `include_str!` reaches into the sibling macOS
/// shell crate, so gating the whole module keeps the Linux/Windows builds from
/// depending on that path.
#[cfg(all(test, target_os = "macos"))]
mod agent_app_tests {
    // Relative to core/rust-lib/src/ → repo root → the macOS shell.
    const INFO_PLIST: &str = include_str!("../../../macos/src-tauri/Info.plist");

    #[test]
    fn the_macos_bundle_is_declared_a_menu_bar_agent() {
        // The key AND its true value, tolerant of plutil's whitespace: a bare
        // `<key>LSUIElement</key>` with a `<false/>` under it would be worse
        // than nothing (it would look handled while showing the Dock icon).
        let body = INFO_PLIST
            .split("<key>LSUIElement</key>")
            .nth(1)
            .expect("Info.plist must declare LSUIElement");
        let next_tag = body.trim_start();
        assert!(
            next_tag.starts_with("<true/>"),
            "LSUIElement must be <true/> (agent app), found: {}",
            &next_tag[..next_tag.len().min(24)]
        );
    }
}
