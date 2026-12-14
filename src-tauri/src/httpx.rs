// HTTP helpers over ureq: JSON calls to the local engines, resumable file
// downloads, and cancel-friendly streaming reads (short read timeouts so an
// abort/cancel flag is checked constantly while data flows).
//
// v4.4.1: every Agent now carries an explicit TLS connector. ureq's
// `native-tls` feature is only an ADAPTER - it is never installed as the
// default backend (only the rustls `tls` feature is). With just the feature
// flag, every HTTPS call died with "cannot make HTTPS request because no TLS
// backend is configured", which broke all model downloads in v4.4.0. On
// Windows the connector is Schannel (OS trust store, no bundled roots, no
// extra native code to cross-compile).

use serde_json::Value;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

pub struct HttpReply {
    pub status: u16,
    pub json: Value,
    pub text: String,
}

// Shared Schannel connector. Init cannot realistically fail on Windows
// (no certs to load, no config files), so a panic here is a hard bug worth
// dying loudly for rather than silently reverting to the v4.4.0 behavior.
fn tls() -> Arc<ureq::native_tls::TlsConnector> {
    static TLS: OnceLock<Arc<ureq::native_tls::TlsConnector>> = OnceLock::new();
    TLS.get_or_init(|| {
        Arc::new(ureq::native_tls::TlsConnector::new().expect("Schannel TLS init failed"))
    })
    .clone()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .tls_connector(tls())
        .timeout_connect(Duration::from_secs(15))
        .build()
}

pub fn get_json(port: u16, path: &str) -> Result<HttpReply, String> {
    let url = format!("http://127.0.0.1:{port}{path}");
    match agent().get(&url).timeout(Duration::from_secs(300)).call() {
        Ok(resp) => {
            let status = resp.status();
            match resp.into_string() {
                Ok(text) => Ok(HttpReply {
                    status,
                    json: serde_json::from_str(&text).unwrap_or(Value::Null),
                    text,
                }),
                Err(e) => Err(format!("read error: {e}")),
            }
        }
        Err(ureq::Error::Status(code, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            Ok(HttpReply {
                status: code,
                json: serde_json::from_str(&text).unwrap_or(Value::Null),
                text,
            })
        }
        Err(e) => Err(format!("{e}")),
    }
}

pub fn post_json(port: u16, path: &str, body: &Value) -> Result<HttpReply, String> {
    let url = format!("http://127.0.0.1:{port}{path}");
    let payload = serde_json::to_string(body).unwrap_or_default();
    let request = agent()
        .post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(300));
    match request.send_string(&payload) {
        Ok(resp) => {
            let status = resp.status();
            match resp.into_string() {
                Ok(text) => Ok(HttpReply {
                    status,
                    json: serde_json::from_str(&text).unwrap_or(Value::Null),
                    text,
                }),
                Err(e) => Err(format!("read error: {e}")),
            }
        }
        Err(ureq::Error::Status(code, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            Ok(HttpReply {
                status: code,
                json: serde_json::from_str(&text).unwrap_or(Value::Null),
                text,
            })
        }
        Err(e) => Err(format!("{e}")),
    }
}

// POST that returns the raw response reader (used for chat SSE streaming).
// The agent has a short read timeout so every read wakes up and the abort
// flag is honored quickly without busy-waiting.
pub fn post_stream(port: u16, path: &str, body: String) -> Result<ureq::Response, String> {
    let url = format!("http://127.0.0.1:{port}{path}");
    let agent = ureq::AgentBuilder::new()
        .tls_connector(tls())
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_millis(250))
        .build();
    agent
        .post(&url)
        .set("Content-Type", "application/json")
        .send_string(&body)
        .map_err(|e| format!("{e}"))
}

// Read all remaining bytes of a streaming response while checking a cancel flag
// between reads. Returns Err("canceled") when the flag flips.
// Download with resume (Range) - like main.js downloadFile(). Redirects are
// followed by ureq. Progress callback receives (done, total).
// Read timeouts keep the cancel check live; no overall deadline so multi-GB
// model files can take as long as they need.
pub fn download_file<F: Fn(u64, u64)>(
    url: &str,
    dest: &Path,
    mut on_progress: F,
    is_canceled: &dyn Fn() -> bool,
) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let part = {
        let mut p = dest.as_os_str().to_os_string();
        p.push(".part");
        std::path::PathBuf::from(p)
    };

    let start = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let dl_agent = ureq::AgentBuilder::new()
        .tls_connector(tls())
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(30))
        .build();
    let mut req = dl_agent.get(url);
    if start > 0 {
        req = req.set("Range", &format!("bytes={start}-"));
    }
    let resp = req
        .call()
        .map_err(|e| format!("HTTP request failed for {url}: {e}"))?;;

    let status = resp.status();
    if status != 200 && status != 206 {
        return Err(format!("HTTP {status} for {url}"));
    }

    let header_total: u64 = resp
        .header("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let total: u64 = if status == 206 { header_total + start } else { header_total };

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(start > 0)
        .write(true)
        .truncate(start == 0)
        .open(&part)
        .map_err(|e| format!("cannot write {}: {e}", part.display()))?;

    let mut reader = resp.into_reader();
    let mut done = start;
    let mut chunk = [0u8; 64 * 1024];
    loop {
        if is_canceled() {
            return Err("canceled".into());
        }
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                file.write_all(&chunk[..n]).map_err(|e| format!("write failed: {e}"))?;
                done += n as u64;
                on_progress(done, total);
            }
            Err(e) => {
                let kind = e.kind();
                if kind == std::io::ErrorKind::WouldBlock
                    || kind == std::io::ErrorKind::TimedOut
                    || kind == std::io::ErrorKind::Interrupted
                {
                    continue;
                }
                return Err(format!("download error: {e}"));
            }
        }
    }
    file.flush().map_err(|e| format!("{e}"))?;
    drop(file);
    std::fs::rename(&part, dest).map_err(|e| format!("rename failed: {e}"))?;
    Ok(())
}
