// Settings store: %APPDATA%\localllm-studio\settings.json (Electron-compatible).
// Every field defaults exactly like main.js DEFAULT_SETTINGS, and partial
// updates from the Settings tab are merged over the stored values.
//
// v4.2.0: real DEFAULTS (v4.1.0 derived all-zero settings, which sent
// max_tokens:0 / temperature:0 / top_p:0 to llama-server - the reason fresh
// installs got one-word replies). Legacy all-zero files are healed on load.

use serde_json::{json, Map, Value};
use std::fs;
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct Settings {
    pub threads: u32,                 // 0 = auto (physical cores)
    pub ctx_size: u32,                // ctxSize in JS
    pub gpu_offload: String,          // auto | cpu | vulkan
    pub vulkan_device: String,        // '' = auto, or 'Vulkan0' etc
    pub offload_layers: u32,          // 99 = all
    pub sd_backend: String,           // auto (iGPU via Vulkan) | cpu
    pub sd_threads: u32,              // 0 = auto
    pub temperature: f64,
    pub top_p: f64,                   // topP in JS
    pub max_tokens: u32,              // maxTokens in JS, 0 = unlimited
    pub doc_context_chars: u32,       // docContextChars in JS
    pub system_prompt: String,
    pub agent_max_steps: u32,         // agentMaxSteps in JS
    pub vision_bridge: bool,          // visionBridge in JS (default on)
    pub vision_bridge_model: String,  // visionBridgeModel in JS ('' = auto)
    pub extra: Map<String, Value>,    // unknown keys from older versions - preserved
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            threads: 0,
            ctx_size: 8192,
            gpu_offload: "auto".into(),
            vulkan_device: String::new(),
            offload_layers: 99,
            sd_backend: "auto".into(),
            sd_threads: 0,
            temperature: 0.7,
            top_p: 0.9,
            // v4.5.0: 2048 default - 1024 cut long code answers and math
            // derivations in half; 0 stays "unlimited"
            max_tokens: 2048,
            doc_context_chars: 12000,
            system_prompt: "You are a helpful, friendly assistant running fully locally on the user's PC. Be concise and accurate.".into(),
            // v4.5.0: agent tasks are multi-step by nature
            agent_max_steps: 16,
            vision_bridge: true,
            vision_bridge_model: String::new(),
            extra: Map::new(),
        }
    }
}

impl Settings {
    pub fn from_json(value: &Value) -> Settings {
        let mut s = Settings::default();
        s.merge_from(value);
        // heal the v4.1.0 zero-signature (all generation knobs zeroed at once)
        if s.temperature == 0.0 && s.top_p == 0.0 && s.max_tokens == 0 && s.doc_context_chars == 0 && s.ctx_size == 0 {
            s.temperature = Settings::default().temperature;
            s.top_p = Settings::default().top_p;
            s.max_tokens = Settings::default().max_tokens;
            s.doc_context_chars = Settings::default().doc_context_chars;
            s.ctx_size = Settings::default().ctx_size;
        }
        // v4.1.0 also wrote maxTokens=1 for any legacy value (its clamp turned
        // 0 into 1). A one-token cap is never intentional in a chat app - it
        // is the exact "one-word replies" bug - so heal it to the default.
        if s.max_tokens == 1 {
            s.max_tokens = Settings::default().max_tokens;
        }
        // zero context never makes sense either
        if s.ctx_size == 0 {
            s.ctx_size = Settings::default().ctx_size;
        }
        if let Some(obj) = value.as_object() {
            for (k, v) in obj {
                if !matches!(
                    k.as_str(),
                    "threads" | "ctxSize" | "gpuOffload" | "vulkanDevice" | "offloadLayers"
                        | "sdBackend" | "sdThreads" | "temperature" | "topP" | "maxTokens"
                        | "docContextChars" | "systemPrompt" | "agentMaxSteps" | "visionBridge" | "visionBridgeModel"
                ) {
                    s.extra.insert(k.clone(), v.clone());
                }
            }
        }
        s
    }

    // Canonical JSON shape sent to the renderer (camelCase, like Electron).
    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "threads": self.threads,
            "ctxSize": self.ctx_size,
            "gpuOffload": self.gpu_offload,
            "vulkanDevice": self.vulkan_device,
            "offloadLayers": self.offload_layers,
            "sdBackend": self.sd_backend,
            "sdThreads": self.sd_threads,
            "temperature": self.temperature,
            "topP": self.top_p,
            "maxTokens": self.max_tokens,
            "docContextChars": self.doc_context_chars,
            "systemPrompt": self.system_prompt,
            "agentMaxSteps": self.agent_max_steps,
            "visionBridge": self.vision_bridge,
            "visionBridgeModel": self.vision_bridge_model,
        });
        if let Some(obj) = v.as_object_mut() {
            for (k, val) in &self.extra {
                obj.insert(k.clone(), val.clone());
            }
        }
        v
    }

    pub fn merge_from(&mut self, patch: &Value) {
        let get = |k: &str| patch.get(k).cloned();
        if let Some(v) = get("threads").and_then(|v| v.as_f64()) { self.threads = v.max(0.0) as u32; }
        if let Some(v) = get("ctxSize").and_then(|v| v.as_f64()) { self.ctx_size = v.max(0.0) as u32; }
        if let Some(v) = get("gpuOffload").and_then(|v| v.as_str().map(|s| s.to_string())) { self.gpu_offload = v; }
        if let Some(v) = get("vulkanDevice").and_then(|v| v.as_str().map(|s| s.to_string())) { self.vulkan_device = v; }
        if let Some(v) = get("offloadLayers").and_then(|v| v.as_f64()) { self.offload_layers = v.max(0.0) as u32; }
        if let Some(v) = get("sdBackend").and_then(|v| v.as_str().map(|s| s.to_string())) { self.sd_backend = v; }
        if let Some(v) = get("sdThreads").and_then(|v| v.as_f64()) { self.sd_threads = v.max(0.0) as u32; }
        if let Some(v) = get("temperature").and_then(|v| v.as_f64()) { self.temperature = v.max(0.0); }
        if let Some(v) = get("topP").and_then(|v| v.as_f64()) { self.top_p = v.max(0.0); }
        if let Some(v) = get("maxTokens").and_then(|v| v.as_f64()) { self.max_tokens = v.max(0.0) as u32; }
        if let Some(v) = get("docContextChars").and_then(|v| v.as_f64()) { self.doc_context_chars = v.max(0.0) as u32; }
        if let Some(v) = get("systemPrompt").and_then(|v| v.as_str().map(|s| s.to_string())) { self.system_prompt = v; }
        if let Some(v) = get("agentMaxSteps").and_then(|v| v.as_f64()) { self.agent_max_steps = v.clamp(1.0, 64.0) as u32; }
        if let Some(v) = get("visionBridge").and_then(|v| v.as_bool()) { self.vision_bridge = v; }
        if let Some(v) = get("visionBridgeModel").and_then(|v| v.as_str().map(|s| s.to_string())) { self.vision_bridge_model = v; }
    }
}

#[derive(Default)]
pub struct SettingsState(pub Mutex<Option<Settings>>);

pub fn load() -> Settings {
    match fs::read_to_string(crate::paths::settings_file()) {
        Ok(text) => serde_json::from_str::<Value>(&text)
            .map(|v| Settings::from_json(&v))
            .unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save(s: &Settings) {
    let path = crate::paths::settings_file();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    // stored in the JS camelCase shape so the file stays interchangeable with v2.x
    if let Ok(text) = serde_json::to_string_pretty(&s.to_json()) {
        let _ = fs::write(&path, text);
    }
}

pub fn get(state: &SettingsState) -> Settings {
    let mut guard = state.0.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(load());
    }
    guard.clone().unwrap()
}

pub fn set(state: &SettingsState, patch: &Value) -> Settings {
    let mut guard = state.0.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(load());
    }
    let mut s = guard.clone().unwrap();
    s.merge_from(patch);
    save(&s);
    *guard = Some(s.clone());
    s
}
