#!/bin/sh
# Direct production AvPlayer/GXM code with host SDK mocks; not decoder/device proof.
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export VITASDK="${VITASDK:-/opt/vitasdk}"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export CARGO_TARGET_DIR="${BG_NATIVE_GXM_HOST_TARGET:-${XDG_CACHE_HOME:-$HOME/.cache}/oldtsik-native-gxm-host}"
binary=$(mktemp /tmp/oldtsik-native-video.XXXXXX)
trap 'rm -f -- "$binary"' EXIT HUP INT TERM
for test in native_video_player_mock native_gxm_device_mock; do
    cc -std=c11 -g -O1 -Wall -Wextra -Werror -Wno-misleading-indentation \
        -fsanitize=address,undefined -idirafter "$VITASDK/arm-vita-eabi/include" \
        "tests/$test.c" -lpthread -lm -o "$binary"
    "$binary"
done
cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
    --features native-video --test native_video
if [ -n "${BG_NATIVE_ASSET_ROOT:-}" ]; then
    cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
        --features native-video --test native_video actual_app_title \
        -- --ignored --nocapture
fi
