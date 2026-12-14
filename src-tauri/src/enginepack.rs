// v4.7.0 - Optional CUDA engine pack.
//
// The installer ships the Vulkan build of llama.cpp (runs on NVIDIA, AMD and
// Intel). NVIDIA laptops get noticeably faster with the official CUDA 12.4
// build - but it needs the CUDA runtime DLLs (~730 MB), far too big to bundle
// in the setup.exe. Instead the Hardware tab offers a one-click download:
// this module fetches the two official zips (resumable, cancelable, same
// downloader as models) and unpacks them into engines\llama-cuda. The engine
// starter picks that build automatically whenever it is present AND an
// NVIDIA GPU is detected, and falls back to Vulkan on any failure.

use crate::engines;
use crate::httpx;
use crate::logging;
use crate::paths;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

// Pinned to the SAME llama.cpp release the app bundles (b13171).
pub const LLAMA_CUDA_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b13171/llama-b13171-bin-win-cuda-12.4-x64.zip";
pub const CUDART_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b13171/cudart-llama-bin-win-cuda-12.4-x64.zip";
pub const PACK_BUILD: &str = "b13171 (CUDA 12.4)";

fn cancel_flag() -> &'static AtomicBool {
    static CANCEL: OnceLock<AtomicBool> = OnceLock::new();
    CANCEL.get_or_init(|| AtomicBool::new(false))
}

fn busy_flag() -> &'static AtomicBool {
    static BUSY: OnceLock<AtomicBool> = OnceLock::new();
    BUSY.get_or_init(|| AtomicBool::new(false))
}

fn emit(app: &tauri::AppHandle, payload: Value) {
    use tauri::Emitter;
    let _ = app.emit("engine-pack", payload);
}

pub fn status() -> Value {
    json!({
        "installed": engines::cuda_installed(),
        "nvidia": engines::nvidia_present(),
        "busy": busy_flag().load(Ordering::SeqCst),
        "build": PACK_BUILD,
    })
}

pub fn cancel() -> Value {
    cancel_flag().store(true, Ordering::SeqCst);
    json!({ "ok": true })
}

pub fn remove() -> Value {
    if busy_flag().load(Ordering::SeqCst) {
        return json!({ "ok": false, "error": "The pack is being downloaded right now." });
    }
    let dir = engines::cuda_dir();
    if dir.is_dir() {
        if let Err(e) = std::fs::remove_dir_all(&dir) {
            return json!({ "ok": false, "error": format!("{e}") });
        }
        logging::log("CUDA engine pack removed");
    }
    json!({ "ok": true })
}

// Kick off the install on a background thread; progress arrives as
// "engine-pack" events: {stage: "downloading"|"extracting"|"done"|"error", ...}
pub fn install(app: tauri::AppHandle) -> Value {
    if engines::cuda_installed() {
        return json!({ "ok": false, "error": "The CUDA engine pack is already installed." });
    }
    if busy_flag().swap(true, Ordering::SeqCst) {
        return json!({ "ok": false, "error": "The download is already running." });
    }
    cancel_flag().store(false, Ordering::SeqCst);
    logging::log("engine pack: starting CUDA pack download");
    std::thread::spawn(move || {
        let result = install_inner(&app);
        busy_flag().store(false, Ordering::SeqCst);
        match result {
            Ok(()) => {
                emit(&app, json!({ "stage": "done", "build": PACK_BUILD }));
                logging::log("engine pack: CUDA pack installed");
            }
            Err(e) => {
                emit(&app, json!({ "stage": "error", "error": e }));
                logging::log(&format!("engine pack failed: {e}"));
            }
        }
    });
    json!({ "ok": true })
}

fn install_inner(app: &tauri::AppHandle) -> Result<(), String> {
    // temp download dir inside the user data root (always writable)
    let tmp = paths::data_root().join("engine-pack-tmp");
    std::fs::create_dir_all(&tmp).map_err(|e| format!("cannot create {tmp:?}: {e}"))?;

    let dest = engines::cuda_dir();
    std::fs::create_dir_all(&dest).map_err(|e| format!("cannot create {dest:?}: {e} - is the app folder writable?"))?;

    let files: [(&str, &str); 2] = [
        (LLAMA_CUDA_URL, "llama-cuda.zip"),
        (CUDART_URL, "cudart.zip"),
    ];
    let mut overall: u64 = 0;
    for (url, name) in files {
        let part = tmp.join(name);
        let app_cb = app.clone();
        let base = overall;
        let is_canceled = || cancel_flag().load(Ordering::SeqCst);
        httpx::download_file(url, &part, move |done, total| {
            emit(&app_cb, json!({
                "stage": "downloading", "file": name,
                "fileDone": done, "fileTotal": total,
                "overallDone": base + done,
            }));
        }, &is_canceled)?;
        overall += std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);

        if cancel_flag().load(Ordering::SeqCst) {
            return Err("canceled".into());
        }
        emit(&app, json!({ "stage": "extracting", "file": name }));
        extract_zip(&part, &dest).map_err(|e| format!("extracting {name}: {e}"))?;
        let _ = std::fs::remove_file(&part);
    }
    let _ = std::fs::remove_dir(&tmp);

    if !dest.join("llama-server.exe").is_file() {
        return Err("the archive did not contain llama-server.exe".into());
    }
    Ok(())
}

// Expand-Archive via PowerShell - zero extra Rust dependencies, present on
// every Windows 10/11 install.
fn extract_zip(zip: &std::path::Path, dest: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            zip.display(),
            dest.display()
        );
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("could not run PowerShell: {e}"))?;
        if !out.status.success() {
            let msg = String::from_utf8_lossy(&out.stderr);
            return Err(msg.chars().take(300).collect::<String>());
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        // dev/CI path: unzip via the system tool
        let out = std::process::Command::new("unzip")
            .args(["-qo", &zip.display().to_string(), "-d", &dest.display().to_string()])
            .output()
            .map_err(|e| format!("unzip: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).chars().take(300).collect::<String>());
        }
        Ok(())
    }
}
