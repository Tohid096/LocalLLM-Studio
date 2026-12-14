# LocalLLM Studio v4.4.0 — Portable

**No installation.** Unzip anywhere (Desktop, USB stick) and run
`LocalLLM-Studio.exe`. Windows 10/11 x64 required.

**Important:** keep `WebView2Loader.dll` in the same folder as
`LocalLLM-Studio.exe` — the app needs it to show its window (v4.4.0 fixes the
"WebView2Loader.dll was not found" error of v4.3 by shipping it).

Prefer a real installer with Start-menu shortcuts and an uninstaller? Use
`LocalLLM-Studio-Setup-4.4.0.exe` from the download page instead — both
editions are the same app and share your models.

## What's new in 4.4.0

- **Your models are back.** The app again uses the original Electron data
  folder `%APPDATA%\LocalLLM Studio\models`, so every model you downloaded
  with any previous version is found — including ones no catalog ever knew
  about (Qwen coder, Klein, Z-Image …): they are discovered on disk and work
  in Chat and Image Studio. The v4.1–4.3 folder is scanned as well.
- **Startup fix:** WebView2Loader.dll is bundled next to the exe.
- **Faster:** no fixed delay when loading a model on a cold start, llama-server
  KV-cache reuse makes multi-turn chats only re-evaluate new tokens, and
  streaming stays batched.
- Everything from 4.3.0: Mirage vision engine (gives every LLM eyes), agent
  mode, projects, Vision Bridge, documents.

## First run — fetch the engines (one-time, ~186 MB)

The app drives llama.cpp and stable-diffusion.cpp through their HTTP APIs.
Run the bootstrap script in this folder:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\get-engines.ps1
```

It downloads the official **Windows x64 Vulkan** builds into
`engines\llama\` and `engines\sd\` (see `engines\README.md` for manual URLs
and pinned versions if you prefer). This zip already contains a working set.

## Then

1. **Models** tab: your existing models show as installed. Download more if
   you like (Mirage, 22 MB, gives every model vision).
2. **Chat** tab: pick a model, press ⏻ to load it, chat away. Attach images
   with any model; press the agent button for file tasks.
3. **Image Studio** tab: load an image model and generate.
4. **Hardware** tab: see what the app detected (CPU / GPU / RAM).

Everything runs locally. No account, no telemetry, no network use beyond the
model downloads you start yourself.
