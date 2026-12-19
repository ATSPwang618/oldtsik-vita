import tempfile
import unittest
from pathlib import Path


from vita_asset_pipeline.cli import build_package_manifest
from vita_asset_pipeline.assets import validate_paths

REQUIRED = (
    "script.rpy", "images/bg", "images/cg", "images/tachi", "images/word",
    "gui/classic/menu.webp", "gui/classic/title.webp", "gui/classic/title_eclipse.webp",
    "gui/portraits", "audio", "gui/transitions", "fonts/notoserif_sc.otf",
    "fonts/classic_jinwen.ttf", "fonts/lxgw_wenkai.ttf", "fonts/notosans_med.otf",
)
CUSTOM = (
    "华康金文体W3-0.ttf", "华康金文体W3-1.ttf",
    "其他字体/方正金陵 Bold.TTF", "其他字体/方正细金陵 GBK.TTF",
)


def make_sources(root):
    game = root / "input" / "game"
    fonts = root / "input" / "custom-fonts"
    for rel in REQUIRED:
        path = game / rel
        if rel.endswith(".rpy") or "." in Path(rel).name:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()
        else:
            path.mkdir(parents=True, exist_ok=True)
    for rel in CUSTOM:
        path = fonts / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.touch()
    return game, fonts


class ValidatePathsTests(unittest.TestCase):
    def test_rejects_output_nested_in_game_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            game, fonts = make_sources(root)
            errors = validate_paths(game, fonts, game / "generated")
            self.assertTrue(any("overlap" in error.lower() for error in errors), errors)

    def test_accepts_separate_user_sources_and_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            game, fonts = make_sources(root)
            errors = validate_paths(game, fonts, root / "output" / "blueglass-native")
            self.assertEqual([], errors)

    def test_package_manifest_hashes_only_payload_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = root / "Tsukihime-classic"
            data.mkdir()
            (data / "story.json").write_text("story", encoding="utf-8")
            (root / "reports").mkdir()
            (root / "reports" / "report.json").write_text("report", encoding="utf-8")
            manifest = build_package_manifest(data)
            self.assertEqual(["story.json"], [entry["path"] for entry in manifest["files"]])
            self.assertEqual(5, manifest["files"][0]["bytes"])

    def test_ons_sources_must_be_provided_as_a_pair(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            game, fonts = make_sources(root)
            errors = validate_paths(game, fonts, root / "out", base_ons=root / "base.txt")
            self.assertTrue(any("together" in error.lower() for error in errors), errors)


if __name__ == "__main__":
    unittest.main()
