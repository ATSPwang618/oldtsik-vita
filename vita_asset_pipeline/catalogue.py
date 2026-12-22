"""Validate complete, text-only runtime locale catalogues against the compiled story."""
import hashlib
import json
from pathlib import Path
import re
import unicodedata

MAX_BYTES = 32 * 1024 * 1024
MAX_LINE_BYTES = 8192
UI_KEYS = frozenset(
    line for line in Path(__file__).with_name("locale_ui_keys.txt").read_text(encoding="utf-8").splitlines()
    if line
)
TAG = re.compile(r"\{(?:color=#[0-9a-fA-F]{6}|/color|vspace=\d+|w(?:=\d+(?:\.\d+)?)?)\}")


def _plain_and_tags(value):
    tags = TAG.findall(value)
    plain = TAG.sub("", value)
    if "{" in plain or "}" in plain:
        raise ValueError("Unsupported or malformed story text tag")
    return plain, tags


def _bounded_text(value, *, choice=False):
    if not isinstance(value, str) or len(value.encode("utf-8")) > MAX_LINE_BYTES:
        raise ValueError("Invalid localized text length")
    if any(char != "\n" and unicodedata.category(char) == "Cc" for char in value):
        raise ValueError("Localized text contains a control character")
    if choice and (not value.strip() or "\n" in value or "{" in value or "}" in value):
        raise ValueError("Invalid localized choice caption")
    return value


def validate_catalogue(program, payload, language):
    """Return the number of UI entries after exact structural validation.

    This certifies row positions, unchanged branch targets and markup safety,
    not translation quality or semantic alignment to the supplied ONS prose.
    """
    if not isinstance(payload, dict) or set(payload) != {"version", "source_id", "language", "dialogue", "choices", "ui"}:
        raise ValueError("Invalid language catalogue fields")
    if type(payload["version"]) is not int or payload["version"] != 1 or payload["language"] != language or language not in {"en", "ja"}:
        raise ValueError("Language catalogue version or language mismatch")
    if payload["source_id"] != program.get("source_id"):
        raise ValueError("Language catalogue belongs to another story version")

    dialogue, choices = payload["dialogue"], payload["choices"]
    if not isinstance(dialogue, list) or not isinstance(choices, list):
        raise ValueError("Language rows must be arrays")
    expected_dialogue, expected_choices = [], []
    for pc, row in enumerate(program.get("ops", [])):
        op = row.get("op", row)
        if op.get("kind") == "text":
            expected_dialogue.append((pc, op["text"]))
        elif op.get("kind") == "choice":
            for item, original in enumerate(op.get("items", [])):
                expected_choices.append((pc, item, original["target"]))
    if len(dialogue) != len(expected_dialogue) or len(choices) != len(expected_choices):
        raise ValueError("Language catalogue is incomplete")
    for row, (pc, original) in zip(dialogue, expected_dialogue):
        if not isinstance(row, dict) or set(row) != {"pc", "text"} or type(row["pc"]) is not int or row["pc"] != pc:
            raise ValueError(f"Missing, duplicate or unordered dialogue at PC {pc}")
        translated = _bounded_text(row["text"])
        before_plain, before_tags = _plain_and_tags(original)
        after_plain, after_tags = _plain_and_tags(translated)
        if before_tags != after_tags or bool(before_plain.strip()) != bool(after_plain.strip()):
            raise ValueError(f"Text markup mismatch at PC {pc}")
    for row, (pc, item, target) in zip(choices, expected_choices):
        if (not isinstance(row, dict) or set(row) != {"pc", "item", "target", "text"}
                or any(type(row[key]) is not int for key in ("pc", "item", "target"))
                or (row["pc"], row["item"], row["target"]) != (pc, item, target)):
            raise ValueError(f"Missing, duplicate or altered choice target at PC {pc}, item {item}")
        _bounded_text(row["text"], choice=True)
    ui = payload["ui"]
    if not isinstance(ui, dict) or set(ui) != UI_KEYS:
        raise ValueError("Incomplete language UI catalogue")
    for key, value in ui.items():
        if not isinstance(key, str) or not isinstance(value, str) or not value.strip() or len(key.encode("utf-8")) > 2048:
            raise ValueError("Invalid language UI entry")
        _bounded_text(value, choice=True)
        if key.count("%slot%") != value.count("%slot%"):
            raise ValueError("Invalid UI slot placeholder")
    return len(ui)


def _unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("Duplicate language catalogue field")
        result[key] = value
    return result


def load_locale_files(program, locale_files):
    """Snapshot and validate the same bounded bytes that will go in the PAK."""
    prepared, reports = {}, {}
    for language, path in sorted(locale_files.items()):
        if language not in {"en", "ja"}:
            raise ValueError("Unsupported language catalogue")
        with path.open("rb") as file:
            raw = file.read(MAX_BYTES + 1)
        if len(raw) > MAX_BYTES:
            raise ValueError(f"Language catalogue ({language}) exceeds size limit")
        try:
            payload = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique_object)
            ui_entries = validate_catalogue(program, payload, language)
        except (UnicodeError, ValueError, RecursionError) as error:
            raise ValueError(f"Invalid language catalogue ({language}): {error}") from error
        prepared[language] = raw
        reports[language] = {"bytes": len(raw), "ui_entries": ui_entries,
                             "sha256": hashlib.sha256(raw).hexdigest(),
                             "source_id": program["source_id"]}
    return prepared, reports
