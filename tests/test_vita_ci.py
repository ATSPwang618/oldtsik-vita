"""CI SDK checks run without VitaSDK, private assets or external packages."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]

@unittest.skipIf(os.name == 'nt', 'POSIX shell fixture; run under Linux/WSL')
class VitaSdkChecks(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.sdk = self.root / 'sdk'
        (self.sdk / 'bin').mkdir(parents=True)
        (self.sdk / 'arm-vita-eabi/lib/pkgconfig').mkdir(parents=True)
        for name in ('arm-vita-eabi-gcc', 'vita-elf-create', 'vita-make-fself', 'vita-mksfoex', 'vita-pack-vpk'):
            f = self.sdk / 'bin' / name
            f.write_text('#!/bin/sh\nexit 0\n')
            f.chmod(0o755)
        self.host = self.root / 'host'
        self.host.mkdir()
        pkg = self.host / 'pkg-config'
        pkg.write_text("""#!/bin/sh
[ "$PKG_CONFIG_LIBDIR" = "$VITASDK/arm-vita-eabi/lib/pkgconfig" ] || exit 9
[ -z "$PKG_CONFIG_PATH" ] || exit 8
case "$*" in
  '--modversion sdl2') echo "${TEST_SDL_VERSION:-2.32.8}" ;;
  '--exists sdl2 SDL2_image SDL2_ttf SDL2_mixer') [ "${TEST_MISSING_DEPS:-0}" = 0 ] ;;
  '--libs --static sdl2 SDL2_image SDL2_ttf SDL2_mixer') echo '-L/sdk/lib -lSDL2' ;;
  *) exit 7 ;;
esac
""")
        pkg.chmod(0o755)

    def run_check(self, **extra):
        env = dict(os.environ, VITASDK=str(self.sdk),
                   PATH=str(self.host)+os.pathsep+os.environ['PATH'],
                   PKG_CONFIG_PATH='/wrong/host/pkgconfig', **extra)
        return subprocess.run(['sh', str(ROOT/'tools/check-vita-sdk.sh')],
                              env=env, text=True, capture_output=True)

    def test_checks_installed_sdk_without_installing_packages(self):
        result = self.run_check()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('2.32.8', result.stdout)

    def test_wrong_sdk_root_fails_before_package_fallback(self):
        (self.sdk/'bin/arm-vita-eabi-gcc').unlink()
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('VITASDK', result.stderr)

    def test_wrong_sdl_abi_requires_explicit_review(self):
        result = self.run_check(TEST_SDL_VERSION='2.34.0')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('2.32.8', result.stderr)

    def test_missing_transitive_packages_fail_clearly(self):
        result = self.run_check(TEST_MISSING_DEPS='1')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('SDL', result.stderr)

class WorkflowChecks(unittest.TestCase):
    def test_container_uses_actual_sdk_root_and_preflight(self):
        text = (ROOT/'.github/workflows/vita-build.yml').read_text()
        self.assertIn('VITASDK: /usr/local/vitasdk', text)
        self.assertIn('sh tools/check-vita-sdk.sh', text)
        self.assertNotIn('|| vdpm', text)
        self.assertIn('test_vita_ci.py', text)

if __name__ == '__main__':
    unittest.main()
