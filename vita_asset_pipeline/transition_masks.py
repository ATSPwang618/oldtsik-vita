"""Extract separable transition masks from the user's local BlueGlassHD copy."""
from pathlib import Path

from PIL import Image

MASK_PATH = Path('gui/transitions/bands-v1.bin')
MAGIC = b'BGMSK01\0'
# Keep order aligned with native/src/transition.rs.
MASK_NAMES = tuple(f'{family}_{axis}' for family in ('shutter', 'curtain')
                   for axis in ('h_16x9', 'h_4x3', 'v'))


def write_transition_masks(game, target):
    profiles = []
    for name in MASK_NAMES:
        source = game / 'gui/transitions' / f'{name}.png'
        vertical = name.endswith('_v')
        with Image.open(source) as fixture:
            rgba = fixture.convert('RGBA')
            if rgba.size != (1920, 1080) or rgba.getchannel('A').getextrema() != (255, 255):
                raise ValueError(f'Mask must be opaque at 1920x1080: {source}')
            red = rgba.getchannel('R').tobytes()
        profile = red[::1920] if vertical else red[:1920]
        reconstructed = (b''.join(bytes([value]) * 1920 for value in profile)
                         if vertical else profile * 1080)
        if reconstructed != red:
            raise ValueError(f'Mask is not separable on its specified axis: {source}')
        profiles.append(profile)
    out = target / MASK_PATH
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(MAGIC + b''.join(profiles))
    return out
