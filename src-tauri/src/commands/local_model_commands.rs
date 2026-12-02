//! Local models (Ollama) for Preferences → Local models. Everything that
//! touches the network or the disk runs off the main thread: on Windows a
//! synchronous command holds the webview's IPC while it runs.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::Emitter;

use crate::local_models::{self, catalog, hardware, install, models_dir, ollama, opencode_config};

/// The event a download's progress goes out on.
const PULL_EVENT: &str = "local-model-pull";

async fn off_main<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task).await.map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn local_status() -> Result<local_models::LocalStatus, String> {
    off_main(local_models::status).await
}

/// What the status bar's Ollama item shows: whether it answers and what it
/// has in memory. Cheap (two quick calls), unlike `local_status`, which
/// measures the models folder.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Brief {
    pub running: bool,
    pub loaded: Vec<ollama::Loaded>,
}

#[tauri::command]
pub async fn local_brief() -> Result<Brief, String> {
    off_main(|| {
        let host = local_models::host();
        let running = ollama::version(&host).is_some();
        Brief { running, loaded: if running { ollama::loaded(&host) } else { Vec::new() } }
    })
    .await
}

#[tauri::command]
pub async fn local_hardware() -> Result<hardware::Hardware, String> {
    off_main(hardware::detect).await
}

#[tauri::command]
pub async fn local_disks() -> Result<Vec<hardware::Disk>, String> {
    off_main(hardware::disks).await
}

#[tauri::command]
pub fn local_catalog() -> Vec<catalog::CatalogEntry> {
    catalog::entries()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Models {
    pub models: Vec<ollama::LocalModel>,
    /// Their names, for the ones in memory right now.
    pub loaded: Vec<ollama::Loaded>,
}

#[tauri::command]
pub async fn local_models() -> Result<Models, String> {
    off_main(|| {
        let host = local_models::host();
        let models = ollama::models(&host)?;
        Ok(Models { models, loaded: ollama::loaded(&host) })
    })
    .await?
}

/// What a Linux user runs to install Ollama (it asks for their password).
#[tauri::command]
pub fn local_install_command() -> String {
    install::LINUX_INSTALL.to_string()
}

#[tauri::command]
pub async fn local_install(app: tauri::AppHandle, dir: String) -> Result<String, String> {
    off_main(move || install::install(&app, &dir)).await?
}

#[tauri::command]
pub fn local_cancel_install() {
    install::cancel();
}

#[tauri::command]
pub async fn local_start() -> Result<(), String> {
    off_main(|| {
        install::start()?;
        opencode_config::refresh();
        Ok(())
    })
    .await?
}

/// Stops this computer's Ollama (tray app and server). It starts again with
/// Windows/macOS login as before, or with `local_start`.
#[tauri::command]
pub async fn local_stop() -> Result<(), String> {
    if !crate::local_models::host_is_local() {
        return Err(crate::i18n::tr(crate::i18n::Msg::LocalRemoteStop));
    }
    off_main(install::stop).await
}

fn pulls() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    static PULLS: std::sync::OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = std::sync::OnceLock::new();
    PULLS.get_or_init(Default::default)
}

/// Downloads `model`, reporting progress on `local-model-pull`. Ends when
/// it's done, failed or cancelled.
#[tauri::command]
pub async fn local_pull(app: tauri::AppHandle, model: String) -> Result<(), String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut pulls = pulls().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if pulls.contains_key(&model) {
            return Ok(());
        }
        pulls.insert(model.clone(), cancel.clone());
    }
    let name = model.clone();
    let result = off_main(move || {
        let host = local_models::host();
        let result = ollama::pull(&host, &name, &cancel, |progress| {
            let _ = app.emit(PULL_EVENT, progress);
        });
        if result.is_ok() {
            opencode_config::refresh();
        }
        result
    })
    .await;
    pulls().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&model);
    result?
}

#[tauri::command]
pub fn local_cancel_pull(model: String) {
    if let Some(cancel) = pulls().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&model) {
        cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
pub async fn local_delete(model: String) -> Result<(), String> {
    off_main(move || {
        ollama::delete(&local_models::host(), &model)?;
        opencode_config::refresh();
        Ok(())
    })
    .await?
}

/// Makes the variant of `model` with `context` tokens that agents run on,
/// and returns its name.
#[tauri::command]
pub async fn local_set_context(model: String, context: u32) -> Result<String, String> {
    off_main(move || {
        let context = context.clamp(4096, 262_144);
        let name = ollama::create_variant(&local_models::host(), &model, context)?;
        opencode_config::refresh();
        Ok(name)
    })
    .await?
}

/// Makes `dir` the models folder, moving the downloaded models there when
/// `move_existing`. Progress goes out on `local-model-move`.
#[tauri::command]
pub async fn local_set_models_dir(app: tauri::AppHandle, dir: String, move_existing: bool) -> Result<String, String> {
    off_main(move || models_dir::relocate(&app, &dir, move_existing)).await?
}

#[tauri::command]
pub fn local_cancel_move() {
    models_dir::cancel();
}

/// Ollama's own default models folder, for the picker's "reset".
#[tauri::command]
pub fn local_default_models_dir() -> String {
    models_dir::default_dir().display().to_string()
}
