from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import subprocess
import shutil
import wave
from vita_asset_pipeline import assets as prepare_assets


class AudioSourceTests(unittest.TestCase):
    def test_mixed_editions_use_reference_priority_and_unique_stems(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ["se_01.mp3", "01.ogg", "01.flac", "01.wav", "se_01.ogg", "readme.txt"]:
                (root / name).write_bytes(b"source selection only")
            (root / "02.wav").mkdir()
            actual = [p.name for p in prepare_assets.select_audio_sources(root)]
            self.assertEqual(actual, ["01.wav", "se_01.ogg"])

    def test_unique_ogg_pack_keeps_current_sources(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ["02.ogg", "01.ogg", "se_11.ogg"]:
                (root / name).write_bytes(b"source selection only")
            self.assertEqual([p.name for p in prepare_assets.select_audio_sources(root)],
                             ["01.ogg", "02.ogg", "se_11.ogg"])

    def test_reimport_rebuilds_changed_preferred_source_and_tampered_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source, dest = root / "source", root / "data"
            source.mkdir(); dest.mkdir()
            (source / "01.ogg").write_bytes(b"ogg source")
            (dest / "01.ogg").write_bytes(b"legacy untracked output")
            def encode(command, **kwargs):
                Path(command[-1]).write_bytes(b"encoded:" + Path(command[command.index("-i") + 1]).read_bytes())
            with patch.object(prepare_assets.subprocess, "run", side_effect=encode) as converter:
                prepare_assets.prepare_audio_sources(source, dest, "fixture-ffmpeg")
                self.assertEqual((dest / "01.ogg").read_bytes(), b"encoded:ogg source")
                self.assertEqual(converter.call_count, 1)
                prepare_assets.prepare_audio_sources(source, dest, "fixture-ffmpeg")
                self.assertEqual(converter.call_count, 1)
                (source / "01.wav").write_bytes(b"preferred wav")
                prepare_assets.prepare_audio_sources(source, dest, "fixture-ffmpeg")
                self.assertEqual((dest / "01.ogg").read_bytes(), b"encoded:preferred wav")
                (source / "01.wav").write_bytes(b"updated wav")
                prepare_assets.prepare_audio_sources(source, dest, "fixture-ffmpeg")
                self.assertEqual((dest / "01.ogg").read_bytes(), b"encoded:updated wav")
                (dest / "01.ogg").write_bytes(b"corrupt cache")
                prepare_assets.prepare_audio_sources(source, dest, "fixture-ffmpeg")
                self.assertEqual((dest / "01.ogg").read_bytes(), b"encoded:updated wav")
                self.assertEqual(converter.call_count, 4)

    def test_failed_conversion_preserves_previous_output_and_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); source, dest = root / "source", root / "data"
            source.mkdir(); dest.mkdir()
            (source / "01.wav").write_bytes(b"new input")
            (dest / "01.ogg").write_bytes(b"last good output")
            def fail(command, **kwargs):
                Path(command[-1]).write_bytes(b"partial output")
                raise subprocess.CalledProcessError(1, command)
            with patch.object(prepare_assets.subprocess, "run", side_effect=fail):
                with self.assertRaises(subprocess.CalledProcessError):
                    prepare_assets.prepare_audio_sources(source, dest, "fixture-ffmpeg")
            self.assertEqual((dest / "01.ogg").read_bytes(), b"last good output")
            self.assertEqual((source / "01.wav").read_bytes(), b"new input")
            self.assertEqual(sorted(p.name for p in dest.iterdir()), ["01.ogg"])

    def test_copy_fallback_and_conflicting_leftovers_are_explicit(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); source, dest = root / "source", root / "data"
            source.mkdir()
            (source / "01.wav").write_bytes(b"wav fixture")
            result = prepare_assets.prepare_audio_sources(source, dest, None)
            self.assertEqual([p.name for p in result], ["01.wav"])
            self.assertEqual((dest / "01.wav").read_bytes(), b"wav fixture")
            with self.assertRaisesRegex(ValueError, "conflicting"):
                prepare_assets.prepare_audio_sources(source, dest, "fixture-ffmpeg")
            self.assertFalse((dest / "01.ogg").exists())

    @unittest.skipUnless(shutil.which("ffmpeg"), "ffmpeg unavailable")
    def test_real_wav_transcode_roundtrip_and_failed_update_keep_good_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp); source, dest = root/"source", root/"data"
            source.mkdir()
            original = source/"01.wav"
            with wave.open(str(original), "wb") as file:
                file.setnchannels(2); file.setsampwidth(2); file.setframerate(48000)
                file.writeframes(bytes(48000*2*2))
            raw=original.read_bytes()
            ffmpeg=shutil.which("ffmpeg")
            prepare_assets.prepare_audio_sources(source,dest,ffmpeg)
            output=(dest/"01.ogg").read_bytes()
            ledger=(dest/".sources.json").read_bytes()
            self.assertTrue(output.startswith(b"OggS"))
            subprocess.run([ffmpeg,"-v","error","-i",str(dest/"01.ogg"),"-f","null","-"],check=True)
            self.assertEqual(original.read_bytes(),raw)
            original.write_bytes(b"invalid preferred source")
            with self.assertRaises(subprocess.CalledProcessError):
                prepare_assets.prepare_audio_sources(source,dest,ffmpeg)
            self.assertEqual((dest/"01.ogg").read_bytes(),output)
            self.assertEqual((dest/".sources.json").read_bytes(),ledger)
            self.assertFalse(list(dest.glob(".audio-import-*")))

    def test_redirected_output_is_rejected_without_writing_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp); source, dest=root/"source", root/"data"
            source.mkdir(); (source/"01.wav").write_bytes(b"protected source")
            try:
                dest.symlink_to(source, target_is_directory=True)
            except (OSError,NotImplementedError):
                self.skipTest("directory symlinks unavailable")
            with self.assertRaisesRegex(ValueError,"redirected"):
                prepare_assets.prepare_audio_sources(source,dest,None)
            self.assertEqual((source/"01.wav").read_bytes(),b"protected source")
            self.assertFalse((source/".sources.json").exists())

    def test_windows_junction_output_guard_works_without_following_target(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp); source=root/"source"
            source.mkdir(); (source/"01.wav").write_bytes(b"protected source")
            for target in [root/"data", root/"redirected-parent"/"data"]:
                for redirected in [target,target.parent]:
                    with self.subTest(target=target,redirected=redirected):
                        with patch.object(Path,"is_junction",lambda p:p==redirected,create=True):
                            with self.assertRaisesRegex(ValueError,"redirected"):
                                prepare_assets.prepare_audio_sources(source,target,None)
                        self.assertFalse(target.exists())

    def test_reparse_attribute_guard_covers_python_without_junction_predicate(self):
        fake=unittest.mock.Mock()
        fake.is_symlink.return_value=False
        fake.is_junction.return_value=False
        fake.lstat.return_value=unittest.mock.Mock(st_file_attributes=0x400)
        with patch.object(prepare_assets.stat,"FILE_ATTRIBUTE_REPARSE_POINT",0x400,create=True):
            self.assertTrue(prepare_assets.redirected_output(fake))
        fake.lstat.side_effect=FileNotFoundError
        self.assertFalse(prepare_assets.redirected_output(fake))


if __name__ == "__main__":
    unittest.main()
