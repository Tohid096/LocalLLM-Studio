// Hardware detection: CPU, RAM, GPU devices (via llama-server --list-devices)
// and NPU presence (via PowerShell on Windows). Same JSON shape as the
// Electron hw:detect handler.
//
// v4.7.0: results are cached for 60 s (the Hardware tab re-opens instantly,
// and the PowerShell NPU query no longer runs on every tab click), and the
// report now includes the exact engine versions + CUDA pack status.

use crate::engines;
use crate::paths;
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const CACHE_TTL_SECS: u64 = 60;

fn hw_cache() -> &'static Mutex<Option<(Instant, Value)>> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Value)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

pub fn detect() -> Value {
    {
        let cache = hw_cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, v)) = cache.as_ref() {
            if at.elapsed().as_secs() < CACHE_TTL_SECS {
                return v.clone();
            }
        }
    }

    let mut sys = sysinfo::System::new_all();
    sys.refresh_all();

    let logical = sys.cpus().len().max(1);
    let physical = sys.physical_core_count().unwrap_or((logical / 2).max(1)).max(1);
    let auto_threads = physical as u32;

    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let ram_total_gb = (sys.total_memory() as f64 / 1e9 * 10.0).round() / 10.0;
    let ram_free_gb = (sys.free_memory() as f64 / 1e9 * 10.0).round() / 10.0;

    let mut info = json!({
        "cpu": {
            "name": cpu_name,
            "logical": logical,
            "physical": physical,
            "threads": auto_threads
        },
        "ram": { "totalGB": ram_total_gb, "freeGB": ram_free_gb },
        "vulkanDevices": [],
        "cpuBackends": [],
        "npu": { "detected": false },
        "platform": if cfg!(target_os = "windows") { "win32" } else { "linux" },
        "arch": std::env::consts::ARCH
    });

    // enumerate ggml devices (shared 5-min cache with the engine starter)
    let devices = engines::cached_device_list();
    let device_json: Vec<Value> = devices
        .iter()
        .map(|(id, name)| json!({ "id": id, "name": name }))
        .collect();
    let has_nvidia = engines::nvidia_present();
    info.as_object_mut().unwrap().insert("vulkanDevices".into(), Value::Array(device_json));
    info.as_object_mut().unwrap().insert("nvidia".into(), json!(has_nvidia));
    info.as_object_mut().unwrap().insert("cudaPack".into(), json!({
        "installed": engines::cuda_installed(),
        "supported": has_nvidia,
    }));

    // NPU detection (Windows only, same PnP query as the Electron build)
    #[cfg(target_os = "windows")]
    {
        let ps = "Get-CimInstance Win32_PnPEntity | Where-Object { $_.Name -match 'NPU|Neural|XDNA|AI Engine' -or $_.PNPClass -eq 'NETProcessingUnit' } | Select-Object -ExpandProperty Name";
        let out = run_capture(std::path::PathBuf::from("powershell.exe"), &["-NoProfile", "-Command", ps], 15);
        if let Some(out) = out {
            let names: Vec<String> = out
                .lines()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if !names.is_empty() {
                info.as_object_mut().unwrap().insert("npu".into(), json!({ "detected": true, "names": names }));
            }
        }
    }

    // engine versions for the Hardware tab (cached alongside everything else)
    let llama_v = engine_version(paths::llama_server());
    let sd_v = engine_version(paths::sd_server());
    info.as_object_mut().unwrap().insert(
        "engineVersions".into(),
        json!({ "llama": llama_v, "sd": sd_v }),
    );

    let mut cache = hw_cache().lock().unwrap_or_else(|e| e.into_inner());
    *cache = Some((Instant::now(), info.clone()));
    info
}

// "llama-server.exe --version" -> "version: 5843 (abcdef12)" (first matching line)
pub fn engine_version(exe: std::path::PathBuf) -> String {
    let out = run_capture(exe, &["--version"], 15).unwrap_or_default();
    for line in out.lines() {
        let low = line.to_lowercase();
        if low.contains("version") || low.contains("master-") || low.starts_with('b') {
            return line.trim().to_string();
        }
    }
    "unknown".to_string()
}

pub fn run_capture(program: std::path::PathBuf, args: &[&str], timeout_secs: u64) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let started = Instant::now();
    let mut out = String::new();
    if let Some(mut s) = child.stdout.take() {
        let mut buf = [0u8; 4096];
        loop {
            if started.elapsed() > Duration::from_secs(timeout_secs) {
                break;
            }
            // drain without blocking forever: read whatever is ready now
            match s.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => out.push_str(&String::from_utf8_lossy(&buf[..n])),
                Err(_) => break,
            }
        }
    }
    if let Some(mut s) = child.stderr.take() {
        let mut buf = [0u8; 4096];
        loop {
            if started.elapsed() > Duration::from_secs(timeout_secs) {
                break;
            }
            match s.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => out.push_str(&String::from_utf8_lossy(&buf[..n])),
                Err(_) => break,
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    Some(out)
}
