<p align="center">
  <img src="screenshots/cover.png" alt="LocalLLM Studio" width="880">
</p>

<h1 align="center">LocalLLM Studio</h1>

<p align="center">
  <strong>Private AI on your PC.</strong> LLM + vision chat, agent mode with real file tools,<br>
  PDF reading and image generation — <strong>100% offline</strong>, Vulkan / CUDA accelerated, zero telemetry.
</p>

<p align="center">
  <a href="https://github.com/YOUR-USERNAME/LocalLLM-Studio/releases"><img src="https://img.shields.io/badge/download-Setup.exe-5b8cff?style=flat-square&logo=github&logoColor=white&label=Download&color=5b8cff" alt="Download"></a>
  <a href="https://github.com/YOUR-USERNAME/LocalLLM-Studio/releases"><img src="https://img.shields.io/badge/release-v4.8.0-7c5bff?style=flat-square&label=release" alt="release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-34d399?style=flat-square" alt="MIT"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d6?style=flat-square&logo=windows&logoColor=white" alt="Windows">
  <img src="https://img.shields.io/badge/built%20with-Tauri%202-FFC131?style=flat-square&logo=tauri&logoColor=black" alt="Tauri 2">
  <img src="https://img.shields.io/badge/backend-Rust%20%2B%20WebView2-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/chat%20engine-llama.cpp%20Vulkan-75c046?style=flat-square" alt="llama.cpp">
  <img src="https://img.shields.io/badge/images-stable--diffusion.cpp%20Vulkan-f472b6?style=flat-square" alt="sd.cpp">
  <img src="https://img.shields.io/badge/vision-Mirage%20engine-22d3ee?style=flat-square" alt="Mirage">
  <img src="https://img.shields.io/badge/privacy-100%25%20offline-8b5cf6?style=flat-square" alt="offline">
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/PRs-welcome-brightgreen?style=flat-square&logo=github" alt="PRs welcome"></a>
</p>

<p align="center">
  <a href="https://github.com/YOUR-USERNAME/LocalLLM-Studio/stargazers"><img src="https://img.shields.io/github/stars/YOUR-USERNAME/LocalLLM-Studio?style=flat-square&color=5b8cff&label=stars" alt="stars"></a>
  <a href="https://github.com/YOUR-USERNAME/LocalLLM-Studio/network/members"><img src="https://img.shields.io/github/forks/YOUR-USERNAME/LocalLLM-Studio?style=flat-square&color=7c5bff&label=forks" alt="forks"></a>
  <a href="https://github.com/YOUR-USERNAME/LocalLLM-Studio/issues"><img src="https://img.shields.io/github/issues/YOUR-USERNAME/LocalLLM-Studio?style=flat-square&color=fbbf24" alt="issues"></a>
  <a href="https://github.com/YOUR-USERNAME/LocalLLM-Studio/commits"><img src="https://img.shields.io/github/last-commit/YOUR-USERNAME/LocalLLM-Studio?style=flat-square&color=8b96ab" alt="last commit"></a>
  <a href="https://github.com/YOUR-USERNAME/LocalLLM-Studio/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/YOUR-USERNAME/LocalLLM-Studio/ci.yml?style=flat-square&label=CI" alt="CI"></a>
</p>

---

Run large language models, vision models and image generation **fully offline
on your Windows PC** — private chat with PDF/image context, an agent that
actually reads and writes files, and a local image studio. GPU-accelerated on
NVIDIA, AMD and Intel (Vulkan everywhere, plus an optional one-click **CUDA
engine pack** for NVIDIA), works on any x64 Windows 10/11 machine with a GPU
driver.

The whole app is one small **Rust (Tauri 2)** executable — no embedded
browser, no Node.js, no telemetry:

| | Electron (old 2.1.0) | **Tauri 4.8.0 (this)** |
|---|---|---|
| Frontend | bundled Chromium | your system WebView2 (built into Windows 10/11) |
| Backend | Node.js 22 | **Rust** |
| App size | ~180 MB installed | **~7 MB single exe** |
| Base RAM | Node + Chromium sidecars | one small Rust process |

## Screenshots

| Chat: streaming, syntax highlighting & real math (KaTeX) | Agent mode: sandboxed file tools, step by step |
|:---:|:---:|
| <img src="screenshots/chat.png" alt="Chat with code and math"> | <img src="screenshots/agent.png" alt="Agent mode"> |

| Vision: attach images with ANY model (Mirage bridge) | Image Studio: local gallery, full parameter control |
|:---:|:---:|
| <img src="screenshots/chat-vision.png" alt="Vision chat"> | <img src="screenshots/image-studio.png" alt="Image Studio"> |

| Models: curated 2026 catalog, resumable downloads | Documents: built-in PDF reader + AI hand-off |
|:---:|:---:|
| <img src="screenshots/models.png" alt="Models catalog"> | <img src="screenshots/documents.png" alt="Documents"> |

| Hardware: honest CPU / GPU / NPU detection + CUDA pack | Settings: generation, engines, vision & agent |
|:---:|:---:|
| <img src="screenshots/hardware.png" alt="Hardware"> | <img src="screenshots/settings.png" alt="Settings"> |

| Projects: a folder + its chats = the agent's workspace | Responsive: drawers + hamburger menu on narrow windows |
|:---:|:---:|
| <img src="screenshots/projects.png" alt="Projects"> | <img src="screenshots/responsive.png" alt="Responsive layout"> |

All screenshots live in [`screenshots/`](screenshots) — use them anywhere
(release notes, social posts, your fork's README).

## What's new in v4.8.0

- **Completely new UI.** Precision dark design, collapsible navigation rail
  (the hamburger folds the whole sidebar away), chat history that tucks under
  a chevron, drawers with scrim on narrow windows — the layout now adapts
  fluidly from 960 px windows to 4K. The logo and the six-tab workflow you
  know are unchanged.
- **Image generation fixed and faster.** Generation parameters (steps, CFG,
  sampler, seed, batch) are validated and mapped correctly to the async job
  API — no more `invalid generation parameters`; modern DiT recipes
  (Z-Image Turbo, FLUX.2/3 klein) get the right defaults automatically.
- **v4.7.0 engine refresh** is included: llama.cpp **b13171** and
  stable-diffusion.cpp **master-1233** (both Vulkan), automatic
  discrete-GPU selection for hybrid laptops, VRAM-aware load retries
  (99 → 33 → 0 layers instead of failing), native `--jinja` tool calling
  for agent mode, and the optional one-click **CUDA 12.4 engine pack**
  (~730 MB, typically 20–40 % faster on NVIDIA).

Full history (v4.1 → v4.8, with every fix) is in the
[USER-GUIDE.md](USER-GUIDE.md) changelog.

## Features

**Chat**
- Streaming generation with Stop (partial text kept), tokens/s + first-token stats
- Syntax highlighting for 40+ languages (highlight.js, bundled) and real math
  typesetting (KaTeX): `$x^2$`, `$$…$$`, `\(...\)` all render like a textbook
- System prompt, temperature / top-p / max tokens, auto thread count

**Agent mode**
- One toggle. The model works in steps with four sandboxed tools —
  `list_files`, `read_file`, `write_file`, `search_files` — inside your
  project folder (or a private `%APPDATA%` sandbox)
- Paths locked inside the workspace, per-step token floor so long file
  writes never get cut, automatic context compression for 40+ step tasks

**Vision (VLM + Mirage)**
- Vision models load with their `mmproj` projector, auto-paired on download
- **Mirage**: a 22 MB vision engine built into the exe (scene understanding,
  OCR, objects, segmentation) — with it, the **Vision Bridge** lets ANY
  text-only chat model "see" attached images, in-process, no VRAM

**Image Studio**
- Z-Image Turbo, FLUX.3 Image Klein, FLUX.2 [klein] 4B, DreamShaper 8,
  SD-Turbo, SD 1.5, SDXL-Turbo, FLUX.1-schnell Q4 — complete pipelines in
  one download, wired automatically
- Full size / steps / seed / sampler / CFG / negative prompt control, async
  jobs with real step progress ("Painting… 12/16"), gallery + save to Pictures

**Documents**
- Built-in pdf.js viewer: renders every page, extracts text with page
  markers, hands it to the AI as context — "Ask AI about this document"
- 60+ code/text/data formats attachable to chat with a context budget

**Models**
- Curated 2026 catalog (Qwen 3.5, Ornith 1.5, LFM 2.5, DeepSeek R1,
  Z-Image, FLUX.2/3…) plus an **uncensored / security research** section —
  resumable multi-file downloads, one-click remove
- Bring your own `.gguf`: local scan + GGUF header inspection, manual
  mmproj pairing — any model folder on disk is discovered automatically

**Hardware**
- CPU / RAM / Vulkan device / NPU detection with honest guidance (GGUF
  models run on CPU + GPU via Vulkan/CUDA; the NPU stays free), real engine
  versions, and the optional NVIDIA CUDA pack with live progress

## Requirements

- Windows 10 or 11, x64 (WebView2 ships with the OS)
- A GPU driver with Vulkan support (AMD / Intel / NVIDIA — iGPUs included)
- ~4 GB free RAM for 1–3B Q4 models; more for larger ones (the app watches
  free RAM while loading and stops an engine before Windows freezes)

## Download & run

Grab `LocalLLM-Studio-Setup-4.8.0.exe` (installer, no admin) or
`LocalLLM-Studio-Portable-4.8.0.zip` (unzip anywhere, even a USB stick)
from the [releases page](https://github.com/YOUR-USERNAME/LocalLLM-Studio/releases)
after you publish it — see [GIT-GUIDE.md](GIT-GUIDE.md). Then:

1. One-time: fetch the engines (~186 MB) — run
   `powershell -ExecutionPolicy Bypass -File scripts\get-engines.ps1`
   (the portable zip already includes them).
2. Start the app → **Models** tab → download a model → **Chat** tab →
   press ⏻ to load → chat.

Models live in `%APPDATA%\LocalLLM Studio\models`, generated images in
`Pictures\LocalLLM Studio`. Nothing is installed system-wide, nothing
phones home.

## Build from source

Requires Rust (stable). The frontend has no build step — `renderer/` is
plain HTML/CSS/JS served from the binary; `renderer/js/bridge.js` maps the
UI's `window.api` onto Tauri `invoke()`/events, and the Rust command surface
in `src-tauri/src/commands.rs` mirrors the old Electron IPC one-to-one.

```bash
# Windows (MSVC toolchain):
cd src-tauri
cargo build --release
# -> target\release\LocalLLM-Studio.exe (keep WebView2Loader.dll next to it)

# or cross-compile from Linux with llvm-mingw:
./scripts/cross-compile.sh
# -> src-tauri/target/x86_64-pc-windows-gnu/release/LocalLLM-Studio.exe

# engines (needed at runtime, fetched next to the app):
powershell -ExecutionPolicy Bypass -File scripts/get-engines.ps1   # Windows
# Linux: ./scripts/get-engines.sh
```

The Mirage vision engine is statically linked: `src-tauri/engine/` contains
`libcactus-win.a` / `libcactus-linux.a` + `cactus.h` (Apache-2.0, from
[Cactus Compute](https://cactuscompute.com)) — `cargo build` picks the right
one automatically, no extra setup.

The NSIS installer script is `scripts/installer.nsi`
(`makensis -DUNPACKED=<staging dir> installer.nsi`), and
`scripts/package.sh` reproduces the portable zip + setup.exe pair.

## Repository layout

```
src-tauri/                Rust backend (Tauri 2)
  src/commands.rs         all 28 commands — the Electron IPC surface, ported
  src/engines.rs          llama-server / sd-server lifecycle + chat streaming
  src/downloads.rs        resumable model downloads, installed model listing
  src/catalog.rs          curated model catalog (chat / vision / image / security)
  src/gguf.rs             GGUF header parser (arch, quants, mmproj detection)
  src/hardware.rs         CPU / RAM / Vulkan / NPU detection
  src/agent.rs            agent loop: tool calling, sandbox, context compression
  src/mirage.rs           in-process Mirage vision engine (libcactus C API)
  src/httpx.rs            HTTP client (engine JSON, SSE streaming, downloads)
  src/settings.rs         settings.json (same shape as the Electron app)
  src/paths.rs            %APPDATA% data roots (Electron-compatible)
  src/logging.rs          early file logs
  engine/                 libcactus static libs (Apache-2.0) — linked at build
renderer/                 the UI (no build step)
  index.html              app shell (CSP-locked)
  css/style.css           the whole design system
  js/app.js               tabs, badges, settings
  js/ui.js                responsive shell: rail collapse, drawers, hamburger
  js/chat.js              chat + agent rendering, streaming, attachments
  js/projects.js          projects tab
  js/studio.js            image studio + gallery
  js/models.js            model catalog, downloads, local .gguf
  js/docs.js              documents tab (pdf.js viewer + text extraction)
  js/hardware.js          hardware tab (CPU/RAM/Vulkan/NPU + CUDA pack)
  js/bridge.js            window.api -> Tauri invoke()/events
  js/markdown.js          markdown -> HTML (highlight.js + KaTeX)
  vendor/                 pdf.js, highlight.js, KaTeX + fonts (all bundled, offline)
scripts/                  get-engines.ps1 / .sh, cross-compile.sh,
                          installer.nsi, package.sh
screenshots/              all app screenshots used in this README
.github/workflows/ci.yml  CI: syntax + layout checks on every push
```

## How acceleration works

- **GPU**: both engines ship in Vulkan builds; model layers offload to the
  GPU automatically. On hybrid laptops the **discrete** GPU (NVIDIA /
  Radeon / Arc) is picked for you — the fast one, not the weak iGPU. On
  NVIDIA, the optional CUDA 12.4 engine pack is tried first with automatic
  Vulkan fallback.
- **CPU**: llama.cpp's multi-variant kernels (AVX2, AVX-512, Zen 4/5) are
  runtime-dispatched; threads default to physical cores.
- **NPU**: detected and shown, but not used for GGUF inference — NPUs run
  ONNX graphs, llama.cpp has no XDNA2 path. The app tells you exactly
  what's in use (see the Hardware tab).

## Privacy

Everything runs locally: models, chat history (browser localStorage),
generated images and documents never leave your PC. The only network access
is downloading models/engines from Hugging Face / GitHub when you click
Download. No telemetry, no accounts, no cloud fallback.

## Troubleshooting

- **"engine missing" badge** — run `scripts\get-engines.ps1`, then restart.
- **No Vulkan devices listed** — update your GPU driver; on hybrid laptops
  force the dedicated GPU in Windows Graphics Settings.
- **Slow generation** — prefer Q4_K_M quants; on NVIDIA install the CUDA
  pack (Hardware tab); keep threads = physical cores.
- **Model failed to load** — the app retries with fewer GPU layers and
  falls back to CPU; check free RAM (a Q4 model needs ~0.6 GB per billion
  parameters).
- More in [USER-GUIDE.md](USER-GUIDE.md).

## Contributing & publishing

- Hacking on it? Read [CONTRIBUTING.md](CONTRIBUTING.md) — vanilla JS up
  front, Rust behind the bridge, no build step, strict CSP.
- Publishing this repo (or cutting a release)? Follow the step-by-step
  [GIT-GUIDE.md](GIT-GUIDE.md) — git setup, pushing, badge activation,
  attaching the Setup .exe + portable zip to a release.

## Acknowledgments

- [llama.cpp](https://github.com/ggml-org/llama.cpp) — GGUF inference engine
- [stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp) — image generation engine
- [Cactus Compute / Mirage](https://cactuscompute.com/blog/mirage) — the in-process vision engine
- [pdf.js](https://github.com/mozilla/pdf.js), [highlight.js](https://github.com/highlightjs/highlight.js),
  [KaTeX](https://github.com/KaTeX/KaTeX) — bundled in `renderer/vendor/`
- Model authors via [Hugging Face](https://huggingface.co): Liquid AI (LFM),
  Alibaba (Qwen, Z-Image), Ornith AI, Meta (Llama), Google (Gemma), DeepSeek,
  Black Forest Labs (FLUX), Lykon (DreamShaper), Stability AI, Dolphin,
  WhiteRabbitNeo, and the bartowski / unsloth / mradermacher quantizers.

## License

MIT — see [LICENSE](LICENSE). Third-party engines keep their own MIT /
Apache-2.0 licenses and are fetched by `scripts/get-engines.ps1`; bundled
vendor libraries keep theirs (`renderer/vendor/*_LICENSE`).
