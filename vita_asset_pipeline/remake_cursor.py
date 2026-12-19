#!/usr/bin/env python3
"""Extract the two NVL cursors from a user-owned TSUKIHIME-RE Vita data pack."""
import argparse
import hashlib
from io import BytesIO
from pathlib import Path
import struct

from PIL import Image

# Bound to the two exact KIMG members of DISP_PARTS_JA in the supported 540p pack.
MEMBERS = (
    (524557, "dae8e3a40b8fae7ffa518d955982f2c7f8969d597bdd412edae27edcdf737dd5"),
    (557440, "939be370cb60b5cb83d9cb65483e47e4baa3e61c068f3fc30e85c4bbc92a429b"),
)
SECTOR, MEMBER_SIZE = 2390, 32864
CELL_W, CELL_H, COLS, ROWS = 14, 13, 15, 7


def decode(member):
    # Power-of-two storage is 2048x16, with BC3 blocks in Vita Morton order.
    width, height = 2048, 16
    linear = bytearray(32768)
    payload = member[96:]
    for y in range(height // 4):
        for x in range(width // 4):
            u = x % 4
            j = x // 4 * 16 + ((u & 2) << 2) + ((u & 1) << 1) + ((y & 2) << 1) + (y & 1)
            i = y * (width // 4) + x
            linear[i * 16:(i + 1) * 16] = payload[j * 16:(j + 1) * 16]
    header = struct.pack('<7I', 124, 0x81007, height, width, len(linear), 0, 1)
    header += bytes(44) + struct.pack('<II4s5I', 32, 4, b'DXT5', 0, 0, 0, 0, 0)
    header += struct.pack('<5I', 0x1000, 0, 0, 0, 0)
    with Image.open(BytesIO(b'DDS ' + header + linear)) as image:
        return image.convert('RGBA').crop((0, 0, 1432, CELL_H))


def extract_atlas(src):
    atlas = Image.new('RGBA', (COLS * CELL_W, ROWS * CELL_H * len(MEMBERS)))
    with (src / 'assets/w_allui.mrg').open('rb') as stream:
        stream.seek(SECTOR * 2048)
        if stream.read(4) != b'KATL':
            raise ValueError('Unsupported w_allui.mrg: expected the prepared 540p atlas')
        for kind, (offset, digest) in enumerate(MEMBERS):
            stream.seek(SECTOR * 2048 + offset)
            member = stream.read(MEMBER_SIZE)
            if hashlib.sha256(member).hexdigest() != digest:
                raise ValueError('Cursor signature mismatch; no output was written')
            strip = decode(member)
            for index in range(105):
                frame = min(index, 103) if kind == 1 else index
                left, right = round(frame * 1432 / 105), round((frame + 1) * 1432 / 105)
                image = strip.crop((left, 0, right, CELL_H))
                if image.width != CELL_W:
                    image = image.resize((CELL_W, CELL_H), Image.Resampling.BILINEAR)
                atlas.paste(image, (index % COLS * CELL_W, (kind * ROWS + index // COLS) * CELL_H))
    return atlas


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('remake', type=Path, help='TSUKIHIME-RE root (containing assets)')
    parser.add_argument('data', type=Path, help='Prepared BlueGlass Native data directory')
    args = parser.parse_args()
    src, data = args.remake.resolve(), args.data.resolve()
    if data.is_relative_to(src) or src.is_relative_to(data) or not (data / 'story.json').is_file():
        parser.error('Provide a separate, prepared BlueGlass Native data directory.')
    try:
        atlas = extract_atlas(src)
    except (OSError, ValueError) as exc:
        parser.exit(1, f'{exc}\n')
    out = data / 'gui' / 'remake-wait-cursor.png'
    if out.resolve().is_relative_to(src) or not out.resolve().is_relative_to(data):
        parser.error('Cursor output must remain inside the BlueGlass Native data directory.')
    if out.is_file():
        with Image.open(out) as existing:
            if existing.mode == atlas.mode and existing.size == atlas.size and existing.tobytes() == atlas.tobytes():
                print(f'Already imported: {out}')
                return
        parser.exit(1, f'Refusing to replace existing file: {out}\n')
    with out.open('xb') as stream:
        atlas.save(stream, format='PNG')
    print(f'Imported local-only cursor: {out}')


if __name__ == '__main__':
    main()
