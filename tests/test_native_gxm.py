"""Asset provenance and command inspection; no game resources or SDK needed."""
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]

class NativeGxmAssets(unittest.TestCase):
    def test_shader_assets_are_exact_audited_bytes_with_license(self):
        folder = ROOT/'native/platform/gxm'
        provenance = json.loads((folder/'shader-provenance.json').read_text())
        self.assertEqual(provenance['upstream'], 'SDL 2.32.8')
        for entry in provenance['shaders']:
            text = (folder/(entry['name']+'.h')).read_text()
            self.assertIn('This notice may not be removed', text)
            self.assertIn('Extracted from SDL 2.32.8', text)
            self.assertIn('aligned(4)', text)
            data = bytes(int(n, 16) for n in re.findall(r'0x([0-9a-fA-F]{2})', text))
            self.assertEqual(data[:4], b'GXP\0')
            self.assertEqual(len(data), entry['bytes'])
            self.assertEqual(hashlib.sha256(data).hexdigest(), entry['sha256'])

    def test_game_verifier_requires_real_platform_audio_video_not_only_probe_symbols(self):
        spec = importlib.util.spec_from_file_location('verify_native_gxm_game', ROOT/'tools/verify-native-gxm.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        symbols = module.required_symbols(require_assets=True, game=True)
        for name in ('ngvideo_open','ngvideo_next','ngvideo_release','ngxm_video_capture','sceAvPlayerGetVideoData','ngaudio_open','sceAudioOutOutput','ngsys_sample','sceTouchPeek','main'):
            self.assertIn(name, symbols)
        self.assertTrue(module.REQUIRED < symbols)

    def test_native_device_has_no_sdl_or_wrapper_includes(self):
        for path in (ROOT/'native/platform/gxm').glob('*.[ch]'):
            text = path.read_text()
            self.assertNotRegex(text, r'#\s*include\s*[<"][^>"\n]*(?:SDL|vita2d|vitaGL)')
        script = (ROOT/'tools/build-native-gxm-probe.sh').read_text()
        self.assertIn('features=native-gxm,native-assets', script)
        self.assertIn('--no-default-features --features "$features"', script)
        self.assertNotIn('cargo vita', script)
        self.assertNotIn('prepare-vita-gxm.py', script)

    def test_symbol_inspection_rejects_all_sdl_family_prefixes(self):
        spec = importlib.util.spec_from_file_location('verify_native_gxm', ROOT/'tools/verify-native-gxm.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        for name in ('SDL_Init', 'TTF_OpenFont', 'Mix_OpenAudio', 'IMG_Load', 'vita2d_init', 'vglInit'):
            self.assertIsNotNone(module.FORBIDDEN.match(name))
        self.assertIsNone(module.FORBIDDEN.match('sceGxmInitialize'))
        self.assertIn('sceGxmDraw', module.REQUIRED)

if __name__ == '__main__':
    unittest.main()
