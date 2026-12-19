"""Replay three isolated real-reference branch captures and prove mismatch rejection.

Only writes reports/negative fixtures under native/validation; never runs Ren'Py,
changes the reference source, or touches saves. Capture fresh traces separately.
"""
import datetime
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1] / 'native'
VALIDATION = ROOT / "validation"


def compare(trace, report, log):
    command = ["cargo", "run", "--features", "media", "--example", "compare_branch_reference", "--", str(trace), str(report)]
    result = subprocess.run(command, cwd=ROOT, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    log.write_text(result.stdout, encoding="utf-8")
    return result


def main():
    cases = []
    traces = []
    for index in range(3):
        candidates = sorted(VALIDATION.glob(f"reference-branch-*-c{index}-trace.json"))
        if not candidates:
            raise SystemExit(f"Missing isolated capture for choice {index}; run capture-branch-reference.ps1 -ChoiceIndex {index}")
        trace = candidates[-1]
        report = VALIDATION / f"branch-c{index}-comparison.json"
        result = compare(trace, report, VALIDATION / f"branch-c{index}-comparison.txt")
        if result.returncode:
            raise SystemExit(f"Branch {index} differs: see branch-c{index}-comparison.txt")
        data = json.loads(report.read_text(encoding="utf-8"))
        if data["selected_indices"] != [index] or not data["reached_following_choice"] or data["differences"]:
            raise SystemExit(f"Wrong branch trace or incomplete replay: {trace}")
        cases.append(data)
        traces.append(trace)

    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    fixtures = VALIDATION / f"branch-negative-{stamp}"
    fixtures.mkdir(exist_ok=False)
    original = json.loads(traces[0].read_text(encoding="utf-8"))
    negatives = []
    for kind, expected in [
        ("text", "Text event"),
        ("choices", "Choice captions/order differ"),
        ("source", "Reference source changed"),
        ("persistent", "persistent writes enabled"),
    ]:
        bad = json.loads(json.dumps(original))
        if kind == "text":
            bad["texts"][-1]["text"] += " [deliberate mismatch]"
        elif kind == "choices":
            bad["choices"][-1][0] += " [deliberate mismatch]"
        elif kind == "source":
            bad["reference_source_sha256"]["story/story_branches.rpy"] = "0" * 64
        else:
            bad["save_persistent"] = True
        trace = fixtures / f"{kind}.json"
        trace.write_text(json.dumps(bad, ensure_ascii=False), encoding="utf-8")
        result = compare(trace, fixtures / f"{kind}-report.json", fixtures / f"{kind}.log")
        if result.returncode == 0 or expected not in result.stdout:
            raise SystemExit(f"Comparator did not correctly reject {kind} mutation; see {fixtures}")
        negatives.append({"mutation": kind, "exit_code": result.returncode, "diagnostic_matched": expected})
    summary = {
        "date": datetime.date.today().isoformat(),
        "cases": cases,
        "negative_checks": negatives,
        "negative_fixture_directory": str(fixtures),
        "scope": "Three choices from f24 reached via original f21, each to the following choice. Text/stage/local vars/choice captions only; not full route, audio, pixels, timing, Vita or save-migration equivalence.",
    }
    (VALIDATION / "branch-reference-verification.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("Branch reference comparison:", ", ".join(f"choice {i}: {case['native_text_events']} text events" for i, case in enumerate(cases)))
    print("All three reached the next choice with zero differences; four deliberate mutations rejected.")


if __name__ == "__main__":
    main()
