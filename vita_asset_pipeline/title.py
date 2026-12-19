"""Prepare original local title art for the existing handheld composition."""
from PIL import Image


def handheld_title(game, target, eclipse=False):
    in_name = 'title_eclipse.webp' if eclipse else 'title.webp'
    out_name = 'title-handheld-eclipse.png' if eclipse else 'title-handheld.png'
    with Image.open(target / 'gui/menu.png') as image:
        base = image.convert('RGB')
    with Image.open(game / 'gui/classic' / in_name) as image:
        header = image.convert('RGB').crop((360, 0, 1560, 804))
    header.thumbnail((356, 238), Image.Resampling.LANCZOS)
    width, height = header.size
    mask = Image.new('L', header.size)
    mask.putdata([int(255 * min(1., x / 22, (width - 1 - x) / 22, (height - 1 - y) / 25))
                  for y in range(height) for x in range(width)])
    base.paste(header, ((960 - width) // 2, 0), mask)
    out = target / 'gui' / out_name
    base.save(out)
    return out


def prepare_eclipse_title(game, target):
    frame = handheld_title(game, target, eclipse=True)
    corona = target / 'gui/title-handheld-corona.png'
    with Image.open(game / 'gui/title_eclipse_corona.png') as source:
        source.convert('RGBA').resize((286, 286), Image.Resampling.LANCZOS).save(corona, optimize=True)
    return [frame, corona]
