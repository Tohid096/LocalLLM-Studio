// Mirage vision engine (Cactus Compute) - in-process FFI.
//
// libcactus.a (Apache-2.0, from https://huggingface.co/Cactus-Compute/cactus)
// is linked statically into the app, and the 21.6 MB mirage.cact weights are
// downloaded from the Models tab. The engine gives ANY text-only LLM "eyes":
// attached images are described with scene understanding, object detection,
// OCR and structured extraction, and the description is injected into the
// conversation by the Vision Bridge.
//
// Native API (cactus.h):
//   int cactus_load(const unsigned char* cact, unsigned long long n);
//   int cactus_models(void);
//   const char* cactus_last_error(void);
//   int cactus_describe(const unsigned char* rgb, int width, int height,
//                       const char* options, const char* language,
//                       const char* keywords, char* out, int out_capacity);
//   void cactus_set_threads(int threads);

use crate::logging;
use serde_json::{json, Value};
use std::ffi::{c_char, c_int, c_ulonglong, CStr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

// ---------------------------------------------------------------- FFI surface

extern "C" {
    fn cactus_load(cact: *const u8, n: c_ulonglong) -> c_int;
    fn cactus_models() -> c_int;
    fn cactus_last_error() -> *const c_char;
    fn cactus_describe(
        rgb: *const u8,
        width: c_int,
        height: c_int,
        options: *const c_char,
        language: *const c_char,
        keywords: *const c_char,
        out: *mut c_char,
        out_capacity: c_int,
    ) -> c_int;
    fn cactus_set_threads(threads: c_int);
}

// NOTE (v4.5.0): older llvm-mingw (LLVM <= 18) libc++ lacked the internal
// std::__1::__hash_memory symbol used by the statically linked libcactus-win.a,
// so v4.4 shipped a Rust re-implementation of it here. The toolchain is now
// llvm-mingw 23.1.6 whose libc++ provides the real symbol - defining it again
// made the linker fail with "duplicate symbol". If you ever build with an
// older toolchain and hit an undefined __hash_memory, restore the shim.

const CACTUS_VISION: c_int = 4;

fn last_error() -> String {
    unsafe {
        let ptr = cactus_last_error();
        if ptr.is_null() {
            return "unknown cactus engine error".into();
        }
        CStr::from_ptr(ptr).to_string_lossy().to_string()
    }
}

// ---------------------------------------------------------------- state

// Weights live at models/mirage/mirage.cact (downloaded from the Models tab).
// v4.4: they may sit in either the Electron models folder or the v4.1-4.3 one.
fn find_weights() -> Option<std::path::PathBuf> {
    for base in crate::paths::all_models_dirs() {
        let p = base.join("mirage").join("mirage.cact");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn weights_path() -> std::path::PathBuf {
    find_weights().unwrap_or_else(|| crate::paths::models_dir().join("mirage").join("mirage.cact"))
}

pub fn installed() -> bool {
    find_weights().is_some()
}

struct MirageState {
    loaded: Mutex<Option<String>>, // path of the loaded weights
    busy: Mutex<()>,               // the engine is not re-entrant
    failed: AtomicBool,             // load failed once: don't retry every send
}

fn state() -> &'static MirageState {
    static STATE: OnceLock<MirageState> = OnceLock::new();
    STATE.get_or_init(|| MirageState {
        loaded: Mutex::new(None),
        busy: Mutex::new(()),
        failed: AtomicBool::new(false),
    })
}

// Load the .cact weights once per app run. Cheap after the first call.
fn ensure_loaded() -> Result<(), String> {
    let path = weights_path();
    if !path.is_file() {
        return Err("Mirage is not installed. Open the Models tab, download Mirage (22 MB), then retry.".into());
    }
    let path_str = path.to_string_lossy().to_string();
    let mut guard = state().loaded.lock().unwrap_or_else(|e| e.into_inner());
    if guard.as_deref() == Some(path_str.as_str()) {
        return Ok(());
    }
    if state().failed.load(Ordering::SeqCst) {
        return Err("Mirage failed to load in this session - restart the app and retry.".into());
    }

    let data = std::fs::read(&path).map_err(|e| format!("could not read mirage.cact: {e}"))?;
    logging::log(&format!("mirage: loading mirage.cact ({} MB)...", data.len() / 1_000_000));
    let t0 = std::time::Instant::now();
    let rc = unsafe { cactus_load(data.as_ptr(), data.len() as c_ulonglong) };
    if rc < 0 {
        let err = last_error();
        logging::log(&format!("mirage: cactus_load failed: {err}"));
        state().failed.store(true, Ordering::SeqCst);
        *guard = None;
        return Err(format!("Mirage load failed: {err}"));
    }
    let models = unsafe { cactus_models() };
    if models & CACTUS_VISION == 0 {
        state().failed.store(true, Ordering::SeqCst);
        return Err("the selected archive is not a Mirage vision model".into());
    }
    *guard = Some(path_str);
    logging::log(&format!("mirage: loaded in {:.1}s", t0.elapsed().as_secs_f32()));
    Ok(())
}

// ---------------------------------------------------------------- describe

// Decode a data-URL (base64 png/jpeg/webp/...) to packed RGB bytes.
fn decode_data_url(url: &str) -> Result<(Vec<u8>, i32, i32), String> {
    use base64::Engine as _;
    let (meta, b64) = url
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(","))
        .ok_or_else(|| "not a data URL".to_string())?;
    let _mime = meta.split(';').next().unwrap_or("");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| format!("invalid base64 image: {e}"))?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("could not decode image: {e}"))?;
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width() as i32, rgb.height() as i32);
    if w <= 0 || h <= 0 {
        return Err("empty image".into());
    }
    Ok((rgb.into_raw(), w, h))
}

const OUT_CAPACITY: usize = 24 * 1024 * 1024;

/// Describe one image (data URL). Returns the engine's structured JSON.
pub fn describe(url: &str) -> Result<Value, String> {
    let _busy = state().busy.lock().unwrap_or_else(|e| e.into_inner());
    ensure_loaded()?;

    let (rgb, w, h) = decode_data_url(url)?;
    // options: engine defaults (all sections: scene, objects, text, masks,
    // relations, decisions). language: auto-detect. keywords: none.
    let options = b"{}";
    let language = b"\0";
    let keywords = b"\0";
    let mut out = vec![0u8; OUT_CAPACITY];

    let t0 = std::time::Instant::now();
    let rc = unsafe {
        cactus_describe(
            rgb.as_ptr(),
            w,
            h,
            options.as_ptr() as *const c_char,
            language.as_ptr() as *const c_char,
            keywords.as_ptr() as *const c_char,
            out.as_mut_ptr() as *mut c_char,
            (OUT_CAPACITY - 1) as c_int,
        )
    };
    if rc < 0 {
        let err = last_error();
        logging::log(&format!("mirage: describe failed: {err}"));
        return Err(format!("Mirage describe failed: {err}"));
    }
    let cstr_end = out.iter().position(|&b| b == 0).unwrap_or(out.len());
    let text = String::from_utf8_lossy(&out[..cstr_end]).to_string();
    logging::log(&format!("mirage: described a {}x{} image in {:.2}s ({} bytes out)", w, h, t0.elapsed().as_secs_f32(), text.len()));
    let value: Value = serde_json::from_str(&text).map_err(|e| format!("Mirage returned invalid JSON: {e}"))?;
    Ok(value)
}

// ---------------------------------------------------------------- formatting

/// Turn Mirage's structured JSON into a compact natural-language description
/// injected into the conversation for text-only models by the Vision Bridge.
pub fn format_description(value: &Value) -> String {
    let mut out = String::new();
    let mut push = |s: String| {
        if !s.is_empty() && out.len() < 6000 {
            out.push_str(&s);
            out.push('\n');
        }
    };

    // scene
    if let Some(scene) = value.get("scene") {
        if let Some(obj) = scene.as_object() {
            let mut parts: Vec<String> = Vec::new();
            for (k, v) in obj {
                if let Some(s) = scalar(v) {
                    parts.push(format!("{}: {}", k, s));
                }
            }
            if !parts.is_empty() {
                push(format!("Scene - {}", parts.join("; ")));
            }
        }
    }

    // objects (skip masks - they are huge and useless as text)
    if let Some(objects) = value.get("objects").and_then(|v| v.as_array()) {
        if !objects.is_empty() {
            let mut lines = vec!["Objects:".to_string()];
            for o in objects.iter().take(40) {
                let name = o.get("name").and_then(|v| v.as_str()).unwrap_or("object");
                let position = o.get("position").and_then(|v| v.as_str()).unwrap_or("");
                let score = o.get("score").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let bbox = o.get("bbox").and_then(|v| v.as_array());
                let box_str = bbox
                    .map(|b| {
                        let nums: Vec<String> = b.iter().filter_map(|n| {
                            n.as_f64().map(|x| format!("{}", x.round() as i64))
                        }).collect();
                        format!("at [{}, {}]", nums.first().unwrap_or(&"?".into()), nums.get(1).unwrap_or(&"?".into()))
                    })
                    .unwrap_or_default();
                let mut desc = String::new();
                if let Some(d) = o.get("description").and_then(|d| d.as_object()) {
                    for (k, v) in d {
                        if let Some(s) = scalar(v) {
                            desc.push_str(&format!("{k}={s} "));
                        }
                    }
                }
                let p = if position.is_empty() { String::new() } else { format!(", {position}") };
                let b = if box_str.is_empty() { String::new() } else { format!(" {box_str}") };
                lines.push(format!("- {name}{p}{b} (confidence {score:.2}) {desc}", desc = desc.trim()));
            }
            push(lines.join("\n"));
        }
    }

    // text / OCR
    for key in ["text", "ocr"] {
        if let Some(t) = value.get(key) {
            if let Some(s) = scalar(t) {
                push(format!("Text read from the image: \"{s}\""));
            } else if let Some(arr) = t.as_array() {
                let lines: Vec<String> = arr.iter().filter_map(scalar).collect();
                if !lines.is_empty() {
                    push(format!("Text read from the image:\n{}", lines.join("\n")));
                }
            } else if let Some(obj) = t.as_object() {
                // {"lines": [...], ...} style
                if let Some(lines) = obj.get("lines").and_then(|l| l.as_array()) {
                    let strs: Vec<String> = lines.iter().filter_map(scalar).collect();
                    if !strs.is_empty() {
                        push(format!("Text read from the image:\n{}", strs.join("\n")));
                    }
                }
            }
        }
    }

    // relations
    if let Some(rel) = value.get("relations").and_then(|v| v.as_array()) {
        let strs: Vec<String> = rel
            .iter()
            .filter_map(|r| {
                if let Some(s) = scalar(r) {
                    return Some(s);
                }
                // {"subject": ..., "relation": ..., "object": ...}
                let s = r.get("subject").and_then(|v| v.as_str());
                let p = r.get("relation").and_then(|v| v.as_str()).or_else(|| r.get("predicate").and_then(|v| v.as_str()));
                let o = r.get("object").and_then(|v| v.as_str());
                match (s, p, o) {
                    (Some(s), Some(p), Some(o)) => Some(format!("- {s} {p} {o}")),
                    _ => None,
                }
            })
            .take(30)
            .collect();
        if !strs.is_empty() {
            push(format!("Relations:\n{}", strs.join("\n")));
        }
    }

    // decisions
    if let Some(dec) = value.get("decisions").and_then(|v| v.as_array()) {
        let strs: Vec<String> = dec.iter().filter_map(scalar).take(20).collect();
        if !strs.is_empty() {
            push(format!("Decisions:\n{}", strs.join("\n")));
        }
    }

    if out.is_empty() {
        // unknown schema: compact dump minus masks
        let mut trimmed = value.clone();
        if let Some(obj) = trimmed.as_object_mut() {
            obj.remove("masks");
            if let Some(arr) = obj.get_mut("objects").and_then(|o| o.as_array_mut()) {
                for o in arr {
                    if let Some(oo) = o.as_object_mut() {
                        oo.remove("mask");
                    }
                }
            }
        }
        out = serde_json::to_string(&trimmed).unwrap_or_default();
    }
    out.trim().to_string()
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() { None } else { Some(t.to_string()) }
        }
        Value::Bool(b) => Some(if *b { "yes".into() } else { "no".into() }),
        _ => None,
    }
}

// ---------------------------------------------------------------- status

pub fn status() -> Value {
    let loaded = state()
        .loaded
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_deref()
        .map(|p| p.to_string());
    json!({
        "installed": installed(),
        "loaded": loaded.is_some(),
        "path": weights_path().to_string_lossy().to_string(),
        "engine": "cactus 4.1.4 (built-in)",
        "weights": if installed() { 22 } else { 0 },
    })
}
