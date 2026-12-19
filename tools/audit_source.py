"""Read-only source inventory and guard for the native rewrite."""
from pathlib import Path
import ast,collections,hashlib,json,re,sys
ROOT=Path(__file__).resolve().parents[1]
SOURCE=ROOT/'old-game/BlueGlassHD-2.2.1-win/game'
OUT=ROOT/'native/validation'

def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()
def main():
 OUT.mkdir(exist_ok=True)
 guards=[]
 for folder in (ROOT/'old-game',):
  for p in folder.rglob('*'):
   if p.is_file(): guards.append({'path':p.relative_to(ROOT).as_posix(),'bytes':p.stat().st_size,'sha256':sha(p)})
 target=OUT/'reference-guard.json'
 if not target.exists(): target.write_text(json.dumps(guards,indent=2,ensure_ascii=False),encoding='utf-8')
 else:
  old=json.loads(target.read_text(encoding='utf-8')); diff=[e['path'] for e in old if not (ROOT/e['path']).is_file() or sha(ROOT/e['path'])!=e['sha256']]
  if diff: raise SystemExit('Reference files changed: '+repr(diff))
 ops=collections.Counter(); helpers=collections.Counter(); expressions=collections.defaultdict(set); sources=[]; labels=[]
 for p in sorted((SOURCE/'story').glob('*.rpy')):
  sources.append({'file':p.relative_to(SOURCE).as_posix(),'sha256':sha(p)})
  for num,line in enumerate(p.read_text(encoding='utf-8').splitlines(),1):
   s=line.strip()
   if not s or s.startswith('#'): continue
   ops[s.split()[0]]+=1
   if s.startswith('label '): labels.append(s[6:].split(':')[0])
   if s.startswith('$ '):
    node=ast.parse(s[2:]).body[0]
    if isinstance(node,ast.Expr) and isinstance(node.value,ast.Call):
     name=ast.unparse(node.value.func); helpers[name]+=1; expressions[name].add(ast.unparse(node.value))
 report={'sources':sources,'labels':len(labels),'statement_counts':dict(ops),'helpers':dict(helpers),'helper_examples':{k:sorted(v) for k,v in expressions.items()}}
 (OUT/'source-inventory.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8')
 print(f'Protected {len(guards)} reference files; {len(sources)} story files, {len(labels)} labels.')
if __name__=='__main__': main()