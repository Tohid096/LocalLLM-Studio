# LocalLLM Studio v4.8.0 — Tauri Edition

Run large language models, vision models and image generation **fully offline
on your Windows PC** — private chat with PDF/image context, and a local image
studio. GPU-accelerated on NVIDIA, AMD and Intel (Vulkan everywhere, plus an
optional one-click **CUDA engine pack** for NVIDIA), works on any x64
Windows 10/11 machine with a GPU driver.

**v4.7.0 is the engine + model refresh**: the latest llama.cpp /
stable-diffusion.cpp releases, automatic discrete-GPU selection for hybrid
laptops, VRAM-aware load retries, native agent tool calling, and the 2026
model catalog (Qwen 3.5, Ornith 1.5, LFM 2.5, Z-Image Turbo, FLUX.2/3
klein, uncensored security models). Still one small **Rust (Tauri 2)** exe,
fully offline —

| | Electron 2.1.0 | **Tauri 4.7.0 (this)** |
|---|---|---|
| Frontend | Chromium (bundled) | your system WebView2 (Windows 10/11 built-in) |
| Backend | Node.js 22 | **Rust** |
| App size | ~180 MB installed | **~7 MB single exe** |
| Base RAM | Node + Chromium sidecars | one small Rust process |
| UI | identical | **identical** (same renderer) |

The chat area, streaming tokens, model loading, VLM image input, PDF reading
and the Image Studio all work exactly like v2.1.0 — data (settings, downloaded
models, custom models) is read from the **same
`%APPDATA%\LocalLLM Studio`** folder as the original Electron app, so nothing
needs to be re-downloaded when switching from 2.1.0 (a v4.1–4.3 data folder is
scanned as well; nothing is lost).

Built with Tauri 2 + [llama.cpp](https://github.com/ggml-org/llama.cpp)
(Vulkan build) for LLM/VLM chat and
[stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp)
(Vulkan build) for image generation. **MIT licensed.**

## What's new in v4.7.0

- **Latest engines.** llama.cpp **b12774 → b13171**, stable-diffusion.cpp
  **master-1147 → master-1233**: newer model architectures load, Vulkan is
  faster, and the load-failure bugs on NVIDIA laptops are fixed.
- **NVIDIA / hybrid laptops fixed and faster.** The engine now enumerates
  the GPUs and picks the **discrete** one (NVIDIA / Radeon / Arc) instead of
  defaulting to the weak iGPU, and the optional **CUDA engine pack** (Hardware
  tab, ~730 MB resumable download) installs the official CUDA 12.4 build of
  llama.cpp — typically 20-40% faster — used automatically with Vulkan
  fallback.
- **Smart load retries.** A VRAM overflow retries with fewer offloaded layers
  (99 → 33 → 0) instead of failing; CUDA runtime problems fall back to the
  Vulkan engine automatically.
- **Fixed: chat bar hidden in small / floating windows** (a flexbox `min-height`
  bug that let long conversations push the composer out of the viewport).
- **Agent mode: native tool calling.** Models that embed a chat template (all
  2026 models) are started with `--jinja`, enabling OpenAI-style tool calls
  for faster, more reliable agent loops.
- **2026 model catalog.** Chat: Qwen 3.5 4B / 9B (vision, 262K ctx), Ornith
  1.5 9B (MIT, agentic, vision), LFM 2.5 1.2B, LFM 2.5 24B A2B (24B MoE,
  2B active). Security: Cyber Ornith 1.5 9B (obliterated), Ornith 1.5 9B
  Uncensored (vision), LFM 2.5 24B A2B Uncensored. Images: Z-Image Turbo,
  FLUX.2 [klein] 4B, FLUX.3 Image Klein — single all-in-one GGUFs.
- **Hardware tab**: instant (60 s cache), shows real engine versions, NVIDIA
  status and the CUDA pack.

## What's new in v4.5.0

- **Fixed: FLUX.3 Klein crashes.** The bundled stable-diffusion.cpp engine is
  now **master-1147** (a year newer than the previous pin): **day-0 support
  for FLUX.3 Image Klein / Klein Base, FLUX.2-klein, Z-Image (incl. Turbo),
  Qwen-Image 2.1 and more**. Modern DiT folders are wired correctly — the
  Qwen text encoder goes to `--llm` (the old wiring tried clip/t5 and every
  generation failed), `--offload-to-cpu` keeps 4–8 GB VRAM machines usable,
  and FLUX.3 / Z-Image models get proper sampler defaults (CFG 1.0, euler,
  8–16 steps) instead of SD1.5-era values.
- **Chat: real code + real math.** Answers are now fully rendered — **syntax
  highlighting** for 40+ languages (highlight.js, with a language label on
  every code block) and **book-style math typesetting** (KaTeX): `$x^2$`,
  `$$...$$`, `\(...\)` and `\[...\]` all render as real symbols like in a
  textbook — fractions, square roots, integrals, Greek letters — so solved
  math problems read naturally. Headings, lists, tables, quotes and links
  render too. Everything is offline (both libraries are bundled).
- **Agent mode: built for long tasks.** Default step budget 16 (up to 64),
  per-step token floor of 3072 so whole-file writes never get cut in half,
  `read_file` offset pagination for big files, and automatic context
  compression of old tool results so 40-step tasks never overflow the
  context window.
- **Faster engines.** llama.cpp upgraded **b12020 → b12774** (a year of
  Vulkan + CPU optimizations), sd-server accepts the new async-job API with
  **real step progress** ("Painting… 12/16"), and default `max_tokens`
  rose to 2048 so long answers stop getting truncated.
- **Crash-proofing.** Panics no longer abort the whole process (a worker
  thread failing can't take the app down), UTF-8-safe log truncation
  everywhere (the v4.4 slicing could panic on multibyte text), engine error
  buffers are capped, a modelless image engine fails fast with a clear
  message, and big-model load timeouts were extended (FLUX.3 + Qwen encoder
  on CPU is legitimately slow the first time).

## What's new in v4.4.1

- **Fixed: all model downloads failed** with `Unknown Scheme: cannot make
  HTTPS request because no TLS backend is configured` — the v4.4.0 exe was
  accidentally shipped without a TLS backend. v4.4.1 links the Windows
  Schannel TLS backend (via `ureq`/`native-tls`), so the Mirage weights,
  every chat/vision/image catalog entry, resumable Range downloads and
  cancel all work over HTTPS again. This is the only change in 4.4.1.

## What's new in v4.4.0

- **Fixed: "WebView2Loader.dll was not found" on startup.** The exe imports
  the DLL dynamically (GNU toolchain builds of webview2-com do), and v4.3
  shipped without it. The DLL now sits next to the exe in every package
  (portable zip, setup.exe) and the launcher/diagnostics warn clearly if it
  is missing.
- **Your models are back.** v4.1–4.3 wrote to `%APPDATA%\localllm-studio`
  while the Electron app used `%APPDATA%\LocalLLM Studio` — so models
  downloaded with the Electron app never showed up. v4.4.0 uses the Electron
  folder again as the canonical data root **and scans both folders**.
  Additionally, the Models tab now **discovers any model folder on disk that
  the catalog never knew about** (Qwen 2.5 / Qwen3 Coder, Klein, Z-Image,
  manual copies …): chat/vision GGUFs become loadable chat models (mmproj
  auto-paired), diffusion folders become Image Studio entries wired by an
  auto-detected stable-diffusion.cpp layout. Qwen 2.5 Coder 7B and Qwen3
  Coder 30B A3B were also added to the download catalog.
- **Setup.exe.** Besides the portable zip there is now a proper per-user NSIS
  installer (no admin): Start-menu + desktop shortcuts, uninstaller, WebView2
  runtime check — your models are never touched by install or uninstall.
- **Performance.** No fixed 800 ms delay when loading a model while no engine
  was running (cold start), `--cache-reuse 256` on llama-server (multi-turn
  chats only re-evaluate new tokens; ignored automatically where
  unsupported), plus the v4.3 batched token streaming.

## What's new in v4.3.0
- **Mirage vision engine (Cactus Compute) built into the exe.** The 51M-param
  vision model from [cactuscompute.com/blog/mirage](https://cactuscompute.com/blog/mirage)
  runs in-process via its C API (`cactus_load` / `cactus_describe`, statically
  linked `libcactus.a`, Apache-2.0): scene understanding, OCR, object
  detection, segmentation masks, spatial relations and structured extraction —
  in ~22 MB of 2-bit weights downloaded from the Models → Vision tab
  (`Cactus-Compute/mirage` on Hugging Face). With Mirage installed, the
  **Vision Bridge prefers it automatically**: attach images in a chat with ANY
  text-only LLM and Mirage describes them (objects with positions and
  confidence, read text, relations) into the conversation — no sidecar
  engine process, no VRAM, ~100 ms per image on CPU. GGUF VLMs (SmolVLM,
  Moondream, Qwen2-VL…) remain supported as bridge models and for direct
  multimodal chat.
- **Fixed for real: one-word replies on legacy settings.** v4.1.0 could also
  write `maxTokens: 1` into saved settings (its loader clamped 0 → 1), which
  survived the v4.2.0 all-zero heal and still produced "Sure"-then-nothing
  replies. Now every pathological value is healed on load (`1 → 1024`), and
  the request builder never sends a 1-token cap.
- **Performance.** Streamed tokens are batched into ~40 ms bursts on the
  backend (a fraction of the previous IPC volume), engine health polling is
  3× faster (models report ready sooner), and the vision sidecar startup is
  faster too.

## What's new in v4.2.0

- **Fixed: one-word replies on fresh installs.** v4.1.0 shipped with
  zeroed generation defaults, so llama-server received `max_tokens: 0`
  (and temperature/top_p 0) — models answered "Sure" and stopped. Defaults
  now match the Electron edition (max tokens 1024, temp 0.7, top-p 0.9,
  ctx 4096), legacy zeroed settings files are healed on load, and a
  `max_tokens ≤ 0` is never sent (0 = unlimited).
- **Streaming that never stalls or drops text**: connection hiccups at the
  end of a stream keep the generated text instead of erroring, a stall
  watchdog surfaces a clear message if the engine stops responding, and
  the 600 s → 1800 s budget matches long CPU generations. Token rendering
  in the UI is throttled and cheap, so long code answers stream smoothly.
- **Vision Bridge (see with ANY model).** Attach images in a chat with a
  text-only LLM and a small vision model (sidecar llama-server with
  mmproj — SmolVLM 500M by default) describes each image; the description
  is injected into the conversation, so the text model "sees". Turn it on
  in Settings → Vision & Agent, pick the describing model; descriptions
  are cached per image. **Moondream 2** (fast 1B VLM, official ggml-org
  build) was added to the Models catalog as the ideal bridge companion.
- **Agent mode 🤖.** One toggle in the chat toolbar. The model works in
  steps and can use four sandboxed tools — `list_files`, `read_file`,
  `write_file`, `search_files` — inside your project folder (or a private
  `%APPDATA%` sandbox when no project is selected). Every step, tool call,
  arguments and result renders as a card in the chat; Stop works between
  steps; paths are locked inside the workspace (no `..`, no absolute
  paths, size caps). Works via llama.cpp's native OpenAI tool-calling on
  new engines and falls back to a JSON text protocol on any model.
- **Projects 📁.** A project = one of your folders + its chats. Scan its
  files, attach any of them to a chat as context with one click, start a
  project chat or a ready-made agent task. Agent mode uses the project
  folder as its workspace.
- **Performance & UI polish**: `--no-webui` on the engines (less RAM),
  prompt KV-cache reuse between turns, tokens/sec + first-token stats under
  each reply, copy buttons on code blocks, agent cards, bridge notes,
  smoother streaming layout on narrow windows.
- Also fixed a latent crash in the Image Studio status path
  (`window.App` was not exported).

## What's new in v4.1.0

- **Rust backend, ~4.8 MB portable exe** (single file, no installer, no
  embedded browser). WebView2 ships with Windows 10/11 — nothing extra to
  install for virtually every modern PC.
- **UI parity with Electron** by design: the renderer is the exact
  chat/studio/models/docs UI you know, so everything you used in v2.1.0 is
  where it was, including the responsive fluid layout improvements below.
- **Fluid + responsive UI**: the layout now adapts to the window size —
  conversation list folds away under ~1100 px, the sidebar collapses to an
  icon rail under ~900 px, panels re-flow, tab transitions and smooth
  scrolling are added. Resizable window with sane minimums (960×640).
- **Chat reliability**: streaming over the Rust backend with a Stop button
  that keeps the partial text, abort checks 4×/second, 10-minute timeout,
  friendly errors for missing mmproj / context overflow.
- **Early file logging** (kept from 3.0.x): `%APPDATA%\localllm-studio\logs\app.log`
  plus `LocalLLM-Studio.log` next to the exe, written before the UI opens —
  if anything ever misbehaves you have a log.
- Single-instance lock: launching twice focuses the running window instead
  of double-loading engines.
- Engines shut down cleanly when the window closes (no orphan llama-server
  processes).

## Quick start (portable)

1. Unzip `LocalLLM-Studio-Portable-4.8.0.zip` anywhere (Desktop, USB stick…)
   — or install with `LocalLLM-Studio-Setup-4.8.0.exe` (no admin needed).
2. One-time: fetch the engines (~186 MB) — run `scripts\get-engines.ps1` inside
   the unzipped folder (see `engines\README.md` for manual URLs):
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\get-engines.ps1
   ```
3. Double-click `LocalLLM-Studio.exe` (keep `WebView2Loader.dll` next to it —
   both are in the zip).
4. Models tab → your existing models are already listed; download more if you
   like → Chat tab → press ⏻ to load → chat.

No installation, no admin rights, no telemetry. Models live in
`%APPDATA%\LocalLLM Studio\models`, images in `Pictures\LocalLLM Studio`.

## Features

**Chat**
- Streaming generation with Stop (partial text kept), Enter to send / Shift+Enter for newline
- System prompt, temperature / top-p / max tokens controls
- Auto thread count = physical cores (override in Settings)

**Vision (VLM)**
- Vision models load with their `mmproj` projector — auto-paired on download
- Catalog: SmolVLM 500M, Qwen2-VL 2B, Qwen2.5-VL 3B, Gemma 3 4B
- Attach images in chat and the model actually sees them

**Image Studio**
- Five models: DreamShaper 8, SD-Turbo, SD 1.5, SDXL-Turbo, FLUX.1-schnell (Q4_K_S GGUF)
- Full size / steps / seed / sampler / negative prompt control, async jobs with progress, save to Pictures

**Documents**
- Built-in pdf.js viewer: renders every page, extracts full text with page markers, hands it to the AI as context — "Ask AI about this document"
- 60+ code/text formats as chat attachments with a context budget

**Hardware**
- CPU / RAM / Vulkan iGPU / NPU detection with honest guidance (GGUF models run on CPU+iGPU; the NPU stays free for other apps)

## Build from source

Requires Rust (stable) and the llvm-mingw cross toolchain on Linux (see
`scripts/cross-compile.sh`). The frontend has no build step.

```bash
# Windows exe (cross-compile from Linux with llvm-mingw)
./scripts/cross-compile.sh
# -> src-tauri/target/x86_64-pc-windows-gnu/release/LocalLLM-Studio.exe
#    (+ WebView2Loader.dll copied next to it)

# or natively on Windows (MSVC):
cd src-tauri && cargo build --release
```

The frontend in `renderer/` is plain HTML/CSS/JS (served from the binary, no
npm install, no bundler). `js/bridge.js` maps the UI's `window.api` onto
Tauri `invoke()`/events — the Rust command surface in `src-tauri/src/commands.rs`
mirrors the Electron IPC handlers one-to-one.

## Layout

```
src-tauri/            Rust backend (Tauri 2, v4.1.0)
  src/commands.rs     all 28 commands = Electron ipcMain handlers
  src/engines.rs      llama-server / sd-server lifecycle + chat streaming
  src/downloads.rs    resumable model downloads, installed model listing
  src/catalog.rs      model catalog (same URLs/sizes as v2.1.0)
  src/gguf.rs         GGUF header parser (vision/mmproj detection)
  src/hardware.rs     CPU/RAM/Vulkan/NPU detection
  src/httpx.rs        HTTP client (engine JSON calls, SSE streaming, downloads)
  src/settings.rs     settings.json (same shape as Electron)
  src/logging.rs      early file logs
renderer/             the UI (identical to the Electron edition) + bridge.js
scripts/              engine bootstrap (get-engines.ps1 / .sh)
engines/              engine binaries (gitignored, fetched by the scripts)
```

## Privacy

Everything runs locally: models, chat history (browser localStorage),
generated images and documents never leave your PC. The only network access
is downloading models/engines from Hugging Face / GitHub when you click
Download.

## License

MIT — see `LICENSE`. Third-party: llama.cpp and stable-diffusion.cpp (MIT)
are fetched separately by `scripts/get-engines.ps1`; pdf.js (Apache-2.0) is
bundled in `renderer/vendor/`.
