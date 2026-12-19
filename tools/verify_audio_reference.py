"""Replay controlled original-helper cases and require intentional corruptions to fail.
Does not launch Ren'Py or decode sound; capture separately with PowerShell.
"""
import copy
import datetime
import json
from pathlib import Path
import subprocess
ROOT=Path(__file__).resolve().parents[1] / 'native'
VALIDATION=ROOT/"validation"

def run(reference,report,log):
    p=subprocess.run(["cargo","run","--features","media","--example","compare_audio_reference","--",str(reference),str(report)],cwd=ROOT,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
    log.write_text(p.stdout,encoding="utf-8")
    return p

def main():
    reference=VALIDATION/"audio-resolution-reference.json"
    result=run(reference,VALIDATION/"audio-resolution-comparison.json",VALIDATION/"audio-resolution-comparison.txt")
    if result.returncode:raise SystemExit("Audio helper comparison failed; inspect audio-resolution-comparison.txt")
    base=json.loads(reference.read_text(encoding="utf-8"))
    directory=VALIDATION/("audio-negative-"+datetime.datetime.now().strftime("%Y%m%d-%H%M%S-%f"))
    directory.mkdir(exist_ok=False)
    checks=[]
    for mutation, expected in [("path","differences"),("source","helper source changed"),("inputs","case input hash differs"),("persistent","writes persistent")]:
        bad=copy.deepcopy(base)
        if mutation=="path":
            row=next(row for row in bad["cases"] if row["resolved"] is not None)
            row["resolved"]="audio/wrong.ogg"
        elif mutation=="source":bad["source_sha256"]["core/engine_state.rpy"]="0"*64
        elif mutation=="inputs":bad["cases_sha256"]="0"*64
        else:bad["save_persistent"]=True
        path=directory/(mutation+".json")
        path.write_text(json.dumps(bad,ensure_ascii=False),encoding="utf-8")
        result=run(path,directory/(mutation+"-report.json"),directory/(mutation+".log"))
        if result.returncode==0 or expected not in result.stdout:
            raise SystemExit("Comparator did not reject corruption: "+mutation)
        checks.append({"mutation":mutation,"rejected":True,"exit_code":result.returncode})
    summary={"date":datetime.date.today().isoformat(),"positive_cases":len(base["cases"]),"negative_checks":checks,"negative_directory":str(directory),
        "scope":"Controlled loadability and observed original-helper play calls vs native resolver/VM projection. Not actual mixer/output/hardware parity."}
    (VALIDATION/"audio-reference-verification.json").write_text(json.dumps(summary,indent=2)+"\n",encoding="utf-8")
    print(f"{len(base['cases'])} controlled helper cases match; all four intentional corruptions rejected.")
if __name__=="__main__":main()
