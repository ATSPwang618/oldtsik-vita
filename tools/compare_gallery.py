"""Read-only comparison of native CG grouping against the reference literal data/regex.
Does not execute Ren'Py/Python from the game and does not modify reference files.
"""
import ast
import hashlib
import json
from pathlib import Path
import re
import textwrap

ROOT = Path(__file__).resolve().parents[1] / 'native'
SOURCE = ROOT.parent / "old-game/BlueGlassHD-2.2.1-win/game/ui/gallery.rpy"
KEYS = ("arc", "ciel", "akiha", "hisui", "kohaku", "others")

def main():
    raw = SOURCE.read_bytes()
    source = raw.decode("utf-8-sig")
    block = source.split("init -1 python:\n", 1)[1].split("\nscreen cg_gallery", 1)[0]
    tree = ast.parse(textwrap.dedent(block))
    data = None
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == "GALLERY_DATA" for t in node.targets):
            data = ast.literal_eval(node.value)
            break
    if data is None:
        raise ValueError("Reference GALLERY_DATA literal not found")
    data["all"] = [name for key in KEYS for name in data[key]]
    expected = []
    for key in ("all", *KEYS):
        groups = {}
        for name in data[key]:
            base = re.sub(r"(\d+)[a-z]\d*$", r"\1", name)
            groups.setdefault(base, []).append(name)
        expected.append({"key": key, "scenes": [{"base": b, "variants": v} for b, v in groups.items()]})
    native = json.loads((ROOT / "validation/gallery-catalog.json").read_text(encoding="utf-8"))
    if native["categories"] != expected:
        raise ValueError("Native gallery categories/grouping/order differ from reference")
    report = {
        "source_id": native["source_id"],
        "reference_sha256": hashlib.sha256(raw).hexdigest(),
        "categories": [{"key": c["key"], "scenes": len(c["scenes"]), "variants": len(data[c["key"]])} for c in expected],
        "differences": 0,
        "scope": "Literal category membership/order and scene grouping/variant order only; not rendered pixels, full interaction or device validation.",
    }
    (ROOT / "validation/gallery-comparison.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))

if __name__ == "__main__":
    main()
