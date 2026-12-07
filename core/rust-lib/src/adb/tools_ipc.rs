//! IPC for the popup's controls, apps, install and mirroring (v0.284.0).
//! Every command that spawns adb or scrcpy is async + `spawn_blocking`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;
use tauri::State;

use super::apps::{self, AppDetail, Permission};
use super::control::{self, ControlState};
use super::mirror::{MirrorInfo, MirrorOptions, MirrorState, SETTING as MIRROR_SETTING};
use crate::db::DbHandle;
use crate::settings;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("adb task: {e}"))?
}

#[tauri::command]
pub async fn adb_controls(serial: String) -> Result<ControlState, String> {
    blocking(move || control::read_state(&serial)).await
}

#[tauri::command]
pub async fn adb_control_set(serial: String, what: String, value: i64) -> Result<ControlState, String> {
    blocking(move || control::set_and_read(&serial, &what, value)).await
}

#[tauri::command]
pub async fn adb_reboot(serial: String, mode: String) -> Result<(), String> {
    blocking(move || control::reboot(&serial, &mode)).await
}

#[tauri::command]
pub async fn adb_open_url(serial: String, url: String) -> Result<String, String> {
    blocking(move || control::open_url(&serial, url.trim())).await
}

#[derive(Serialize)]
pub struct AppDetails {
    pub details: BTreeMap<String, AppDetail>,
    pub disabled: Vec<String>,
}

#[tauri::command]
pub async fn adb_app_details(serial: String) -> Result<AppDetails, String> {
    blocking(move || {
        Ok(AppDetails {
            disabled: apps::disabled_packages(&serial).unwrap_or_default(),
            details: apps::package_details(&serial)?,
        })
    })
    .await
}

#[tauri::command]
pub async fn adb_permissions(serial: String, package: String) -> Result<Vec<Permission>, String> {
    blocking(move || apps::permissions(&serial, &package)).await
}

#[tauri::command]
pub async fn adb_permission_set(
    serial: String,
    package: String,
    permission: String,
    grant: bool,
) -> Result<Vec<Permission>, String> {
    blocking(move || apps::set_permission(&serial, &package, &permission, grant)).await
}

#[tauri::command]
pub async fn adb_app_extra(serial: String, action: String, package: String) -> Result<String, String> {
    blocking(move || apps::extra_action(&serial, &action, &package)).await
}

#[tauri::command]
pub async fn adb_bg_restricted(serial: String, package: String) -> Result<Option<bool>, String> {
    blocking(move || apps::bg_restricted(&serial, &package)).await
}

/// Pull every APK of the app into Downloads and show it in the Finder.
#[tauri::command]
pub async fn adb_apk_backup(serial: String, package: String) -> Result<String, String> {
    let path = blocking(move || apps::backup_apk(&serial, &package)).await?;
    crate::commands::reveal_in_file_manager(&path);
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn adb_install(serial: String, paths: Vec<String>) -> Result<(), String> {
    blocking(move || {
        let inputs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        apps::install(&serial, &inputs)
    })
    .await
}

fn mirror_options(db: &DbHandle) -> MirrorOptions {
    settings::get(db, MIRROR_SETTING)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub async fn adb_mirror_info(db: State<'_, DbHandle>, mirror: State<'_, MirrorState>) -> Result<MirrorInfo, String> {
    let mut info = mirror.info();
    info.options = Some(mirror_options(&db));
    Ok(info)
}

/// Remember the options and start scrcpy. Returns the recording path when
/// recording is on.
#[tauri::command]
pub async fn adb_mirror_start(
    db: State<'_, DbHandle>,
    mirror: State<'_, MirrorState>,
    serial: String,
    options: MirrorOptions,
) -> Result<Option<String>, String> {
    let json = serde_json::to_string(&options).map_err(|e| e.to_string())?;
    settings::set(&db, MIRROR_SETTING, &json).map_err(|e| e.to_string())?;
    mirror
        .start(&serial, &options)
        .map(|p| p.map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn adb_mirror_stop(mirror: State<'_, MirrorState>) {
    mirror.stop();
}
