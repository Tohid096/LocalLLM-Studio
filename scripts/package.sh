#!/bin/bash
# LocalLLM Studio v4.8.0 - package the Windows deliverables from Linux.
# Produces:
#   build-<ver>/out/LocalLLM-Studio-Portable-<ver>.zip
#   build-<ver>/out/LocalLLM-Studio-Setup-<ver>.exe     (NSIS, per-user)
#   build-<ver>/out/LocalLLM-Studio-windows-source-<ver>.zip
# Prerequisite: scripts/cross-compile.sh already built the exe.
set -e

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VER="$(grep -m1 '^version' "$ROOT/src-tauri/Cargo.toml" | sed 's/version = "\(.*\)"/\1/')"
ENGINES="${ENGINES:-/home/z/my-project/work/engines-new}"
NSIS="${NSIS:-/home/z/my-project/work/toolchain/nsis/usr/bin/makensis}"
export NSISDIR="/home/z/my-project/work/toolchain/nsis/usr/share/nsis"
BUILD="$ROOT/build-$VER"
STAGE="$BUILD/stage/LocalLLM-Studio"
OUT="$BUILD/out"
TARGET="$ROOT/src-tauri/target/x86_64-pc-windows-gnu/release"

echo "packaging v$VER"
rm -rf "$BUILD"
mkdir -p "$STAGE" "$OUT" "$STAGE/scripts" "$STAGE/engines"

# ---- app files ----
cp "$TARGET/LocalLLM-Studio.exe" "$STAGE/"
cp "$TARGET/WebView2Loader.dll" "$STAGE/"
cp "$ROOT/src-tauri/icons/icon.ico" "$STAGE/icon.ico"
cp "$ROOT/src-tauri/icons/icon.ico" "$STAGE/app.ico"      # NSIS expects app.ico
cp "$ROOT/README-START-HERE.txt" "$ROOT/README-PORTABLE.md" "$ROOT/Run-Diagnostics.bat" \
   "$ROOT/START-LocalLLM-Studio.bat" "$STAGE/"
[ -f "$ROOT/LICENSE" ] || { echo "!! LICENSE missing from repo root"; exit 1; }
cp "$ROOT/LICENSE" "$STAGE/"
cp "$ROOT/scripts/get-engines.sh" "$ROOT/scripts/get-engines.ps1" "$STAGE/scripts/"

# ---- engines (llama.cpp + stable-diffusion.cpp Vulkan builds) ----
cp -r "$ENGINES/llama" "$STAGE/engines/llama"
cp -r "$ENGINES/sd" "$STAGE/engines/sd"
for f in "$STAGE/engines/llama/llama-server.exe" "$STAGE/engines/llama/ggml-vulkan.dll" \
         "$STAGE/engines/sd/sd-server.exe" "$STAGE/engines/sd/ggml-vulkan.dll"; do
  [ -f "$f" ] || { echo "!! engine file missing: $f"; exit 1; }
done

# ---- installer (UNPACKED must be the folder that directly holds the exe
# and engines\, per the .nsi header) ----
"$NSIS" -DUNPACKED="$STAGE" "$ROOT/scripts/installer.nsi"
mv "$ROOT/scripts/LocalLLM-Studio-Setup-$VER.exe" "$OUT/"

# ---- portable zip ----
( cd "$BUILD/stage" && zip -qr "$OUT/LocalLLM-Studio-Portable-$VER.zip" LocalLLM-Studio )

# ---- source zip (same layout as the shipped 4.5.0 source archive;
# excludes build outputs and the local git state) ----
rm -f "$OUT/LocalLLM-Studio-windows-source-$VER.zip"
( cd "$ROOT/.." && zip -qr "$OUT/LocalLLM-Studio-windows-source-$VER.zip" LocalLLM-Studio \
    -x "LocalLLM-Studio/src-tauri/target/*" "LocalLLM-Studio/build-*/*" "LocalLLM-Studio/.git/*" )

echo
ls -la "$OUT"
