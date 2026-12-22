"""Generate original procedural LiveArea art without original assets or fonts."""
import argparse
from pathlib import Path
from PIL import Image, ImageDraw


def art(size):
    image = Image.new('RGB', size)
    draw = ImageDraw.Draw(image)
    for y in range(size[1]):
        t = y / max(1, size[1] - 1)
        draw.line((0, y, size[0], y), fill=(6 + int(t * 10), 22 + int(t * 42), 76 + int(t * 68)))
    r = int(min(size) * .30)
    cx, cy = int(size[0] * .5), int(size[1] * .42)
    draw.ellipse((cx-r, cy-r, cx+r, cy+r), fill=(228, 240, 255))
    draw.ellipse((cx-r*.55, cy-r*.9, cx+r*.9, cy+r*.55), fill=(26, 65, 126))
    draw.line((size[0]*.15, size[1]*.76, size[0]*.85, size[1]*.76), fill=(185, 212, 241))
    return image.quantize(colors=256)


def generate(dest):
    dest.mkdir(parents=True, exist_ok=True)
    for name, size in (('icon0.png', (128, 128)), ('bg.png', (840, 500)), ('startup.png', (280, 158))):
        art(size).save(dest / name)
    (dest / 'template.xml').write_text('''<?xml version="1.0" encoding="utf-8"?>
<livearea style="a1" format-ver="01.00" content-rev="1">
 <livearea-background><image>bg.png</image></livearea-background>
 <gate><startup-image>startup.png</startup-image></gate>
</livearea>
''', encoding='utf-8', newline='\n')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    generate(parser.parse_args().output)
