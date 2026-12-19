#!/usr/bin/env python3
"""Build-local source of the SDL GXM driver, pinned and hash-verified.
Only this driver object is replaced; the installed SDL archive is not modified.
"""
import hashlib
import os
import re
from pathlib import Path
import tarfile
from urllib.request import urlopen

VERSION = '2.32.8'
SHA256 = '0ca83e9c9b31e18288c7ec811108e58bac1f1bb5ec6577ad386830eac51c787e'
PROJECT = Path(__file__).resolve().parents[1]


def prepare():
    sdk = Path(os.environ.get('VITASDK', '/opt/vitasdk'))
    header = (sdk / 'arm-vita-eabi/include/SDL2/SDL_version.h').read_text()
    installed = '.'.join(re.search(r'#define SDL_' + part + r'\s+(\d+)', header)[1]
                         for part in ('MAJOR_VERSION', 'MINOR_VERSION', 'PATCHLEVEL'))
    if installed != VERSION:
        raise ValueError(f'GXM bridge requires SDL {VERSION}, SDK has {installed}; review ABI before updating')
    archive = PROJECT / f'native/vendor-cache/SDL2-{VERSION}.tar.gz'
    if not archive.is_file():
        archive.parent.mkdir(parents=True, exist_ok=True)
        url = f'https://github.com/libsdl-org/SDL/releases/download/release-{VERSION}/SDL2-{VERSION}.tar.gz'
        pending = archive.with_suffix('.tmp')
        with urlopen(url, timeout=120) as source:
            pending.write_bytes(source.read())
        if hashlib.sha256(pending.read_bytes()).hexdigest() != SHA256:
            raise ValueError('Unexpected SDL source hash')
        pending.replace(archive)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != SHA256:
        raise ValueError('Unexpected SDL source hash')
    cache = Path(os.environ.get('BG_GXM_SOURCE_CACHE', Path.home() / '.cache/blueglass-sdl-gxm'))
    cache.mkdir(parents=True, exist_ok=True)
    # Re-extract verified contents so altered cache files cannot change the ABI.
    with tarfile.open(archive) as source:
        members = []
        for entry in source.getmembers():
            if entry.name.startswith('/') or '..' in Path(entry.name).parts:
                raise ValueError('Unsafe SDL archive entry')
            # Upstream has Android project symlinks; this driver needs only
            # regular files. Do not create or follow any archive links.
            if entry.isfile() or entry.isdir():
                target = cache / entry.name
                if not target.resolve().is_relative_to(cache.resolve()):
                    raise ValueError('Unsafe existing SDL cache path')
                members.append(entry)
        source.extractall(cache, members=members)
    root = cache / f'SDL2-{VERSION}'
    driver = root / 'src/render/vitagxm/SDL_render_vita_gxm.c'
    text = driver.read_text()
    marker = '#endif /* SDL_VIDEO_RENDER_VITA_GXM */'
    if text.count(marker) != 1:
        raise ValueError('Unexpected SDL GXM driver structure')
    generated = driver.with_name('SDL_render_vita_gxm_bg.c')
    generated.write_text("/* Altered for BlueGlass: optional title_gxm.inc appended. */\n" + text.replace(marker, '#include "title_gxm.inc"\n' + marker))
    return root


if __name__ == '__main__':
    print(prepare())
