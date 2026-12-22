#!/bin/sh
# Pure command contracts plus failure injection using actual SDK declarations.
# No game data, firmware, network or device access. Host execution is not GXM.
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export VITASDK="${VITASDK:-/opt/vitasdk}"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export CARGO_TARGET_DIR="${BG_NATIVE_GXM_HOST_TARGET:-${XDG_CACHE_HOME:-$HOME/.cache}/oldtsik-native-gxm-host}"
mkdir -p native/validation/native-gxm
binary=$(mktemp /tmp/oldtsik-gxm-test.XXXXXX)
trap 'rm -f -- "$binary"' EXIT HUP INT TERM
cc -std=c11 -g -O1 -Wall -Wextra -Werror -fsanitize=address,undefined \
    tests/native_gxm_contract.c -lm -o "$binary"
"$binary"
# -idirafter keeps the host libc/atomics; only Vita declarations come from SDK.
cc -std=c11 -g -O1 -Wall -Wextra -Werror -Wno-misleading-indentation \
    -fsanitize=address,undefined -idirafter "$VITASDK/arm-vita-eabi/include" \
    tests/native_gxm_device_mock.c -lm -o "$binary"
"$binary"
cc -std=c11 -g -O1 -Wall -Wextra -Werror -Wno-misleading-indentation \
    -fsanitize=address,undefined $(pkg-config --cflags freetype2 libpng) \
    tests/native_asset_codec.c native/platform/assets/png.c native/platform/assets/font.c \
    $(pkg-config --libs freetype2 libpng) -o "$binary"
"$binary"
cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
    --features native-gxm,native-assets --test render2d --test native_assets --test native_text_frames --test native_ui --test native_images --test native_paint --test native_scenes --test native_canvas --test native_device_ownership --test diagnostic_log --test frame_profile
python3 -m unittest discover -s tests -p test_native_gxm.py -v

cargo test --manifest-path native/Cargo.toml --locked --no-default-features --features native-gxm,native-assets --doc

cargo test --manifest-path native/Cargo.toml --locked --no-default-features --features native-gxm,native-assets --lib native_assets::composite
