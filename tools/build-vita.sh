#!/bin/sh
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export VITASDK="${VITASDK:-/opt/vitasdk}"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$VITASDK/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/blueglass-native-vita}"
mode="${1:-}"
if [ "$#" -gt 1 ] || { [ -n "$mode" ] && [ "$mode" != --portable-ci ]; }; then
    printf 'Usage: sh tools/build-vita.sh [--portable-ci]\n' >&2
    exit 2
fi
log="${BG_VITA_BUILD_LOG:-native/validation/vita-build.txt}"
python="${PYTHON:-python3}"
vitars="${BG_VITA_TOOLCHAIN:-nightly-2026-05-28}"
target=armv7-sony-vita-newlibeabihf
sh tools/check-vita-sdk.sh
mkdir -p "$(dirname -- "$log")"
art="${BG_PROJECT_LIVEAREA_DIR:-native/platform/livearea}"
logos="${BG_STARTUP_LOGOS_DIR:-native/thanks}"
videos="${BG_TITLE_VIDEOS_DIR:-native/thanks}"
"$python" -m vita_asset_pipeline.title_video "$videos" >"$(dirname -- "$log")/title-videos.json"
if ! (cd native && cargo "+$vitars" vita build vpk -Zbuild-std=std,panic_abort,panic_unwind --locked --release --no-default-features --features native-video --bin blueglass-native) >"$log" 2>&1; then
    cat "$log" >&2
    exit 1
fi
src="$CARGO_TARGET_DIR/$target/release"
# Inspect the actual final game, never substitute a native probe ELF.
"$python" tools/verify-native-gxm.py "$src/blueglass-native.elf" \
    --nm "$VITASDK/bin/arm-vita-eabi-nm" --game \
    --report "$(dirname -- "$log")/actual-game-elf.json"

if [ "$mode" = --portable-ci ]; then
    # Public CI runs without any user-owned files, outside the local release directory.
    "$python" -m vita_asset_pipeline.vpk "$src/blueglass-native.vpk" \
        "${BG_VITA_CI_OUTPUT:-dist/vita-ci}/blueglass-native.vpk" \
        --project-art "$art" --startup-logos "$logos" --title-videos "$videos"
else
    private="${BG_PRIVATE_OUTPUT:-dist/psvita}"
    "$python" -m vita_asset_pipeline.vpk "$src/blueglass-native.vpk" \
        "$private/blueglass-native-local-fonts.vpk" \
        --project-art "$art" \
        --private-fonts "${BG_PRIVATE_FONTS_DIR:-native/local-data/fonts}" \
        --startup-logos "$logos" \
        --title-videos "$videos" \
        --sync-release "${BG_VITA_OUTPUT:-release}"
fi
