"""Prepare local-only runtime assets from a user-owned BlueGlassHD copy."""
from pathlib import Path
import hashlib, json, os, shutil, stat, subprocess, tempfile
from PIL import Image
from .title import handheld_title, prepare_eclipse_title
from .transition_masks import write_transition_masks

AUDIO_EXTENSIONS = ('.wav', '.flac', '.ogg', '.mp3')
CUSTOM_FONTS = (
    ('华康金文体W3-0.ttf', 'jinwen-title.ttf'),
    ('华康金文体W3-1.ttf', 'jinwen-title-alt.ttf'),
    ('其他字体/方正金陵 Bold.TTF', 'jinling-bold.ttf'),
    ('其他字体/方正细金陵 GBK.TTF', 'jinling-fine.ttf'),
)


def select_audio_sources(directory):
    """Pick one same-stem file in the original helper's fixed preference order."""
    selected = {}
    for path in sorted(Path(directory).iterdir(), key=lambda item: item.name):
        if not path.is_file() or path.suffix.lower() not in AUDIO_EXTENSIONS:
            continue
        current = selected.get(path.stem)
        if current is None or AUDIO_EXTENSIONS.index(path.suffix.lower()) < AUDIO_EXTENSIONS.index(current.suffix.lower()):
            selected[path.stem] = path
    return [selected[stem] for stem in sorted(selected)]


def file_sha256(path):
    digest = hashlib.sha256()
    with Path(path).open('rb') as file:
        for chunk in iter(lambda: file.read(64 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def redirected_output(path):
    if path.is_symlink() or getattr(path, 'is_junction', lambda: False)():
        return True
    try:
        attributes = getattr(path.lstat(), 'st_file_attributes', 0)
    except FileNotFoundError:
        return False
    return bool(attributes & getattr(stat, 'FILE_ATTRIBUTE_REPARSE_POINT', 0))


def paths_overlap(left, right):
    left, right = Path(left).resolve(), Path(right).resolve()
    return left == right or left.is_relative_to(right) or right.is_relative_to(left)


def validate_paths(game, custom_fonts, target, base_ons=None, hawkwin_ons=None):
    game, custom_fonts, target = map(Path, (game, custom_fonts, target))
    errors = []
    if not game.is_dir():
        errors.append(f'BlueGlassHD game directory does not exist: {game}')
    if not custom_fonts.is_dir():
        errors.append(f'Custom font directory does not exist: {custom_fonts}')
    if (base_ons is None) != (hawkwin_ons is None):
        errors.append('Original and Hawkwin ONS files must be provided together')
    for name, path in (('original ONS', base_ons), ('Hawkwin ONS', hawkwin_ons)):
        if path is not None and not Path(path).is_file():
            errors.append(f'{name} file does not exist: {path}')
    sources = [game, custom_fonts]
    sources.extend(Path(path) for path in (base_ons, hawkwin_ons) if path is not None)
    if any(paths_overlap(target, source) for source in sources):
        errors.append('Output directory must be separate from all source paths (no overlap)')
    if any(redirected_output(path) for path in (target, *target.parents)):
        errors.append('Output directory or an ancestor must not be a symlink/junction/reparse point')
    if game.is_dir():
        required = (
            'script.rpy', 'images/bg', 'images/cg', 'images/tachi', 'images/word',
            'gui/classic/menu.webp', 'gui/classic/title.webp', 'gui/classic/title_eclipse.webp',
            'gui/portraits', 'audio', 'gui/transitions',
            'fonts/notoserif_sc.otf', 'fonts/classic_jinwen.ttf',
            'fonts/lxgw_wenkai.ttf', 'fonts/notosans_med.otf',
        )
        missing = [rel for rel in required if not (game / rel).exists()]
        if missing:
            errors.append('BlueGlassHD source is incomplete; missing: ' + ', '.join(missing))
    if custom_fonts.is_dir():
        missing = [source for source, _ in CUSTOM_FONTS if not (custom_fonts / source).is_file()]
        if missing:
            errors.append('Custom font source is incomplete; missing: ' + ', '.join(missing))
    return errors


def prepare_audio_sources(source, dest, ffmpeg):
    """Use a verified cache and atomic per-file replacement; never modify sources."""
    source, dest = Path(source), Path(dest)
    if any(redirected_output(path) for path in (dest, *dest.parents)):
        raise ValueError('Audio output directory must not be redirected')
    srcroot, dstroot = source.resolve(), dest.resolve()
    if dstroot.is_relative_to(srcroot) or srcroot.is_relative_to(dstroot):
        raise ValueError('Audio source and output directories must be separate')
    plan = []
    for path in select_audio_sources(source):
        output = dest / (path.stem + ('.ogg' if ffmpeg else path.suffix.lower()))
        if redirected_output(output) or (output.exists() and not output.is_file()):
            raise ValueError('Audio output is redirected or not a file: ' + str(output))
        conflicts = [dest / (path.stem + ext) for ext in AUDIO_EXTENSIONS
                     if dest / (path.stem + ext) != output and (dest / (path.stem + ext)).exists()]
        if conflicts:
            raise ValueError('Audio output has conflicting formats; move them explicitly before reimport: '
                             + ', '.join(map(str, conflicts)))
        plan.append((path, output))
    dest.mkdir(parents=True, exist_ok=True)
    ledger = dest / '.sources.json'
    if redirected_output(ledger):
        raise ValueError('Audio import cache must not be redirected')
    previous = {}
    if ledger.exists():
        if ledger.stat().st_size > 2 * 1024 * 1024:
            raise ValueError('Audio import cache too large')
        cached = json.loads(ledger.read_text(encoding='utf-8'))
        if cached.get('version') != 1 or not isinstance(cached.get('entries'), dict):
            raise ValueError('Unsupported audio import cache')
        previous = cached['entries']
    entries, files = {}, []
    for path, output in plan:
        identity = {'source': path.name, 'source_sha256': file_sha256(path),
                    'recipe': 'vorbis-q4-v1' if ffmpeg else 'copy-v1'}
        old = previous.get(output.name, {})
        reusable = (output.is_file() and all(old.get(key) == value for key, value in identity.items())
                    and old.get('output_sha256') == file_sha256(output))
        if not reusable:
            handle = tempfile.NamedTemporaryFile(prefix='.audio-import-', suffix=output.suffix,
                                                 dir=dest, delete=False)
            temporary = Path(handle.name)
            handle.close()
            try:
                if ffmpeg:
                    subprocess.run([ffmpeg, '-v', 'error', '-y', '-i', str(path), '-c:a', 'libvorbis',
                                    '-q:a', '4', str(temporary)], check=True)
                else:
                    shutil.copyfile(path, temporary)
                if not temporary.is_file() or temporary.stat().st_size == 0:
                    raise ValueError('Audio conversion produced empty output: ' + str(path))
                if file_sha256(path) != identity['source_sha256']:
                    raise ValueError('Audio source changed during conversion: ' + str(path))
                os.replace(temporary, output)
            finally:
                if temporary.exists():
                    temporary.unlink()
        entries[output.name] = {**identity, 'output_sha256': file_sha256(output)}
        files.append(output)
    handle = tempfile.NamedTemporaryFile(prefix='.audio-cache-', suffix='.json', dir=dest, delete=False)
    temporary = Path(handle.name)
    handle.close()
    try:
        temporary.write_text(json.dumps({'version': 1, 'entries': entries}, indent=2) + '\n', encoding='utf-8')
        os.replace(temporary, ledger)
    finally:
        if temporary.exists():
            temporary.unlink()
    return files


def manifest_entry(path, target):
    return {'path': path.relative_to(target).as_posix(), 'bytes': path.stat().st_size,
            'sha256': file_sha256(path)}


def prepare_assets(game, custom_fonts, target):
    game, custom_fonts, target = map(Path, (game, custom_fonts, target))
    target.mkdir(parents=True, exist_ok=True)
    files = [write_transition_masks(game, target)]
    for folder in ('bg', 'cg', 'tachi', 'word'):
        dest = target / 'images' / folder
        dest.mkdir(parents=True, exist_ok=True)
        for source in sorted((game / 'images' / folder).glob('*.webp')):
            output = dest / (source.stem + '.png')
            if not output.exists():
                with Image.open(source) as image:
                    image.thumbnail((960, 720))
                    image.save(output, optimize=True)
            files.append(output)
    (target / 'gui').mkdir(exist_ok=True)
    for source_rel, name in (('gui/classic/menu.webp', 'menu.png'),
                             ('gui/classic/title.webp', 'title.png'),
                             ('gui/classic/title_eclipse.webp', 'eclipse.png')):
        output = target / 'gui' / name
        with Image.open(game / source_rel) as image:
            image.resize((960, 544), Image.Resampling.LANCZOS).save(output)
        files.append(output)
    files.append(handheld_title(game, target))
    files.extend(prepare_eclipse_title(game, target))
    portraits = target / 'gui/portraits'
    portraits.mkdir(parents=True, exist_ok=True)
    for source in sorted((game / 'gui/portraits').glob('*.png')):
        output = portraits / source.name
        shutil.copy2(source, output)
        files.append(output)
    (target / 'fonts').mkdir(exist_ok=True)
    for source_rel, name in (('fonts/notoserif_sc.otf', 'body.ttf'),
                             ('fonts/classic_jinwen.ttf', 'heading.ttf'),
                             ('fonts/lxgw_wenkai.ttf', 'kai.ttf'),
                             ('fonts/notosans_med.otf', 'sans.ttf')):
        output = target / 'fonts' / name
        if name == 'heading.ttf':
            from fontTools.ttLib import TTFont
            import logging
            logging.getLogger('fontTools.ttLib.tables._c_m_a_p').setLevel(logging.ERROR)
            with TTFont(game / source_rel) as font:
                for table in font['cmap'].tables:
                    if table.isUnicode():
                        table.cmap = {cp: glyph for cp, glyph in table.cmap.items()
                                      if glyph in font['glyf'] and (font['glyf'][glyph].numberOfContours != 0 or cp == 32)}
                font.save(output)
        else:
            shutil.copy2(game / source_rel, output)
        files.append(output)
    from fontTools.ttLib import TTFont
    for source_rel, name in CUSTOM_FONTS:
        output = target / 'fonts' / name
        if name.startswith('jinwen'):
            with TTFont(custom_fonts / source_rel) as font:
                for table in font['cmap'].tables:
                    if table.isUnicode():
                        table.cmap = {cp: glyph for cp, glyph in table.cmap.items()
                                      if chr(cp).isspace() or (glyph in font['glyf']
                                      and font['glyf'][glyph].numberOfContours != 0)}
                font.save(output)
        else:
            shutil.copy2(custom_fonts / source_rel, output)
        files.append(output)
    files.extend(prepare_audio_sources(game / 'audio', target / 'audio', shutil.which('ffmpeg')))
    files.append(target / 'audio/.sources.json')
    manifest = [manifest_entry(path, target) for path in files]
    (target / 'assets.json').write_text(
        json.dumps({'version': 1, 'local_only': True, 'files': manifest}, indent=2) + '\n', encoding='utf-8')
    return files
