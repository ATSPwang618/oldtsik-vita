"""Read-only full node/edge/English/tracker comparison with original Ren'Py declarations.
AST literal parsing only: the reference's Python code is not executed.
"""
import ast
import hashlib
import json
from pathlib import Path
import re
import textwrap
ROOT=Path(__file__).resolve().parents[1] / 'native'
SOURCE=ROOT.parent/'old-game/BlueGlassHD-2.2.1-win/game/ui/flowchart.rpy'

def declarations(source):
    values={}
    aliases={}
    for match in re.finditer(r'^init[^\n]* python:\s*\n',source,re.M):
        start=match.end()
        end=re.search(r'^\S',source[start:],re.M)
        block=source[start:start+end.start()] if end else source[start:]
        for node in ast.parse(textwrap.dedent(block)).body:
            if isinstance(node,ast.Assign) and len(node.targets)==1 and isinstance(node.targets[0],ast.Name):
                try:values[node.targets[0].id]=ast.literal_eval(node.value)
                except (ValueError,TypeError):pass
            if isinstance(node,ast.Expr) and isinstance(node.value,ast.Call):
                call=node.value
                if isinstance(call.func,ast.Attribute) and isinstance(call.func.value,ast.Name) and call.func.value.id=='FC_LABEL_TO_NODE' and call.func.attr=='update':
                    aliases.update(ast.literal_eval(call.args[0]))
    return values,aliases

def main():
    raw=SOURCE.read_bytes()
    values,aliases=declarations(raw.decode('utf-8-sig'))
    nodes=values['FLOWCHART_NODES']
    labels={}
    for n in nodes:
        for field in ('branch_label','seen_label'):
            if n.get(field):labels[n[field]]=n['id']
    labels.update(aliases)
    expected={'nodes':nodes,'edges':[{'from':a,'to':b,'kind':k} for a,b,k in values['FC_MASTER_EDGES']],
        'english':values['FC_EN_DETAILS'],'label_map':labels,'ending_badges':values['FC_ENDING_BADGES'],'cast_translations':values['FC_CAST_EN']}
    expected=json.loads(json.dumps(expected))  # JSON IR represents original literal tuples as arrays.
    native=json.loads((ROOT/'validation/chart-catalog.json').read_text(encoding='utf-8'))
    differences=[key for key,value in expected.items() if native.get(key)!=value]
    if native['unavailable_nodes']:differences.append('unavailable_nodes')
    report={'source_id':native['source_id'],'reference_sha256':hashlib.sha256(raw).hexdigest(),
        'nodes':len(nodes),'edges':len(expected['edges']),'english_details':len(expected['english']),
        'label_mappings':len(labels),'epilogue_aliases':len(aliases),'cast_translations':len(values['FC_CAST_EN']),
        'ending_badges':len(values['FC_ENDING_BADGES']),'differences':differences,
        'scope':'Full literal data, topology, label callbacks map, cast and badges only; not actual reference UI rendering, transition timing, whole-game behavior or Vita runtime validation.'}
    (ROOT/'validation/chart-comparison.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(report,indent=2))
    if differences:raise ValueError('Chart reference mismatch: '+', '.join(differences))
if __name__=='__main__':main()
