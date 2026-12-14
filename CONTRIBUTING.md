# Contributing to LocalLLM Studio

Thanks for your interest! This is a small, focused project — keep changes
tight and documented.

## Development setup

```bash
# 1. Rust (stable) + your platform's Tauri 2 prerequisites.
#    Windows: MSVC toolchain (or cross-compile from Linux, see below).

# 2. Build the backend (the frontend has no build step):
cd src-tauri
cargo build --release

# 3. Engines (llama.cpp + stable-diffusion.cpp, Vulkan x64):
#    Windows:
powershell -ExecutionPolicy Bypass -File scripts/get-engines.ps1
#    Linux:
./scripts/get-engines.sh

# 4. Run the built exe (src-tauri/target/release/LocalLLM-Studio.exe).
```

Cross-compiling a Windows exe from Linux?
`./scripts/cross-compile.sh` (llvm-mingw) does it in one command.

## Ground rules

- **Two layers, one seam.** The UI in `renderer/` is plain HTML/CSS/JS with
  **no build step and no framework** — keep it that way. It talks to the
  Rust backend exclusively through `js/bridge.js` (`window.api`), which
  maps onto Tauri `invoke()`/events. New backend capabilities get a Rust
  command in `src-tauri/src/commands.rs` and a matching `window.api`
  method — never a raw `__TAURI__` call from feature code.
- **Security**: the renderer runs under a strict CSP (`renderer/index.html`).
  Never add remote content, remote scripts or `dangerous*` Tauri flags.
  Agent file tools must stay sandboxed to the project folder (see
  `src-tauri/src/agent.rs`).
- **Engines** are third-party (llama.cpp / stable-diffusion.cpp); the app
  consumes their HTTP APIs. Don't vendor their binaries into the repo.
- **Models**: new catalog entries must be verified against the Hugging Face
  repo (file names, sizes, mmproj pairing) before submitting.
- **Vendor libs** (pdf.js, highlight.js, KaTeX) are bundled in
  `renderer/vendor/` for offline use — keep them pinned and keep their
  `*_LICENSE` files.

## Submitting changes

1. Fork, branch (`git switch -c my-feature`), commit with clear messages.
2. `node --check` every `renderer/js/*.js` you touched (CI runs this too).
3. If you changed Rust: `cargo check` must pass inside `src-tauri/`.
4. Test manually on Windows: chat with a local model, run one agent task,
   generate one image, open one PDF.
5. Open a Pull Request describing what changed and why.

## Reporting bugs

Open an issue with: Windows version, GPU (or iGPU), the engine badge state,
and the logs from `%APPDATA%\LocalLLM Studio\logs` (or
`LocalLLM-Studio.log` next to the exe) if present.

## License

By contributing you agree your work is released under the project's
[MIT license](LICENSE).
