#!/bin/bash
# LocalLLM Studio v4.5 (Tauri) - cross-compile Windows x64 exe from Linux.
# Toolchain: ../work/toolchain (relative to this repo's parent dirs):
#   ~/.rustup + ~/.cargo                          (rustup install)
#   work/toolchain/llvm-mingw                     (llvm-mingw cross toolchain)
# The Cactus/Mirage vision engine (src-tauri/engine/libcactus-win.a) is linked
# statically into the exe - libc++/libunwind come from llvm-mingw.
#
# v4.4.0: WebView2Loader.dll is copied next to the exe after the build. The
# exe hard-imports it (webview2-com GNU builds link it dynamically) and the
# "code execution cannot proceed" error of v4.3 was exactly this DLL missing
# from the package. Every distribution (portable zip, setup.exe) must keep it
# next to LocalLLM-Studio.exe.

set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT/src-tauri"

# Toolchain lives INSIDE the project so sandbox recycles cannot wipe it:
#   work/toolchain/rustup     (rustup home: stable + x86_64-pc-windows-gnu)
#   work/toolchain/cargo      (cargo home: crate registry cache)
#   work/toolchain/llvm-mingw (LLVM-MinGW cross toolchain, libc++ for cactus)
TC="/home/z/my-project/work/toolchain"
LLVM_MINGW="${LLVM_MINGW:-$TC/llvm-mingw}"
export RUSTUP_HOME="${RUSTUP_HOME:-$TC/rustup}"
export CARGO_HOME="${CARGO_HOME:-$TC/cargo}"
export PATH="$LLVM_MINGW/bin:$TC/cargo/bin:$TC/rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:$PATH"
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-clang
export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-clang++
export AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-llvm-ar
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-clang

if [ ! -x "$LLVM_MINGW/bin/x86_64-w64-mingw32-clang" ]; then
  echo "llvm-mingw not found at $LLVM_MINGW - run scripts/setup-toolchain.sh first" >&2
  exit 1
fi

# rustc passes -lgcc / -lgcc_eh which llvm-mingw does not ship (it uses
# compiler-rt + libunwind). Create empty stub archives once.
STUB_DIR="$LLVM_MINGW/x86_64-w64-mingw32/lib"
if [ ! -f "$STUB_DIR/libgcc.a" ]; then
  TMP=$(mktemp -d)
  : > "$TMP/empty.c"
  "$LLVM_MINGW/bin/clang" --target=x86_64-w64-mingw32 -c "$TMP/empty.c" -o "$TMP/empty.o"
  "$LLVM_MINGW/bin/llvm-ar" crs "$STUB_DIR/libgcc.a" "$TMP/empty.o"
  "$LLVM_MINGW/bin/llvm-ar" crs "$STUB_DIR/libgcc_eh.a" "$TMP/empty.o"
  rm -rf "$TMP"
fi

# Mirage engine: C++ static lib needs libc++ + libc++abi + libunwind (+psapi).
export RUSTFLAGS="-C link-arg=-l:libc++.a -C link-arg=-l:libc++abi.a -C link-arg=-l:libunwind.a -C link-arg=-lpsapi -C link-arg=-Wl,--stack,0x1000000"

JOBS="${LLS_BUILD_JOBS:-3}"

cargo build --release --target x86_64-pc-windows-gnu -j "$JOBS"

EXE=target/x86_64-pc-windows-gnu/release/LocalLLM-Studio.exe
echo
echo "Built: $EXE ($(du -h "$EXE" | cut -f1))"

# ---- WebView2Loader.dll: required next to the exe (hard import) ----
# The webview2-com-sys crate ships the DLL for GNU targets.
find_webview2_loader() {
  for base in "$CARGO_HOME/registry/src" "$TC/cargo/registry/src"; do
    [ -d "$base" ] || continue
    find "$base" -maxdepth 2 -type d -name "webview2-com-sys-*" 2>/dev/null | while read -r d; do
      for sub in "x64" "lib/x64" "lib"; do
        if [ -f "$d/$sub/WebView2Loader.dll" ]; then
          echo "$d/$sub/WebView2Loader.dll"
          return 0
        fi
      done
    done
  done
  # fallback: reuse the DLL shipped with the 4.7.0 build (same webview2-com-sys)
  for fallback in \
    "/home/z/my-project/work/tauri/LocalLLM-Studio/build-4.7.0/stage/LocalLLM-Studio/WebView2Loader.dll"; do
    [ -f "$fallback" ] && { echo "$fallback"; return 0; }
  done
  return 1
}

DLL_SRC="$(find_webview2_loader | head -1)"
if [ -z "$DLL_SRC" ]; then
  echo "WARNING: WebView2Loader.dll not found in the cargo registry!" >&2
  echo "         The exe will not start without it next to it." >&2
else
  cp -f "$DLL_SRC" "$(dirname "$EXE")/WebView2Loader.dll"
  echo "Bundled: $(dirname "$EXE")/WebView2Loader.dll ($(du -h "$(dirname "$EXE")/WebView2Loader.dll" | cut -f1)) from"
  echo "         $DLL_SRC"
fi

if command -v "$LLVM_MINGW/bin/llvm-objdump" >/dev/null 2>&1; then
  echo "Imported DLLs:"
  "$LLVM_MINGW/bin/llvm-objdump" -p "$EXE" | grep "DLL Name" | sed 's/^/  /'
fi
