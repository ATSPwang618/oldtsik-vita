"""Bake the four supplied backdrops for both renderers. No player PAK input."""
from pathlib import Path
from PIL import Image


def main():
    root = Path(__file__).resolve().parents[1] / 'native'
    for name in ('bg-1', 'bg-2', 'bg-3', 'bg-light'):
        with Image.open(root / 'thanks/ui-bg' / (name + '.png')) as source:
            if source.size != (960, 544):
                raise ValueError(f'Unexpected artwork dimensions: {name}')
            # Half-size soft artwork; menus, glyphs and icons stay at native resolution.
            sky = source.convert('RGB').resize((480, 272), Image.Resampling.LANCZOS)
        # A deeper blue at the header keeps the white tabs legible even in daylight.
        light = name == 'bg-light'
        veil = Image.new('L', (1, sky.height))
        for y in range(sky.height):
            top = 1 - min(1, y / 168)
            veil.putpixel((0, y), round((60 if light else 40) + (142 if light else 25) * top**1.5))
        sky.paste((7, 22, 52), (0, 0, *sky.size), veil.resize(sky.size))
        sky.save(root / 'platform/ui' / (name + '.png'), optimize=True)


if __name__ == '__main__':
    main()
