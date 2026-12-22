"""No-SDL executable inspection must inspect the actual App test process."""
import importlib.util
from pathlib import Path
import unittest

ROOT=Path(__file__).resolve().parents[1]
class NativeFrontendInspection(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        spec=importlib.util.spec_from_file_location("verify_native_frontend",ROOT/"tools/verify-native-frontend.py")
        cls.module=importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.module)
    def test_rejects_all_sdl_symbol_families_even_dynamic_versions(self):
        for symbol in ("SDL_Init", "TTF_OpenFont", "IMG_Load", "Mix_OpenAudio", "SDL_Init@@SDL2"):
            with self.assertRaises(ValueError):
                self.module.validate("00001000 T "+symbol, "libc.so.6 => /lib/libc.so.6")
    def test_rejects_sdl_transitive_shared_dependency(self):
        with self.assertRaises(ValueError):
            self.module.validate("00001 T main", "libSDL2-2.0.so.0 => /lib/libSDL2-2.0.so.0")
    def test_accepts_real_non_sdl_code_not_string_mentions(self):
        self.module.validate("00001 t blueglass_native::native_frontend::without_sdl", "libfreetype.so.6 => /lib/libfreetype.so.6")
if __name__=="__main__":unittest.main()
