"""Generate every file-format subset for each canonical audio helper ID in this story."""
from pathlib import Path
import json
ROOT=Path(__file__).resolve().parents[1] / 'native'
def main():
    program=json.loads((ROOT/"local-data/story.json").read_text(encoding="utf-8"))
    kinds={"tsuki_play_bgm":"music", "tsuki_play_ambient":"ambient", "tsuki_play_se":"effect"}
    used=set()
    for row in program["ops"]:
        op=row["op"]
        if op["kind"]=="command" and op["name"] in kinds:
            value=op["args"][0]
            if value["kind"]!="literal" or not isinstance(value["value"],str):
                raise ValueError("Dynamic audio ID requires extra scenarios")
            used.add((kinds[op["name"]],value["value"]))
    cases=[]
    for kind,asset in sorted(used):
        for mask in range(16):
            cases.append({"id":f"{kind}-{asset}-{mask:02}","kind":kind,"asset":asset,
                "available":[f"audio/{asset}.{ext}" for i,ext in enumerate(("wav","flac","ogg","mp3")) if mask&(1<<i)]})
    (ROOT/"validation/audio-resolution-cases.json").write_text(json.dumps(cases,indent=2)+"\n",encoding="utf-8")
    print(f"Generated {len(cases)} canonical-ID format cases from {len(used)} helper/ID combinations; not sound output tests")
if __name__=="__main__": main()
