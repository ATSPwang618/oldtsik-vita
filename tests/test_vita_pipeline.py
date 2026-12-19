import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from zipfile import ZipFile

from vita_asset_pipeline.vpk import FILENAME, PORTABLE_NAMES, engine_manifest, validate_engine
from vita_asset_pipeline.cli import Sources, validate_destination, staged_delivery
from vita_asset_pipeline.story import stamp_story_id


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
                    z.writestr(name, b'engine fixture')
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
            self.assertEqual(set(release.parent.glob('*.vpk')), {release})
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
                    z.writestr(name, b'engine fixture')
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
                self.assertEqual(set(z.namelist()), {*vpk.ENGINE, *sources})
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


class DeliveryTests(unittest.TestCase):
    def test_four_roots_resolve_distinct_ons_inputs(self):
        s = Sources(*(Path(n) for n in ('BlueGlassHD', 'Hawkwin', 'Fonts', 'ONS')))
        self.assertEqual(s.game, Path('BlueGlassHD/game'))
        self.assertEqual(s.patch, Path('Hawkwin/0.txt'))
        self.assertEqual(s.original, Path('ONS/0.txt'))

    def test_output_must_not_overwrite_source_or_previous_delivery(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            s = Sources(*(root / n for n in ('BlueGlassHD', 'Hawkwin', 'Fonts', 'ONS')))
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
        for flag in ('--blueglass', '--hawkwin', '--fonts', '--ons'):
            self.assertIn(flag, process.stdout)
        for directory in (root / 'tools', root / 'native/tools'):
            for name in ('prepare_vita.py', 'prepare_user_data.py'):
                self.assertFalse((directory / name).exists())
