// Minimal GGUF metadata reader - parses the KV header without loading weights.
// Rust port of gguf.js: detects vision models (need an mmproj) and projector files.

use serde_json::{json, Map, Value};
use std::fs;
use std::io::Read;
use std::path::Path;

const GGUF_MAGIC: u32 = 0x4655_4747; // "GGUF" little-endian

struct Reader<'a> {
    buf: &'a [u8],
    off: usize,
}

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.buf.get(self.off)?;
        self.off += 1;
        Some(v)
    }
    fn u32(&mut self) -> Option<u32> {
        let b = self.buf.get(self.off..self.off + 4)?;
        self.off += 4;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Option<u64> {
        let b = self.buf.get(self.off..self.off + 8)?;
        self.off += 8;
        Some(u64::from_le_bytes(b.try_into().ok()?))
    }
    fn f64(&mut self) -> Option<f64> {
        let v = self.u64()?;
        Some(f64::from_bits(v))
    }
    fn f32(&mut self) -> Option<f32> {
        let v = self.u32()?;
        Some(f32::from_bits(v))
    }
    fn str(&mut self) -> Option<String> {
        let len = self.u64()? as usize;
        let b = self.buf.get(self.off..self.off + len)?;
        self.off += len;
        Some(String::from_utf8_lossy(b).to_string())
    }
}

fn type_name(t: u32) -> &'static str {
    match t {
        0 => "u8", 1 => "i8", 2 => "u16", 3 => "i16", 4 => "u32", 5 => "i32",
        6 => "f32", 7 => "bool", 8 => "string", 9 => "array", 10 => "u64",
        11 => "i64", 12 => "f64", _ => "unknown",
    }
}

fn read_value(r: &mut Reader, type_: u32) -> Option<Value> {
    match type_ {
        0 => r.u8().map(|v| json!(v)),
        1 => r.u8().map(|v| json!(v as i64 - 128 + 128)), // i8 (as number)
        2 => {
            let b = r.buf.get(r.off..r.off + 2)?;
            r.off += 2;
            Some(json!(u16::from_le_bytes(b.try_into().unwrap())))
        }
        3 => {
            let b = r.buf.get(r.off..r.off + 4)?;
            r.off += 4;
            Some(json!(i32::from_le_bytes(b.try_into().unwrap())))
        }
        4 => r.u32().map(|v| json!(v)),
        5 => {
            let b = r.buf.get(r.off..r.off + 4)?;
            r.off += 4;
            Some(json!(i32::from_le_bytes(b.try_into().unwrap())))
        }
        6 => r.f32().map(|v| json!(v)),
        7 => r.u8().map(|v| json!(v == 1)),
        8 => r.str().map(|v| json!(v)),
        10 | 11 => r.u64().map(|v| json!(v)), // u64/i64 as number (JS-compatible)
        12 => r.f64().map(|v| json!(v)),
        9 => {
            let etype = r.u32()?;
            let count = r.u64()? as usize;
            let mut out = Vec::new();
            for _ in 0..count {
                if r.off >= r.buf.len() {
                    break;
                }
                out.push(read_value(r, etype)?);
            }
            Some(Value::Array(out))
        }
        _ => None,
    }
}

// Parse header + metadata of a GGUF file. Returns a JSON object with the same
// shape as the JS inspectGguf().
pub fn inspect_gguf(file_path: &str) -> Value {
    let path = Path::new(file_path);
    let fsize = fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    let mut file = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) => return json!({ "valid": false, "error": format!("cannot open file: {e}") }),
    };
    let mut head = vec![0u8; 64 * 1024];
    let n = match file.read(&mut head) {
        Ok(n) => n,
        Err(e) => return json!({ "valid": false, "error": format!("read failed: {e}") }),
    };
    head.truncate(n);
    let mut r = Reader { buf: &head, off: 0 };

    let magic = match r.u32() {
        Some(m) if m == GGUF_MAGIC => m,
        _ => return json!({ "valid": false, "error": "Not a GGUF file (bad magic). The file may be corrupted or a different format." }),
    };
    let _magic = magic;
    let version = r.u32().unwrap_or(0);
    let tensor_count = r.u64().unwrap_or(0);
    let kv_count = r.u64().unwrap_or(0);

    let mut meta = Map::new();
    for _ in 0..kv_count {
        if r.off >= head.len().saturating_sub(8) {
            break;
        }
        let key = match r.str() {
            Some(k) => k,
            None => break,
        };
        let t = match r.u32() {
            Some(t) => t,
            None => break,
        };
        if type_name(t) == "unknown" {
            break;
        }
        let v = match read_value(&mut r, t) {
            Some(v) => v,
            None => break,
        };
        meta.insert(key, v);
    }

    let arch = meta.get("general.architecture").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let name = meta.get("general.name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let size_label = meta.get("general.size_label").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let has_vision = meta.get("clip.has_vision").and_then(|v| v.as_bool()).unwrap_or(false)
        || meta.get("clip.has_text_encoder").and_then(|v| v.as_bool()).unwrap_or(false);
    let is_projector = arch == "clip" || meta.get("clip.has_vision").and_then(|v| v.as_bool()).unwrap_or(false);
    let is_mmproj = is_projector
        && fsize < 4_000_000_000u64
        && (arch == "clip" || file_path.to_lowercase().contains("mmproj"));

    json!({
        "valid": true,
        "version": version,
        "arch": arch,
        "name": name,
        "sizeLabel": size_label,
        "tensorCount": tensor_count,
        "fsize": fsize,
        "hasVision": has_vision,
        "isProjector": is_projector,
        "isMmproj": is_mmproj,
        "metadata": Value::Object(meta)
    })
}
