#!/bin/sh
# Actual App native backend in a separate host process. No SDL linked into that
# process. Host test services do NOT validate audio/input/video or Vita hardware.
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export CARGO_TARGET_DIR="${BG_NATIVE_GXM_HOST_TARGET:-${XDG_CACHE_HOME:-$HOME/.cache}/oldtsik-native-gxm-host}"
cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
    --features native-frontend --test native_frontend
inspection=$(mktemp /tmp/oldtsik-native-app-artifacts.XXXXXX)
trap 'rm -f -- "$inspection"' EXIT HUP INT TERM
cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
    --features native-frontend --test native_frontend --no-run --message-format=json >"$inspection"
if [ -n "${BG_NATIVE_FRONTEND_REPORT:-}" ]; then
    python3 tools/verify-native-frontend.py "$inspection" --report "$BG_NATIVE_FRONTEND_REPORT"
else
    python3 tools/verify-native-frontend.py "$inspection"
fi
rm -f -- "$inspection"
trap - EXIT HUP INT TERM
if [ "${1:-}" = --compare-app ]; then
    : "${BG_NATIVE_ASSET_ROOT:?Read-only player asset root is required}"
    reference=$(mktemp -d /tmp/oldtsik-native-reference.XXXXXX)
    trap 'rm -rf -- "$reference"' EXIT HUP INT TERM
    export BG_NATIVE_APP_REFERENCE="$reference"
    # Identical displayed save path, but sequential isolated fixture ownership.
    # The SDL fixture removes its saves; native creates a new empty fixture here.
    export BG_NATIVE_APP_SAVES="$reference/saves"
    cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
        --features test-input,native-assets --test native_app_capture \
        -- --ignored --nocapture --test-threads=1
    cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
        --features native-frontend --test native_frontend \
        -- --ignored --nocapture --test-threads=1
elif [ "$#" -ne 0 ]; then
    printf 'Usage: %s [--compare-app]\n' "$0" >&2
    exit 2
fi
