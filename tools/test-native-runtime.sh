#!/bin/sh
# Host production system logic + actual VitaSDK declarations with fake syscalls.
# No firmware, user data, network, device manipulation or production packaging.
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export VITASDK="${VITASDK:-/opt/vitasdk}"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export CARGO_TARGET_DIR="${BG_NATIVE_GXM_HOST_TARGET:-${XDG_CACHE_HOME:-$HOME/.cache}/oldtsik-native-gxm-host}"
binary=$(mktemp /tmp/oldtsik-native-runtime.XXXXXX)
trap 'rm -f -- "$binary"' EXIT HUP INT TERM
cc -std=c11 -g -O1 -Wall -Wextra -Werror -Wno-misleading-indentation \
    -fsanitize=address,undefined -idirafter "$VITASDK/arm-vita-eabi/include" \
    tests/native_runtime_mock.c -o "$binary"
"$binary"
cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
    --features native-frontend --test native_runtime --test native_frontend
