=====================================================
  LocalLLM Studio v4.4.0 - START HERE (portable)
=====================================================

WHAT THIS IS
  Private local AI on your PC - chat, vision, agent
  mode with file tools, projects, documents and image
  generation. Small exe, no embedded browser, no
  Node.js. 100% offline. Nothing is installed.

  NEW in v4.4.0
  - FIXED: "WebView2Loader.dll was not found" startup
    error. The DLL now ships next to the exe - keep
    LocalLLM-Studio.exe and WebView2Loader.dll in the
    same folder always.
  - YOUR MODELS ARE BACK: the app again reads and
    writes the original Electron folder
    %APPDATA%\LocalLLM Studio\models - so every model
    you already have (DeepSeek, Qwen 2.5/3 Coder,
    DreamShaper, SDXL, Klein, Z-Image ...) shows up
    in the Models tab and just works. Folders from
    v4.1-4.3 are scanned too; nothing is lost.
  - SETUP.EXE: prefer a real installer with Start-menu
    shortcuts and an uninstaller? Use
    LocalLLM-Studio-Setup-4.4.0.exe from the website.
  - Performance: model switching no longer waits on a
    cold start, llama-server gets KV cache reuse
    (multi-turn chats only re-evaluate new tokens),
    token streaming stays batched for smooth output.
  - Image models found on disk (Z-Image, Klein, ...)
    are auto-wired for the image engine.

  From v4.3.0
  - MIRAGE VISION ENGINE (Cactus Compute) built into
    the exe: install the 22 MB weights from Models ->
    Vision and EVERY chat model - even text-only ones
    - can see images. In-process: no extra engine
    server, no VRAM.
  - Agent mode + Projects tab, Vision Bridge,
    tok/s stats, document chat.

QUICK START
  1. Double-click  START-LocalLLM-Studio.bat
     (or LocalLLM-Studio.exe).
     Keep WebView2Loader.dll next to the exe!
  2. Models tab -> your existing models are already
     listed as installed. Press Download for more:
        - chat:    Llama 3.2 1B (0.8 GB, quick start)
        - vision:  Mirage (22 MB!) - gives EVERY model eyes
        - images:  DreamShaper 8 (2.1 GB, recommended)
  3. Chat tab -> pick the model in the dropdown -> press
     the power button to load it.
  4. Attach images to ANY model (Vision Bridge),
     or press the agent button for file tasks.

IF IT DOES NOT START
  - Missing WebView2Loader.dll? Keep it next to the
    exe (both are in this zip).
  - Run  Run-Diagnostics.bat  -> send diag.txt +
    %APPDATA%\LocalLLM Studio\logs\app.log
  - Logs: LocalLLM-Studio.log sits next to the exe;
    %APPDATA%\LocalLLM Studio\logs\app.log holds the rest.
  - Antivirus quarantined the exe? Restore it in
    Windows Security -> Protection history, run
    Trust-App.ps1, retry.

WHERE THINGS LIVE
  Models / settings / logs : %APPDATA%\LocalLLM Studio
    (same folder as the original Electron app; a
     v4.1-4.3 folder is scanned as well)
  Mirage weights (22 MB)   : %APPDATA%\LocalLLM Studio\models\mirage
  Agent sandbox (no project) :
         %APPDATA%\LocalLLM Studio\workspace
  Generated images         : Pictures\LocalLLM Studio
  Engines (llama.cpp + stable-diffusion.cpp, Vulkan) :
                           engines\ in this folder
  Updating engines        : powershell -ExecutionPolicy
                           Bypass -File scripts\get-engines.ps1

LICENSE: MIT (see LICENSE). Engines are MIT too; the
  Mirage vision engine is Apache-2.0 (Cactus Compute),
  see src-tauri\engine\NOTICE in the source archive.
=====================================================
