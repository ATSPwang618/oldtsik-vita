#!/bin/sh
# Actual native game ELF only; no packaging, deployment or old VPK replacement.
# Default/CI packaging switches only after all local feature gates are satisfied.
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export VITASDK="${VITASDK:-/opt/vitasdk}"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$VITASDK/bin:$PATH"
export CARGO_TARGET_DIR="${BG_NATIVE_GXM_TARGET_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/oldtsik-native-gxm-vita}"
target=armv7-sony-vita-newlibeabihf
toolchain="${BG_VITA_TOOLCHAIN:-nightly-2026-05-28}"
out=native/validation/native-gxm/video
mkdir -p "$out"
if ! cargo "+$toolchain" build --manifest-path native/Cargo.toml \
    --target "$target" -Zbuild-std=std,panic_abort,panic_unwind \
    --release --locked --no-default-features --features native-video \
    --bin blueglass-native >"$out/actual-game-build.txt" 2>&1; then
    cat "$out/actual-game-build.txt" >&2
    exit 1
fi
"${PYTHON:-python3}" tools/verify-native-gxm.py \
    "$CARGO_TARGET_DIR/$target/release/blueglass-native.elf" \
    --nm "$VITASDK/bin/arm-vita-eabi-nm" --game \
    --report "$out/actual-game-elf.json"
printf 'Actual native game ELF verified statically; not hardware-tested, no formal VPK changed.\n'
