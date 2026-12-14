// Engine lifecycle + chat streaming. Direct port of the Electron main-process
// logic: llama-server & sd-server child processes, health polling, log events,
// abortable chat (Stop keeps the partial text) and image generation jobs.

use crate::httpx;
use crate::logging;
use crate::paths;
use crate::settings;
use crate::downloads;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- state

pub struct LlamaProc {
    pub child: Child,
    pub port: u16,
    pub model_info: Value,
    pub mmproj: bool,
    pub model_path: String,
    pub engine: String, // "Vulkan" | "CUDA"
}

pub struct SdProc {
    pub child: Child,
    pub port: u16,
    pub model_info: Value,
}

pub struct ChatJob {
    pub abort: Arc<AtomicBool>,
    pub timed_out: Arc<AtomicBool>,
    pub started: Instant,
}

#[derive(Default)]
pub struct Engines {
    pub llama: Option<LlamaProc>,
    pub vlm: Option<LlamaProc>, // vision-bridge sidecar (describes images for blind LLMs)
    pub sd: Option<SdProc>,
    pub chat: Option<ChatJob>, // active chat OR agent job
}

pub fn lock() -> MutexGuard<'static, Engines> {
    // Engines is registered as managed state; a process-wide static keeps this simple.
    use std::sync::OnceLock;
    static ENGINES: OnceLock<Mutex<Engines>> = OnceLock::new();
    ENGINES.get_or_init(|| Mutex::new(Engines::default())).lock().unwrap_or_else(|e| e.into_inner())
}

fn physical_cores(logical: usize) -> u32 {
    let logical = logical.max(1);
    ((logical / 2).max(1)) as u32
}

fn auto_threads() -> u32 {
    let logical = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(8);
    let s = settings::load();
    if s.threads > 0 { s.threads } else { physical_cores(logical) }
}

fn random_below(n: u16) -> u16 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    (nanos % n as u32) as u16
}

// byte-slice at a UTF-8 char boundary (a plain [..n] slice panics on multibyte
// text and panic-killed the whole app in v4.4.x)
fn safe_take(s: &str, n: usize) -> &str {
    if s.len() <= n {
        return s;
    }
    let mut i = n;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    &s[..i]
}

fn safe_tail(s: &str, n: usize) -> &str {
    if s.len() <= n {
        return s;
    }
    let mut i = s.len() - n;
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    &s[i..]
}

// ---------------------------------------------------------------- helpers

#[cfg(target_os = "windows")]
fn no_window(mut cmd: Command) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}
#[cfg(not(target_os = "windows"))]
fn no_window(cmd: Command) -> Command {
    cmd
}

pub fn kill_tree(child: &mut Child) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("taskkill")
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    let _ = child.kill();
}

fn emit(app: &tauri::AppHandle, event: &str, payload: Value) {
    use tauri::Emitter;
    let _ = app.emit(event, payload);
}

// ---------------------------------------------------------------- v4.7.0 engine builds
//
// Two llama.cpp builds can live next to the app:
//   engines\llama       Vulkan build   (always bundled - runs on NVIDIA, AMD and Intel)
//   engines\llama-cuda  CUDA 12.4 build (optional "CUDA engine pack" download from
//                                     the Hardware tab; ~730 MB, fastest path on
//                                     NVIDIA laptops)
// The build actually used for a load is decided here: CUDA when it is
// installed AND an NVIDIA GPU is present, Vulkan otherwise.

pub struct EngineBuild {
    pub dir: std::path::PathBuf,
    pub label: &'static str,
}

pub fn cuda_dir() -> std::path::PathBuf {
    paths::exe_dir().join("engines").join("llama-cuda")
}

pub fn cuda_installed() -> bool {
    cuda_dir().join("llama-server.exe").is_file()
}

// enumerate ggml devices once (5 min cache): "Vulkan0 : NVIDIA GeForce RTX ..." lines
pub fn cached_device_list() -> Vec<(String, String)> {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<Option<(Instant, Vec<(String, String)>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, list)) = guard.as_ref() {
        if at.elapsed() < Duration::from_secs(300) && !list.is_empty() {
            return list.clone();
        }
    }
    let mut list: Vec<(String, String)> = Vec::new();
    if let Some(out) = crate::hardware::run_capture(paths::llama_server(), &["--list-devices"], 20) {
        for line in out.lines() {
            if let Some((id_part, name_part)) = line.split_once(':') {
                let id = id_part.trim();
                let name = name_part.trim();
                let id_low = id.to_lowercase();
                let valid = ["vulkan", "cuda", "metal", "sycl"]
                    .iter()
                    .any(|p| id_low.starts_with(p) && id_low.chars().skip(p.len()).all(|c| c.is_ascii_digit()))
                    || id_low == "rpc";
                if valid && !name.is_empty() {
                    list.push((id.to_string(), name.to_string()));
                }
            }
        }
    }
    if !list.is_empty() {
        *guard = Some((Instant::now(), list.clone()));
    }
    list
}

pub fn nvidia_present() -> bool {
    if cached_device_list().iter().any(|(_, n)| n.to_lowercase().contains("nvidia")) {
        return true;
    }
    // driver-level check (works even when Vulkan enumeration fails)
    #[cfg(target_os = "windows")]
    {
        if let Some(windir) = std::env::var_os("SystemRoot") {
            let nvcuda = std::path::PathBuf::from(windir).join("System32").join("nvcuda.dll");
            if nvcuda.is_file() {
                return true;
            }
        }
    }
    false
}

// Best Vulkan device for LLM work: on hybrid laptops the dGPU (NVIDIA / AMD
// Radeon / Intel Arc) is dramatically faster than the iGPU, but llama.cpp
// defaults to device 0 - usually the Intel/AMD iGPU. Pick the dGPU explicitly.
fn pick_best_vulkan_device() -> Option<String> {
    let devices = cached_device_list();
    let vulkan: Vec<&(String, String)> = devices.iter().filter(|(id, _)| id.to_lowercase().starts_with("vulkan")).collect();
    if vulkan.is_empty() {
        return None;
    }
    if vulkan.len() == 1 {
        return None; // single device: let the engine use its default
    }
    let discrete = ["nvidia", "geforce", "rtx", "gtx", "radeon", " amd ", "arc", "a770", "a750", "rx 7", "rx 6", "rx 9"];
    let best = vulkan
        .iter()
        .find(|(_, name)| {
            let n = format!(" {} ", name.to_lowercase());
            discrete.iter().any(|d| n.contains(d))
        })
        .or_else(|| vulkan.first());
    best.map(|(id, _)| id.clone())
}

pub fn engine_builds() -> Vec<EngineBuild> {
    let mut builds = Vec::new();
    if cuda_installed() && nvidia_present() {
        builds.push(EngineBuild { dir: cuda_dir(), label: "CUDA" });
    }
    builds.push(EngineBuild { dir: paths::engines_llama_dir(), label: "Vulkan" });
    builds
}

// ---------------------------------------------------------------- v4.6.0 load guards

// Model files the stock engine cannot run. Ternary Bonsai 2.5 ships PTQ1_0 /
// PQ2_0 / *-mtp files that need PrismML's own llama.cpp fork (CUDA/Metal) -
// loading them on the bundled Vulkan engine made it abort mid-load and, on
// low-RAM machines, took the whole app down with it. The stock-compatible
// build is Q2_0 (that is what our catalog downloads).
fn unsupported_model_reason(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_uppercase();
    if name.contains("PTQ1_0") || name.contains("PTQ2_0") || name.contains("PQ1_0") || name.contains("PQ2_0") {
        return Some(
            "This file uses the PTQ ternary format, which the bundled engine build does not support yet (still under review upstream).\n\u{2022} Remove it and download \u{201c}Ternary Bonsai 2.5 27B\u{201d} from the Models tab instead - that entry ships the Q2_0 build that runs on the stock engine at near-identical quality.\n\u{2022} The PTQ builds only run on PrismML's CUDA/Metal fork of llama.cpp.".into(),
        );
    }
    if name.contains("-MTP") || name.contains("_MTP") {
        return Some(
            "This is an MTP (multi-token prediction) build - it needs the draft head support of PrismML's llama.cpp fork and cannot load on the bundled engine.\n\u{2022} Use the plain Q2_0 build (\u{201c}Ternary Bonsai 2.5 27B\u{201d} in the Models tab).".into(),
        );
    }
    None
}

// never let a model bigger than physical RAM through - mmap would page-thrash
// the machine to a standstill (the \u{201c}app stopped responding\u{201d} crash class)
fn memory_guard(fsize: u64, name: &str) -> Option<String> {
    if fsize == 0 {
        return None;
    }
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    let total = sys.total_memory(); // bytes
    if fsize > total {
        let need_gb = (fsize as f64 / 1e9).ceil();
        let have_gb = (total as f64 / 1e9).floor();
        return Some(format!(
            "{name} needs ~{need_gb:.0} GB just for the weights, but this machine has {have_gb:.0} GB of RAM in total. Loading it would freeze Windows instead of running.\n\u{2022} Pick a smaller build of the same model (Q2_0 / Q4 instead of FP16) or a smaller model."
        ));
    }
    None
}

// turn raw engine abort lines into advice a user can act on
fn friendly_engine_error(et: &str) -> String {
    let low = et.to_lowercase();
    if low.contains("tensor type") && (low.contains("unknown") || low.contains("unsupported") || low.contains("unrecognized"))
        || low.contains("ptq1_0") || low.contains("pq2_0")
    {
        return "The engine cannot read this model file's quantization format.\n\u{2022} Ternary Bonsai PTQ1_0 / PQ2_0 builds need PrismML's own llama.cpp fork - the stock-friendly Q2_0 build is in the Models tab.\n\u{2022} Other models: prefer Q4_K_M / Q5_K_M / Q8_0 or IQ quants.".into();
    }
    if low.contains("unknown model architecture") || low.contains("unknown architecture") || low.contains("unsupported model architecture") {
        return "The engine build does not know this model's architecture yet (very new or exotic model). It may need a newer engine release - check for app updates.".into();
    }
    if low.contains("out of memory") || low.contains("failed to allocate") || low.contains("alloc buffer failed") || low.contains("not enough memory")
        || low.contains("vkallocatememory") || low.contains("out_of_device_memory") || low.contains("outofmemoryerror") || low.contains("device lost") || low.contains("vk_error") {
        return "The engine ran out of (V)RAM while loading this model.\n\u{2022} The app already retried with fewer GPU layers - if it still fails, close other apps (browsers eat VRAM too) and try again.\n\u{2022} Settings \u{2192} Engine: lower Context size, or set GPU offload to \u{201c}CPU\u{201d}.\n\u{2022} Or use a smaller build of the model (Q4_K_S / Q3 instead of Q4_K_M).".into();
    }
    if low.contains("cuda") || low.contains("cublas") || low.contains("cudart") {
        return "The CUDA engine could not initialize on this GPU (driver too old or a runtime DLL is missing).\n\u{2022} The app automatically retried on the Vulkan engine.\n\u{2022} For the fastest CUDA path, update the NVIDIA driver (GeForce app / Windows Update) and reinstall the CUDA pack.".into();
    }
    if low.contains("no vulkan") || low.contains("vulkan device") || low.contains("vk instance") || low.contains("vulkan runtime") || low.contains("no devices") {
        return "No usable Vulkan GPU was found.\n\u{2022} Update the graphics driver (the Vulkan runtime ships with it) and restart the app.\n\u{2022} Or set GPU offload to \u{201c}CPU\u{201d} in Settings \u{2192} Engine - everything keeps working, just slower.".into();
    }
    if low.contains("no such file") || low.contains("file not found") || low.contains("failed to open") {
        return "The engine could not open the model file - it may have been moved, renamed or is still downloading. Re-download it from the Models tab.".into();
    }
    let lines: Vec<String> = et
        .lines()
        .filter(|l| {
            let low = l.to_lowercase();
            ["error", "failed", "cannot", "unknown", "unsupported", "invalid", "assert", "fatal", "exceeds"]
                .iter()
                .any(|w| low.contains(w))
        })
        .take(3)
        .map(|s| s.to_string())
        .collect();
    if lines.is_empty() {
        "Engine exited while loading the model".to_string()
    } else {
        lines.join("\n")
    }
}

// ---------------------------------------------------------------- llama status

pub fn llama_status() -> Value {
    let engines = lock();
    match &engines.llama {
        Some(p) => json!({
            "running": true,
            "pid": p.child.id(),
            "port": p.port,
            "model": p.model_info,
            "hasMmproj": p.mmproj,
            "engine": p.engine
        }),
        None => json!({ "running": false, "pid": null, "port": null, "model": null, "hasMmproj": false, "engine": null }),
    }
}

pub fn sd_status() -> Value {
    let engines = lock();
    match &engines.sd {
        Some(p) => json!({ "running": true, "port": p.port, "model": p.model_info }),
        None => json!({ "running": false, "port": null, "model": null }),
    }
}

// ---------------------------------------------------------------- start LLM

pub struct StartOpts {
    pub model_path: String,
    pub mmproj_path: Option<String>,
    pub model_info: Value,
    pub ctx_size: Option<u32>,
}

pub fn start_llm(app: tauri::AppHandle, opts: StartOpts) -> Value {
    // stop any previous engine (and abort its chat) first
    abort_active_chat();
    let had_engine = {
        let mut engines = lock();
        if let Some(ref mut old) = engines.llama {
            kill_tree(&mut old.child);
        }
        let had = engines.llama.is_some();
        engines.llama = None;
        had
    };
    // give the old process a moment to release the model file + VRAM -
    // but don't make a cold start wait for nothing
    if had_engine {
        std::thread::sleep(Duration::from_millis(800));
    }

    let model_path = std::path::PathBuf::from(&opts.model_path);
    if !model_path.is_file() {
        return json!({ "ok": false, "error": format!("Model file not found: {}", opts.model_path) });
    }

    // v4.6.0 pre-flight guards: refuse the files the engine provably cannot
    // run (PTQ/MTP ternary builds) and the ones bigger than physical RAM -
    // both used to end in a dead engine at best and a frozen app at worst.
    if let Some(reason) = unsupported_model_reason(&opts.model_path) {
        logging::log(&format!("start_llm blocked: {}", reason));
        return json!({ "ok": false, "error": reason });
    }
    let fsize = std::fs::metadata(&model_path).map(|m| m.len()).unwrap_or(0);
    let display_name = opts
        .model_info
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("This model")
        .to_string();
    if let Some(reason) = memory_guard(fsize, &display_name) {
        logging::log(&format!("start_llm blocked: {}", reason));
        return json!({ "ok": false, "error": reason });
    }

    let s = settings::load();

    // ctx guard: never pass 0 (the v4.1.0 all-zero settings did exactly that)
    let ctx = opts
        .ctx_size
        .filter(|c| *c >= 256)
        .unwrap_or_else(|| if s.ctx_size >= 256 { s.ctx_size } else { 4096 });

    // --jinja only when the GGUF embeds its own chat template: modern models
    // get native OpenAI-style tool calls (Agent mode!) and exact templates;
    // GGUFs without one keep the engine's legacy template table.
    let use_jinja = crate::gguf::inspect_gguf(&opts.model_path)
        .get("metadata")
        .and_then(|m| m.get("tokenizer.chat_template"))
        .is_some();

    // v4.7.0 attempt ladder: the old versions gave up after the first failure.
    // A hybrid laptop with the engine on the weak iGPU, an NVIDIA dGPU without
    // the CUDA pack, or a full -ngl 99 offload that did not fit VRAM all ended
    // in a dead engine. Now: CUDA build -> Vulkan build fallback, and
    // 99 layers -> 33 -> 0 (CPU) automatic retries.
    let cpu_only = s.gpu_offload == "cpu";
    let cfg_ngl: u32 = if cpu_only { 0 } else if s.offload_layers > 0 { s.offload_layers } else { 99 };
    let builds = engine_builds();
    if builds.is_empty() {
        return json!({ "ok": false, "error": "No llama.cpp engine build was found next to the app (engines\\llama). Reinstall the app." });
    }

    let mut build_idx = 0usize;
    let mut ngl = cfg_ngl;
    let mut last_err = String::from("The engine could not be started.");
    const MAX_ATTEMPTS: u32 = 4;
    let mut attempt = 0u32;
    loop {
        attempt += 1;
        let build = &builds[build_idx.min(builds.len() - 1)];
        if attempt > 1 {
            logging::log(&format!("load attempt {attempt}/{MAX_ATTEMPTS}: {} engine, -ngl {ngl}", build.label));
        }
        match spawn_llama_once(&app, build, &opts, &s, ctx, ngl, use_jinja, fsize) {
            Ok(v) => return v,
            Err((msg, retry)) => {
                last_err = msg;
                if attempt >= MAX_ATTEMPTS {
                    break;
                }
                let note = match retry {
                    RetryKind::SwitchBuild => {
                        if build_idx + 1 < builds.len() {
                            build_idx += 1;
                            Some(format!(
                                "The {} engine could not run this model - retrying with the {} build.",
                                build.label, builds[build_idx].label
                            ))
                        } else {
                            None
                        }
                    }
                    RetryKind::FewerLayers => {
                        let next = if ngl > 33 { 33 } else { 0 };
                        if next < ngl {
                            let old = ngl;
                            ngl = next;
                            Some(format!(
                                "The GPU ran out of memory at {old} offloaded layers - retrying with {}.",
                                if ngl == 0 { "everything on the CPU (slower but it works)".to_string() } else { format!("{ngl} layers (the rest on the CPU)") }
                            ))
                        } else {
                            None
                        }
                    }
                    RetryKind::None => None,
                };
                match note {
                    Some(n) => {
                        logging::log(&n);
                        emit(&app, "llama-log", json!(format!("\n[note] {n}\n")));
                        continue;
                    }
                    None => break,
                }
            }
        }
    }
    json!({ "ok": false, "error": last_err })
}

enum RetryKind {
    None,
    SwitchBuild,
    FewerLayers,
}

// classify an engine failure so the attempt ladder knows what to try next
fn classify_failure(err_text: &str) -> RetryKind {
    let low = err_text.to_lowercase();
    // the file itself is the problem - no retry can help
    let unsupported = [
        "tensor type", "unknown model architecture", "unsupported model architecture", "unknown architecture",
        "gguf magic", "not a gguf", "ptq1_0", "pq2_0", "mtp", "invalid gguf", "model file format",
    ];
    if unsupported.iter().any(|w| low.contains(w)) {
        return RetryKind::None;
    }
    // CUDA runtime problems (missing cublas, driver too old) - Vulkan still works
    let cuda_runtime = [
        "cuda", "cublas", "cudart", "nvml", "could not load", "cannot load", "failed to load", "the specified module could not be found",
    ];
    if cuda_runtime.iter().any(|w| low.contains(w)) {
        return RetryKind::SwitchBuild;
    }
    // out of (V)RAM while offloading - fewer layers can fix it
    let oom = [
        "out of memory", "failed to allocate", "alloc buffer failed", "not enough memory",
        "vkallocatememory", "out_of_device_memory", "outofmemoryerror", "device lost", "vk_error",
    ];
    if oom.iter().any(|w| low.contains(w)) {
        return RetryKind::FewerLayers;
    }
    RetryKind::None
}

// One full llama-server start: spawn, log tailing, death watcher, memory
// watchdog and the health poll. Ok(value) when the server answers /health,
// Err((user-facing message, retry hint)) when it dies or times out.
fn spawn_llama_once(
    app: &tauri::AppHandle,
    build: &EngineBuild,
    opts: &StartOpts,
    s: &settings::Settings,
    ctx: u32,
    ngl: u32,
    use_jinja: bool,
    fsize: u64,
) -> Result<Value, (String, RetryKind)> {
    let port: u16 = 18900 + random_below(100);

    let mut args: Vec<String> = vec![
        "--host".into(), "127.0.0.1".into(), "--port".into(), port.to_string(),
        "-m".into(), opts.model_path.clone(),
        "-c".into(), ctx.to_string(),
        "-t".into(), auto_threads().to_string(),
        "--flash-attn".into(), "auto".into(),
        "--no-ui".into(),
        // KV cache chunk reuse: multi-turn chats re-evaluate only the new
        // tokens instead of the whole conversation (ignored automatically
        // for multimodal contexts on engine builds without support)
        "--cache-reuse".into(), "256".into(),
    ];
    // v4.7.0: --jinja enables the model's own chat template + native tool
    // calls (Agent mode) - only for GGUFs that embed a template (all modern
    // models do; older ones keep the engine's legacy template table).
    if use_jinja {
        args.push("--jinja".into());
    }
    if let Some(mm) = &opts.mmproj_path {
        if std::path::PathBuf::from(mm).is_file() {
            args.push("--mmproj".into());
            args.push(mm.clone());
        }
    }
    // GPU offload + device pick
    // v4.7.0: on hybrid laptops the engine used to grab Vulkan device 0 -
    // usually the weak iGPU while the NVIDIA/AMD dGPU sat idle. Now the
    // discrete GPU is picked explicitly whenever more than one device exists.
    if ngl == 0 {
        args.push("-ngl".into());
        args.push("0".into());
    } else {
        args.push("-ngl".into());
        args.push(ngl.to_string());
        let device: Option<String> = if s.gpu_offload == "vulkan" && !s.vulkan_device.is_empty() {
            Some(s.vulkan_device.clone()) // explicit user choice wins
        } else if build.label == "Vulkan" {
            pick_best_vulkan_device()
        } else {
            None // CUDA build: device 0 is the NVIDIA GPU already
        };
        if let Some(dev) = device {
            args.push("--device".into());
            args.push(dev);
        }
    }

    let server_exe = build.dir.join("llama-server.exe");
    logging::log(&format!(
        "starting llama-server ({}) on port {port}: {}",
        build.label,
        server_exe.display()
    ));

    let mut child = match no_window(Command::new(&server_exe))
        .args(&args)
        .current_dir(&build.dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("Failed to start the {0} engine: {e}", build.label);
            logging::log(&msg);
            return Err((msg, RetryKind::SwitchBuild));
        }
    };

    let mmproj = opts
        .mmproj_path
        .as_deref()
        .map(|p| std::path::PathBuf::from(p).is_file())
        .unwrap_or(false);

    let pid = child.id();
    let _ = pid;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let err_text = Arc::new(Mutex::new(String::new()));

    let mut readers: Vec<Box<dyn Read + Send>> = Vec::new();
    if let Some(s) = stdout {
        readers.push(Box::new(s));
    }
    if let Some(s) = stderr {
        readers.push(Box::new(s));
    }
    for stream in readers {
        let app = app.clone();
        let err_text = err_text.clone();
        std::thread::spawn(move || {
            let mut stream = stream;
            let mut buf = [0u8; 4096];
            // v4.6.0: log throttling - a 27B model load spews thousands of
            // progress ticks; emitting one IPC event per 4 KB chunk flooded
            // the webview. Batch them: at most one event / 250 ms / 16 KB.
            let mut pending = String::new();
            let mut last_emit = Instant::now();
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => {
                        if !pending.is_empty() {
                            emit(&app, "llama-log", json!(pending.clone()));
                        }
                        break;
                    }
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&buf[..n]).to_string();
                        pending.push_str(&text);
                        let looks_bad = ["error", "failed", "cannot", "abort", "unknown", "unsupported", "fatal", "assert"]
                            .iter()
                            .any(|w| text.to_lowercase().contains(w));
                        if looks_bad {
                            let mut et = err_text.lock().unwrap_or_else(|e| e.into_inner());
                            et.push_str(&text);
                            // cap: a crashing engine must not eat RAM
                            if et.len() > 32 * 1024 {
                                let keep: String = safe_tail(&et, 24 * 1024).to_string();
                                *et = keep;
                            }
                        }
                        if pending.len() >= 16 * 1024 || last_emit.elapsed() >= Duration::from_millis(250) {
                            emit(&app, "llama-log", json!(pending.clone()));
                            pending.clear();
                            last_emit = Instant::now();
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    // store the proc immediately (llamaStatus must reflect "running" while loading)
    {
        let mut engines = lock();
        engines.llama = Some(LlamaProc {
            child,
            port,
            model_info: opts.model_info.clone(),
            mmproj,
            model_path: opts.model_path.clone(),
            engine: build.label.to_string(),
        });
    }

    // watcher: when the process dies before/after startup, update state + notify UI.
    // Port check: a failed attempt's watcher must never touch the engine of a
    // LATER retry attempt (v4.7.0 retry ladder).
    {
        let app = app.clone();
        std::thread::spawn(move || {
            // poll the pid without consuming the child: try lock and kill check
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let mut engines = lock();
                // this attempt was replaced by a newer one - stop watching
                if engines.llama.as_ref().map(|p| p.port) != Some(port) {
                    return;
                }
                let running = match &mut engines.llama {
                    Some(p) => {
                        if p.child.try_wait().map(|r| r.is_some()).unwrap_or(true) {
                            // process ended
                            kill_tree(&mut p.child);
                            false
                        } else {
                            true
                        }
                    }
                    None => false,
                };
                if !running {
                    if engines.llama.is_some() {
                        engines.llama = None;
                        emit(&app, "llama-status", llama_status());
                    }
                    return;
                }
                drop(engines);
            }
        });
    }

    // v4.6.0 memory watchdog: a big model that eats every last byte of RAM
    // would page-thrash Windows until the whole app "stops responding".
    // Watch free memory while the engine loads; when it gets critical,
    // kill the engine with a reason instead of letting the machine die.
    let kill_reason: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    {
        let kill_reason = kill_reason.clone();
        let app = app.clone();
        std::thread::spawn(move || {
            let mut sys = sysinfo::System::new();
            let mut critical_ticks = 0u32;
            loop {
                std::thread::sleep(Duration::from_millis(2000));
                let reason_set = kill_reason.lock().unwrap_or_else(|e| e.into_inner()).is_some();
                if reason_set {
                    return; // another path already resolved the outcome
                }
                // load finished (server healthy) or died - the guard is over
                if let Ok(reply) = httpx::get_json(port, "/health") {
                    if reply.json.get("status").and_then(|v| v.as_str()) == Some("ok") {
                        return;
                    }
                }
                let mut engines = lock();
                // this attempt was replaced by a newer one - stop guarding
                if engines.llama.as_ref().map(|p| p.port) != Some(port) {
                    return;
                }
                let running = match &mut engines.llama {
                    Some(p) => p.child.try_wait().map(|r| r.is_none()).unwrap_or(false),
                    None => false,
                };
                if !running {
                    return; // engine died or was stopped - nothing to guard
                }
                drop(engines);
                sys.refresh_memory();
                let free = sys.free_memory();
                if free < 600 * 1024 * 1024 {
                    critical_ticks += 1;
                } else {
                    critical_ticks = 0;
                }
                if critical_ticks >= 2 {
                    let msg = "The engine was loading this model with almost no RAM left (<600 MB free), so it was stopped to keep Windows responsive.\n\u{2022} Close other apps and try again.\n\u{2022} Settings \u{2192} Engine: try \u{201c}CPU\u{201d} offload with fewer layers, or a lower Context size.\n\u{2022} Or pick a smaller build of the model.".to_string();
                    logging::log("memory watchdog: killing llama-server (RAM critical)");
                    *kill_reason.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg);
                    let mut engines = lock();
                    if let Some(ref mut p) = engines.llama {
                        kill_tree(&mut p.child);
                    }
                    engines.llama = None;
                    drop(engines);
                    emit(&app, "llama-status", llama_status());
                    return;
                }
            }
        });
    }

    // health polling
    let mut tries = 0u32;
    // v4.6.0: scale the startup budget with the model size - a dense 27B on
    // CPU legitimately needs many minutes to mmap + repack tensors.
    let max_tries: u32 = 800 + ((fsize / 1_000_000_000) as u32 * 90).min(1500);
    loop {
        tries += 1;
        {
            let engines = lock();
            if engines.llama.is_none() {
                // died during startup (error, abort or watchdog) - explain it
                let reason = kill_reason.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if let Some(reason) = reason {
                    return Err((reason, RetryKind::None));
                }
                let et = err_text.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let msg = if et.is_empty() {
                    "Engine exited while loading the model".to_string()
                } else {
                    friendly_engine_error(&et)
                };
                let retry = classify_failure(&et);
                return Err((msg, retry));
            }
        }
        if let Ok(reply) = httpx::get_json(port, "/health") {
            if reply.json.get("status").and_then(|v| v.as_str()) == Some("ok") {
                *kill_reason.lock().unwrap_or_else(|e| e.into_inner()) = None;
                let mut modalities = vec!["text".to_string()];
                if let Ok(pr) = httpx::get_json(port, "/props") {
                    if let Some(m) = pr.json.get("modalities") {
                        if let Some(arr) = m.as_array() {
                            modalities = arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
                        }
                    }
                }
                emit(&app, "llama-status", llama_status());
                logging::log("llama-server ready");
                return Ok(json!({ "ok": true, "port": port, "modalities": modalities, "engine": build.label }));
            }
        }
        if tries > max_tries {
            // ~4 min base + ~27 s per GB (cap ~11.5 min): big MoE models
            // (qwen3-coder-30b) on CPU legitimately need minutes to warm up
            let et = err_text.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let extra = if et.is_empty() { String::new() } else { format!("\n{}", safe_take(&et, 500)) };
            *kill_reason.lock().unwrap_or_else(|e| e.into_inner()) =
                Some("timeout".into()); // stop the watchdog before stop_llm
            stop_llm(&app);
            return Err((format!("Engine did not become ready in time.{extra}"), RetryKind::None));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

pub fn stop_llm(app: &tauri::AppHandle) -> Value {
    abort_active_chat();
    {
        let mut engines = lock();
        if let Some(ref mut p) = engines.llama {
            kill_tree(&mut p.child);
        }
        engines.llama = None;
    }
    stop_vlm_quiet();
    emit(app, "llama-status", llama_status());
    json!({ "ok": true })
}

// stop the vision-bridge sidecar without emitting UI events
pub fn stop_vlm_quiet() {
    let mut engines = lock();
    if let Some(ref mut p) = engines.vlm {
        kill_tree(&mut p.child);
    }
    engines.vlm = None;
    vlm_cache().lock().unwrap_or_else(|e| e.into_inner()).clear();
}

// ---------------------------------------------------------------- chat streaming

fn abort_active_chat() {
    let mut engines = lock();
    if let Some(job) = &engines.chat {
        job.abort.store(true, Ordering::SeqCst);
    }
    engines.chat = None;
}

pub fn chat_stop() -> Value {
    let mut engines = lock();
    if let Some(job) = &engines.chat {
        job.abort.store(true, Ordering::SeqCst);
        return json!({ "ok": true });
    }
    json!({ "ok": false, "error": "Nothing is generating" })
}

// human-friendly engine error extraction (image-not-supported, context overflow)
pub fn extract_api_error(body: &str) -> String {
    let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let msg = parsed
        .get("error")
        .and_then(|e| e.get("message").and_then(|m| m.as_str()).map(|s| s.to_string()).or_else(|| e.as_str().map(|s| s.to_string())))
        .or_else(|| parsed.get("message").and_then(|m| m.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| body.to_string());
    let m = msg.as_str();
    if m.contains("image input is not supported") {
        return "This model cannot see images. Two options:\n\u{2022} Install Mirage (Models \u{2192} Vision, 22 MB) and turn on \u{201c}Vision bridge\u{201d} in Settings \u{2192} Vision & Agent \u{2014} the built-in vision engine describes your images for this model automatically.\n\u{2022} Or switch the chat to a vision model \u{1f441} that has its mmproj projector.".into();
    }
    let low = m.to_lowercase();
    let context_err = [
        "exceeds the available context", "context size", "context window", "prompt too long",
        "too many tokens", "maximum context",
    ]
    .iter()
    .any(|w| low.contains(w))
        || (low.contains("exceeds") && (low.contains("context") || low.contains("tokens")));
    if context_err {
        let mut s: String = m.chars().take(400).collect();
        s.push_str("\n\nTip: the conversation plus attached documents is longer than the model's context. Lower \"Document context\" in Settings → Generation, start a new chat, or raise Context size and reload the model.");
        return s;
    }
    let mut s: String = m.chars().take(800).collect();
    if s.is_empty() {
        s = "Unknown engine error".into();
    }
    s
}

pub fn chat(
    app: tauri::AppHandle,
    messages: Value,
    opts: Option<Value>,
) -> Value {
    let (port, _model, has_mmproj) = {
        let engines = lock();
        match &engines.llama {
            Some(p) => (p.port, p.model_info.clone(), p.mmproj),
            None => return json!({ "ok": false, "error": "No model is running" }),
        }
    };

    let s = settings::load();
    let temperature = opts.as_ref().and_then(|o| o.get("temperature")).and_then(|v| v.as_f64()).unwrap_or(s.temperature);
    let top_p = opts.as_ref().and_then(|o| o.get("topP")).and_then(|v| v.as_f64()).unwrap_or(s.top_p);
    let mut max_tokens = opts.as_ref().and_then(|o| o.get("maxTokens")).and_then(|v| v.as_f64()).unwrap_or(s.max_tokens as f64);
    // never send a one-token cap: that is the v4.1.0 settings bug that
    // produced the "Sure"-then-nothing one-word replies
    if max_tokens == 1.0 {
        logging::log("chat: maxTokens=1 (v4.1.0 settings signature) - generating up to 1024 tokens");
        max_tokens = 1024.0;
    }

    // ---- vision bridge: describe attached images when this model cannot see ----
    // Mirage (in-process engine) is preferred when installed; a GGUF VLM
    // sidecar (SmolVLM & co) is the fallback.
    let mut messages = messages;
    let mut bridge = json!({ "count": 0, "model": null });
    if count_image_parts(&messages) > 0 && !has_mmproj {
        if !s.vision_bridge {
            // fall through: llama-server's own "image input is not supported"
            // error will surface and explain how to fix this
        } else {
            let mirage_preferred = match s.vision_bridge_model.as_str() {
                "mirage" => true,
                "" => crate::mirage::installed(), // auto: prefer Mirage when installed
                _ => false,
            };
            let bridged = if mirage_preferred {
                bridge_messages_mirage(&app, &mut messages)
            } else {
                bridge_messages(&app, &s, &mut messages)
            };
            match bridged {
                Ok((count, model_name)) => {
                    bridge = json!({ "count": count, "model": model_name });
                    emit(&app, "vision-bridge", json!({ "stage": "done", "count": count, "model": model_name }));
                }
                Err(e) => {
                    logging::log(&format!("vision bridge failed: {e}"));
                    emit(&app, "vision-bridge", json!({ "stage": "error", "error": e }));
                }
            }
        }
    }

    // ---- request body: degenerate sampler values are omitted, never sent ----
    let mut body = serde_json::Map::new();
    body.insert("model".into(), json!("local"));
    body.insert("messages".into(), messages);
    if temperature > 0.0 { body.insert("temperature".into(), json!(temperature)); }
    if top_p > 0.0 { body.insert("top_p".into(), json!(top_p)); }
    if max_tokens > 0.0 { body.insert("max_tokens".into(), json!(max_tokens)); }
    body.insert("stream".into(), json!(true));
    // KV cache reuse between turns = big prompt-speedup on multi-turn chats
    body.insert("cache_prompt".into(), json!(true));
    let body = Value::Object(body);

    let abort = Arc::new(AtomicBool::new(false));
    let timed_out = Arc::new(AtomicBool::new(false));
    {
        let mut engines = lock();
        engines.chat = Some(ChatJob { abort: abort.clone(), timed_out: timed_out.clone(), started: Instant::now() });
    }

    let response = httpx::post_stream(port, "/v1/chat/completions", serde_json::to_string(&body).unwrap_or_default());
    let mut resp = match response {
        Ok(r) => r,
        Err(e) => {
            clear_chat_job();
            return json!({ "ok": false, "error": e });
        }
    };

    if resp.status() != 200 {
        let text = resp.into_string().unwrap_or_default();
        clear_chat_job();
        return json!({ "ok": false, "error": extract_api_error(&text) });
    }

    let mut reader = resp.into_reader();
    let mut full = String::new();
    let mut carry = String::new();
    let mut chunk = [0u8; 8192];
    let started = Instant::now();
    let mut last_data = Instant::now();
    let mut token_count: u64 = 0;
    // token coalescing: many small "chat-token" events per second are the
    // single biggest IPC cost of streaming - batch them into ~40ms bursts
    let mut pending = String::new();
    let mut last_emit = Instant::now();
    let flush = |app: &tauri::AppHandle, pending: &mut String| {
        if !pending.is_empty() {
            emit(app, "chat-token", json!({ "text": pending.as_str() }));
            pending.clear();
        }
    };

    loop {
        // abort / timeout / elapsed checks between every read
        if abort.load(Ordering::SeqCst) {
            let timed_out = timed_out.load(Ordering::SeqCst);
            flush(&app, &mut pending);
            clear_chat_job();
            if timed_out && full.is_empty() {
                return json!({ "ok": false, "error": "Generation timed out" });
            }
            return json!({ "ok": true, "text": full, "stopped": true, "tokens": token_count });
        }
        if started.elapsed() > Duration::from_secs(1800) {
            timed_out.store(true, Ordering::SeqCst);
            abort.store(true, Ordering::SeqCst);
            continue; // loop once more to return via the abort branch
        }
        // stall watchdog: prompt evaluation can legitimately take minutes on
        // CPU, but 10 minutes without a single byte means the engine is stuck
        if last_data.elapsed() > Duration::from_secs(600) && full.is_empty() {
            flush(&app, &mut pending);
            clear_chat_job();
            return json!({ "ok": false, "error": "The engine stopped responding (no output for 10 minutes). Try a smaller context or a smaller model." });
        }
        match reader.read(&mut chunk) {
            Ok(0) => {
                flush(&app, &mut pending);
                clear_chat_job();
                return json!({ "ok": true, "text": full, "stopped": false, "tokens": token_count, "visionBridge": bridge });
            }
            Ok(n) => {
                last_data = Instant::now();
                carry.push_str(&String::from_utf8_lossy(&chunk[..n]));
                // SSE lines are split on '\n'
                while let Some(pos) = carry.find('\n') {
                    let line: String = carry.drain(..=pos).collect();
                    let line = line.trim();
                    if !line.starts_with("data:") {
                        continue;
                    }
                    let data = line[5..].trim();
                    if data == "[DONE]" {
                        continue;
                    }
                    if let Ok(j) = serde_json::from_str::<Value>(data) {
                        let delta = j
                            .get("choices").and_then(|c| c.get(0))
                            .and_then(|c| c.get("delta"))
                            .and_then(|d| d.get("content"))
                            .and_then(|c| c.as_str());
                        if let Some(delta) = delta {
                            if !delta.is_empty() {
                                full.push_str(delta);
                                token_count += 1;
                                pending.push_str(delta);
                                if pending.len() >= 16384 || last_emit.elapsed() >= Duration::from_millis(40) {
                                    flush(&app, &mut pending);
                                    last_emit = Instant::now();
                                }
                            }
                        }
                    }
                }
            }
            Err(e) => {
                let kind = e.kind();
                if kind == std::io::ErrorKind::WouldBlock || kind == std::io::ErrorKind::TimedOut || kind == std::io::ErrorKind::Interrupted {
                    // keep the UI live while waiting for the next chunk
                    if last_emit.elapsed() >= Duration::from_millis(40) {
                        flush(&app, &mut pending);
                        last_emit = Instant::now();
                    }
                    continue;
                }
                // connection ended abruptly: if user-aborted keep partial text;
                // if we already have text the stream simply finished, keep it
                if abort.load(Ordering::SeqCst) {
                    flush(&app, &mut pending);
                    clear_chat_job();
                    let timed_out = timed_out.load(Ordering::SeqCst);
                    if timed_out && full.is_empty() {
                        return json!({ "ok": false, "error": "Generation timed out" });
                    }
                    return json!({ "ok": true, "text": full, "stopped": true, "tokens": token_count });
                }
                if !full.is_empty() {
                    logging::log(&format!("chat stream ended with {e} - keeping partial text"));
                    flush(&app, &mut pending);
                    clear_chat_job();
                    return json!({ "ok": true, "text": full, "stopped": false, "tokens": token_count, "visionBridge": bridge });
                }
                clear_chat_job();
                return json!({ "ok": false, "error": format!("{e}") });
            }
        }
    }
}

fn clear_chat_job() {
    let mut engines = lock();
    engines.chat = None;
}

// ---------------------------------------------------------------- vision bridge
// Lets a text-only LLM "see": a small vision model (sidecar llama-server with
// mmproj) describes each attached image, and the description is injected as
// text into the conversation before the main model runs.

#[derive(Clone)]
struct BridgeModel {
    id: String,
    name: String,
    model_path: String,
    mmproj_path: String,
}

fn resolve_bridge_model(s: &settings::Settings) -> Option<BridgeModel> {
    let list = downloads::list_installed();
    let mut candidates: Vec<BridgeModel> = Vec::new();
    let extract = |e: &Value| -> Option<BridgeModel> {
        Some(BridgeModel {
            id: e.get("id").and_then(|v| v.as_str())?.to_string(),
            name: e.get("name").and_then(|v| v.as_str()).unwrap_or("vision model").to_string(),
            model_path: e.get("modelPath").and_then(|v| v.as_str())?.to_string(),
            mmproj_path: e.get("mmprojPath").and_then(|v| v.as_str())?.to_string(),
        })
    };
    if let Some(arr) = list.get("vision").and_then(|v| v.as_array()) {
        for e in arr {
            if e.get("installed").and_then(|v| v.as_bool()).unwrap_or(false) {
                if let Some(bm) = extract(e) { candidates.push(bm); }
            }
        }
    }
    if let Some(arr) = list.get("custom").and_then(|v| v.as_array()) {
        for e in arr {
            if let Some(bm) = extract(e) { candidates.push(bm); }
        }
    }
    let wanted = s.vision_bridge_model.trim();
    if !wanted.is_empty() {
        if let Some(found) = candidates.iter().find(|c| c.id == wanted) {
            return Some(found.clone());
        }
    }
    candidates.first().cloned()
}

fn vlm_cache() -> &'static Mutex<HashMap<u64, String>> {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<HashMap<u64, String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn data_url_hash(url: &str) -> u64 {
    use std::hash::DefaultHasher;
    let mut h = DefaultHasher::new();
    url.hash(&mut h);
    h.finish()
}

// count messages carrying image parts (content array with image_url entries)
pub fn count_image_parts(messages: &Value) -> usize {
    let mut n = 0;
    if let Some(arr) = messages.as_array() {
        for m in arr {
            if let Some(parts) = m.get("content").and_then(|c| c.as_array()) {
                for p in parts {
                    if p.get("type").and_then(|t| t.as_str()) == Some("image_url") {
                        n += 1;
                    }
                }
            }
        }
    }
    n
}

const DESCRIBE_PROMPT: &str = "Describe this image precisely and completely for someone who cannot see it. Include: the type of image (photo, screenshot, diagram, chart, meme), the main subjects and their arrangement, ALL visible text verbatim (OCR it carefully), relevant numbers, colors, and anything a person would need to answer questions about it. Be factual and thorough.";

fn describe_image(app: &tauri::AppHandle, port: u16, url: &str) -> Result<String, String> {
    let cached = vlm_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&data_url_hash(url))
        .cloned();
    if let Some(c) = cached {
        return Ok(c);
    }
    let body = json!({
        "messages": [{
            "role": "user",
            "content": [
                { "type": "text", "text": DESCRIBE_PROMPT },
                { "type": "image_url", "image_url": { "url": url } }
            ]
        }],
        "max_tokens": 320,
        "temperature": 0.2
    });
    let reply = httpx::post_json(port, "/v1/chat/completions", &body)?;
    let text = reply
        .json
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if text.is_empty() {
        return Err("the vision model returned an empty description".into());
    }
    let mut cache = vlm_cache().lock().unwrap_or_else(|e| e.into_inner());
    if cache.len() >= 24 {
        cache.clear(); // keep it simple: reset when full
    }
    cache.insert(data_url_hash(url), text.clone());
    let _ = app;
    Ok(text)
}

// start (or reuse) the sidecar vision model
fn ensure_vlm(bm: &BridgeModel) -> Result<u16, String> {
    {
        let engines = lock();
        if let Some(p) = &engines.vlm {
            if p.model_path == bm.model_path {
                // still healthy?
                if let Ok(r) = httpx::get_json(p.port, "/health") {
                    if r.json.get("status").and_then(|v| v.as_str()) == Some("ok") {
                        return Ok(p.port);
                    }
                }
            }
        }
    }
    stop_vlm_quiet();
    std::thread::sleep(Duration::from_millis(400));

    let s = settings::load();
    let port: u16 = 19200 + random_below(100);
    // v4.7.0: sidecar uses the best available build (CUDA pack when present)
    let build = engine_builds().into_iter().next()
        .unwrap_or(EngineBuild { dir: paths::engines_llama_dir(), label: "Vulkan" });
    let mut args: Vec<String> = vec![
        "--host".into(), "127.0.0.1".into(), "--port".into(), port.to_string(),
        "-m".into(), bm.model_path.clone(),
        "--mmproj".into(), bm.mmproj_path.clone(),
        "-c".into(), "2048".into(),
        "-t".into(), auto_threads().to_string(),
        "--flash-attn".into(), "auto".into(),
        "--no-ui".into(),
    ];
    if s.gpu_offload == "cpu" {
        args.push("-ngl".into());
        args.push("0".into());
    } else {
        args.push("-ngl".into());
        args.push((if s.offload_layers > 0 { s.offload_layers } else { 99 }).to_string());
        let device: Option<String> = if s.gpu_offload == "vulkan" && !s.vulkan_device.is_empty() {
            Some(s.vulkan_device.clone())
        } else if build.label == "Vulkan" {
            pick_best_vulkan_device()
        } else {
            None
        };
        if let Some(dev) = device {
            args.push("--device".into());
            args.push(dev);
        }
    }
    logging::log(&format!("vision bridge: starting sidecar {} on port {port} ({})", bm.name, build.label));
    let mut child = no_window(Command::new(build.dir.join("llama-server.exe")))
        .args(&args)
        .current_dir(&build.dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start the vision model: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let err_text = Arc::new(Mutex::new(String::new()));
    let mut readers: Vec<Box<dyn Read + Send>> = Vec::new();
    if let Some(s) = stdout {
        readers.push(Box::new(s));
    }
    if let Some(s) = stderr {
        readers.push(Box::new(s));
    }
    for stream in readers {
        let err_text = err_text.clone();
        std::thread::spawn(move || {
            let mut stream = stream;
            let mut buf = [0u8; 4096];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&buf[..n]).to_string();
                        if ["error", "failed", "cannot", "abort"].iter().any(|w| text.to_lowercase().contains(w)) {
                            err_text.lock().unwrap_or_else(|e| e.into_inner()).push_str(&text);
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    {
        let mut engines = lock();
        engines.vlm = Some(LlamaProc {
            child,
            port,
            model_info: json!({ "id": bm.id, "name": bm.name }),
            mmproj: true,
            model_path: bm.model_path.clone(),
            engine: build.label.to_string(),
        });
    }

    // health poll (vision models are small; ~90s is plenty)
    let mut tries = 0u32;
    loop {
        tries += 1;
        {
            let engines = lock();
            if engines.vlm.is_none() {
                let et = err_text.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let msg = if et.is_empty() { "vision model exited".to_string() } else { et.chars().take(400).collect() };
                return Err(msg);
            }
        }
        if let Ok(reply) = httpx::get_json(port, "/health") {
            if reply.json.get("status").and_then(|v| v.as_str()) == Some("ok") {
                return Ok(port);
            }
        }
        if tries > 300 {
            stop_vlm_quiet();
            return Err("vision model did not become ready in time".into());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

// public wrapper used by the agent loop (agent.rs)
pub fn bridge_for_agent(app: &tauri::AppHandle, s: &settings::Settings, messages: &mut Value) -> Result<(usize, String), String> {
    let mirage_preferred = match s.vision_bridge_model.as_str() {
        "mirage" => true,
        "" => crate::mirage::installed(), // auto: prefer Mirage when installed
        _ => false,
    };
    if mirage_preferred {
        bridge_messages_mirage(app, messages)
    } else {
        bridge_messages(app, s, messages)
    }
}

// rewrite messages in place: image parts -> text descriptions. Returns
// (described_count, model_name).
fn bridge_messages(app: &tauri::AppHandle, s: &settings::Settings, messages: &mut Value) -> Result<(usize, String), String> {
    let bm = resolve_bridge_model(s)
        .ok_or_else(|| "No vision model installed for the Vision Bridge. Open the Models tab and download one (e.g. SmolVLM 500M), then retry.".to_string())?;
    let port = ensure_vlm(&bm)?;

    let arr = match messages.as_array_mut() {
        Some(a) => a,
        None => return Ok((0, bm.name.clone())),
    };
    let total = count_image_parts(&Value::Array(arr.clone()));
    let mut described = 0usize;
    let mut image_no = 0usize;
    for m in arr.iter_mut() {
        let parts = match m.get_mut("content").and_then(|c| c.as_array_mut()) {
            Some(p) => p,
            None => continue,
        };
        for p in parts.iter_mut() {
            if p.get("type").and_then(|t| t.as_str()) != Some("image_url") {
                continue;
            }
            let url = p
                .pointer("/image_url/url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !url.starts_with("data:") {
                continue; // only local data-URLs are bridged
            }
            image_no += 1;
            emit(app, "vision-bridge", json!({ "stage": "progress", "done": described, "total": total, "model": bm.name }));
            let desc = describe_image(app, port, &url)?;
            described += 1;
            *p = json!({
                "type": "text",
                "text": format!("[Image {} - described by the vision model {}: {}]", image_no, bm.name, desc)
            });
        }
    }
    logging::log(&format!("vision bridge: {described} image(s) described via {}", bm.name));
    Ok((described, bm.name.clone()))
}

// rewrite messages in place: image parts -> text descriptions via the
// in-process Mirage engine (Cactus Compute). Returns (count, model_name).
fn bridge_messages_mirage(app: &tauri::AppHandle, messages: &mut Value) -> Result<(usize, String), String> {
    if !crate::mirage::installed() {
        return Err("Mirage was selected as the bridge vision model but is not installed. Open the Models tab, download Mirage (22 MB), or switch the bridge model in Settings.".into());
    }
    let arr = match messages.as_array_mut() {
        Some(a) => a,
        None => return Ok((0, "Mirage".into())),
    };
    let total = count_image_parts(&Value::Array(arr.clone()));
    let mut described = 0usize;
    let mut image_no = 0usize;
    for m in arr.iter_mut() {
        let parts = match m.get_mut("content").and_then(|c| c.as_array_mut()) {
            Some(p) => p,
            None => continue,
        };
        for p in parts.iter_mut() {
            if p.get("type").and_then(|t| t.as_str()) != Some("image_url") {
                continue;
            }
            let url = p
                .pointer("/image_url/url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !url.starts_with("data:") {
                continue; // only local data-URLs are bridged
            }
            image_no += 1;
            emit(app, "vision-bridge", json!({ "stage": "progress", "done": described, "total": total, "model": "Mirage" }));
            let value = crate::mirage::describe(&url)?;
            let desc = crate::mirage::format_description(&value);
            described += 1;
            *p = json!({
                "type": "text",
                "text": format!("[Image {} - described by the built-in vision engine Mirage: {}]", image_no, desc)
            });
        }
    }
    logging::log(&format!("vision bridge: {described} image(s) described via Mirage"));
    Ok((described, "Mirage".into()))
}

// ---------------------------------------------------------------- image engine

fn sd_args_for_model(entry: &Value) -> Vec<String> {
    let models_dir = paths::models_dir();
    let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let base = models_dir.join(id);
    let kind = entry.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let p = |s: &str| base.join(s).to_string_lossy().to_string();
    match kind {
        "sd1-dir" => vec!["-m".into(), p("ds8")],
        "sd-file" => {
            let file = entry
                .get("files")
                .and_then(|f| f.get(0))
                .and_then(|f| f.get("path"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            vec!["-m".into(), base.join(file).to_string_lossy().to_string()]
        }
        "flux" => vec![
            "--diffusion-model".into(), p("flux/flux1-schnell-Q4_K_S.gguf"),
            "--clip_l".into(), p("flux/clip_l.safetensors"),
            "--t5xxl".into(), p("flux/t5-v1_1-xxl-encoder-Q3_K_M.gguf"),
            "--vae".into(), p("flux/ae.safetensors"),
        ],
        // discovered image models (z-image / klein / flux3 / any folder layout):
        // scan the folder and wire up what is there
        "auto-dir" => sd_args_for_dir(&base),
        _ => vec![],
    }
}

// Generic image-model folder layout detector for stable-diffusion.cpp:
//   biggest .gguf/.safetensors -> --diffusion-model
//   qwen* / *vl* / *llm*       -> --llm     (FLUX.3 klein + Z-Image text encoders)
//   clip_l* / clip-l*          -> --clip_l  (FLUX.1)
//   t5*                        -> --t5xxl   (FLUX.1 / SD3)
//   *vae* / ae.safetensors     -> --vae
// If nothing but the diffusion file exists, fall back to plain -m (single-file
// checkpoint). Searched one level deep (like the flux/ layout).
// v4.5.0: FLUX.3 Image Klein and Z-Image need an LLM text encoder (--llm),
// not clip/t5 - without it the old wiring started the engine with no encoder
// and every generation failed. The engine build bundled since v4.5.0
// (stable-diffusion.cpp master-1147) supports FLUX.3 / FLUX.2-klein /
// Z-Image / Qwen-Image natively.
// recursive scan for image-model files (gguf / safetensors)
fn collect_image_files(dir: &std::path::Path, depth: u8, all: &mut Vec<(std::path::PathBuf, u64, String)>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_lowercase();
            if path.is_dir() && depth < 2 {
                collect_image_files(&path, depth + 1, all);
                continue;
            }
            let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
            if name.ends_with(".gguf") || name.ends_with(".safetensors") {
                all.push((path, sz, name));
            }
        }
    }
}

// Does this file name look like the Qwen-family LLM text encoder that
// FLUX.3-klein / Z-Image / Qwen-Image pipelines use?
fn is_llm_encoder_name(name: &str) -> bool {
    let n = name.to_lowercase();
    (n.starts_with("qwen") || n.contains("-vl-") || n.contains("_vl_") || n.contains("vl-4b") || n.contains("vl-8b"))
        && !n.contains("mmproj") // that is a llama.cpp projector, not for sd
}

fn sd_args_for_dir(base: &std::path::Path) -> Vec<String> {
    let mut all: Vec<(std::path::PathBuf, u64, String)> = Vec::new();
    collect_image_files(base, 0, &mut all);
    if all.is_empty() {
        return vec![];
    }
    let diffusion = all.iter().max_by_key(|(_, sz, _)| *sz).cloned().unwrap();
    let rest: Vec<&(std::path::PathBuf, u64, String)> = all.iter().filter(|(p, _, _)| p != &diffusion.0).collect();

    let find = |pred: &dyn Fn(&str) -> bool| -> Option<String> {
        rest.iter()
            .find(|(_, _, name)| pred(name))
            .map(|(p, _, _)| p.to_string_lossy().to_string())
    };
    // LLM text encoder (FLUX.3 klein / Z-Image) takes priority: when present
    // this folder is a modern DiT pipeline and clip/t5 are not used.
    let llm = find(&|n| is_llm_encoder_name(n));
    let clip_l = find(&|n| n.contains("clip_l") || n.contains("clip-l"));
    let t5 = find(&|n| n.starts_with("t5") || n.contains("t5xxl"));
    let vae = find(&|n| n.contains("vae") || n == "ae.safetensors" || n.ends_with("ae.safetensors"));

    if llm.is_none() && clip_l.is_none() && t5.is_none() && vae.is_none() {
        // single-file checkpoint (or all-in-one gguf)
        return vec!["-m".into(), diffusion.0.to_string_lossy().to_string()];
    }
    let mut args = vec!["--diffusion-model".into(), diffusion.0.to_string_lossy().to_string()];
    if let Some(l) = llm {
        args.push("--llm".into());
        args.push(l);
    }
    if let Some(c) = clip_l {
        args.push("--clip_l".into());
        args.push(c);
    }
    if let Some(t) = t5 {
        args.push("--t5xxl".into());
        args.push(t);
    }
    if let Some(v) = vae {
        args.push("--vae".into());
        args.push(v);
    }
    args
}

// Modern DiT families (FLUX.3 klein / Z-Image / FLUX.2): recommended sampler
// defaults differ from SD1.5 - CFG 1.0, euler, 8-16 steps.
pub fn is_dit_family(entry: &Value) -> bool {
    let mut hay = String::new();
    if let Some(id) = entry.get("id").and_then(|v| v.as_str()) {
        hay.push_str(&id.to_lowercase());
    }
    for f in entry.get("files").and_then(|v| v.as_array()).unwrap_or(&Vec::new()).iter() {
        if let Some(p) = f.get("path").and_then(|v| v.as_str()) {
            hay.push(' ');
            hay.push_str(&p.to_lowercase());
        }
    }
    ["flux3", "flux-3", "flux.3", "z-image", "zimage", "klein", "flux2", "flux-2"].iter().any(|k| hay.contains(k))
}

pub fn start_sd(app: tauri::AppHandle, entry: Value) -> Value {
    {
        let mut engines = lock();
        if let Some(ref mut old) = engines.sd {
            kill_tree(&mut old.child);
        }
        engines.sd = None;
    }
    std::thread::sleep(Duration::from_millis(800));

    let s = settings::load();
    let port: u16 = 19100 + random_below(100);
    let mut args: Vec<String> = vec![
        "--listen-ip".into(), "127.0.0.1".into(),
        "--listen-port".into(), "0".into(),
    ];
    args[3] = port.to_string();
    let model_args = sd_args_for_model(&entry);
    if model_args.is_empty() {
        // v4.5.0: a modelless sd-server used to sit there until timeout -
        // fail fast with a message that actually tells the user something.
        let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("?");
        return json!({
            "ok": false,
            "error": format!("No loadable model files (.gguf / .safetensors) were found in the \"{id}\" folder. Re-download the model from the Models tab.")
        });
    }
    args.extend(model_args);
    let threads = if s.sd_threads > 0 { s.sd_threads } else { auto_threads() };
    args.push("--threads".into());
    args.push(threads.to_string());
    if s.sd_backend == "cpu" {
        args.push("--backend".into());
        args.push("cpu".into());
    } else if is_dit_family(&entry) {
        // FLUX.3-klein / Z-Image style DiT pipelines: keep the text encoder
        // and VAE in system RAM so even 4-8 GB VRAM works (upstream default).
        args.push("--offload-to-cpu".into());
    }

    logging::log(&format!("starting sd-server on port {port} (args: {})", args.join(" ")));

    let mut child = match no_window(Command::new(paths::sd_server()))
        .args(&args)
        .current_dir(paths::engines_sd_dir())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("Failed to start image engine: {e} (missing Vulkan runtime? update your GPU driver)");
            return json!({ "ok": false, "error": msg });
        }
    };

    let model_info = json!({
        "id": entry.get("id").cloned().unwrap_or(json!(null)),
        "name": entry.get("name").cloned().unwrap_or(json!(null)),
        "defaults": entry.get("defaults").cloned().unwrap_or(json!({})),
        "recipe": entry.get("recipe").cloned().unwrap_or(json!(null)),
    });

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let err_text = Arc::new(Mutex::new(String::new()));
    let mut readers: Vec<Box<dyn Read + Send>> = Vec::new();
    if let Some(s) = stdout {
        readers.push(Box::new(s));
    }
    if let Some(s) = stderr {
        readers.push(Box::new(s));
    }
    for stream in readers {
        let app = app.clone();
        let err_text = err_text.clone();
        std::thread::spawn(move || {
            let mut stream = stream;
            let mut buf = [0u8; 4096];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&buf[..n]).to_string();
                        emit(&app, "sd-log", json!(text.clone()));
                        let low = text.to_lowercase();
                        if low.contains("error") || low.contains("failed") {
                            let mut et = err_text.lock().unwrap_or_else(|e| e.into_inner());
                            et.push_str(&text);
                            // cap: pathological log spew must not eat RAM
                            if et.len() > 32 * 1024 {
                                let keep: String = safe_tail(&et, 24 * 1024).to_string();
                                *et = keep;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    {
        let mut engines = lock();
        engines.sd = Some(SdProc { child, port, model_info: model_info.clone() });
    }

    // death watcher
    {
        let app = app.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(700));
            let mut engines = lock();
            let died = match &mut engines.sd {
                Some(p) => p.child.try_wait().map(|r| r.is_some()).unwrap_or(true),
                None => return,
            };
            if died {
                if let Some(ref mut p) = engines.sd {
                    kill_tree(&mut p.child);
                }
                engines.sd = None;
                emit(&app, "sd-status", sd_status());
                return;
            }
        });
    }

    // health polling: /sdcpp/v1/models/status
    // stable-diffusion.cpp states: old builds report "loading" -> "ready"/"failed";
    // master-1147+ reports "empty" -> "configured"/"failed". Accept both.
    let mut tries = 0u32;
    let mut empty_seen = 0u32;
    loop {
        tries += 1;
        {
            let engines = lock();
            if engines.sd.is_none() {
                let et = err_text.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let msg = if !et.is_empty() {
                    et.chars().take(600).collect::<String>()
                } else {
                    "Image engine exited".to_string()
                };
                return json!({ "ok": false, "error": msg });
            }
        }
        if let Ok(reply) = httpx::get_json(port, "/sdcpp/v1/models/status") {
            let state = reply.json.get("state").and_then(|v| v.as_str());
            match state {
                Some("ready") | Some("configured") => {
                    emit(&app, "sd-status", sd_status());
                    logging::log("sd-server ready");
                    return json!({ "ok": true, "port": port });
                }
                Some("failed") => {
                    let err = reply.json.get("error").cloned().unwrap_or(json!(""));
                    let msg = format!("Model failed to load: {}", err);
                    stop_sd(&app);
                    return json!({ "ok": false, "error": msg });
                }
                Some("empty") => {
                    // server is up but no model yet: could still be loading
                    // the CLI model. Give it a long grace before giving up.
                    empty_seen += 1;
                }
                _ => {}
            }
        }
        // FLUX.3 + its Qwen3-VL text encoder is gigabytes; on CPU-only
        // machines the first load can take many minutes. 10 min total.
        if tries > 600 {
            let et = err_text.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let extra = if et.is_empty() { String::new() } else { format!("\n{}", &et.chars().take(400).collect::<String>()) };
            let hint = if empty_seen > 30 {
                "\nThe engine started but never finished loading the model. If this is a FLUX.3 / Z-Image model, make sure the Qwen text encoder file is in the model folder and be patient - the first load of multi-GB models on CPU can take several minutes."
            } else {
                ""
            };
            stop_sd(&app);
            return json!({ "ok": false, "error": format!("Image engine did not become ready in time.{hint}{extra}") });
        }
        std::thread::sleep(Duration::from_millis(1000));
    }
}

pub fn stop_sd(app: &tauri::AppHandle) -> Value {
    {
        let mut engines = lock();
        if let Some(ref mut p) = engines.sd {
            kill_tree(&mut p.child);
        }
        engines.sd = None;
    }
    emit(app, "sd-status", sd_status());
    json!({ "ok": true })
}

pub fn sd_gen(params: &Value) -> Result<Value, String> {
    let port = {
        let engines = lock();
        match &engines.sd {
            Some(p) => p.port,
            None => return Err("Image engine not running".into()),
        }
    };
    let g = |k: &str, d: f64| params.get(k).and_then(|v| v.as_f64()).unwrap_or(d);
    let gs = |k: &str, d: &str| params.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string();
    let seed = params.get("seed").and_then(|v| v.as_f64()).unwrap_or(-1.0) as i64;

    // v4.7.1 FIX: "default" is NOT a valid scheduler name in stable-diffusion.cpp
    // (valid names: discrete, karras, exponential, ays, gits, sgm_uniform, simple,
    // smoothstep, kl_optimal, lcm, ...). The master-1236 engine validates sample
    // params strictly and rejected the old body with
    // {"error":"invalid generation parameters"}.
    // Omit the scheduler field entirely so the engine picks its model-specific
    // default (same behavior the old lenient builds had with "default").
    let scheduler = {
        let s = gs("scheduler", "default");
        if s == "default" || s.is_empty() { None } else { Some(s) }
    };

    // v4.5.0: request body matches the master-1147+ native async schema
    // (null instead of "" for optional numerics; slg as a nested object).
    let mut sample_params = json!({
        "sample_method": gs("sampler", "euler_a"),
        "sample_steps": g("steps", 20.0) as i64,
        "eta": null,
        "shifted_timestep": 0,
        "flow_shift": null,
        "guidance": {
            "txt_cfg": g("cfg", 7.0),
            "img_cfg": null,
            "distilled_guidance": g("distilledGuidance", 3.5),
            "slg": {
                "layers": [7, 8, 9],
                "layer_start": 0.01,
                "layer_end": 0.2,
                "scale": 0
            }
        }
    });
    if let Some(s) = scheduler {
        sample_params["scheduler"] = json!(s);
    }
    let body = json!({
        "prompt": gs("prompt", ""),
        "negative_prompt": gs("negative", ""),
        "width": g("width", 512.0) as i64,
        "height": g("height", 512.0) as i64,
        "seed": if params.get("seed").is_none() { -1 } else { seed },
        "batch_count": g("batch", 1.0) as i64,
        "clip_skip": -1,
        "strength": 0.75,
        "output_format": gs("format", "png"),
        "output_compression": 100,
        "preview": "none",
        "preview_interval": 1,
        "cache_mode": "disabled",
        "sample_params": sample_params
    });

    let reply = httpx::post_json(port, "/sdcpp/v1/img_gen", &body).map_err(|e| e)?;

    // Resilience layer (v4.7.1): if this engine build still rejects the body as
    // invalid, retry once with a minimal body - whatever fields the engine
    // considers mandatory are the ones we keep.
    let mut reply = reply;
    if reply.status == 400 && reply.text.contains("invalid generation parameters") {
        logging::log("sd_gen: full body rejected, retrying with minimal body");
        let minimal = json!({
            "prompt": gs("prompt", ""),
            "negative_prompt": gs("negative", ""),
            "width": g("width", 512.0) as i64,
            "height": g("height", 512.0) as i64,
            "seed": if params.get("seed").is_none() { -1 } else { seed },
            "batch_count": g("batch", 1.0) as i64,
            "output_format": gs("format", "png"),
            "sample_params": {
                "sample_method": gs("sampler", "euler_a"),
                "sample_steps": g("steps", 20.0) as i64,
                "guidance": { "txt_cfg": g("cfg", 7.0) }
            }
        });
        reply = httpx::post_json(port, "/sdcpp/v1/img_gen", &minimal).map_err(|e| e)?;
    }

    if reply.status != 202 {
        return Err(format!("Generation request failed: {}", &reply.text.chars().take(300).collect::<String>()));
    }
    let id = reply.json.get("id").cloned().unwrap_or(Value::Null);
    Ok(json!({ "job_id": id }))
}

// kill every engine - called on window close / app exit
pub fn shutdown(app: &tauri::AppHandle) {
    abort_active_chat();
    let mut engines = lock();
    if let Some(ref mut p) = engines.llama {
        kill_tree(&mut p.child);
    }
    if let Some(ref mut p) = engines.vlm {
        kill_tree(&mut p.child);
    }
    if let Some(ref mut p) = engines.sd {
        kill_tree(&mut p.child);
    }
    engines.llama = None;
    engines.vlm = None;
    engines.sd = None;
    let _ = app;
    logging::log("engines shut down");
}
