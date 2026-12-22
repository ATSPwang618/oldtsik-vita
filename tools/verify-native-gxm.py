#!/usr/bin/env python3
"""Inspect a native game or probe ARM ELF; static linkage is not device testing."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

REQUIRED = {'ngxm_draw', 'sceGxmInitialize', 'sceGxmDraw', 'sceGxmShaderPatcherCreate',
            'sceGxmDisplayQueueAddEntry', 'sceDisplaySetFrameBuf', 'sceCtrlPeekBufferPositive',
            'bg_console_emit', 'sceClibPrintf'}
FORBIDDEN = re.compile(r'^(?:SDL_|TTF_|Mix_|IMG_|vita2d_|vgl)')

ASSET_REQUIRED = {"ngfont_raster", "ngcodec_png_decode", "FT_Load_Glyph", "png_image_finish_read", "ngxm_texture_update"}

GAME_REQUIRED = {'main', 'ngsys_open', 'ngsys_sample', 'ngsys_clocks', 'sceTouchPeek',
                 'ngaudio_open', 'ngaudio_write', 'sceAudioOutOpenPort', 'sceAudioOutOutput',
                 'ngvideo_open', 'ngvideo_next', 'ngvideo_release', 'sceAvPlayerGetVideoData',
                 'ngxm_video_capture', '_newlib_heap_size_user'}

def required_symbols(require_assets=False, game=False):
    return REQUIRED | (ASSET_REQUIRED if require_assets or game else set()) | (GAME_REQUIRED if game else set())

def inspect(elf, nm, require_assets=False, game=False):
    data = elf.read_bytes()
    if data[:6] != b'\x7fELF\x01\x01' or int.from_bytes(data[18:20], 'little') != 40:
        raise ValueError('Expected a 32-bit little-endian ARM ELF')
    output = subprocess.run([str(nm), '-a', str(elf)], check=True,
                            capture_output=True, text=True).stdout
    names = {line.split()[-1] for line in output.splitlines() if line.split()}
    forbidden = sorted(name for name in names if FORBIDDEN.match(name))
    if forbidden:
        raise ValueError('Unexpected SDL/GL wrapper symbols: ' + ', '.join(forbidden[:20]))
    required = required_symbols(require_assets, game)
    missing = required - names
    if missing:
        raise ValueError('Native target missing required symbols: ' + ', '.join(sorted(missing)))
    return {'elf': elf.name, 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest(),
            'required_native_symbols': sorted(required), 'forbidden_symbols': forbidden,
            'device_tested': False, 'game_entry_linked': game, 'default_build_not_inferred_from_ELF': True,
            'scope': ('Actual game App entry with native GXM/platform/audio/AvPlayer; static ELF proof only, not device validation' if game else ('Native GXM and read-only PNG/FreeType asset probe' if require_assets else 'Native GXM procedural renderer probe; no player data'))}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path)
    parser.add_argument('--nm', type=Path, required=True)
    parser.add_argument('--report', type=Path)
    parser.add_argument("--require-assets", action="store_true")
    parser.add_argument("--game", action="store_true", help="Require actual platform/audio/AvPlayer/game entry symbols, not a probe")
    args = parser.parse_args()
    report = inspect(args.elf, args.nm, args.require_assets, args.game)
    text = json.dumps(report, indent=2)+'\n'
    if args.report:
        args.report.write_text(text, encoding='utf-8')
    print(text, end='')

if __name__ == '__main__':
    main()
