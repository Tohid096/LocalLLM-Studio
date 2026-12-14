// LocalLLM Studio v4.6.0 - Tauri (web renderer + Rust backend)
// The whole application shell: early logging, single-instance, engine shutdown on exit.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod agent;
mod catalog;
mod commands;
mod downloads;
mod enginepack;
mod engines;
mod gguf;
mod hardware;
mod httpx;
mod logging;
mod mirage;
mod paths;
mod settings;

use tauri::{Manager, RunEvent, WindowEvent};

fn main() {
    // Very first thing: early file logging (before any UI) so startup problems
    // can be diagnosed from %APPDATA%\LocalLLM Studio\logs\app.log and the
    // portable log next to the exe.
    logging::init();
    logging::log("=== LocalLLM Studio v4.8.0 (Tauri) starting ===");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // focus the existing window instead of spawning engines twice
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }))
        .manage(engines::Engines::default())
        .manage(settings::SettingsState::default())
        .manage(downloads::DownloadJobs::default())
        .invoke_handler(tauri::generate_handler![
            commands::catalog,
            commands::models_list,
            commands::models_download,
            commands::models_cancel,
            commands::models_delete,
            commands::models_add_local,
            commands::models_set_mmproj,
            commands::models_pick_file,
            commands::models_inspect,
            commands::mirage_status,
            commands::mirage_describe,
            commands::engine_start_llm,
            commands::engine_stop_llm,
            commands::engine_llama_status,
            commands::engine_chat,
            commands::engine_chat_stop,
            commands::agent_run,
            commands::agent_stop,
            commands::projects_pick_folder,
            commands::projects_scan,
            commands::projects_read_file,
            commands::engine_start_sd,
            commands::engine_stop_sd,
            commands::engine_sd_status,
            commands::engine_sd_gen,
            commands::engine_sd_job,
            commands::engine_sd_cancel,
            commands::engine_sd_caps,
            commands::hw_detect,
            commands::engine_pack_status,
            commands::engine_pack_install,
            commands::engine_pack_cancel,
            commands::engine_pack_remove,
            commands::settings_get,
            commands::settings_set,
            commands::app_save_image,
            commands::app_open_folder,
            commands::app_open_path,
            commands::app_paths
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                // user closed the window: tear engines down with it
                engines::shutdown(window.app_handle());
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build LocalLLM Studio")
        .run(|app, event| {
            if let RunEvent::ExitRequested { .. } = event {
                engines::shutdown(app);
                logging::log("=== app exit ===");
            }
        });
}
