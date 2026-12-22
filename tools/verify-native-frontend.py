#!/usr/bin/env python3
"""Inspect the host actual-App test executable. NOT the final Vita game ELF."""
import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path

FORBIDDEN=re.compile(r"(?:^|\s)(?:SDL_|TTF_|Mix_|IMG_)[A-Za-z0-9_@.]*",re.M)
def validate(symbols, dependencies):
    found=FORBIDDEN.findall(symbols)
    if found:raise ValueError("SDL symbols in native App test: "+str(found[:8]))
    if re.search(r"libSDL(?:2|_)",dependencies,re.I):raise ValueError("SDL shared dependency in native App test")

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifacts",type=Path)
    parser.add_argument("--report",type=Path)
    args=parser.parse_args()
    paths=[]
    for line in args.artifacts.read_text().splitlines():
        item=json.loads(line)
        if item.get("reason")=="compiler-artifact" and item.get("target",{}).get("name")=="native_frontend" and item.get("executable"):
            paths.append(Path(item["executable"]))
    if len(paths)!=1:raise ValueError("Expected exactly one actual native_frontend test executable")
    exe=paths[0]
    symbols=subprocess.run(["nm","-a",str(exe)],check=True,capture_output=True,text=True).stdout
    dependencies=subprocess.run(["ldd",str(exe)],check=True,capture_output=True,text=True).stdout
    validate(symbols,dependencies)
    result={"scope":"host actual App/native Media test, CPU raster and explicit test platform services; NOT final Vita game ELF", "executable":str(exe),"sha256":hashlib.sha256(exe.read_bytes()).hexdigest(),"no_sdl_symbols":True,"no_sdl_shared_libraries":True,"dependencies":dependencies.splitlines()}
    if args.report:args.report.write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps(result,indent=2))
if __name__=="__main__":main()
