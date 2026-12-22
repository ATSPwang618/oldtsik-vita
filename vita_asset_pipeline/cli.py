"""Build a local Tsukihime-classic delivery from two game directories and the bundled trilingual resources."""
import argparse
from collections import Counter
from contextlib import contextmanager
from dataclasses import dataclass
import json
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import BadZipFile

from .vpk import FILENAME, LOCAL_FILENAME, PROJECT, sha256, validate_engine
from .assets import CUSTOM_FONTS, paths_overlap, prepare_assets, redirected_output, validate_paths
from .hawkwin import make_overlay
from .story import compile_game, stamp_story_id
from .validation import validate
from .pak import NAME as PACK_NAME, verify_pack, write_pack
from .catalogue import load_locale_files

DATA_NAME = 'Tsukihime-classic'
BUNDLE = Path(__file__).resolve().with_name('bundled')
REVIEW_PATH = Path(__file__).with_name('alignment') / 'reviewed.json'


@dataclass(frozen=True)
class Sources:
    blueglass: Path
    ons: Path
    bundle: Path = BUNDLE

    @property
    def fonts(self):
        return self.bundle / 'fonts'

    @property
    def scripts(self):
        return self.bundle / 'scripts'

    @property
    def game(self):
        return self.blueglass / 'game'

    @property
    def patch(self):
        return self.scripts / '中文（Hawkwin 修正版 v0.97）.txt'

    @property
    def script_paths(self):
        return {'zh': self.patch, 'en': self.scripts / '英文.txt', 'ja': self.scripts / '日文.txt'}

    @property
    def original(self):
        return self.ons / '0.txt'


def verify_bundle(sources):
    """Only accept the seven reviewed inputs. Never fall back to a partial pack."""
    expected = json.loads((BUNDLE / 'sha256.json').read_text(encoding='utf-8'))
    files = [*sources.script_paths.values(), *(sources.fonts / name for name, _ in CUSTOM_FONTS)]
    verified = {}
    for path in files:
        name = path.relative_to(sources.bundle).as_posix()
        if not path.is_file():
            raise ValueError(f'Missing bundled resource: {name}; restore the complete pipeline directory')
        digest = sha256(path)
        if expected.get(name) != digest:
            raise ValueError(f'Bundled resource checksum mismatch: {name}')
        verified[name] = digest
    if verified != expected:
        raise ValueError('Unexpected bundled resource manifest')
    return verified


def validate_destination(output, sources, engine_dir):
    protected = (sources.blueglass, sources.ons, sources.bundle, Path(__file__).resolve().parent,
                 PROJECT / 'old-game', PROJECT / 'native/local-data', PROJECT / 'native/player-data',
                 PROJECT / 'release', PROJECT / 'native/platform/livearea')
    if engine_dir is not None:
        protected = (*protected, engine_dir)
    if any(redirected_output(path) for path in (output, *output.parents)):
        raise ValueError(f'Output path must not use a symlink, junction or reparse point: {output}')
    if any(paths_overlap(output, other) for other in protected):
        raise ValueError(f'Output must be separate from engine artifacts, inputs and protected data: {output}')
    if output.exists():
        raise ValueError(f'Output already exists; choose a new directory: {output}')
    return output.resolve()


@contextmanager
def staged_delivery(output):
    output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix='.vita-build-', dir=output.parent) as staging:
        temp = Path(staging).resolve()
        if temp.parent != output.parent.resolve() or redirected_output(temp):
            raise ValueError('Temporary directory is not inside the intended output parent')
        result = temp / 'ready'
        result.mkdir()
        yield result
        if output.exists() or redirected_output(output) or result.resolve() != result or output.resolve() != output:
            raise ValueError(f'Output or temporary path changed during the build: {output}')
        result.rename(output)


def json_write(path, content):
    path.write_text(json.dumps(content, indent=2, ensure_ascii=False) + '\n', encoding='utf-8', newline='\n')


def build_package_manifest(data):
    files = []
    for path in sorted(data.rglob('*')):
        if path.is_file():
            files.append({'path': path.relative_to(data).as_posix(),
                          'bytes': path.stat().st_size, 'sha256': sha256(path)})
    return {'version': 1, 'files': files, 'note': 'Local user data only; do not redistribute.'}


def export_script_files(program, patch, paths, scratch):
    """Resolve both catalogues against the corrected IR, never the unpatched story."""
    from .localization import parse_script
    from .story_alignment import chinese_baseline, export_catalogue

    review = json.loads(REVIEW_PATH.read_text(encoding='utf-8'))
    scripts = {language: parse_script(path.read_bytes(), language) for language, path in paths.items()}
    baseline = chinese_baseline(program, patch)
    scratch.mkdir()
    files = {}
    for language in ('en', 'ja'):
        payload = export_catalogue(baseline, scripts, review, language)
        files[language] = scratch / f'{language}.json'
        json_write(files[language], payload)
    return files


def assemble(sources, engine_dir, output, remake_cursor=None):
    output = validate_destination(output, sources, engine_dir)
    bundled = verify_bundle(sources)
    if remake_cursor and paths_overlap(output, remake_cursor):
        raise ValueError("Output must be separate from the optional cursor source")
    errors = validate_paths(sources.game, sources.fonts, output / DATA_NAME, sources.original, sources.patch)
    if errors:
        raise ValueError('\n'.join(errors))
    options = sources.game / 'options.rpy'
    if not options.is_file() or not re.search(r'^\s*define\s+config\.version\s*=\s*[\'"]2\.2\.1[\'"]\s*$',
                                              options.read_text(encoding='utf-8-sig'), re.MULTILINE):
        raise ValueError('Expected BlueGlassHD 2.2.1 (game/options.rpy)')
    if sources.original.resolve() == sources.patch.resolve() or sha256(sources.original) == sha256(sources.patch):
        raise ValueError('The original and Hawkwin 0.txt inputs must be different files with distinct contents')
    for name in ('git', 'ffmpeg'):
        if shutil.which(name) is None:
            raise ValueError(f'Missing {name} on PATH (see the PS Vita setup guide)')
    manifest = None
    if engine_dir is not None:
        engine = engine_dir / LOCAL_FILENAME
        if not engine.exists():
            engine = engine_dir / FILENAME
        manifest = validate_engine(engine)
        if manifest.get('data_container') != 'TSIPAK01':
            raise ValueError('This VPK does not declare PAK support; use the updated VPK and matching JSON')
    with staged_delivery(output) as result:
        # Conversion happens in a sibling scratch tree; only the pack is installed.
        data = result.parent / "loose"
        reports = result / 'reports'
        reports.mkdir()
        program = compile_game(sources.game)
        program['defaults'] = {k: v for k, v in program['defaults'].items() if not isinstance(v, set)}
        stamp_story_id(program)
        data.mkdir()
        story = data / 'story.json'
        story.write_text(json.dumps(program, ensure_ascii=False, separators=(',', ':')), encoding='utf-8')
        json_write(reports / 'compiler-report.json', {
            'version': program['version'], 'source_id': program['source_id'],
            'labels': len(program['labels']), 'ops': len(program['ops']),
            'counts': dict(Counter(row['op']['kind'] for row in program['ops'])),
        })
        patch, overlay = make_overlay(sources.original.resolve(), sources.patch.resolve(), story)
        (data / 'hawkwin-text.json').write_text(
            json.dumps(patch, ensure_ascii=False, separators=(',', ':')) + '\n', encoding='utf-8')
        json_write(reports / 'hawkwin-import-report.json', overlay)
        locale_files = export_script_files(program, patch, sources.script_paths, result.parent / 'catalogues')
        locale_payloads, locale_report = load_locale_files(program, locale_files)
        if set(locale_payloads) != {'en', 'ja'}:
            raise ValueError('Both complete language catalogues are required')
        locale_dir = data / 'locale'
        locale_dir.mkdir()
        for language, raw in locale_payloads.items():
            (locale_dir / f'{language}.json').write_bytes(raw)
        json_write(reports / 'language-catalogues.json', {
            'source_id': program['source_id'], 'catalogues': locale_report,
            'scope': 'Structural completeness and unchanged control-flow checks only; no semantic translation certification.',
        })
        prepare_assets(sources.game, sources.fonts, data)
        closure = validate(data)
        json_write(reports / 'closure-report.json', closure)
        if closure['errors'] or closure['missing_optional_audio']:
            raise ValueError(f'Incomplete Vita data: {closure["errors"] or closure["missing_optional_audio"]}')
        if remake_cursor:
            from .remake_cursor import extract_atlas
            extract_atlas(remake_cursor).save(data / "gui/remake-wait-cursor.png")
        # Runtime inventory includes the compiled story and patch, not the manifest itself.
        package = build_package_manifest(data)
        inventory = [entry for entry in package['files'] if entry['path'] != 'assets.json']
        required = {'story.json', 'hawkwin-text.json', 'locale/en.json', 'locale/ja.json',
                    *(f'fonts/{name}' for _, name in CUSTOM_FONTS)}
        if missing := required - {entry['path'] for entry in inventory}:
            raise ValueError(f'Missing trilingual assets: {sorted(missing)}')
        json_write(data / 'assets.json', {'version': 1, 'local_only': True, 'files': inventory})
        final = build_package_manifest(data)
        if [entry for entry in final['files'] if entry['path'] != 'assets.json'] != inventory:
            raise ValueError('Vita data changed during assembly')
        install = result / DATA_NAME
        install.mkdir()
        pack = install / PACK_NAME
        write_pack(data, final['files'], pack)
        pack_digest = verify_pack(pack, final['files'])
        json_write(result / 'reports/package-manifest.json', final)
        if verify_bundle(sources) != bundled:
            raise ValueError('Bundled resources changed during assembly')
        if engine_dir is not None and validate_engine(engine) != manifest:
            raise ValueError('VPK changed while assembling data')
        json_write(result / 'build-report.json', {
            'profile': 'blueglasshd-2.2.1-hawkwin-v0.97-trilingual-vita',
            'languages': ['zh', 'en', 'ja'],
            'bundled_sha256': bundled,
            'engine': manifest,
            'engine_included': False,
            'data_name': DATA_NAME,
            'container': {'name': PACK_NAME, 'format': 'TSIPAK01',
                          'bytes': pack.stat().st_size, 'sha256': pack_digest, 'verified_entries': len(final['files'])},
            'data_files': len(final['files']),
            'data_bytes': sum(entry['bytes'] for entry in final['files']),
            'data_manifest_sha256': sha256(data / 'assets.json'),
            'sources': {'blueglasshd_version': '2.2.1', 'native_story_source_id': closure['source_id'],
                        'original_ons_sha256': overlay['base_ons_sha256'], 'hawkwin_ons_sha256': overlay['hawkwin_ons_sha256']},
            'hawkwin_counts': overlay['counts'],
            'language_catalogues': locale_report,
            'required_assets': closure['required_assets'],
            'original_remake_cursor': remake_cursor is not None,
            'scope': 'Local static data closure, file hashes and optional external VPK checks; no Vita device validation.',
        })
    return output


def main():
    parser = argparse.ArgumentParser(prog="python -m vita_asset_pipeline", description=__doc__)
    parser.add_argument('--blueglass', required=True, type=Path, help='BlueGlassHD-2.2.1-win directory')
    parser.add_argument('--ons', required=True, type=Path, help='Tsukihime v1.4 source directory containing original 0.txt')
    parser.add_argument('--engine-dir', type=Path,
                        help='optional: trusted engine build/download directory containing the local-fonts or CI VPK and matching JSON manifest (not copied)')
    parser.add_argument('--output', type=Path, default=PROJECT / 'dist/psvita/player-build',
                        help='fresh delivery directory; never overwritten')
    parser.add_argument("--remake-cursor", type=Path, help="optional user-owned Tsukihime RE 540p root")
    args = parser.parse_args()
    try:
        delivery = assemble(Sources(args.blueglass, args.ons), args.engine_dir, args.output, args.remake_cursor)
    except (OSError, ValueError, BadZipFile, subprocess.CalledProcessError) as exc:
        parser.exit(1, f'Vita delivery failed: {exc}\n')
    print(f'Local Vita delivery: {delivery}')
