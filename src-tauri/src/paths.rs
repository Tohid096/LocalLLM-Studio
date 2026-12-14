// Filesystem layout - 100% compatible with the original Electron release.
//
// v4.4.0: the canonical data root is again the Electron folder
//   %APPDATA%\LocalLLM Studio          (models, settings.json, logs)
// exactly where the v2.x Electron app kept them, so every model the user
// already has (deepseek, qwen coder, dreamshaper, sdxl, klein, z-image, ...)
// is found without any migration. The v4.1-4.3 folder
//   %APPDATA%\localllm-studio
// is kept as a secondary models location so nothing downloaded with those
// versions disappears either.

use std::path::PathBuf;

#[cfg(target_os = "windows")]
fn appdata() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

pub fn data_root() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = appdata() {
            // Electron wrote to "LocalLLM Studio" (with a space); v4.1-4.3 wrote
            // to "localllm-studio". Prefer whichever already has models; on a
            // fresh machine use the Electron name so both app families share data.
            let electron = appdata.join("LocalLLM Studio");
            let tauri_legacy = appdata.join("localllm-studio");
            if electron.join("models").is_dir() {
                return electron;
            }
            if tauri_legacy.join("models").is_dir() {
                return tauri_legacy;
            }
            return electron;
        }
        return PathBuf::from(".").join("localllm-studio");
    }
    // fallbacks (non-Windows / dev runs only; the shipped build is Windows x64)
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("localllm-studio");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".local/share/localllm-studio");
        }
        PathBuf::from("./localllm-studio")
    }
}

pub fn models_dir() -> PathBuf {
    data_root().join("models")
}

// v4.1-4.3 models folder, when it is different from the primary one - scanned
// in addition to models_dir() so no installed model ever goes missing.
pub fn legacy_models_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = appdata() {
            let legacy = appdata.join("localllm-studio").join("models");
            let primary = models_dir();
            if legacy.is_dir() && legacy != primary {
                return Some(legacy);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let primary = models_dir();
        if let Some(home) = std::env::var_os("HOME") {
            let legacy = PathBuf::from(home).join(".local/share/localllm-studio/models");
            if legacy.is_dir() && legacy != primary {
                return Some(legacy);
            }
        }
    }
    None
}

// every folder that can contain <model-id>/ subdirectories
pub fn all_models_dirs() -> Vec<PathBuf> {
    let mut v = vec![models_dir()];
    if let Some(l) = legacy_models_dir() {
        v.push(l);
    }
    v
}

pub fn settings_file() -> PathBuf {
    data_root().join("settings.json")
}

// Agent-mode sandbox used when no project folder is selected:
// <data_root>\workspace\default
pub fn workspace_dir(session: &str) -> PathBuf {
    let safe: String = session
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(48)
        .collect();
    let id = if safe.is_empty() { "default".to_string() } else { safe };
    data_root().join("workspace").join(id)
}

pub fn logs_dir() -> PathBuf {
    data_root().join("logs")
}

pub fn pictures_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile).join("Pictures").join("LocalLLM Studio");
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Pictures").join("LocalLLM Studio");
        }
    }
    PathBuf::from("LocalLLM Studio")
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

// Portable layout: engines live next to the exe (engines\llama, engines\sd).
pub fn engines_llama_dir() -> PathBuf {
    exe_dir().join("engines").join("llama")
}
pub fn engines_sd_dir() -> PathBuf {
    exe_dir().join("engines").join("sd")
}
pub fn llama_server() -> PathBuf {
    engines_llama_dir().join("llama-server.exe")
}
pub fn sd_server() -> PathBuf {
    engines_sd_dir().join("sd-server.exe")
}
