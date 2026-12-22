#!/bin/sh
# Synthetic waveform only; original game data and user saves never opened.
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export CARGO_TARGET_DIR="${BG_NATIVE_GXM_HOST_TARGET:-${XDG_CACHE_HOME:-$HOME/.cache}/oldtsik-native-gxm-host}"
fixture=$(mktemp -d /tmp/oldtsik-native-audio.XXXXXX)
trap 'rm -rf -- "$fixture"' EXIT HUP INT TERM
mkdir -p "$fixture/loose/audio" "$fixture/packed"
ffmpeg -v error -f lavfi -i 'sine=frequency=440:sample_rate=48000:duration=0.25' -ac 2 "$fixture/loose/audio/tone.wav"
for ext in flac ogg mp3; do
    ffmpeg -v error -i "$fixture/loose/audio/tone.wav" "$fixture/loose/audio/tone.$ext"
done
ffmpeg -v error -f lavfi -i 'sine=frequency=730:sample_rate=48000:duration=2' -ac 2 "$fixture/loose/audio/long.mp3"
python3 - "$fixture" <<'PY'
from pathlib import Path
import hashlib,sys
from vita_asset_pipeline.pak import write_pack
root=Path(sys.argv[1]);data=root/'loose'
files=[{'path':p.relative_to(data).as_posix(),'bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest()} for p in data.rglob('*') if p.is_file()]
write_pack(data,files,root/'packed'/'Tsukihime-classic.pak')
PY
cargo test --manifest-path native/Cargo.toml --locked --no-default-features \
    --features native-audio --test native_audio --test native_audio_output
BG_NATIVE_AUDIO_FIXTURE="$fixture/packed" cargo test --manifest-path native/Cargo.toml \
    --locked --no-default-features --features native-audio --test native_audio \
    all_four_real_codecs -- --ignored --nocapture
BG_NATIVE_AUDIO_FIXTURE="$fixture/packed" cargo test --manifest-path native/Cargo.toml \
    --locked --no-default-features --features native-audio --test native_audio \
    long_mp3 -- --ignored --nocapture
binary=$(mktemp /tmp/oldtsik-native-audio-port.XXXXXX)
trap 'rm -rf -- "$fixture"; rm -f -- "$binary"' EXIT HUP INT TERM
cc -std=c11 -g -O1 -Wall -Wextra -Werror -fsanitize=address,undefined \
    -idirafter "${VITASDK:-/opt/vitasdk}/arm-vita-eabi/include" \
    tests/native_audio_output_mock.c -o "$binary"
"$binary"
