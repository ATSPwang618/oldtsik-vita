#!/bin/sh
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export PATH="/root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
export CARGO_TARGET_DIR=/root/.cache/blueglass-native-windows
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export BG_SDL_PREFIX=/root/.cache/blueglass-sdl-windows
output="${BG_WINDOWS_OUTPUT:-dist/windows}"
mkdir -p "$BG_SDL_PREFIX" "$output" native/validation
for library in SDL SDL_image SDL_ttf SDL_mixer; do
 prefix=$(find "native/vendor-cache/windows/$library" -maxdepth 2 -type d -name x86_64-w64-mingw32 | head -1)
 test -n "$prefix"
 cp -a "$prefix/include" "$BG_SDL_PREFIX/"
 cp -a "$prefix/lib" "$BG_SDL_PREFIX/"
 find "$prefix/bin" -maxdepth 1 -name '*.dll' -exec cp {} "$output/" \;
 if test -d "$prefix/bin/optional"; then find "$prefix/bin/optional" -maxdepth 1 -name '*.dll' -exec cp {} "$output/" \;; fi
 mkdir -p "$output/licenses/$library"
 find "$(dirname "$prefix")" -maxdepth 1 -iname '*license*' -o -iname '*copying*' | while read -r f; do cp "$f" "$output/licenses/$library/"; done
 done
cargo build --manifest-path native/Cargo.toml --release --features media --target x86_64-pc-windows-gnu > native/validation/windows-build.txt 2>&1
cp "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release/blueglass-native.exe" "$output/"
cp native/LICENSE "$output/"
cp docs/third-party.md "$output/THIRD_PARTY.md"

if test "${BG_BUILD_TESTS:-0}" = 1; then
 cargo test --manifest-path native/Cargo.toml --no-run --features test-input --target x86_64-pc-windows-gnu > native/validation/windows-test-build.txt 2>&1
 mkdir -p "$output/tests"
 for test in fusion_ui classic_motion_model classic_motion_platform core app_restore reading_pages input_platform gallery gallery_model chart chart_model affection affection_model audio_model audio_restore stage_presentation transition_masks transition_scroll phase_cards nvl_compositing eclipse_title story_overlay startup save_recovery asset_diagnostics audio_missing touch_rollback audio_resolver music_session audio_settings handheld_polish ui_polish_model; do
  binary=$(find "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/deps" -maxdepth 1 -name "$test-*.exe" -type f | head -1)
  test -n "$binary"
  cp "$binary" "$output/tests/$test.exe"
 done
fi

cat > "$output/Play-BlueGlass-Native.cmd" <<'CMD'
@echo off
cd /d "%~dp0"
set "BG_DATA=..\..\native\local-data"
if exist "..\psvita\player-build\Tsukihime-classic\Tsukihime-classic.pak" set "BG_DATA=..\psvita\player-build\Tsukihime-classic"
"blueglass-native.exe" "%BG_DATA%" "..\..\native\player-data"
if errorlevel 1 pause
CMD
