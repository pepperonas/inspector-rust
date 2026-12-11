//! Tauri commands for `music`. Every command that touches the disk, the
//! network or a child process runs on the blocking pool. The IPCs exist on
//! every platform and answer `music.unsupported` off Apple Silicon.

use super::setup::{self, Control, Layout, SetupProgress, Step};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

pub const SETUP_EVENT: &str = "music-setup";

static CONTROL: Control = Control::new();
/// The running setup's last progress (`None` = none running) and the last
/// failure (kept until the next start).
static RUNNING: Mutex<Option<SetupProgress>> = Mutex::new(None);
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SetupStatus {
    Ready,
    Missing { plan: Vec<Step>, need_bytes: u64, download_bytes: u64 },
    Running { progress: SetupProgress },
    Failed { error: String, message: String, plan: Vec<Step>, need_bytes: u64, download_bytes: u64 },
}

#[derive(Debug, Clone, Serialize)]
pub struct MusicStatus {
    pub supported: bool,
    pub setup: Option<SetupStatus>,
    pub free_bytes: Option<u64>,
    /// 1 normal, 2 warn, 4 critical.
    pub pressure: Option<u8>,
    /// Bytes the start needs free on top of the plan.
    pub reserve_bytes: u64,
    /// Used space (settings): environment and weights.
    pub env_bytes: u64,
    pub weights_bytes: u64,
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

fn layout() -> Result<Layout, String> {
    if !super::supported() {
        return Err("music.unsupported".into());
    }
    Layout::current().ok_or_else(|| "music.no_data_dir".into())
}

fn status_now(with_sizes: bool) -> MusicStatus {
    let free = super::free_bytes();
    let mut st = MusicStatus {
        supported: super::supported(),
        setup: None,
        free_bytes: free,
        pressure: super::pressure(),
        reserve_bytes: super::MIN_FREE_RESERVE,
        env_bytes: 0,
        weights_bytes: 0,
    };
    let Ok(l) = layout() else { return st };
    if with_sizes {
        st.env_bytes = setup::dir_size(&l.root.join("env")) + setup::dir_size(&l.root.join("python"));
        st.weights_bytes = setup::dir_size(&l.checkpoints);
    }
    if let Some(p) = RUNNING.lock().ok().and_then(|g| g.clone()) {
        st.setup = Some(SetupStatus::Running { progress: p });
        return st;
    }
    let plan = setup::SetupPlan::from_probe(&setup::inspect(&l));
    let need = setup::space_needed(&plan);
    let dl = setup::download_needed(&plan);
    let failed = LAST_ERROR.lock().ok().and_then(|g| g.clone());
    st.setup = Some(match (plan.is_empty(), failed) {
        (true, _) => SetupStatus::Ready,
        (false, Some(error)) => SetupStatus::Failed {
            message: super::user_error(&error),
            error,
            plan,
            need_bytes: need,
            download_bytes: dl,
        },
        (false, None) => SetupStatus::Missing { plan, need_bytes: need, download_bytes: dl },
    });
    st
}

/// `with_sizes` walks the environment and weights folders (settings only).
#[tauri::command]
pub async fn music_status(with_sizes: Option<bool>) -> Result<MusicStatus, String> {
    blocking(move || Ok(status_now(with_sizes.unwrap_or(false)))).await
}

/// Starts the setup in the background (`music-setup` events). Refuses while
/// one runs or when the disk is too full.
#[tauri::command]
pub async fn music_setup_start(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        let l = layout()?;
        let mut running = RUNNING.lock().map_err(|_| "music.busy".to_string())?;
        if running.is_some() {
            return Err("music.busy".into());
        }
        let plan = setup::SetupPlan::from_probe(&setup::inspect(&l));
        if plan.is_empty() {
            return Ok(());
        }
        let free = super::free_bytes().unwrap_or(u64::MAX);
        if !setup::may_start(&plan, free) {
            return Err("music.disk_low".into());
        }
        CONTROL.cancel.store(false, Ordering::SeqCst);
        if let Ok(mut e) = LAST_ERROR.lock() {
            *e = None;
        }
        let first = SetupProgress {
            step: plan[0].id().into(),
            steps: plan.len() as u32,
            state: "running".into(),
            ..Default::default()
        };
        *running = Some(first);
        drop(running);
        std::thread::Builder::new()
            .name("ir-music-setup".into())
            .spawn(move || {
                let mut last_emit = std::time::Instant::now() - std::time::Duration::from_secs(1);
                let mut on = |p: SetupProgress| {
                    if let Ok(mut g) = RUNNING.lock() {
                        *g = Some(p.clone());
                    }
                    // Throttle byte progress; a step start always passes.
                    if p.done == 0 || last_emit.elapsed() > std::time::Duration::from_millis(150) {
                        last_emit = std::time::Instant::now();
                        let _ = app.emit(SETUP_EVENT, &p);
                    }
                };
                let result = setup::run(&l, &plan, &CONTROL, &mut on);
                let mut end = RUNNING.lock().ok().and_then(|g| g.clone()).unwrap_or_default();
                match &result {
                    Ok(()) => end.state = "done".into(),
                    Err(e) if e == "music.cancelled" => end.state = "cancelled".into(),
                    Err(e) => {
                        end.state = "failed".into();
                        end.error = Some(super::user_error(e));
                        if let Ok(mut g) = LAST_ERROR.lock() {
                            *g = Some(e.clone());
                        }
                        tracing::warn!("music setup failed at {}: {e}", end.step);
                    }
                }
                if let Ok(mut g) = RUNNING.lock() {
                    *g = None;
                }
                let _ = app.emit(SETUP_EVENT, &end);
            })
            .map_err(|_| "music.spawn_failed".to_string())?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn music_setup_cancel() -> Result<(), String> {
    blocking(|| {
        CONTROL.cancel.store(true, Ordering::SeqCst);
        CONTROL.stop_child();
        Ok(())
    })
    .await
}

fn refuse_while_running() -> Result<(), String> {
    if RUNNING.lock().map(|g| g.is_some()).unwrap_or(true) {
        return Err("music.busy".into());
    }
    Ok(())
}

/// Removes `music/{env,python,bin,src,cache}` — never weights or the library.
#[tauri::command]
pub async fn music_env_remove() -> Result<(), String> {
    blocking(|| {
        refuse_while_running()?;
        setup::remove_env(&layout()?)
    })
    .await
}

#[tauri::command]
pub async fn music_weights_remove() -> Result<(), String> {
    blocking(|| {
        refuse_while_running()?;
        setup::remove_weights(&layout()?)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_serialises_with_a_state_tag() {
        let s = SetupStatus::Missing { plan: vec![Step::Uv, Step::Probe], need_bytes: 1, download_bytes: 2 };
        let v = serde_json::to_value(s).unwrap();
        assert_eq!(v["state"], "missing");
        assert_eq!(v["plan"][0]["step"], "uv");
        let r = serde_json::to_value(SetupStatus::Ready).unwrap();
        assert_eq!(r["state"], "ready");
    }
}
