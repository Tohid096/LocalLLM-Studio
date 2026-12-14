// Early file logging, mirroring the diagnostic setup of the previous releases:
//  - <data_root>\logs\app.log   (always; %APPDATA%\LocalLLM Studio\logs)
//  - LocalLLM-Studio.log next to the exe      (portable copy, when writable)
// Panic messages are captured into the same logs.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;

static LOG_FILES: Mutex<Option<Vec<File>>> = Mutex::new(None);

fn timestamp() -> String {
    // local time without pulling a chrono/tz dependency
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // convert to UTC HH:MM:SS + unix prefix (enough for diagnosing startup issues)
    let day = secs / 86400;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    format!("d+{day} {h:02}:{m:02}:{s:02}")
}

fn open_all() -> Vec<File> {
    let mut files = Vec::new();
    if let Ok(dir) = crate::paths::logs_dir().into_os_string().into_string() {
        let _ = fs::create_dir_all(&dir);
        if let Ok(f) = OpenOptions::new().create(true).append(true).open(format!("{dir}/app.log")) {
            files.push(f);
        }
    }
    if let Ok(f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(crate::paths::exe_dir().join("LocalLLM-Studio.log"))
    {
        files.push(f);
    }
    files
}

pub fn init() {
    let mut guard = LOG_FILES.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(open_all());
    drop(guard);
    log("logger ready");
    // capture panics into the log files as well
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("PANIC: {info}");
        log(&msg);
        default(info);
    }));
}

pub fn log(line: &str) {
    let stamp = timestamp();
    let mut guard = LOG_FILES.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(open_all());
    }
    if let Some(files) = guard.as_mut() {
        for f in files.iter_mut() {
            let _ = writeln!(f, "[{stamp}] {line}");
        }
    }
    #[cfg(debug_assertions)]
    println!("[{stamp}] {line}");
}
