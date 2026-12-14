// Model downloads with resume (HTTP Range), cancel, and 'dl-progress' events -
// port of the Electron download logic including the inline model_index.json
// for DreamShaper 8.

use crate::catalog;
use crate::httpx;
use crate::logging;
use crate::paths;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct DownloadJobs(pub Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>);

pub fn cancel(state: &DownloadJobs, id: &str) -> Value {
    let map = state.0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(flag) = map.get(id) {
        flag.store(true, Ordering::SeqCst);
    }
    json!({ "ok": true })
}

fn emit(app: &tauri::AppHandle, payload: Value) {
    use tauri::Emitter;
    let _ = app.emit("dl-progress", payload);
}

pub fn download_model(app: tauri::AppHandle, jobs: &Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>, id: &str) -> Value {
    let entry = match catalog::find_entry(id) {
        Some(e) => e,
        None => return json!({ "ok": false, "error": format!("Unknown model: {id}") }),
    };

    let flag = Arc::new(AtomicBool::new(false));
    jobs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id.to_string(), flag.clone());

    let dir: PathBuf = paths::models_dir().join(id);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return json!({ "ok": false, "error": format!("{e}") });
    }

    let entry_size = entry.get("size").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let files = entry.get("files").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let result = (|| -> Result<(), String> {
        let mut done_bytes: f64 = 0.0;
        for f in &files {
            if flag.load(Ordering::SeqCst) {
                return Err("canceled".into());
            }
            let rel = f.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let dest = dir.join(rel);
            if f.get("inline").and_then(|v| v.as_str()) == Some("json") {
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("{e}"))?;
                }
                let idx = catalog::dreamshaper_index();
                std::fs::write(&dest, serde_json::to_string_pretty(&idx).unwrap_or_default())
                    .map_err(|e| format!("{e}"))?;
                continue;
            }
            // dest only exists after a fully completed download (.part is renamed on success)
            if dest.is_file() {
                done_bytes += dest.metadata().map(|m| m.len()).unwrap_or(0) as f64;
                continue;
            }
            let url = f.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let id_owned = id.to_string();
            let rel_owned = rel.to_string();
            let app = app.clone();
            let base_done = done_bytes;
            let is_canceled = {
                let flag = flag.clone();
                move || flag.load(Ordering::SeqCst)
            };
            httpx::download_file(url, &dest, move |done, total| {
                let overall_done = base_done + done as f64;
                let pct = if entry_size > 0.0 {
                    ((overall_done / entry_size) * 100.0).min(100.0)
                } else {
                    0.0
                };
                emit(
                    &app,
                    json!({
                        "id": id_owned, "file": rel_owned,
                        "fileDone": done, "fileTotal": total,
                        "overallDone": overall_done, "overallTotal": entry_size,
                        "pct": pct
                    }),
                );
            }, &is_canceled)?;
            done_bytes += dest.metadata().map(|m| m.len()).unwrap_or(0) as f64;
        }
        // manifest
        let manifest = json!({
            "id": id,
            "name": entry.get("name").cloned().unwrap_or(json!(null)),
            "category": entry.get("category").cloned().unwrap_or(json!(null)),
            "downloadedAt": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0)
        });
        let mf = dir.join("manifest.json");
        std::fs::write(&mf, serde_json::to_string_pretty(&manifest).unwrap_or_default())
            .map_err(|e| format!("{e}"))?;
        Ok(())
    })();

    jobs.lock().unwrap_or_else(|e| e.into_inner()).remove(id);

    match result {
        Ok(()) => {
            logging::log(&format!("model {id} downloaded"));
            emit(&app, json!({ "id": id, "pct": 100, "done": true }));
            json!({ "ok": true })
        }
        Err(e) if e == "canceled" => {
            emit(&app, json!({ "id": id, "pct": 0, "canceled": true }));
            json!({ "ok": false, "canceled": true })
        }
        Err(e) => {
            logging::log(&format!("download {id} failed: {e}"));
            emit(&app, json!({ "id": id, "pct": 0, "error": e }));
            json!({ "ok": false, "error": e })
        }
    }
}

// ---------- installed model listing (models:list shape) ----------
//
// v4.4.0: scans the Electron folder (%APPDATA%\LocalLLM Studio\models) AND the
// v4.1-4.3 folder, and DISCOVERS any model folder that is not part of the
// catalog (qwen coder, klein, z-image, manual copies, ...) so every model on
// disk shows up and can be used.

struct FoundModel {
    model_path: String,
    mmproj_path: Option<String>,
    quant: String,
    size: u64,
}

// recursive folder scan collecting model files (gguf / safetensors / .cact)
fn collect_model_files(d: &std::path::Path, depth: u8, ggufs: &mut Vec<(String, u64)>, st: &mut Vec<(String, u64)>, has_cact: &mut bool) {
    if let Ok(entries) = std::fs::read_dir(d) {
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.starts_with('.') || name == "manifest.json" || name.ends_with(".part") || name.ends_with(".json") || name.ends_with(".txt") {
                continue;
            }
            if p.is_dir() && depth < 2 {
                collect_model_files(&p, depth + 1, ggufs, st, has_cact);
                continue;
            }
            let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
            if name.ends_with(".gguf") {
                ggufs.push((p.to_string_lossy().to_string(), sz));
            } else if name.ends_with(".safetensors") || name.ends_with(".cst") {
                st.push((p.to_string_lossy().to_string(), sz));
            } else if name.ends_with(".cact") {
                *has_cact = true;
            }
        }
    }
}

// look for the actual model files inside <models_dir>/<id>
fn find_files_in(dir: &std::path::Path) -> Option<FoundModel> {
    let mut ggufs: Vec<(String, u64)> = Vec::new();
    let mut st: Vec<(String, u64)> = Vec::new();
    let mut has_cact = false;
    collect_model_files(dir, 0, &mut ggufs, &mut st, &mut has_cact);

    if ggufs.is_empty() && st.is_empty() && !has_cact {
        return None; // nothing downloadable here (partial download / empty dir)
    }

    // quant label from any file name (Q4_K_M, Q8_0, F16, ...)
    let mut quant = String::new();
    for (p, _) in ggufs.iter().chain(st.iter()) {
        let base = p.rsplit(['/', '\\']).next().unwrap_or(p).to_uppercase();
        if let Some(q) = sniff_quant(&base) {
            quant = q;
            break;
        }
    }

    // mmproj projector + biggest remaining gguf = the model
    let mmproj = ggufs
        .iter()
        .find(|(p, _)| p.rsplit(['/', '\\']).next().unwrap_or(p).to_lowercase().starts_with("mmproj"))
        .map(|(p, _)| p.clone());
    let model = ggufs
        .iter()
        .filter(|(p, _)| !mmproj.as_deref().map(|m| m == p.as_str()).unwrap_or(false))
        .max_by_key(|(_, sz)| *sz)
        .map(|(p, _)| p.clone());

    if let Some(model) = model {
        let total: u64 = ggufs.iter().map(|(_, s)| s).sum::<u64>() + st.iter().map(|(_, s)| s).sum::<u64>();
        return Some(FoundModel { model_path: model, mmproj_path: mmproj, quant, size: total });
    }
    if has_cact {
        return Some(FoundModel {
            model_path: dir.join("mirage.cact").to_string_lossy().to_string(),
            mmproj_path: None,
            quant: quant.is_empty().then(|| ".cact".to_string()).unwrap_or(quant),
            size: 0,
        });
    }
    // image model: biggest safetensors / gguf on disk
    let biggest = st.iter().chain(ggufs.iter()).max_by_key(|(_, s)| *s)?;
    let total: u64 = st.iter().map(|(_, s)| s).sum::<u64>() + ggufs.iter().map(|(_, s)| s).sum::<u64>();
    Some(FoundModel { model_path: biggest.0.clone(), mmproj_path: None, quant, size: total })
}

fn sniff_quant(upper_name: &str) -> Option<String> {
    let tokens: Vec<&str> = upper_name.split(&['-', '_', '.', ' '][..]).collect();
    for t in tokens {
        let is_quant = (t.starts_with('Q') && t.len() >= 2 && t[1..].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
            || (t.starts_with("IQ") && t.len() >= 3)
            // v4.6.0: PrismML ternary packings (PTQ1_0 / PQ2_0) show up in
            // locally added Bonsai files - label them so the UI can say why
            // they refuse to load on the stock engine
            || ((t.starts_with("PTQ") || t.starts_with("PQ")) && t.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false))
            || t == "F16"
            || t == "F32"
            || t == "BF16";
        if is_quant {
            return Some(t.to_string());
        }
    }
    None
}

fn humanize_id(id: &str) -> String {
    let mut out = String::new();
    let mut prev = ' ';
    for ch in id.replace(['-', '_'], " ").chars() {
        if prev == ' ' {
            out.extend(ch.to_uppercase());
        } else {
            out.push(ch);
        }
        prev = ch;
    }
    out
}

// diffusion model families that ship as .gguf (stable-diffusion.cpp style) -
// without this, klein / z-image / flux ggufs would look like chat models
fn looks_like_image_model(id: &str, file_names: &[String]) -> bool {
    let mut hay = id.to_lowercase();
    for n in file_names {
        hay.push(' ');
        hay.push_str(&n.to_lowercase());
    }
    const KEYS: [&str; 16] = [
        "flux", "klein", "z-image", "zimage", "sdxl", "dreamshaper", "qwen-image",
        "sd-turbo", "sdturbo", "sd15", "stable-diffusion", "hidream", "ltx", "pixart",
        "chroma", "cogview",
    ];
    KEYS.iter().any(|k| hay.contains(k))
}

pub fn list_installed() -> Value {
    let c = catalog::catalog();
    let dirs = paths::all_models_dirs();

    let mut out = serde_json::Map::new();
    for cat in ["chat", "vision", "image", "security"] {
        let mut arr = Vec::new();
        let mut seen_ids: Vec<String> = Vec::new();
        if let Some(entries) = c.get(cat).and_then(|v| v.as_array()) {
            for entry in entries {
                let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                seen_ids.push(id.clone());
                let mut local = entry.clone();
                let obj = local.as_object_mut().unwrap();
                obj.insert("installed".into(), json!(false));
                obj.insert("installing".into(), json!(false));
                obj.insert("modelPath".into(), Value::Null);
                obj.insert("mmprojPath".into(), Value::Null);

                // the catalog files expected on disk (inline entries excluded)
                let expected: Vec<String> = entry
                    .get("files")
                    .and_then(|f| f.as_array())
                    .map(|a| {
                        a.iter()
                            .filter(|f| f.get("inline").is_none())
                            .filter_map(|f| f.get("path").and_then(|p| p.as_str()).map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();

                // search every models folder; first one with the model wins
                for base in &dirs {
                    let dir = base.join(&id);
                    let has_manifest = dir.join("manifest.json").is_file();
                    let all_files = !expected.is_empty()
                        && expected.iter().all(|p| dir.join(p).is_file());
                    if !has_manifest && !all_files {
                        continue;
                    }
                    obj.insert("installed".into(), json!(true));
                    // expected files first; if the user renamed them on disk,
                    // fall back to scanning the folder for the biggest gguf
                    let scanned = find_files_in(&dir);
                    match cat {
                        "chat" | "security" => {
                            let mut model_path: Option<String> = None;
                            let mut mmproj_path: Option<String> = None;
                            // v4.6.0: chat-section entries may declare an mmproj
                            // file (Ternary Bonsai ships a vision tower) - honor
                            // the "mmproj": true flag exactly like the vision list
                            if let Some(files) = entry.get("files").and_then(|f| f.as_array()) {
                                for f in files {
                                    let path = f.get("path").and_then(|v| v.as_str()).unwrap_or("");
                                    let full = dir.join(path);
                                    if f.get("mmproj").and_then(|v| v.as_bool()).unwrap_or(false) {
                                        if full.is_file() {
                                            mmproj_path = Some(full.to_string_lossy().to_string());
                                        }
                                    } else if full.is_file() && model_path.is_none() {
                                        model_path = Some(full.to_string_lossy().to_string());
                                    }
                                }
                            }
                            if model_path.is_none() {
                                model_path = scanned.as_ref().map(|f| f.model_path.clone());
                            }
                            if mmproj_path.is_none() {
                                mmproj_path = scanned.as_ref().and_then(|f| f.mmproj_path.clone());
                            }
                            if let Some(mp) = model_path {
                                obj.insert("modelPath".into(), json!(mp));
                            }
                            if let Some(mp) = mmproj_path {
                                obj.insert("mmprojPath".into(), json!(mp));
                            }
                        }
                        "vision" => {
                            let mut model_path: Option<String> = None;
                            let mut mmproj_path: Option<String> = None;
                            if let Some(files) = entry.get("files").and_then(|f| f.as_array()) {
                                for f in files {
                                    let path = f.get("path").and_then(|v| v.as_str()).unwrap_or("");
                                    let full = dir.join(path);
                                    if f.get("mmproj").and_then(|v| v.as_bool()).unwrap_or(false) {
                                        if full.is_file() {
                                            mmproj_path = Some(full.to_string_lossy().to_string());
                                        }
                                    } else if full.is_file() {
                                        model_path = Some(full.to_string_lossy().to_string());
                                    }
                                }
                            }
                            if model_path.is_none() {
                                model_path = scanned.as_ref().map(|f| f.model_path.clone());
                            }
                            if mmproj_path.is_none() {
                                mmproj_path = scanned.as_ref().and_then(|f| f.mmproj_path.clone());
                            }
                            if let Some(mp) = model_path {
                                obj.insert("modelPath".into(), json!(mp));
                            }
                            if let Some(mp) = mmproj_path {
                                obj.insert("mmprojPath".into(), json!(mp));
                            }
                        }
                        _ => {}
                    }
                    break;
                }
                arr.push(local);
            }
        }

        // discovery: model folders that are not in the catalog
        for base in &dirs {
            let names = match std::fs::read_dir(base) {
                Ok(n) => n,
                Err(_) => continue,
            };
            for name in names.flatten() {
                let id = name.file_name().to_string_lossy().to_string();
                if id.starts_with('.') || id.eq_ignore_ascii_case("custom") || seen_ids.iter().any(|s| s.eq_ignore_ascii_case(&id)) {
                    continue;
                }
                let dir = name.path();
                if !dir.is_dir() {
                    continue;
                }
                let Some(found) = find_files_in(&dir) else { continue };
                let manifest = std::fs::read_to_string(dir.join("manifest.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .unwrap_or(Value::Null);
                let manifest_name = manifest.get("name").and_then(|v| v.as_str()).map(|s| s.to_string());
                let manifest_cat = manifest.get("category").and_then(|v| v.as_str()).unwrap_or("");

                // classify: manifest wins, then diffusion-family names, then file type
                let mut file_names: Vec<String> = Vec::new();
                file_names.push(found.model_path.rsplit(['/', '\\']).next().unwrap_or("").to_string());
                if let Some(mm) = &found.mmproj_path {
                    file_names.push(mm.rsplit(['/', '\\']).next().unwrap_or("").to_string());
                }
                let image_family = looks_like_image_model(&id, &file_names);
                let is_gguf = found.model_path.to_lowercase().ends_with(".gguf");
                let category = if !manifest_cat.is_empty() {
                    manifest_cat.to_string()
                } else if image_family {
                    "image".to_string()
                } else if is_gguf {
                    if found.mmproj_path.is_some() { "vision".to_string() } else { "chat".to_string() }
                } else {
                    "image".to_string()
                };
                if category != cat {
                    continue;
                }

                let mut entry = serde_json::Map::new();
                entry.insert("id".into(), json!(id));
                entry.insert("name".into(), json!(manifest_name.clone().unwrap_or_else(|| humanize_id(&id))));
                entry.insert("category".into(), json!(category));
                if !found.quant.is_empty() {
                    entry.insert("quant".into(), json!(found.quant));
                }
                entry.insert("size".into(), json!(found.size));
                entry.insert(
                    "desc".into(),
                    json!("Found on your disk in the models folder - works like any other model here."),
                );
                entry.insert("installed".into(), json!(true));
                entry.insert("installing".into(), json!(false));
                entry.insert("discovered".into(), json!(true));
                if category == "image" {
                    // single-file checkpoints start directly; multi-file layouts
                    // (z-image / klein / flux style) are auto-scanned at engine start
                    let top_level = std::fs::read_dir(&dir)
                        .map(|rd| {
                            rd.flatten()
                                .filter(|e| e.path().is_file())
                                .filter(|e| {
                                    let n = e.file_name().to_string_lossy().to_lowercase();
                                    n.ends_with(".gguf") || n.ends_with(".safetensors")
                                })
                                .count()
                        })
                        .unwrap_or(0);
                    if top_level == 1 {
                        let file = found.model_path.rsplit(['/', '\\']).next().unwrap_or("").to_string();
                        entry.insert("kind".into(), json!("sd-file"));
                        entry.insert("files".into(), json!([{ "path": file }]));
                    } else {
                        entry.insert("kind".into(), json!("auto-dir"));
                        entry.insert("files".into(), json!([]));
                    }
                    entry.insert("recipe".into(), json!("sd1-checkpoint"));
                    // v4.5.0: modern DiT families (FLUX.3 klein, Z-Image,
                    // FLUX.2-klein) are distilled CFG-1.0 euler pipelines -
                    // the old SD1.5-ish defaults (cfg 4+) produced washed-out
                    // or failed generations on them.
                    let id_low = id.to_lowercase();
                    let dit_defaults = if id_low.contains("z-image") && id_low.contains("turbo") {
                        json!({ "width": 1024, "height": 1024, "steps": 8, "cfg": 1, "sampler": "euler", "scheduler": "default", "negative": "" })
                    } else if id_low.contains("flux3") || id_low.contains("flux-3") || id_low.contains("flux.3") {
                        json!({ "width": 1024, "height": 1024, "steps": 16, "cfg": 1, "sampler": "euler", "scheduler": "default", "negative": "" })
                    } else if id_low.contains("klein") || id_low.contains("z-image") || id_low.contains("flux") {
                        json!({ "width": 1024, "height": 1024, "steps": 8, "cfg": 1, "sampler": "euler", "scheduler": "default", "negative": "" })
                    } else {
                        json!({ "width": 512, "height": 512, "steps": 25, "cfg": 7, "sampler": "euler_a", "scheduler": "default", "negative": "blurry, low quality, deformed, watermark, text" })
                    };
                    entry.insert("defaults".into(), dit_defaults);
                } else {
                    entry.insert("modelPath".into(), json!(found.model_path));
                    entry.insert(
                        "mmprojPath".into(),
                        found.mmproj_path.clone().map(|p| json!(p)).unwrap_or(Value::Null),
                    );
                    entry.insert("files".into(), json!([]));
                }
                arr.push(Value::Object(entry));
            }
        }

        out.insert(cat.into(), Value::Array(arr));
    }

    // custom user-added models
    let mut custom = Vec::new();
    for base in &dirs {
        let custom_dir = base.join("custom");
        if let Ok(names) = std::fs::read_dir(&custom_dir) {
            for name in names.flatten() {
                let mf = name.path().join("manifest.json");
                if let Ok(text) = std::fs::read_to_string(&mf) {
                    if let Ok(mut m) = serde_json::from_str::<Value>(&text) {
                        // models stay where the user keeps them; fall back to copied location
                        let source = m.get("sourcePath").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let file = m.get("file").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let base_path = if !source.is_empty() && std::path::PathBuf::from(&source).is_file() {
                            source.clone()
                        } else {
                            name.path().join(&file).to_string_lossy().to_string()
                        };
                        // resolve the mmproj fully before borrowing m mutably
                        let mmproj: Option<String> = m
                            .get("mmprojSourcePath")
                            .and_then(|v| v.as_str())
                            .filter(|p| std::path::PathBuf::from(p).is_file())
                            .map(|p| p.to_string())
                            .or_else(|| {
                                let mmfile = m.get("mmprojFile").and_then(|v| v.as_str()).unwrap_or("");
                                if !mmfile.is_empty() {
                                    std::path::PathBuf::from(&base_path)
                                        .parent()
                                        .map(|d| d.join(mmfile))
                                        .filter(|p| p.is_file())
                                        .map(|p| p.to_string_lossy().to_string())
                                } else {
                                    None
                                }
                            });
                        if let Some(obj) = m.as_object_mut() {
                            obj.insert("modelPath".into(), json!(base_path.clone()));
                            obj.insert("mmprojPath".into(), mmproj.map(|p| json!(p)).unwrap_or(Value::Null));
                            obj.insert("installed".into(), json!(true));
                        }
                        // skip duplicates when both folders carry the same custom id
                        if !custom.iter().any(|e: &Value| e.get("id").and_then(|v| v.as_str()) == m.get("id").and_then(|v| v.as_str())) {
                            custom.push(m);
                        }
                    }
                }
            }
        }
    }
    out.insert("custom".into(), Value::Array(custom));
    Value::Object(out)
}

// ---------- add local model ----------

fn sanitize_id(base: &str) -> String {
    // 'user-' + basename minus .gguf, non [a-z0-9_-] -> '-', lowercase, max 60
    let name = base.trim_end_matches(".gguf").trim_end_matches(".GGUF");
    let mut id = String::with_capacity(name.len());
    let mut last_dash = false;
    for ch in name.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '_' || lower == '-' {
            id.push(lower);
            last_dash = lower == '-';
        } else if !last_dash {
            id.push('-');
            last_dash = true;
        }
    }
    let mut id = format!("user-{}", id.trim_matches('-'));
    if id.len() > 60 + 5 {
        id.truncate(65);
    }
    id
}

pub fn add_local(model_path: &str, mmproj: Option<String>) -> Value {
    use crate::gguf;
    let path = std::path::PathBuf::from(model_path);
    if !path.is_file() {
        return json!({ "ok": false, "error": "File not found" });
    }
    let info = gguf::inspect_gguf(model_path);
    if !info.get("valid").and_then(|v| v.as_bool()).unwrap_or(false) {
        return json!({ "ok": false, "error": info.get("error").and_then(|v| v.as_str()).unwrap_or("invalid GGUF") });
    }

    let is_mmproj = info.get("isMmproj").and_then(|v| v.as_bool()).unwrap_or(false);
    if is_mmproj && mmproj.is_none() {
        return json!({
            "ok": false, "isMmproj": true,
            "error": "This file is a vision projector (mmproj), not a full model. Pick the main model .gguf and use this file as its mmproj."
        });
    }

    let arch = info.get("arch").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    let name = info.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let combined = format!("{} {}", arch, name).to_lowercase();
    let hints = catalog::vision_arch_hints();
    let needs_mmproj = hints.iter().any(|h| arch.contains(h.as_str()))
        || combined.contains("vl")
        || combined.contains("vision")
        || combined.contains("llava")
        || combined.contains("moondream");

    // scan the model's folder for an mmproj
    let mut found_mmproj = mmproj.clone();
    if found_mmproj.is_none() && needs_mmproj {
        if let Some(dir) = path.parent() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let fname = e.file_name().to_string_lossy().to_string();
                    if fname.to_lowercase().starts_with("mmproj") && fname.to_lowercase().ends_with(".gguf") {
                        found_mmproj = Some(e.path().to_string_lossy().to_string());
                        break;
                    }
                }
            }
        }
    }

    let base_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let id = sanitize_id(&base_name);
    let dir = paths::models_dir().join("custom").join(&id);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return json!({ "ok": false, "error": format!("{e}") });
    }
    let manifest = json!({
        "id": id,
        "name": if name.is_empty() { base_name.clone() } else { name.clone() },
        "category": if needs_mmproj { "vision" } else { "chat" },
        "custom": true,
        "arch": arch,
        "sizeLabel": info.get("sizeLabel").cloned().unwrap_or(json!("")),
        "quant": info.get("metadata").map(|m| m.get("general.file_type").cloned().unwrap_or(json!(""))).unwrap_or(json!("")).to_string(),
        "fsize": info.get("fsize").cloned().unwrap_or(json!(0)),
        "needsMmproj": needs_mmproj,
        "file": base_name,
        "sourcePath": model_path,
        "mmprojFile": found_mmproj.as_deref().map(|p| {
            std::path::PathBuf::from(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        }),
        "downloadedAt": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
    });
    let mf = dir.join("manifest.json");
    if let Err(e) = std::fs::write(&mf, serde_json::to_string_pretty(&manifest).unwrap_or_default()) {
        return json!({ "ok": false, "error": format!("{e}") });
    }

    let warning = if needs_mmproj && found_mmproj.is_none() {
        "This looks like a vision model but no mmproj projector file was found next to it. Chat will work, but image input needs the mmproj - pick it in the Models tab."
    } else {
        ""
    };
    json!({
        "ok": true,
        "manifest": manifest,
        "needsMmproj": needs_mmproj,
        "mmprojFound": found_mmproj.is_some(),
        "mmprojName": found_mmproj.as_deref().map(|p| {
            std::path::PathBuf::from(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        }),
        "warning": if warning.is_empty() { Value::Null } else { json!(warning) }
    })
}

pub fn set_mmproj(id: &str, mmproj: &str) -> Value {
    let mf = paths::models_dir().join("custom").join(id).join("manifest.json");
    let (mut m, _) = match std::fs::read_to_string(&mf) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(v) => (v, ()),
            Err(e) => return json!({ "ok": false, "error": format!("{e}") }),
        },
        Err(e) => return json!({ "ok": false, "error": format!("{e}") }),
    };
    let file_name = std::path::PathBuf::from(mmproj)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let obj = m.as_object_mut().unwrap();
    obj.insert("mmprojFile".into(), json!(file_name));
    obj.insert("mmprojSourcePath".into(), json!(mmproj));
    obj.insert("needsMmproj".into(), json!(true));
    if let Err(e) = std::fs::write(&mf, serde_json::to_string_pretty(&m).unwrap_or_default()) {
        return json!({ "ok": false, "error": format!("{e}") });
    }
    json!({ "ok": true })
}

pub fn delete_model(id: &str) -> Value {
    // search every models folder (Electron root + v4.1-4.3 root), plus the
    // custom/ subfolders where locally-added models live
    let mut targets: Vec<std::path::PathBuf> = Vec::new();
    for base in paths::all_models_dirs() {
        targets.push(base.join(id));
        targets.push(base.join("custom").join(id));
    }
    for dir in targets {
        if dir.is_dir() {
            if std::fs::remove_dir_all(&dir).is_ok() {
                continue;
            }
            let _ = std::fs::remove_file(&dir);
        }
    }
    json!({ "ok": true }) // already-gone counts as success too
}
