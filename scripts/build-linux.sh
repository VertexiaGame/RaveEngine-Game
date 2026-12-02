#!/usr/bin/env bash
set -euo pipefail

CONFIG_DISCORD_CLIENT_ID="1558946536199823412"

MODE="${1:-release}"
case "$MODE" in
    release | debug) ;;
    *)
        echo "Usage: scripts/build-linux.sh [release | debug]"
        exit 1
        ;;
esac

if [ -n "${REPO_ROOT:-}" ]; then
    ROOT="$(cd -- "$REPO_ROOT" && pwd)"
else
    ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]:-.}")/.." && pwd)"
fi
cd "$ROOT"

case "$ROOT" in
    /mnt/*)
        export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/rave-build/target}"
        echo "NOTE: the repo is on the Windows filesystem, where drvfs loses cargo's incremental state,"
        echo "      so every build would recompile the whole dependency tree."
        echo "      Building into CARGO_TARGET_DIR=$CARGO_TARGET_DIR (WSL filesystem) instead."
        ;;
esac

APT_PACKAGES=(
    build-essential
    pkg-config
    cmake
    libasound2-dev
    libudev-dev
    libwayland-dev
    libx11-dev
    libxi-dev
    libxcursor-dev
    libxrandr-dev
    libxkbcommon-dev
)

MISSING=()
command -v pkg-config >/dev/null 2>&1 || MISSING+=("pkg-config")
command -v cmake >/dev/null 2>&1 || MISSING+=("cmake")
command -v cc >/dev/null 2>&1 || command -v gcc >/dev/null 2>&1 || MISSING+=("build-essential")
if command -v pkg-config >/dev/null 2>&1; then
    for MODULE in alsa libudev; do
        pkg-config --exists "$MODULE" || MISSING+=("$MODULE")
    done
fi
if [ "${#MISSING[@]}" -gt 0 ]; then
    echo "ERROR: missing Linux build dependencies: ${MISSING[*]}"
    echo "Install them with:"
    echo "  sudo apt-get update && sudo apt-get install -y ${APT_PACKAGES[*]}"
    exit 1
fi

if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "ERROR: cargo not found. Install Rust from https://rust-lang.org/tools/install/"
    echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    exit 1
fi

if [ -n "$CONFIG_DISCORD_CLIENT_ID" ]; then
    export VERTIGO_DISCORD_CLIENT_ID="$CONFIG_DISCORD_CLIENT_ID"
    echo "Discord client ID: provided via environment, baked in at compile time."
else
    echo "NOTE: CONFIG_DISCORD_CLIENT_ID is empty - Discord presence will be disabled in this build."
fi

TARGET_BASE="${CARGO_TARGET_DIR:-$ROOT/target}"
if [ "$MODE" = "release" ]; then
    OUT_DIR="$TARGET_BASE/release"
    STAGE_DIR="dist/linux"
    echo "Building RaveEngine [release] (linux)..."
    cargo build --release --bin RaveEngineServer
else
    OUT_DIR="$TARGET_BASE/debug"
    STAGE_DIR=""
    echo "Building RaveEngine [debug] (linux)..."
    cargo build --bin RaveEngineServer
fi

if [ ! -d "$OUT_DIR" ]; then
    echo "ERROR: expected output directory \"$OUT_DIR\" not found."
    exit 1
fi

echo "Copying assets to $OUT_DIR/assets ..."
mkdir -p "$OUT_DIR/assets"
cp -a assets/. "$OUT_DIR/assets/"

if [ -n "$STAGE_DIR" ]; then
    echo "Staging $MODE build to $STAGE_DIR ..."
    mkdir -p "$STAGE_DIR/assets"
    cp "$OUT_DIR/RaveEngineStudio" "$OUT_DIR/RaveEngineClient" "$OUT_DIR/RaveEngineServer" "$STAGE_DIR/"
    cp -a assets/. "$STAGE_DIR/assets/"
    echo "Staged: $STAGE_DIR/RaveEngineStudio, RaveEngineClient, RaveEngineServer + assets/"
else
    echo "Binaries + assets ready in $OUT_DIR/"
fi

echo "Build OK [$MODE] (linux)."
