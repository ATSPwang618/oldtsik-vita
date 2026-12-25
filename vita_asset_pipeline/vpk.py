"""Package the Vita executable and project presentation; public builds never bundle player fonts or data."""
import argparse
import hashlib
import json
import shutil
import struct
from tempfile import TemporaryDirectory
from pathlib import Path
import tomllib
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

PROJECT = Path(__file__).resolve().parents[1]
ENGINE_VERSION = '0.1.0'
VITA_APP_VERSION = b'01.01'  # Vita SFO uses two digits for both version components.
FILENAME = 'blueglass-native.vpk'
LOCAL_FILENAME = 'blueglass-native-local-fonts.vpk'
TITLE_ID = 'BGHD00001'
ENGINE = frozenset(('eboot.bin', 'sce_sys/param.sfo'))
LIVEAREA = {
    'icon0.png': 'sce_sys/icon0.png',
    'bg.png': 'sce_sys/livearea/contents/bg.png',
    'startup.png': 'sce_sys/livearea/contents/startup.png',
    'template.xml': 'sce_sys/livearea/contents/template.xml',
}
TITLE_VIDEOS = {'普通标题.mp4': 'thanks/title-normal.mp4', '月蚀场景.mp4': 'thanks/title-eclipse.mp4'}
STARTUP_LOGOS = tuple(f'logo-{i}.png' for i in range(1, 5))
PROJECT_ART = ('pic0.png', 'manual/001.png', 'manual/002.png')
PRIVATE_FONTS = ('jinwen-title.ttf', 'jinwen-title-alt.ttf', 'jinling-bold.ttf', 'jinling-fine.ttf')

# The legacy engine-only manifest remains usable with the four-input data schema.
BARE_ENGINE_NAMES = ENGINE.union(LIVEAREA.values())
PRESENTATION_NAMES = ({f'sce_sys/{name}' for name in PROJECT_ART}
                      | {f'thanks/{name}' for name in STARTUP_LOGOS} | set(TITLE_VIDEOS.values()))
# Exact repository-owned notices, never glob arbitrary user content into a VPK.
LICENSE_FILES = {name: PROJECT/source for name,source in
                 json.loads(Path(__file__).with_name('engine_notices.json').read_text(encoding='utf-8')).items()}
LEGACY_PORTABLE_NAMES = BARE_ENGINE_NAMES | PRESENTATION_NAMES
LEGACY_LOCAL_NAMES = LEGACY_PORTABLE_NAMES | {f'fonts/{name}' for name in PRIVATE_FONTS}
PORTABLE_NAMES = LEGACY_PORTABLE_NAMES | set(LICENSE_FILES)
LOCAL_NAMES = PORTABLE_NAMES | {f'fonts/{name}' for name in PRIVATE_FONTS}


def sha256(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def check_entries(archive, expected):
    names = archive.namelist()
    if len(names) != len(expected) or set(names) != expected:
        raise ValueError(f'Unexpected VPK entries: {names!r}')
    if invalid := archive.testzip():
        raise ValueError(f'Failed VPK CRC: {invalid}')


def engine_manifest(path):
    if path.name == LOCAL_FILENAME:
        expected = LOCAL_NAMES
        variant = 'local-fonts'
    elif path.name == FILENAME:
        expected = PORTABLE_NAMES
        variant = 'portable-engine'
    else:
        raise ValueError(f'Unknown VPK filename: {path.name}')
    with ZipFile(path) as archive:
        names=set(archive.namelist())
        # Existing issued engines remain valid with the unchanged four-input PAK
        # protocol. Newly built engines always carry notices below.
        if path.name == FILENAME and names in (BARE_ENGINE_NAMES,LEGACY_PORTABLE_NAMES):
            expected = names
        elif path.name == LOCAL_FILENAME and names == LEGACY_LOCAL_NAMES:
            expected = LEGACY_LOCAL_NAMES
        check_entries(archive, expected)
    return dict(file=path.name, bytes=path.stat().st_size, sha256=sha256(path),
                title_id=TITLE_ID, engine_version=ENGINE_VERSION, data_schema=1,
                variant=variant, device_tested=False)


def validate_engine(path):
    manifest = json.loads(path.with_suffix('.json').read_text(encoding='utf-8'))
    actual = engine_manifest(path)
    for key, value in actual.items():
        if key != 'device_tested' and manifest.get(key) != value:
            raise ValueError(f'Engine manifest mismatch ({key}, file size/hash or version): {path}')
    if "data_container" in manifest:
        if manifest["data_container"] != "TSIPAK01":
            raise ValueError(f"Unsupported engine data container: {path}")
        actual["data_container"] = manifest["data_container"]
    return actual


def set_vita_app_version(sfo):
    """Update the system-visible version without changing other SFO fields."""
    if len(sfo) < 20 or sfo[:4] != b'\0PSF':
        raise ValueError('Invalid Vita param.sfo header')
    keys, values, count = struct.unpack_from('<III', sfo, 8)
    if not 20 + 16 * count <= keys <= values <= len(sfo):
        raise ValueError('Invalid Vita param.sfo tables')
    for i in range(count):
        key, kind, length, capacity, offset = struct.unpack_from('<HHIII', sfo, 20 + 16 * i)
        key_start = keys + key
        key_end = sfo.find(b'\0', key_start, values)
        if key_end < 0:
            raise ValueError('Invalid Vita param.sfo key')
        if sfo[key_start:key_end] != b'APP_VER':
            continue
        start = values + offset
        version = VITA_APP_VERSION + b'\0'
        if kind != 0x0204 or length != len(version) or capacity < length or start + capacity > len(sfo):
            raise ValueError('Invalid Vita param.sfo APP_VER field')
        return sfo[:start] + version + sfo[start + length:]
    raise ValueError('Vita param.sfo is missing APP_VER')


def write_vpk(base, dest, livearea, fonts=None, logos=None, videos=None):
    if logos is None or videos is None:
        raise ValueError('Project startup logos and title videos are required.')
    if dest.name not in (FILENAME, LOCAL_FILENAME) or (fonts is not None) != (dest.name == LOCAL_FILENAME):
        raise ValueError('Only the local-fonts VPK may contain fonts.')
    with ZipFile(base) as source:
        check_entries(source, ENGINE)
        entries = {name: source.read(name) for name in sorted(ENGINE)}
    entries['sce_sys/param.sfo'] = set_vita_app_version(entries['sce_sys/param.sfo'])
    entries.update({name: (livearea / rel).read_bytes() for rel, name in LIVEAREA.items()})
    entries.update({f'sce_sys/{name}': (livearea / name).read_bytes() for name in PROJECT_ART})
    entries.update({f'thanks/{name}': (logos / name).read_bytes() for name in STARTUP_LOGOS})
    entries.update({name: (videos / rel).read_bytes() for rel, name in TITLE_VIDEOS.items()})
    entries.update({name: path.read_bytes() for name,path in LICENSE_FILES.items()})
    if fonts is not None:
        entries.update({f'fonts/{name}': (fonts / name).read_bytes() for name in PRIVATE_FONTS})
    dest.parent.mkdir(parents=True, exist_ok=True)
    temporary = dest.with_suffix('.vpk.tmp')
    with ZipFile(temporary, 'w') as output:
        for name, data in sorted(entries.items()):
            output.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED)
    with ZipFile(temporary) as z:
        check_entries(z, set(entries))
    temporary.replace(dest)


def write_manifest(path):
    manifest = path.with_suffix('.json')
    pending = manifest.with_suffix('.json.tmp')
    manifest_data = engine_manifest(path)
    manifest_data['data_container'] = 'TSIPAK01'
    manifest_data['backend'] = 'native-gxm'
    manifest_data['validation_scope'] = 'Local build, static ELF, automated host and package checks; not Vita hardware acceptance.'
    manifest_data['device_acceptance_pending'] = ['visuals/fonts/colors', 'physical input/touch', 'video playback/loops', 'audio listening/latency', 'save/load on device', 'suspend/resume', 'performance/memory/long session']
    pending.write_text(json.dumps(manifest_data, indent=2) + '\n', encoding='utf-8')
    pending.replace(manifest)


def mirror_local_vpk(source, directory):
    target = directory / source.name
    if target.resolve() == source.resolve():
        return target
    directory.mkdir(parents=True, exist_ok=True)
    expected = validate_engine(source)
    with TemporaryDirectory(prefix='.vpk-sync-', dir=directory) as tmp:
        staged = Path(tmp) / target.name
        shutil.copyfile(source, staged)
        shutil.copyfile(source.with_suffix('.json'), staged.with_suffix('.json'))
        if validate_engine(staged) != expected:
            raise ValueError('Local VPK changed while syncing release')
        staged.replace(target)
        staged.with_suffix('.json').replace(target.with_suffix('.json'))
    return target


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--private-fonts', type=Path)
    parser.add_argument('--project-art', type=Path, default=PROJECT / 'native/platform/livearea')
    parser.add_argument('--startup-logos', type=Path, default=PROJECT / 'native/thanks', help='Directory containing project logo-1.png to logo-4.png')
    parser.add_argument('--title-videos', type=Path, default=PROJECT / 'native/thanks', help='Project silent H.264 title clips: 普通标题.mp4 and 月蚀场景.mp4')
    parser.add_argument('--sync-release', type=Path, help='Mirror the same private VPK and manifest into an additional local directory')
    args = parser.parse_args()
    with (PROJECT / 'native/Cargo.toml').open('rb') as source:
        if tomllib.load(source)['package']['version'] != ENGINE_VERSION:
            parser.error('Update the pipeline engine version before packaging this release.')
    expected = LOCAL_FILENAME if args.private_fonts else FILENAME
    if args.output.name != expected:
        parser.error(f'This VPK must use {expected}.')
    if args.sync_release and not args.private_fonts:
        parser.error('--sync-release is only for the local-fonts VPK.')
    write_vpk(args.base, args.output, args.project_art, args.private_fonts, args.startup_logos, args.title_videos)
    write_manifest(args.output)
    if args.sync_release:
        target = mirror_local_vpk(args.output, args.sync_release)
        print(f'Synced the same local VPK to {target} (not uploaded)')
    print(f'Built {args.output} (not deployed)')


if __name__ == '__main__':
    main()
