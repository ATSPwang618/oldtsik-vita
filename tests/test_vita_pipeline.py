import json
import struct
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from zipfile import ZipFile

from vita_asset_pipeline.vpk import FILENAME, PORTABLE_NAMES, engine_manifest, validate_engine
from vita_asset_pipeline.cli import Sources, validate_destination, staged_delivery
from vita_asset_pipeline.story import stamp_story_id


def fixture_sfo(app_version):
    keys = b'APP_VER\0VERSION\0'
    data_start = 20 + 2 * 16 + len(keys)
    return (struct.pack('<4sIIII', b'\0PSF', 0x101, 52, data_start, 2)
            + struct.pack('<HHIII', 0, 0x0204, 6, 8, 0)
            + struct.pack('<HHIII', 8, 0x0204, 6, 8, 8)
            + keys
            + app_version + b'\0\0\0' + b'00.00\0\0\0')


class EngineTests(unittest.TestCase):
    def test_engine_roundtrip_and_reject_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / FILENAME
            with ZipFile(p, 'w') as z:
                for name in PORTABLE_NAMES:
                    z.writestr(name, b'fixture')
            p.with_suffix('.json').write_text(json.dumps(engine_manifest(p)), encoding='utf-8')
            validate_engine(p)
            with p.open('ab') as f:
                f.write(b'invalid trailing bytes')
            with self.assertRaisesRegex(ValueError, 'hash|size'):
                validate_engine(p)

    def test_local_build_packages_once_and_mirrors_identical_bytes(self):
        from vita_asset_pipeline import vpk
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            base = root / 'base.vpk'
            with ZipFile(base, 'w') as z:
                for name in vpk.ENGINE:
                    z.writestr(name, fixture_sfo(b'00.00') if name == 'sce_sys/param.sfo' else b'engine fixture')
            art, fonts, logos, videos = (root / name for name in ('art', 'fonts', 'logos', 'videos'))
            for path in [*(art / name for name in (*vpk.LIVEAREA, *vpk.PROJECT_ART)),
                         *(fonts / name for name in vpk.PRIVATE_FONTS),
                         *(logos / f'logo-{i}.png' for i in range(1, 5)),
                         *(videos / name for name in ('普通标题.mp4', '月蚀场景.mp4'))]:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b'local fixture')
            filename = 'blueglass-native-local-fonts.vpk'
            dist, release = (root / d / filename for d in ('dist', 'release'))
            with patch.object(sys, 'argv', ['vpk', str(base), str(dist), '--project-art', str(art),
                                            '--private-fonts', str(fonts), '--startup-logos', str(logos),
                                            '--title-videos', str(videos),
                                            '--sync-release', str(release.parent)]), \
                 patch.object(vpk, 'write_vpk', wraps=vpk.write_vpk) as pack:
                vpk.main()
                self.assertEqual(pack.call_count, 1)
            self.assertEqual(dist.read_bytes(), release.read_bytes())
            self.assertEqual(validate_engine(dist), validate_engine(release))
            self.assertEqual(validate_engine(release)['variant'], 'local-fonts')
            manifest=json.loads(release.with_suffix('.json').read_text(encoding='utf-8'))
            self.assertEqual(manifest['backend'],'native-gxm')
            self.assertIn('suspend/resume',manifest['device_acceptance_pending'])
            self.assertFalse(manifest['device_tested'])
            self.assertEqual(set(release.parent.glob('*.vpk')), {release})
            with ZipFile(dist) as z:
                self.assertEqual(z.read('sce_sys/param.sfo'), fixture_sfo(b'01.01'))
                self.assertIn('licenses/native-audio/inventory.json',z.namelist())
                self.assertIn('licenses/native-platform/FreeType-FTL.txt',z.namelist())
                self.assertIn('licenses/engine-MIT.txt',z.namelist())
            with ZipFile(dist) as z:
                for i in range(1, 5):
                    name = f'logo-{i}.png'
                    self.assertEqual(z.read(f'thanks/{name}'), (logos / name).read_bytes())
            with ZipFile(dist) as z:
                self.assertEqual(z.read('thanks/title-normal.mp4'), (videos / '普通标题.mp4').read_bytes())
                self.assertEqual(z.read('thanks/title-eclipse.mp4'), (videos / '月蚀场景.mp4').read_bytes())
            (videos / '普通标题.mp4').unlink()
            with self.assertRaises(FileNotFoundError):
                vpk.write_vpk(base, dist, art, fonts, logos, videos)
            self.assertEqual(dist.read_bytes(), release.read_bytes())
            (videos / '普通标题.mp4').write_bytes(b'local fixture')
            with self.assertRaises(ValueError):
                vpk.write_vpk(base, dist, art, fonts, logos)
            (logos / 'logo-4.png').unlink()
            with self.assertRaises(FileNotFoundError):
                vpk.write_vpk(base, dist, art, fonts, logos, videos)
            self.assertEqual(dist.read_bytes(), release.read_bytes())
            with ZipFile(release, 'a') as z:
                z.writestr('story.json', b'must remain external')
            with self.assertRaisesRegex(ValueError, 'entries'):
                validate_engine(release)

    def test_public_engine_bundles_project_presentation_without_fonts(self):
        from vita_asset_pipeline import vpk
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            base, output = root / 'base.vpk', root / vpk.FILENAME
            with ZipFile(base, 'w') as z:
                for name in vpk.ENGINE:
                    z.writestr(name, fixture_sfo(b'00.00') if name == 'sce_sys/param.sfo' else b'engine fixture')
            art, thanks = root / 'art', root / 'thanks'
            sources = {name: art / rel for rel, name in vpk.LIVEAREA.items()}
            sources.update({f'sce_sys/{name}': art / name for name in vpk.PROJECT_ART})
            sources.update({f'thanks/{name}': thanks / name for name in vpk.STARTUP_LOGOS})
            sources.update({name: thanks / rel for rel, name in vpk.TITLE_VIDEOS.items()})
            for entry, path in sources.items():
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(entry.encode())
            with patch.object(sys, 'argv', ['vpk', str(base), str(output), '--project-art', str(art),
                                            '--startup-logos', str(thanks), '--title-videos', str(thanks)]):
                vpk.main()
            self.assertEqual(validate_engine(output)['variant'], 'portable-engine')
            with ZipFile(output) as z:
                self.assertEqual(z.read('sce_sys/param.sfo'), fixture_sfo(b'01.01'))
                self.assertEqual(set(z.namelist()), {*vpk.ENGINE, *sources, *vpk.LICENSE_FILES})
                for entry, path in sources.items():
                    self.assertEqual(z.read(entry), path.read_bytes())
            old = output.read_bytes()
            (thanks / 'logo-2.png').unlink()
            with self.assertRaises(FileNotFoundError):
                vpk.write_vpk(base, output, art, logos=thanks, videos=thanks)
            self.assertEqual(output.read_bytes(), old)

    def test_engine_rejects_extra_and_duplicate_entries(self):
        for extra in ('gui/remake-wait-cursor.png', 'fonts/jinling-bold.ttf', 'story.json', 'audio/08.ogg', 'thanks/logo-5.png', 'EBOOT.BIN'):
            with self.subTest(extra=extra), tempfile.TemporaryDirectory() as tmp:
                p = Path(tmp) / FILENAME
                with ZipFile(p, 'w') as z:
                    for name in PORTABLE_NAMES:
                        z.writestr(name, b'fixture')
                    z.writestr(extra, b'not portable')
                with self.assertRaisesRegex(ValueError, 'entries'):
                    engine_manifest(p)


class StandalonePipelineTests(unittest.TestCase):
    def test_copied_pipeline_can_validate_engine_without_checkout_native_license_tree(self):
        import shutil, subprocess
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            shutil.copytree(Path(__file__).resolve().parents[1]/'vita_asset_pipeline',root/'vita_asset_pipeline',ignore=shutil.ignore_patterns('__pycache__'))
            result=subprocess.run([sys.executable,'-c','from vita_asset_pipeline.vpk import PORTABLE_NAMES; assert "eboot.bin" in PORTABLE_NAMES'],cwd=root,capture_output=True,text=True)
            self.assertEqual(result.returncode,0,result.stderr)

class DeliveryTests(unittest.TestCase):
    def test_two_inputs_default_to_the_complete_bundled_resources(self):
        from vita_asset_pipeline.cli import verify_bundle
        sources = Sources(Path('BG'), Path('ONS'))
        self.assertEqual(sources.game, Path('BG/game'))
        self.assertEqual(sources.original, Path('ONS/0.txt'))
        self.assertEqual(sources.patch, sources.script_paths['zh'])
        self.assertEqual(set(sources.script_paths), {'zh', 'ja', 'en'})
        self.assertEqual(len(verify_bundle(sources)), 7)
        with self.assertRaisesRegex(ValueError, 'separate'):
            validate_destination(sources.fonts/'output', sources, None)

    def test_two_input_cli_does_not_require_vpk_or_extra_paths(self):
        from unittest.mock import patch
        from vita_asset_pipeline import cli
        with patch.object(sys, 'argv', ['pipeline', '--blueglass', 'BG', '--ons', 'ONS']), \
             patch.object(cli, 'assemble', return_value='mock') as build:
            cli.main()
        self.assertEqual(build.call_args.args[:2], (Sources(Path('BG'), Path('ONS')), None))

    def test_missing_or_changed_bundle_refuses_partial_build(self):
        from vita_asset_pipeline.cli import verify_bundle
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            sources = Sources(root/'game', root/'ons', bundle=root)
            with self.assertRaisesRegex(ValueError, 'Missing bundled'):
                verify_bundle(sources)
            for path in sources.script_paths.values():
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b'invalid')
            with self.assertRaisesRegex(ValueError, 'checksum'):
                verify_bundle(sources)

    def test_trilingual_export_requires_matching_original_bytes_and_patch(self):
        from vita_asset_pipeline.cli import export_script_files
        from unittest.mock import patch
        import hashlib
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            s = Sources(root/'game', root/'ons', bundle=root)
            s.patch.parent.mkdir()
            for lang, file in s.script_paths.items():
                file.write_bytes(b'*s1\n' + ('第一行。' if lang != 'en' else '`First.').encode(
                    'gb18030' if lang == 'zh' else 'utf8') + b'\\\n')
            program = {'source_id':'test', 'ops':[{'op':{'kind':'label','name':'s1'}},
                                                 {'op':{'kind':'text','text':'Original'}}]}
            overlay = {'version':2,'source_id':'test','replacements':[{'pc':1,'before':'Original','after':'第一行。'}]}
            mapping = {'source_id':'test','choices':[], 'complete_scenes':['s1'],
                       'source_hashes':{l:hashlib.sha256(f.read_bytes()).hexdigest() for l,f in s.script_paths.items()},
                       'dialogue':[{'pc':1,'reviewed':True,'before_sha256':hashlib.sha256('第一行。'.encode()).hexdigest(),
                                    'sources':{l:[2] for l in s.script_paths}}]}
            path = root/'review.json'
            path.write_text(json.dumps(mapping), encoding='utf8')
            with patch('vita_asset_pipeline.cli.REVIEW_PATH', path):
                catalogues = export_script_files(program, overlay, s.script_paths, root/'private')
                self.assertEqual(set(catalogues), {'en','ja'})
                en = json.loads(catalogues['en'].read_bytes())
                self.assertEqual(en['dialogue'], [{'pc':1,'text':'First.'}])
                self.assertEqual(program['ops'][1]['op']['text'], 'Original')
                s.script_paths['ja'].write_bytes(b'*s1\n')
                with self.assertRaisesRegex(ValueError, 'different inputs'):
                    export_script_files(program, overlay, s.script_paths, root/'wrong')
                self.assertFalse((root/'wrong/en.json').exists())

    def test_output_must_not_overwrite_source_or_previous_delivery(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            s = Sources(root / 'BlueGlassHD', root / 'ONS')
            for out in (s.blueglass / 'new', root / 'old'):
                if out.name == 'old':
                    out.mkdir()
                with self.assertRaises(ValueError):
                    validate_destination(out, s, root / 'engine')

    def test_failed_stages_leave_no_delivery_and_no_temporary_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            dest = root / 'delivery'
            with self.assertRaisesRegex(RuntimeError, 'fixture'):
                with staged_delivery(dest) as stage:
                    (stage / 'partial').write_bytes(b'incomplete')
                    raise RuntimeError('fixture failure')
            self.assertEqual(list(root.iterdir()), [])
            with staged_delivery(dest) as stage:
                (stage / 'proof').write_bytes(b'complete')
            self.assertEqual((dest / 'proof').read_bytes(), b'complete')


class StoryIdentityTests(unittest.TestCase):
    def test_identity_ignores_compiler_id_and_member_order_but_not_instruction_order(self):
        a = {'source_id': 'compiler-a', 'ops': [{'kind': 'text'}, {'kind': 'end'}], 'version': 1}
        b = {'version': 1, 'ops': list(a['ops']), 'source_id': 'compiler-b'}
        stamp_story_id(a)
        stamp_story_id(b)
        self.assertEqual(a['source_id'], b['source_id'])
        b['ops'].reverse()
        stamp_story_id(b)
        self.assertNotEqual(a['source_id'], b['source_id'])

    def test_identity_uses_persisted_json_key_types(self):
        program = {'metadata': {'nodes': {2: 'two', 11: 'eleven'}}}
        stamp_story_id(program)
        stored = json.loads(json.dumps(program))
        stamp_story_id(stored)
        self.assertEqual(program['source_id'], stored['source_id'])


class EntryPointTests(unittest.TestCase):
    def test_module_is_player_entry_and_old_entrypoints_are_absent(self):
        root = Path(__file__).resolve().parents[1]
        process = subprocess.run([sys.executable, '-B', '-m', 'vita_asset_pipeline', '--help'],
                                 cwd=root, capture_output=True, text=True, check=True)
        for flag in ('--hawkwin', '--trilingual-scripts', '--fonts', '--locale-en', '--locale-ja'):
            self.assertNotIn(flag, process.stdout)
        for flag in ('--blueglass', '--ons'):
            self.assertIn(flag, process.stdout)
        for directory in (root / 'tools', root / 'native/tools'):
            for name in ('prepare_vita.py', 'prepare_user_data.py'):
                self.assertFalse((directory / name).exists())
