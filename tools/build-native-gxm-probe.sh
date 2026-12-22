#!/bin/sh
# Additive native probe ELF only. Never overwrite/package the current game VPK.
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export VITASDK="${VITASDK:-/opt/vitasdk}"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$VITASDK/bin:$PATH"
export CARGO_TARGET_DIR="${BG_NATIVE_GXM_TARGET_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/oldtsik-native-gxm-vita}"
target=armv7-sony-vita-newlibeabihf
toolchain="${BG_VITA_TOOLCHAIN:-nightly-2026-05-28}"
python="${PYTHON:-python3}"
out=native/validation/native-gxm
features=native-gxm
check_assets=
case "${1:-}" in
    "") ;;
    --assets) features=native-gxm,native-assets; check_assets=--require-assets; out="$out/assets" ;;
    *) printf 'Usage: %s [--assets]\n' "$0" >&2; exit 2 ;;
esac
mkdir -p "$out"
if ! cargo "+$toolchain" build --manifest-path native/Cargo.toml \
    --target "$target" -Zbuild-std=std,panic_abort,panic_unwind \
    --release --locked --no-default-features --features "$features" \
    --bin native-gxm-probe >"$out/build.txt" 2>&1; then
    cat "$out/build.txt" >&2
    exit 1
fi
"$python" tools/verify-native-gxm.py \
    "$CARGO_TARGET_DIR/$target/release/native-gxm-probe.elf" \
    --nm "$VITASDK/bin/arm-vita-eabi-nm" --report "$out/elf-verification.json" $check_assets
printf 'Native probe ELF verified; no VPK created, no device deployment, game VPK unchanged.\n'
