// Tauri command surface - a 1:1 mapping of the Electron ipcMain handlers.
// Every command returns the same JSON shape the renderer expects, so the
// unchanged UI modules (chat.js, studio.js, models.js, ...) work as-is.

use crate::agent;
use crate::catalog;
use crate::downloads;
use crate::enginepack;
use crate::engines;
use crate::gguf;
use crate::hardware;
use crate::logging;
use crate::mirage;
use crate::paths;
use crate::settings::{self, SettingsState};
use crate::downloads::DownloadJobs;
use serde_json::{json, Value};

#[tauri::command]
pub fn catalog() -> Value {
    catalog::catalog()
}

#[tauri::command]
pub async fn models_list() -> Result<Value, String> {
    Ok(tauri::async_runtime::spawn_blocking(downloads::list_installed).await.map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub async fn models_download(app: tauri::AppHandle, state: tauri::State<'_, DownloadJobs>, id: String) -> Result<Value, String> {
    logging::log(&format!("download requested: {id}"));
    let jobs = state.0.clone();
    Ok(tauri::async_runtime::spawn_blocking(move || downloads::download_model(app, &jobs, &id))
        .await
        .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub fn models_cancel(state: tauri::State<'_, DownloadJobs>, id: String) -> Value {
    downloads::cancel(&state, &id)
}

#[tauri::command]
pub fn models_delete(id: String) -> Value {
    downloads::delete_model(&id)
}

#[tauri::command]
pub async fn models_add_local(path: String, mmproj: Option<String>) -> Result<Value, String> {
    Ok(tauri::async_runtime::spawn_blocking(move || downloads::add_local(&path, mmproj))
        .await
        .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub fn models_set_mmproj(id: String, mmproj: String) -> Value {
    downloads::set_mmproj(&id, &mmproj)
}

#[tauri::command]
pub async fn models_pick_file(filters: Option<Value>) -> Result<Option<String>, String> {
    let mut dialog = rfd::FileDialog::new();
    let filter_list = filters.and_then(|f| f.as_array().cloned());
    if let Some(filters) = filter_list {
        for f in &filters {
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("Files");
            let exts: Vec<String> = f
                .get("extensions")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|e| e.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            if !exts.is_empty() {
                let exts_ref: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
                dialog = dialog.add_filter(name, &exts_ref);
            }
        }
    } else {
        dialog = dialog.add_filter("GGUF models", &["gguf"]);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.pick_file())
        .await
        .map_err(|e| format!("{e}"))?;
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn models_inspect(path: String) -> Value {
    let info = gguf::inspect_gguf(&path);
    json!({ "ok": true, "info": info })
}

// ---------------- mirage (built-in vision engine) ----------------

#[tauri::command]
pub fn mirage_status() -> Value {
    mirage::status()
}

#[tauri::command]
pub async fn mirage_describe(data_url: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || mirage::describe(&data_url))
        .await
        .map_err(|e| format!("{e}"))?
}

// ---------------- chat engine ----------------

#[tauri::command]
pub async fn engine_start_llm(app: tauri::AppHandle, opts: Value) -> Result<Value, String> {
    let model_path = opts.get("modelPath").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mmproj_path = opts.get("mmprojPath").and_then(|v| v.as_str()).map(|s| s.to_string());
    let model_info = opts.get("modelInfo").cloned().unwrap_or(json!({}));
    let ctx_size = opts.get("ctxSize").and_then(|v| v.as_f64()).map(|v| v as u32);
    logging::log(&format!("engine_start_llm: {model_path}"));
    Ok(tauri::async_runtime::spawn_blocking(move || {
        engines::start_llm(app, engines::StartOpts { model_path, mmproj_path, model_info, ctx_size })
    })
    .await
    .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub fn engine_stop_llm(app: tauri::AppHandle) -> Value {
    engines::stop_llm(&app)
}

#[tauri::command]
pub fn engine_llama_status() -> Value {
    engines::llama_status()
}

#[tauri::command]
pub async fn engine_chat(
    app: tauri::AppHandle,
    messages: Value,
    opts: Option<Value>,
) -> Result<Value, String> {
    logging::log("chat: streaming request");
    Ok(tauri::async_runtime::spawn_blocking(move || engines::chat(app, messages, opts))
        .await
        .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub fn engine_chat_stop() -> Value {
    engines::chat_stop()
}

// ---------------- agent mode ----------------

#[tauri::command]
pub async fn agent_run(app: tauri::AppHandle, messages: Value, opts: Option<Value>) -> Result<Value, String> {
    logging::log("agent_run: starting tool loop");
    Ok(tauri::async_runtime::spawn_blocking(move || agent::run(app, messages, opts))
        .await
        .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub fn agent_stop() -> Value {
    engines::chat_stop()
}

// ---------------- projects ----------------

#[tauri::command]
pub async fn projects_pick_folder() -> Result<Option<String>, String> {
    let dialog = rfd::FileDialog::new();
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.pick_folder())
        .await
        .map_err(|e| format!("{e}"))?;
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn projects_scan(root: String) -> Value {
    agent::scan_project(&root)
}

#[tauri::command]
pub fn projects_read_file(root: String, path: String) -> Value {
    agent::read_project_file(&root, &path)
}

// ---------------- image engine ----------------

#[tauri::command]
pub async fn engine_start_sd(app: tauri::AppHandle, entry: Value) -> Result<Value, String> {
    logging::log("engine_start_sd");
    Ok(tauri::async_runtime::spawn_blocking(move || engines::start_sd(app, entry))
        .await
        .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub fn engine_stop_sd(app: tauri::AppHandle) -> Value {
    engines::stop_sd(&app)
}

#[tauri::command]
pub fn engine_sd_status() -> Value {
    engines::sd_status()
}

#[tauri::command]
pub async fn engine_sd_gen(params: Value) -> Result<Value, String> {
    Ok(tauri::async_runtime::spawn_blocking(move || match engines::sd_gen(&params) {
        Ok(v) => json!({ "ok": true, "jobId": v.get("job_id").cloned().unwrap_or(Value::Null) }),
        Err(e) => json!({ "ok": false, "error": e }),
    })
    .await
    .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub async fn engine_sd_job(job_id: String) -> Result<Value, String> {
    let port = {
        let engines = engines::lock();
        match &engines.sd {
            Some(p) => p.port,
            None => return Ok(json!({ "ok": false, "error": "not running" })),
        }
    };
    Ok(tauri::async_runtime::spawn_blocking(move || {
        match crate::httpx::get_json(port, &format!("/sdcpp/v1/jobs/{job_id}")) {
            Ok(reply) => json!({ "ok": true, "job": reply.json }),
            Err(e) => json!({ "ok": false, "error": e }),
        }
    })
    .await
    .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub async fn engine_sd_cancel(job_id: String) -> Result<Value, String> {
    let port = {
        let engines = engines::lock();
        match &engines.sd {
            Some(p) => p.port,
            None => return Ok(json!({ "ok": false })),
        }
    };
    Ok(tauri::async_runtime::spawn_blocking(move || {
        let _ = crate::httpx::post_json(port, &format!("/sdcpp/v1/jobs/{job_id}/cancel"), &json!({}));
        json!({ "ok": true })
    })
    .await
    .map_err(|e| format!("{e}"))?)
}

#[tauri::command]
pub async fn engine_sd_caps() -> Result<Value, String> {
    let port = {
        let engines = engines::lock();
        match &engines.sd {
            Some(p) => p.port,
            None => return Ok(json!({ "ok": false })),
        }
    };
    Ok(tauri::async_runtime::spawn_blocking(move || {
        match crate::httpx::get_json(port, "/sdcpp/v1/capabilities") {
            Ok(reply) => json!({ "ok": true, "caps": reply.json }),
            Err(e) => json!({ "ok": false, "error": e }),
        }
    })
    .await
    .map_err(|e| format!("{e}"))?)
}

// ---------------- hardware & settings ----------------

#[tauri::command]
pub async fn hw_detect() -> Result<Value, String> {
    Ok(tauri::async_runtime::spawn_blocking(hardware::detect).await.map_err(|e| format!("{e}"))?)
}

// ---------------- CUDA engine pack (optional NVIDIA accelerator) ----------------

#[tauri::command]
pub fn engine_pack_status() -> Value {
    enginepack::status()
}

#[tauri::command]
pub fn engine_pack_install(app: tauri::AppHandle) -> Value {
    enginepack::install(app)
}

#[tauri::command]
pub fn engine_pack_cancel() -> Value {
    enginepack::cancel()
}

#[tauri::command]
pub fn engine_pack_remove() -> Value {
    enginepack::remove()
}

#[tauri::command]
pub fn settings_get(state: tauri::State<'_, SettingsState>) -> Value {
    settings::get(&state).to_json()
}

#[tauri::command]
pub fn settings_set(state: tauri::State<'_, SettingsState>, s: Value) -> Value {
    settings::set(&state, &s).to_json()
}

// ---------------- misc ----------------

#[tauri::command]
pub fn app_save_image(b64: String, name: Option<String>) -> Value {
    use base64::Engine as _;
    let dir = paths::pictures_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return json!({ "ok": false, "error": format!("{e}") });
    }
    let name = name.unwrap_or_else(|| format!("image-{}.png", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)));
    let path = dir.join(&name);
    match base64::engine::general_purpose::STANDARD.decode(b64.as_bytes()) {
        Ok(bytes) => match std::fs::write(&path, bytes) {
            Ok(()) => json!({ "path": path.to_string_lossy().to_string(), "folder": dir.to_string_lossy().to_string() }),
            Err(e) => json!({ "ok": false, "error": format!("{e}") }),
        },
        Err(e) => json!({ "ok": false, "error": format!("{e}") }),
    }
}

#[tauri::command]
pub fn app_open_folder(p: Option<String>) -> Value {
    let target = p.unwrap_or_else(|| paths::pictures_dir().to_string_lossy().to_string());
    open_in_explorer(&target);
    json!({ "ok": true })
}

#[tauri::command]
pub fn app_open_path(p: String) -> Value {
    show_in_explorer(&p);
    json!({ "ok": true })
}

fn open_in_explorer(path: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("explorer.exe")
            .arg(path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

fn show_in_explorer(path: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("explorer.exe")
            .arg(format!("/select,{path}"))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        open_in_explorer(path);
    }
}

#[tauri::command]
pub fn app_paths() -> Value {
    json!({
        "models": paths::models_dir().to_string_lossy().to_string(),
        "pictures": paths::pictures_dir().to_string_lossy().to_string(),
        "userData": paths::data_root().to_string_lossy().to_string(),
        "engines": {
            "llama": paths::engines_llama_dir().to_string_lossy().to_string(),
            "sd": paths::engines_sd_dir().to_string_lossy().to_string()
        }
    })
}
