#!/bin/sh
# Host differential test only. SDL is the unchanged reference, never linked into
# the native Vita probe. Synthetic fixture screenshots stay in a temporary dir.
# Pixel checks are always strict; --strict-pixels remains an explicit gate alias.
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export CARGO_TARGET_DIR="${BG_NATIVE_GXM_HOST_TARGET:-${XDG_CACHE_HOME:-$HOME/.cache}/oldtsik-native-gxm-host}"
app_pages=0
for option in "$@"; do
    case "$option" in
        --strict-pixels) export BG_NATIVE_UI_STRICT_PIXELS=1 ;;
        --app-pages) app_pages=1 ;;
        *) printf 'Usage: %s [--strict-pixels] [--app-pages]\n' "$0" >&2; exit 2 ;;
    esac
done
if [ "$app_pages" = 1 ] && [ -z "${BG_NATIVE_ASSET_ROOT:-}" ]; then
    printf 'BG_NATIVE_ASSET_ROOT is required for --app-pages (read-only data, isolated saves).\n' >&2
    exit 2
fi
cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
    --features test-input,native-assets --test native_ui_sdl --test native_capture -- --nocapture --test-threads=1
if [ -n "${BG_NATIVE_ASSET_ROOT:-}" ]; then
    cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
        --features test-input,native-assets --test native_ui_sdl local_native \
        -- --ignored --nocapture --test-threads=1
fi

if [ "$app_pages" = 1 ]; then
    cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
        --features test-input,native-assets --test native_app_capture \
        -- --ignored --nocapture --test-threads=1
fi
