#!/bin/sh
set -eu

REPO="${UXUXX_REPO:-uxuxx4/uxuxx}"
VERSION="${UXUXX_VERSION:-latest}"
OS="$(uname -s 2>/dev/null || echo unknown)"
ARCH="$(uname -m 2>/dev/null || echo unknown)"
EXT="tar.gz"
TARGET=""
TERMUX=0

case "$OS" in
    Linux)
        case "$ARCH" in
            x86_64|amd64) TARGET="x86_64-unknown-linux-musl" ;;
            aarch64|arm64)
                case "${PREFIX:-}" in
                    *com.termux*) TERMUX=1; TARGET="aarch64-linux-android" ;;
                    *) TARGET="aarch64-unknown-linux-musl" ;;
                esac
                ;;
            *) echo "error: unsupported linux arch $ARCH" >&2; exit 1 ;;
        esac
        ;;
    Darwin)
        case "$ARCH" in
            x86_64) TARGET="x86_64-apple-darwin" ;;
            arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
            *) echo "error: unsupported macos arch $ARCH" >&2; exit 1 ;;
        esac
        ;;
    MINGW*|MSYS*|CYGWIN*)
        TARGET="x86_64-pc-windows-msvc"
        EXT="zip"
        ;;
    *)
        echo "error: unsupported os $OS" >&2
        echo "on windows use install.ps1" >&2
        exit 1
        ;;
esac

if [ -n "${UXUXX_BIN:-}" ]; then
    BIN="$UXUXX_BIN"
elif [ "$TERMUX" = 1 ] && [ -n "${PREFIX:-}" ]; then
    BIN="$PREFIX/bin"
elif [ "$(id -u 2>/dev/null || echo 1)" = 0 ] && [ -d /usr/local/bin ]; then
    BIN="/usr/local/bin"
else
    BIN="$HOME/.local/bin"
fi
mkdir -p "$BIN"

say() { printf '%s\n' "$*"; }

fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL --retry 2 -o "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q -O "$2" "$1"
    else
        return 1
    fi
}

tmp="$(mktemp -d 2>/dev/null || mktemp -d -t uxuxx)"
trap 'rm -rf "$tmp"' EXIT INT TERM

asset="uxuxx-$TARGET.$EXT"
base="${UXUXX_BASE_URL:-https://github.com/$REPO}"
if [ "$VERSION" = "latest" ]; then
    url="$base/releases/latest/download/$asset"
else
    url="$base/releases/download/$VERSION/$asset"
fi

say "installing uxuxx for $TARGET"
if fetch "$url" "$tmp/$asset"; then
    case "$EXT" in
        tar.gz) tar -xzf "$tmp/$asset" -C "$tmp" ;;
        zip) unzip -q "$tmp/$asset" -d "$tmp" ;;
    esac
    src="$tmp/uxuxx"
    [ -f "$src" ] || src="$tmp/uxuxx.exe"
    if [ ! -f "$src" ]; then
        src="$(find "$tmp" -type f \( -name uxuxx -o -name uxuxx.exe \) | head -n 1)"
    fi
    if [ -z "$src" ] || [ ! -f "$src" ]; then
        echo "error: binary not found in archive" >&2
        exit 1
    fi
    cp "$src" "$BIN/"
    chmod 755 "$BIN/$(basename "$src")"
else
    if command -v cargo >/dev/null 2>&1 && command -v git >/dev/null 2>&1; then
        say "release not found, building from source"
        cargo install --git "https://github.com/$REPO" --locked --root "$tmp/cargo" uxuxx
        cp "$tmp/cargo/bin/uxuxx" "$BIN/uxuxx"
        chmod 755 "$BIN/uxuxx"
    else
        echo "error: download failed: $url" >&2
        echo "set UXUXX_REPO to your fork, or build locally with: cargo install --path ." >&2
        exit 1
    fi
fi

if [ "${UXUXX_NO_ARTURO:-0}" != "1" ] && ! command -v arturo >/dev/null 2>&1 && [ "$TERMUX" = 0 ]; then
    case "$OS-$ARCH" in
        Linux-x86_64) a="linux-amd64-mini.zip" ;;
        Linux-aarch64) a="linux-arm64-mini.zip" ;;
        Darwin-x86_64) a="macos-amd64-mini.zip" ;;
        Darwin-arm64) a="macos-arm64-mini.zip" ;;
        MINGW*|MSYS*|CYGWIN*) a="windows-amd64-mini.zip" ;;
        *) a="" ;;
    esac
    if [ -n "$a" ] && command -v unzip >/dev/null 2>&1; then
        say "installing arturo"
        if fetch "https://github.com/arturo-lang/arturo/releases/download/v0.10.0/arturo-0.10.0-$a" "$tmp/arturo.zip"; then
            unzip -q "$tmp/arturo.zip" -d "$tmp/arturo" || true
            f="$(find "$tmp/arturo" -type f \( -name arturo -o -name arturo.exe \) | head -n 1)"
            if [ -n "$f" ]; then
                cp "$f" "$BIN/"
                chmod 755 "$BIN/$(basename "$f")"
            fi
        fi
    fi
fi

if [ -f "$BIN/uxuxx" ]; then
    "$BIN/uxuxx" --version || true
elif [ -f "$BIN/uxuxx.exe" ]; then
    "$BIN/uxuxx.exe" --version || true
fi

case ":$PATH:" in
    *":$BIN:"*) ;;
    *) say "add to path: export PATH=\"$BIN:\$PATH\"" ;;
esac
say "installed to $BIN"
