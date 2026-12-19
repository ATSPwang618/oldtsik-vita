"""Validate pre-created Windows junction guards without deleting the fixture tree.
Use only a separate fixture root with source/protected/link sibling directories.
"""
import hashlib
import json
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from vita_asset_pipeline.assets import prepare_audio_sources,redirected_output

def snapshot(root):
    return {str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest()
            for p in root.rglob("*") if p.is_file()}

def main():
    fixture=Path(sys.argv[1]).resolve()
    source,protected,link=fixture/"source",fixture/"protected",fixture/"link"
    assert link.is_junction() and link.resolve()==protected.resolve()
    before={"source":snapshot(source),"protected":snapshot(protected)}
    rows=[]
    for output in [link,link/"new-child"]:
        try:
            prepare_audio_sources(source,output,None)
        except ValueError as error:
            assert "redirected" in str(error),str(error)
            rows.append({"output":str(output),"rejected":True,"error":str(error)})
        else:raise AssertionError("Junction output was writable: "+str(output))
    after={"source":snapshot(source),"protected":snapshot(protected)}
    assert before==after
    assert not (protected/"new-child").exists()
    report={"fixture_root":str(fixture),"checks":rows,"source_and_junction_target_unchanged":before==after,
            "protected_file_hashes":after,"scope":"Windows real junction at output and ancestor. Single-process preflight; not concurrent junction-swap resistance."}
    (fixture/"verification.json").write_text(json.dumps(report,indent=2)+"\n",encoding="utf-8")
    print(json.dumps(report,indent=2))
if __name__=="__main__":main()
