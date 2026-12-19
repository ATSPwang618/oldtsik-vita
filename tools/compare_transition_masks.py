"""Read-only oracle for the local BlueGlassHD 2.2.1 directional mask data.

This compares source bytes/selection and an independently evaluated set of linear
samples. It does not launch either game engine or capture reference GPU output.
"""
from hashlib import sha256
from pathlib import Path
import json
import math
import re

from PIL import Image

ROOT = Path(__file__).resolve().parents[1] / 'native'
GAME = ROOT.parent / 'old-game/BlueGlassHD-2.2.1-win/game'
ASSET = ROOT / 'local-data/gui/transitions/bands-v1.bin'
SOURCE = ('shutter_h_16x9', 'shutter_h_4x3', 'shutter_v',
          'curtain_h_16x9', 'curtain_h_4x3', 'curtain_v')


def main():
    pack = ASSET.read_bytes()
    if len(pack) != 9848 or pack[:8] != b'BGMSK01\0':
        raise ValueError(f'Bad local profile bundle: {ASSET}')
    profile = {}
    provenance = {}
    offset = 8
    for name in SOURCE:
        source = GAME / 'gui/transitions' / f'{name}.png'
        with Image.open(source) as image:
            red = image.convert('RGB').getchannel('R')
        vertical = name.endswith('_v')
        n = 1080 if vertical else 1920
        data = pack[offset:offset+n]
        ref = red.transpose(Image.Transpose.TRANSPOSE) if vertical else red
        # Every row of the axis-normalized mask must match, not only the first.
        if data * ref.height != ref.tobytes():
            raise ValueError(f'Profile does not reconstruct {source.name}')
        provenance[name] = {'profile_bytes': n, 'png_sha256': sha256(source.read_bytes()).hexdigest()}
        profile[name] = data
        offset += n

    tests = (ROOT / 'tests/transition_masks.rs').read_text(encoding='utf-8')
    pattern = r'\((\d), "([lrtb])((?:shutter|cartain))_(fst|mid|slw)", (\d+), (\d+), ([\d.]+), (\d+)(?:u8)?\),'
    cases = []
    for aspect, direction, family, speed, x, y, p, expected in re.findall(pattern, tests):
        aspect, x, y, p, expected = int(aspect), int(x), int(y), float(p), int(expected)
        four = aspect != 2
        horizontal = direction in 'lr'
        reverse = direction in 'rb'
        family = family.replace('cartain', 'curtain')
        duration = dict(zip(('fst', 'mid', 'slw'), {'shutter': (0.35, 0.65, 1.20), 'curtain': (0.40, 0.75, 1.35)}[family]))[speed]
        pillar = four and not (120 <= x < 840 and 2 <= y < 542)
        if pillar:
            fraction = min(1, p * duration / min(duration, 0.35))
        else:
            data = profile[f'{family}_' + ('h_4x3' if four else 'h_16x9' )] if horizontal else profile[family+'_v']
            # In pixel-center space a 2:1 reduction averages adjacent entries.
            coord = x if horizontal else (y - 2 if four else y)
            ratio = 2 if horizontal or four else 1080 / 544
            i = min(len(data) - 1, max(0, (coord + 0.5) * ratio - 0.5))
            left, right = math.floor(i), math.ceil(i)
            red = (data[left] * (1 - (i - left)) + data[right] * (i - left)) / 255
            shade = (1 - red) if reverse else red
            # ImageDissolve sets offset=-1+progress*(1+ramp/256)
            # and multiplier=256/ramp on the (possibly inverted) red plane.
            fraction = max(0, min(1, (shade - 1 + p * (1 + 8/256)) * (256/8)))
        modeled = math.floor(255 * fraction + 0.5)
        if modeled != expected:
            raise AssertionError((aspect, direction, family, speed, x, y, p, modeled, expected))
        cases.append({'aspect': aspect, 'transition': f'{direction}{family}_{speed}', 'pixel': [x,y], 'progress': p, 'gray': modeled})
    if len(cases) != 21:
        raise AssertionError(f'Expected 21 samples, found {len(cases)}')
    print(json.dumps({'scope': 'Read-only source PNG and mathematical oracle, not RenPy renderer capture.',
                      'profile_sha256': sha256(pack).hexdigest(), 'profile_bytes': len(pack),
                      'source_masks': provenance, 'samples': cases}, indent=2))


if __name__ == '__main__':
    main()
