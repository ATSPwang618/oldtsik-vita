import unittest
from vita_asset_pipeline.catalogue import UI_KEYS, validate_catalogue


class CatalogueTests(unittest.TestCase):
    def setUp(self):
        self.program = {
            "source_id": "fixture",
            "ops": [
                {"op": {"kind": "text", "text": "Before {w=0.2}after"}},
                {"op": {"kind": "choice", "items": [
                    {"caption": "Base", "target": 8},
                    {"caption": "Other", "target": 9},
                ]}},
                {"op": {"kind": "end"}},
            ],
        }
        self.payload = {
            "version": 1, "source_id": "fixture", "language": "en",
            "dialogue": [{"pc": 0, "text": "Translated {w=0.2}story"}],
            "choices": [
                {"pc": 1, "item": 0, "target": 8, "text": "First"},
                {"pc": 1, "item": 1, "target": 9, "text": "Second"},
            ],
            "ui": {key: ("Slot %slot%" if "%slot%" in key else "Fixture UI") for key in UI_KEYS},
        }

    def test_requires_complete_ordered_story_rows_and_exact_control_flow(self):
        self.assertEqual(validate_catalogue(self.program, self.payload, "en"), len(UI_KEYS))
        for field, invalid in (
            ("dialogue", []),
            ("dialogue", [{"pc": 0, "text": "Lost timing"}]),
            ("dialogue", [{"pc": 1, "text": "Wrong PC {w=0.2}"}]),
            ("choices", self.payload["choices"][:1]),
            ("choices", [dict(self.payload["choices"][0], target=10), self.payload["choices"][1]]),
            ("choices", list(reversed(self.payload["choices"]))),
        ):
            bad = dict(self.payload)
            bad[field] = invalid
            with self.subTest(field=field, invalid=invalid), self.assertRaises(ValueError):
                validate_catalogue(self.program, bad, "en")

    def test_rejects_wrong_edition_language_tags_and_incomplete_ui(self):
        for field, value in (
            ("source_id", "other"),
            ("language", "ja"),
            ("dialogue", [{"pc": 0, "text": "Missing wait"}]),
            ("dialogue", [{"pc": 0, "text": "Unknown {bad=tag}"}]),
        ):
            bad = dict(self.payload)
            bad[field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                validate_catalogue(self.program, bad, "en")
        complete = dict(self.payload)
        self.assertGreater(validate_catalogue(self.program, complete, "en"), 0)
        complete["ui"] = dict(complete["ui"])
        complete["ui"].pop(next(iter(complete["ui"])))
        with self.assertRaisesRegex(ValueError, "UI"):
            validate_catalogue(self.program, complete, "en")

    def test_slot_templates_must_preserve_the_slot_number_once(self):
        for text in ("Delete?", "Delete %slot% or %slot%?", "Delete %number%?"):
            bad = dict(self.payload, ui=dict(self.payload["ui"]))
            bad["ui"]["讀取存檔 %slot%？"] = text
            with self.subTest(text=text), self.assertRaisesRegex(ValueError, "UI"):
                validate_catalogue(self.program, bad, "en")

    def test_bundled_ui_tables_cover_keys_and_keep_format_placeholders(self):
        import json
        import re
        from pathlib import Path
        root = Path(__file__).resolve().parents[1] / "vita_asset_pipeline"
        for language in ("en", "ja"):
            table = json.loads((root / "ui" / (language + ".json")).read_text(encoding="utf8"))
            self.assertEqual(set(table), UI_KEYS)
            self.assertTrue(all(value.strip() for value in table.values()))
            for key, value in table.items():
                self.assertEqual(re.findall(r"%[a-z]+%", key), re.findall(r"%[a-z]+%", value))
        self.assertTrue((root / "alignment/reviewed.json").is_file())
        # A new literal tr()/pair() label cannot silently miss the catalogue.
        for path in (root.parent / "native/src").glob("*.rs"):
            source = path.read_text(encoding="utf8")
            for token in re.findall(r'(?:self\s*\.\s*tr|\bpair)\(\s*("(?:[^"\\]|\\.)*")\s*,', source):
                self.assertIn(json.loads(token), UI_KEYS, str(path))


if __name__ == "__main__":
    unittest.main()
