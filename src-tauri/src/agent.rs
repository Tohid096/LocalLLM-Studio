// Agent mode: a local tool loop on top of the chat engine.
//
// The model gets four sandboxed tools (list_files / read_file / write_file /
// search_files) that operate INSIDE one workspace folder - either the folder
// of the selected Project, or a private sandbox under %APPDATA% when no
// project is selected. Every tool call is executed here in Rust (the model
// never touches the filesystem itself) and streamed to the UI as events.
//
// Tool calls are requested two ways, so this works with any local model:
//  1. OpenAI-style `tools` param -> the model emits message.tool_calls
//     (llama.cpp supports this natively on recent builds)
//  2. a text protocol -> the model replies with {"tool": ..., "arguments": ...}
//     as plain content (works on every chat model)

use crate::engines::{self, count_image_parts};
use crate::httpx;
use crate::logging;
use crate::paths;
use crate::settings;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Instant;

const MAX_READ_BYTES: u64 = 2 * 1024 * 1024;      // per file, agent reads
const MAX_WRITE_BYTES: usize = 256 * 1024;         // per file, agent writes
const MAX_LIST_ENTRIES: usize = 500;
const MAX_SEARCH_MATCHES: usize = 60;
const MAX_SEARCH_FILES: usize = 250;

// ---------------------------------------------------------------- workspace

fn resolve_workspace(opts: &Value) -> PathBuf {
    let ws = opts.get("workspace").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty());
    match ws {
        Some(w) => {
            let p = PathBuf::from(w);
            // real folder the user picked for their project
            if p.is_dir() { p } else { sandbox(opts) }
        }
        None => sandbox(opts),
    }
}

fn sandbox(opts: &Value) -> PathBuf {
    let session = opts.get("session").and_then(|v| v.as_str()).unwrap_or("default");
    let p = paths::workspace_dir(session);
    let _ = std::fs::create_dir_all(&p);
    p
}

// All agent paths are relative to the workspace root. No "..", no drive
// letters, no absolute paths; the joined path must canonicalize back inside.
fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel = rel.trim().replace('\\', "/");
    if rel.contains(':') {
        return Err("absolute paths are not allowed - use a path relative to the workspace".into());
    }
    for comp in rel.split('/') {
        if comp == ".." {
            return Err("\"..\" is not allowed - stay inside the workspace".into());
        }
    }
    let joined = root.join(rel.trim_start_matches("./"));
    if joined.exists() {
        if let (Ok(rc), Ok(jc)) = (root.canonicalize(), joined.canonicalize()) {
            if !jc.starts_with(&rc) {
                return Err("path escapes the workspace".into());
            }
        }
    }
    Ok(joined)
}

fn looks_binary(bytes: &[u8]) -> bool {
    let sample = &bytes[..bytes.len().min(4096)];
    sample.contains(&0)
}

fn read_text_file(path: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{e}"))?;
    if meta.is_dir() {
        return Err(format!("{} is a folder - use list_files first", path.display()));
    }
    if meta.len() > MAX_READ_BYTES {
        return Err(format!("{} is {} MB - too large for the agent (2 MB limit)", path.display(), meta.len() / (1024 * 1024)));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{e}"))?;
    if looks_binary(&bytes) {
        return Err(format!("{} looks like a binary file", path.display()));
    }
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

// ---------------------------------------------------------------- tools

fn tool_list_files(root: &Path, args: &Value) -> Result<String, String> {
    let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let dir = safe_join(root, rel)?;
    if !dir.is_dir() {
        return Ok(format!("{rel} is not a folder. Use path \"\" for the workspace root."));
    }
    let mut out = String::new();
    let mut count = 0usize;
    walk_listing(&dir, &dir, 0, &mut out, &mut count)?;
    if count == 0 {
        out.push_str("(the folder is empty)");
    }
    Ok(out)
}

fn walk_listing(root: &Path, dir: &Path, depth: usize, out: &mut String, count: &mut usize) -> Result<(), String> {
    if depth > 3 || *count >= MAX_LIST_ENTRIES {
        if depth > 3 && out.is_empty() == false {
            out.push_str("    (deeper folders not shown)\n");
        }
        return Ok(());
    }
    let mut names: Vec<(String, bool, u64)> = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{e}"))? {
        let entry = entry.map_err(|e| format!("{e}"))?;
        if *count >= MAX_LIST_ENTRIES { break; }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') && name != ".env" && name != ".gitignore" { continue; }
        let is_dir = entry.path().is_dir();
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        names.push((name, is_dir, size));
    }
    names.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (name, is_dir, size) in names {
        if *count >= MAX_LIST_ENTRIES {
            out.push_str("    (list truncated at 500 entries)\n");
            return Ok(());
        }
        *count += 1;
        let pad = "    ".repeat(depth);
        let rel = rel_name(root, &dir.join(&name));
        if is_dir {
            out.push_str(&format!("{pad}{}/   ({})\n", name, rel));
            walk_listing(root, &dir.join(&name), depth + 1, out, count)?;
        } else {
            out.push_str(&format!("{pad}{}   {} KB\n", name, (size + 1023) / 1024));
        }
    }
    Ok(())
}

fn rel_name(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).map(|r| r.to_string_lossy().to_string()).unwrap_or_default()
}

fn tool_read_file(root: &Path, args: &Value) -> Result<String, String> {
    let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    if rel.is_empty() {
        return Err("path is required".into());
    }
    let path = safe_join(root, rel)?;
    let text = read_text_file(&path)?;
    // v4.5.0: offset pagination - long tasks can walk a big file in chunks
    let offset = args.get("offset").and_then(|v| v.as_f64()).map(|v| v.max(0.0) as usize).unwrap_or(0);
    let max = args
        .get("max_chars")
        .and_then(|v| v.as_f64())
        .map(|v| v.max(500.0) as usize)
        .unwrap_or(6000);
    let total = text.chars().count();
    if offset >= total {
        return Ok(format!("[offset {offset} is past the end of the file - it has {total} characters]"));
    }
    let start = floor_char_boundary(&text, char_to_byte(&text, offset));
    let window: String = text[start..].chars().take(max).collect();
    let shown = window.chars().count();
    let more = total - offset - shown;
    let mut out = window;
    if more > 0 {
        out.push_str(&format!(
            "\n\n[...showing characters {offset}..{}/{total} - call read_file again with offset {} for the rest]",
            offset + shown,
            offset + shown
        ));
    }
    Ok(out)
}

// char index -> byte index (offsets in read_file are character-based so
// multibyte text cannot panic the slicing)
fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map(|(b, _)| b).unwrap_or(s.len())
}

fn floor_char_boundary(s: &str, mut i: usize) -> usize {
    if i >= s.len() { return s.len(); }
    while i > 0 && !s.is_char_boundary(i) { i -= 1; }
    i
}

fn tool_write_file(root: &Path, args: &Value) -> Result<String, String> {
    let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
    if rel.is_empty() {
        return Err("path is required".into());
    }
    if content.len() > MAX_WRITE_BYTES {
        return Err(format!("content is {} KB - the agent write limit is 256 KB per file", content.len() / 1024));
    }
    let path = safe_join(root, rel)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("could not create folders: {e}"))?;
    }
    std::fs::write(&path, content.as_bytes()).map_err(|e| format!("could not write: {e}"))?;
    logging::log(&format!("agent wrote {}", path.display()));
    Ok(format!("wrote {} bytes to {rel} ({} lines)", content.len(), content.lines().count()))
}

fn tool_search_files(root: &Path, args: &Value) -> Result<String, String> {
    let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if query.is_empty() {
        return Err("query is required".into());
    }
    let file_filter = args.get("file_filter").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    let needle = query.to_lowercase();
    let mut results = String::new();
    let mut matches = 0usize;
    let mut files = 0usize;
    search_walk(root, root, 0, &needle, &file_filter, &mut results, &mut matches, &mut files)?;
    if matches == 0 {
        Ok(format!("no matches for \"{query}\""))
    } else {
        Ok(format!("{matches} match(es) for \"{query}\":\n{results}"))
    }
}

#[allow(clippy::too_many_arguments)]
fn search_walk(
    root: &Path,
    dir: &Path,
    depth: usize,
    needle: &str,
    file_filter: &str,
    out: &mut String,
    matches: &mut usize,
    files: &mut usize,
) -> Result<(), String> {
    if depth > 4 || *files >= MAX_SEARCH_FILES || *matches >= MAX_SEARCH_MATCHES {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{e}"))? {
        if *files >= MAX_SEARCH_FILES || *matches >= MAX_SEARCH_MATCHES {
            out.push_str("(search truncated)\n");
            return Ok(());
        }
        let entry = entry.map_err(|e| format!("{e}"))?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') && name != ".env" && name != ".gitignore" { continue; }
        if ["node_modules", "target", "__pycache__", "venv", ".venv", "dist", "build", ".git"].contains(&name.as_str()) { continue; }
        let p = entry.path();
        if p.is_dir() {
            search_walk(root, &p, depth + 1, needle, file_filter, out, matches, files)?;
            continue;
        }
        if !file_filter.is_empty() && !name.to_lowercase().contains(file_filter) { continue; }
        *files += 1;
        if let Ok(text) = read_text_file(&p) {
            for (i, line) in text.lines().enumerate() {
                if *matches >= MAX_SEARCH_MATCHES { return Ok(()); }
                if line.to_lowercase().contains(needle) {
                    *matches += 1;
                    let rel = rel_name(root, &p);
                    let snippet: String = line.trim().chars().take(160).collect();
                    out.push_str(&format!("{rel}:{}  {}", i + 1, snippet));
                    out.push('\n');
                }
            }
        }
    }
    Ok(())
}

fn execute_tool(root: &Path, name: &str, args: &Value) -> Result<String, String> {
    match name {
        "list_files" => tool_list_files(root, args),
        "read_file" => tool_read_file(root, args),
        "write_file" => tool_write_file(root, args),
        "search_files" => tool_search_files(root, args),
        _ => Err(format!("unknown tool \"{name}\" - available: list_files, read_file, write_file, search_files")),
    }
}

fn tools_definition() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "list_files",
                "description": "List files and folders of the workspace (the user's project folder). Use path \"\" for the root, or a subfolder path. Folders end with '/'.",
                "parameters": { "type": "object", "properties": {
                    "path": { "type": "string", "description": "folder to list, relative to the workspace; \"\" = root" }
                }, "required": [] }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a text/code file from the workspace (max 2 MB). Returns a window of the content - use offset + max_chars to page through large files.",
                "parameters": { "type": "object", "properties": {
                    "path": { "type": "string", "description": "file path relative to the workspace" },
                    "max_chars": { "type": "number", "description": "optional max characters to return (default 6000)" },
                    "offset": { "type": "number", "description": "optional character offset to start from, for paging through large files (default 0)" }
                }, "required": ["path"] }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a text file in the workspace. Folders are created automatically. The user sees every write in the chat.",
                "parameters": { "type": "object", "properties": {
                    "path": { "type": "string", "description": "file path relative to the workspace" },
                    "content": { "type": "string", "description": "the full file content to write" }
                }, "required": ["path", "content"] }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "search_files",
                "description": "Search for a text fragment across the workspace files. Returns file:line matches.",
                "parameters": { "type": "object", "properties": {
                    "query": { "type": "string", "description": "text to search for (case-insensitive)" },
                    "file_filter": { "type": "string", "description": "optional: only search files whose name contains this (e.g. \".py\")" }
                }, "required": ["query"] }
            }
        }
    ])
}

fn agent_system_prompt(root: &Path) -> String {
    let ws = root.to_string_lossy();
    format!(
        "You are in AGENT mode: you have tools to work with the user's local workspace folder.\n\
Workspace folder: {ws}\n\
Tools: list_files(path), read_file(path, max_chars, offset), write_file(path, content), search_files(query, file_filter).\n\
Tool paths are RELATIVE to the workspace folder. Never use absolute paths.\n\
For big files, page with read_file's offset parameter instead of asking for everything at once.\n\
TO CALL A TOOL, reply with ONLY a JSON object, nothing else:\n\
  {{\"tool\": \"read_file\", \"arguments\": {{\"path\": \"src/main.py\"}}}}\n\
Gather information with list_files / read_file / search_files BEFORE writing files. When you write files, keep them small and complete.\
Work step by step and keep going until the task is fully done - you have plenty of steps.\
When you have everything you need, reply with your final answer as normal text (no JSON, no tool call). Explain what you did and reference the files you created or changed."
    )
}

// ---------------------------------------------------------------- loop helpers

fn is_aborted() -> bool {
    let engines = engines::lock();
    engines.chat.as_ref().map(|j| j.abort.load(std::sync::atomic::Ordering::SeqCst)).unwrap_or(false)
}

fn clear_job() {
    let mut engines = engines::lock();
    engines.chat = None;
}

fn emit_ev(app: &tauri::AppHandle, payload: Value) {
    use tauri::Emitter;
    let _ = app.emit("agent-event", payload);
}

// A text reply might itself be a tool call: parse the plain-JSON protocol.
fn parse_text_tool_call(content: &str) -> Option<(String, Value)> {
    let stripped = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    if !stripped.starts_with('{') {
        return None;
    }
    let start = stripped.find('{')?;
    let end = stripped.rfind('}')?;
    let body = &stripped[start..=end];
    let v: Value = serde_json::from_str(body).ok()?;
    let name = v.get("tool").and_then(|t| t.as_str()).or_else(|| v.get("name").and_then(|t| t.as_str()))?;
    if name.is_empty() {
        return None;
    }
    let args = v.get("arguments").cloned().unwrap_or_else(|| json!({}));
    Some((name.to_string(), args))
}

fn is_final_answer(v: &Value) -> Option<String> {
    for key in ["final", "answer", "final_answer"] {
        if let Some(s) = v.get(key).and_then(|f| f.as_str()) {
            if !s.trim().is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------- main entry

pub fn run(app: tauri::AppHandle, messages: Value, opts: Option<Value>) -> Value {
    let (port, _model, has_mmproj) = {
        let engines = engines::lock();
        match &engines.llama {
            Some(p) => (p.port, p.model_info.clone(), p.mmproj),
            None => return json!({ "ok": false, "error": "No model is running" }),
        }
    };

    let opts = opts.unwrap_or_else(|| json!({}));
    let s = settings::load();
    // v4.5.0: long tasks need more runway - default 16 steps, up to 64
    let max_steps = opts.get("maxSteps").and_then(|v| v.as_f64()).map(|v| v.clamp(1.0, 64.0) as u32)
        .unwrap_or(if s.agent_max_steps > 0 { s.agent_max_steps.min(64) } else { 16 });
    // agent steps write whole files - a 1024-token cap from the chat settings
    // would cut every write in half. Raise the floor for agent mode only.
    let step_max_tokens: u32 = if s.max_tokens == 0 { 0 } else { s.max_tokens.max(3072) };

    let root = resolve_workspace(&opts);

    // register the job so the Stop button works between steps
    let abort = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let timed_out = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let mut engines = engines::lock();
        engines.chat = Some(engines::ChatJob {
            abort: abort.clone(),
            timed_out: timed_out.clone(),
            started: Instant::now(),
        });
    }

    emit_ev(&app, json!({ "type": "start", "maxSteps": max_steps, "workspace": root.to_string_lossy() }));

    // vision bridge first (same behavior as normal chat)
    let mut messages = messages;
    let has_images = count_image_parts(&messages) > 0;
    if has_images && !has_mmproj && s.vision_bridge {
        if let Ok((count, model)) = engines::bridge_for_agent(&app, &s, &mut messages) {
            emit_ev(&app, json!({ "type": "vision", "count": count, "model": model }));
        }
    }

    // agent instructions, inserted right after the user's system prompt
    let mut convo: Vec<Value> = messages.as_array().cloned().unwrap_or_default();
    let insert_at = convo
        .iter()
        .position(|m| m.get("role").and_then(|r| r.as_str()) == Some("system"))
        .map(|i| i + 1)
        .unwrap_or(0);
    convo.insert(insert_at, json!({ "role": "system", "content": agent_system_prompt(&root) }));

    let mut steps_done: u32 = 0;
    let mut tool_calls_done: u32 = 0;
    let started = Instant::now();

    let mut use_tools_param = true; // some builds reject unknown fields; auto-retry once without
    loop {
        if is_aborted() {
            clear_job();
            return json!({ "ok": true, "text": "", "stopped": true, "steps": steps_done, "toolCalls": tool_calls_done });
        }
        if steps_done >= max_steps {
            clear_job();
            return json!({
                "ok": false,
                "error": format!("The agent reached the maximum of {max_steps} steps without a final answer. Raise \"Agent steps\" in Settings \u{2192} Vision & Agent, or ask for something more specific."),
                "steps": steps_done, "toolCalls": tool_calls_done
            });
        }
        steps_done += 1;
        emit_ev(&app, json!({ "type": "step", "n": steps_done, "max": max_steps }));

        let mut body = serde_json::Map::new();
        body.insert("model".into(), json!("local"));
        body.insert("messages".into(), Value::Array(convo.clone()));
        if s.temperature > 0.0 { body.insert("temperature".into(), json!(s.temperature)); }
        if s.top_p > 0.0 { body.insert("top_p".into(), json!(s.top_p)); }
        if step_max_tokens > 0 { body.insert("max_tokens".into(), json!(step_max_tokens)); }
        body.insert("stream".into(), json!(false));
        body.insert("cache_prompt".into(), json!(true));
        if use_tools_param {
            body.insert("tools".into(), tools_definition());
            body.insert("tool_choice".into(), json!("auto"));
        }
        let body = Value::Object(body);

        let reply = httpx::post_json(port, "/v1/chat/completions", &body);
        let reply = match reply {
            Ok(r) => r,
            Err(e) => {
                if use_tools_param && e.contains("400") {
                    use_tools_param = false; // old engine: retry with the text protocol only
                    continue;
                }
                clear_job();
                return json!({ "ok": false, "error": e, "steps": steps_done, "toolCalls": tool_calls_done });
            }
        };
        if reply.status != 200 {
            if use_tools_param && reply.status == 400 {
                use_tools_param = false;
                continue;
            }
            let msg = engines::extract_api_error(&reply.text);
            clear_job();
            return json!({ "ok": false, "error": msg, "steps": steps_done, "toolCalls": tool_calls_done });
        }

        let message = reply.json.pointer("/choices/0/message").cloned().unwrap_or(Value::Null);
        let content = message.get("content").and_then(|c| c.as_str()).unwrap_or("").to_string();
        let tool_calls = message.get("tool_calls").and_then(|t| t.as_array()).cloned().unwrap_or_default();

        // 1) native tool calls
        if !tool_calls.is_empty() {
            convo.push(json!({ "role": "assistant", "content": content, "tool_calls": tool_calls.clone() }));
            for call in &tool_calls {
                if is_aborted() {
                    clear_job();
                    return json!({ "ok": true, "text": "", "stopped": true, "steps": steps_done, "toolCalls": tool_calls_done });
                }
                let name = call.pointer("/function/name").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
                let args_raw = call.pointer("/function/arguments").and_then(|v| v.as_str()).unwrap_or("{}");
                let args: Value = serde_json::from_str(args_raw).unwrap_or_else(|_| json!({ "error": "the model sent invalid arguments JSON" }));
                let call_id = call.get("id").and_then(|v| v.as_str()).unwrap_or("call").to_string();
                tool_calls_done += 1;
                emit_ev(&app, json!({ "type": "tool_call", "step": steps_done, "name": name, "args": args_raw }));
                let t0 = Instant::now();
                let result = match execute_tool(&root, &name, &args) {
                    Ok(text) => { emit_ev(&app, json!({ "type": "tool_result", "step": steps_done, "name": name, "ok": true, "result": truncate_for_ui(&text), "ms": t0.elapsed().as_millis() as u64 })); text }
                    Err(e) => { emit_ev(&app, json!({ "type": "tool_result", "step": steps_done, "name": name, "ok": false, "result": e.clone(), "ms": t0.elapsed().as_millis() as u64 })); format!("ERROR: {e}") }
                };
                convo.push(json!({ "role": "tool", "tool_call_id": call_id, "content": truncate_for_model(&result) }));
            }
            compress_old_tool_results(&mut convo);
            continue;
        }

        // 2) text-protocol tool call in the content
        if let Some((name, args)) = parse_text_tool_call(&content) {
            tool_calls_done += 1;
            let args_raw = serde_json::to_string(&args).unwrap_or_default();
            emit_ev(&app, json!({ "type": "tool_call", "step": steps_done, "name": name, "args": args_raw }));
            let t0 = Instant::now();
            let result = match execute_tool(&root, &name, &args) {
                Ok(text) => { emit_ev(&app, json!({ "type": "tool_result", "step": steps_done, "name": name, "ok": true, "result": truncate_for_ui(&text), "ms": t0.elapsed().as_millis() as u64 })); text }
                Err(e) => { emit_ev(&app, json!({ "type": "tool_result", "step": steps_done, "name": name, "ok": false, "result": e.clone(), "ms": t0.elapsed().as_millis() as u64 })); format!("ERROR: {e}") }
            };
            convo.push(json!({ "role": "assistant", "content": content }));
            convo.push(json!({ "role": "user", "content": format!("Tool result for {name}:\n{}", truncate_for_model(&result)) }));
            compress_old_tool_results(&mut convo);
            continue;
        }

        // 3) a JSON {"final": "..."} answer
        if let Some(v) = serde_json::from_str::<Value>(content.trim()).ok() {
            if let Some(final_text) = is_final_answer(&v) {
                clear_job();
                emit_ev(&app, json!({ "type": "done", "steps": steps_done, "toolCalls": tool_calls_done, "ms": started.elapsed().as_millis() as u64 }));
                return json!({ "ok": true, "text": final_text, "steps": steps_done, "toolCalls": tool_calls_done, "ms": started.elapsed().as_millis() as u64 });
            }
        }

        // 4) plain text = the final answer
        clear_job();
        emit_ev(&app, json!({ "type": "done", "steps": steps_done, "toolCalls": tool_calls_done, "ms": started.elapsed().as_millis() as u64 }));
        return json!({ "ok": true, "text": content, "steps": steps_done, "toolCalls": tool_calls_done, "ms": started.elapsed().as_millis() as u64 });
    }
}

fn truncate_for_ui(s: &str) -> String {
    let mut out: String = s.chars().take(1400).collect();
    if s.chars().count() > 1400 {
        out.push_str("\n[...]");
    }
    out
}

fn truncate_for_model(s: &str) -> String {
    let mut out: String = s.chars().take(6000).collect();
    if s.chars().count() > 6000 {
        out.push_str("\n[...truncated - read the file again in chunks if you need more]");
    }
    out
}

// Long-task context management: once the conversation grows, shrink the tool
// results the model no longer needs. The LAST few tool results keep their full
// text (the model usually works on them); older ones are compacted to a stub
// so a 40-step task never overflows the context window.
fn compress_old_tool_results(convo: &mut Vec<Value>) {
    if convo.len() < 16 {
        return;
    }
    // indexes of tool-result messages (role == "tool" or the "Tool result for"
    // user messages of the text protocol)
    let mut result_idx: Vec<usize> = Vec::new();
    for (i, m) in convo.iter().enumerate() {
        let role = m.get("role").and_then(|r| r.as_str()).unwrap_or("");
        if role == "tool" {
            result_idx.push(i);
        } else if role == "user" {
            if m.get("content").and_then(|c| c.as_str()).map(|c| c.starts_with("Tool result for")).unwrap_or(false) {
                result_idx.push(i);
            }
        }
    }
    // keep the 4 most recent intact, compact the rest
    let keep = 4;
    if result_idx.len() <= keep {
        return;
    }
    let compactable: Vec<usize> = result_idx[..result_idx.len() - keep].to_vec();
    for i in compactable {
        let m = &mut convo[i];
        let content_owned = m
            .get("content")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string());
        if let Some(c) = content_owned {
            if c.chars().count() > 600 {
                let stub: String = c.chars().take(300).collect();
                if let Some(obj) = m.as_object_mut() {
                    obj.insert(
                        "content".into(),
                        json!(format!("{stub}\n[...older tool result compacted to save context - call the tool again if you need it]")),
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------- projects (fs helpers for the Projects tab)

const PROJECT_SKIP_DIRS: [&str; 9] = ["node_modules", "target", "__pycache__", "venv", ".venv", "dist", "build", ".git", ".idea"];

pub fn scan_project(root: &str) -> Value {
    let root_path = PathBuf::from(root);
    if !root_path.is_dir() {
        return json!({ "ok": false, "error": format!("folder not found: {root}") });
    }
    let mut files: Vec<Value> = Vec::new();
    let mut truncated = false;
    scan_walk(&root_path, &root_path, 0, &mut files, &mut truncated);
    files.sort_by(|a, b| {
        let da = a.get("dir").and_then(|v| v.as_bool()).unwrap_or(false);
        let db = b.get("dir").and_then(|v| v.as_bool()).unwrap_or(false);
        db.cmp(&da).then(a.get("path").and_then(|v| v.as_str()).unwrap_or("").cmp(b.get("path").and_then(|v| v.as_str()).unwrap_or("")))
    });
    json!({ "ok": true, "root": root, "files": files, "truncated": truncated, "count": files.len() })
}

fn scan_walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<Value>, truncated: &mut bool) {
    if depth > 4 || *truncated {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        if out.len() >= 1200 {
            *truncated = true;
            return;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') && name != ".env" && name != ".gitignore" { continue; }
        let p = entry.path();
        let is_dir = p.is_dir();
        if is_dir && PROJECT_SKIP_DIRS.contains(&name.as_str()) { continue; }
        let rel = rel_name(root, &p);
        out.push(json!({
            "path": rel,
            "name": name,
            "dir": is_dir,
            "size": if is_dir { 0 } else { entry.metadata().map(|m| m.len()).unwrap_or(0) }
        }));
        if is_dir {
            scan_walk(root, &p, depth + 1, out, truncated);
        }
    }
}

pub fn read_project_file(root: &str, path: &str) -> Value {
    let root_path = PathBuf::from(root);
    if !root_path.is_dir() {
        return json!({ "ok": false, "error": format!("project folder not found: {root}") });
    }
    let file = match safe_join(&root_path, path) {
        Ok(f) => f,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    let meta = match std::fs::metadata(&file) {
        Ok(m) => m,
        Err(_) => return json!({ "ok": false, "error": format!("file not found: {path}") }),
    };
    if meta.is_dir() {
        return json!({ "ok": false, "error": format!("{path} is a folder") });
    }
    if meta.len() > 8 * 1024 * 1024 {
        return json!({ "ok": false, "error": format!("{} is {} MB - the in-chat limit is 8 MB", path, meta.len() / (1024 * 1024)) });
    }
    let bytes = match std::fs::read(&file) {
        Ok(b) => b,
        Err(e) => return json!({ "ok": false, "error": format!("{e}") }),
    };
    if looks_binary(&bytes) {
        return json!({ "ok": false, "error": format!("{path} looks like a binary file") });
    }
    let text = String::from_utf8_lossy(&bytes).to_string();
    let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    json!({ "ok": true, "name": name, "text": text, "path": path, "size": bytes.len() })
}

