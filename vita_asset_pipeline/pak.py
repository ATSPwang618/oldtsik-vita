"""Write TSIPAK01: a bounded index followed by byte-exact, uncompressed assets."""
import hashlib
import os
from pathlib import Path
import struct

NAME = 'Tsukihime-classic.pak'
MAGIC = b'TSIPAK01'
MAX_FILES = 8192
MAX_INDEX = 4 * 1024 * 1024
MAX_SIZE = 2 * 1024**3 - 1


def pack_name(name):
    raw = name.encode('utf-8')
    if (not 0 < len(raw) <= 512 or any(c in name for c in '\\:')
            or any(ord(c) < 32 or 127 <= ord(c) <= 159 for c in name)
            or any(p in ('', '.', '..') for p in name.split('/'))
            or name.split('/')[0].lower() in ('saves', NAME.lower())):
        raise ValueError(f'Invalid pack entry: {name!r}')
    return raw


def _index(files):
    names = [(pack_name(row['path']), row) for row in files]
    names.sort(key=lambda pair: pair[0])
    if not 0 < len(names) <= MAX_FILES:
        raise ValueError('Invalid pack entry count')
    size = sum(18 + len(name) for name, _ in names)
    if size > MAX_INDEX:
        raise ValueError('Pack index too large')
    offset = 16 + size
    seen = set()
    index = bytearray(struct.pack('<8sII', MAGIC, len(names), size))
    for name, row in names:
        key = name.lower()
        length = row['bytes']
        if key in seen or not 0 < length <= MAX_SIZE - offset:
            raise ValueError(f'Invalid pack entry size or duplicate: {name!r}')
        seen.add(key)
        index.extend(struct.pack('<QQH', offset, length, len(name)))
        index.extend(name)
        offset += length
    return names, index


def verify_pack(path, files):
    """Read back the staged index and every payload before publishing the directory."""
    names, index = _index(files)
    with Path(path).open('rb') as src:
        if src.read(len(index)) != index:
            raise ValueError('PAK index does not match the resource manifest')
        whole = hashlib.sha256(index)
        for _, row in names:
            remaining = row['bytes']
            digest = hashlib.sha256()
            while remaining:
                block = src.read(min(remaining, 256 * 1024))
                if not block:
                    raise ValueError(f'Truncated PAK entry: {row["path"]}')
                remaining -= len(block)
                digest.update(block)
                whole.update(block)
            if digest.hexdigest() != row['sha256']:
                raise ValueError(f'PAK checksum mismatch: {row["path"]}')
        if src.read(1):
            raise ValueError('Unexpected trailing PAK data')
    return whole.hexdigest()


def write_pack(data, files, output):
    data, output = Path(data).resolve(), Path(output)
    if output.resolve().is_relative_to(data):
        raise ValueError('Pack output must be outside the input tree')
    names, index = _index(files)
    # Caller publishes its staging directory only after all validation succeeds.
    with output.open('xb') as dst:
        try:
            dst.write(index)
            for _, row in names:
                original = data / row['path']
                if original.resolve() != original or not original.is_file():
                    raise ValueError(f'Invalid source file: {original}')
                digest = hashlib.sha256()
                remaining = row['bytes']
                with original.open('rb') as src:
                    while remaining:
                        block = src.read(min(remaining, 256 * 1024))
                        if not block:
                            raise ValueError(f'Source shrank: {original}')
                        remaining -= len(block)
                        digest.update(block)
                        dst.write(block)
                    if src.read(1) or digest.hexdigest() != row['sha256']:
                        raise ValueError(f'Source changed: {original}')
        except BaseException:
            dst.close()
            output.unlink()
            raise
