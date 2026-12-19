"""Full literal heroine metadata comparison; no reference code execution."""
import ast
import hashlib
import json
from pathlib import Path
import re
import textwrap
ROOT=Path(__file__).resolve().parents[1] / 'native'
GAME=ROOT.parent/'old-game/BlueGlassHD-2.2.1-win/game'
def literals(path):
    source=path.read_text(encoding='utf-8-sig');values={}
    for match in re.finditer(r'^init[^\n]* python:\s*\n',source,re.M):
        end=re.search(r'^\S',source[match.end():],re.M)
        block=source[match.end():match.end()+end.start()] if end else source[match.end():]
        for node in ast.parse(textwrap.dedent(block)).body:
            if isinstance(node,ast.Assign) and len(node.targets)==1 and isinstance(node.targets[0],ast.Name):
                try:values[node.targets[0].id]=ast.literal_eval(node.value)
                except (ValueError,TypeError):pass
    return values

def main():
    data=literals(GAME/'ui/screens.rpy');engine=literals(GAME/'core/engine_state.rpy')
    native=json.loads((ROOT/'validation/affection-native.json').read_text(encoding='utf-8'))
    groups=data['NEAR_HEROINE_PROFILES']+data['FAR_HEROINE_PROFILES']
    differences=[];expected_endings=[]
    for i,(key,zh,en,var,color,endings) in enumerate(groups):
        n=native['heroines'][i];maximum,warm=data['HEROINE_AFFECTION_SPEC'][var]
        expected={'key':key,'chinese':zh,'english':en.title(),'variable':var,'color':color,'maximum':maximum,'warm_threshold':warm,'endings':list(range(len(expected_endings),len(expected_endings)+len(endings)))}
        if n!=expected:differences.append('heroine:'+key)
        for flag,label,zh_label,en_label in endings:
            e=native['endings'][len(expected_endings)]
            expected_endings.append((flag,label))
            if {k:e[k] for k in ('flag','label','chinese','english','heroine')}!={'flag':flag,'label':label,'chinese':zh_label,'english':en_label,'heroine':i}:differences.append('ending:'+flag)
    if expected_endings!=[(flag,label) for flag,label,_ in engine['CANONICAL_ENDINGS']]:differences.append('canonical-ending-order')
    chart=json.loads((ROOT/'local-data/story.json').read_text(encoding='utf-8'))['metadata']['FLOWCHART_NODES']
    nodes={n['id']:n for n in chart}
    for e in native['endings']:
        if nodes[e['node']]['seen_label']!=e['label']:differences.append('ending-chart-node:'+e['flag'])
    portrait_count=0
    manifest=json.loads((ROOT/'local-data/assets.json').read_text(encoding='utf-8'))
    entries={entry['path']:entry for entry in manifest['files']}
    for key,*_ in groups:
        for mode in ('norm','warm'):
            relative=f'gui/portraits/{key}_{mode}.png'
            source=(GAME/relative).read_bytes()
            local=(ROOT/'local-data'/relative).read_bytes()
            checksum=hashlib.sha256(source).hexdigest()
            if source!=local or entries.get(relative,{}).get('sha256')!=checksum:differences.append('portrait:'+relative)
            portrait_count+=1
    hashes={relative:hashlib.sha256((GAME/relative).read_bytes()).hexdigest() for relative in ('ui/screens.rpy','core/engine_state.rpy')}
    report={'source_id':native['source_id'],'heroines':len(groups),'endings':len(expected_endings),'portrait_assets':portrait_count,'reference_sha256':hashes,'differences':differences,'scope':'Literal heroine/endings/caps/thresholds/order plus chart targets only; not actual policy/UI/device acceptance.'}
    (ROOT/'validation/affection-data-comparison.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(json.dumps(report,indent=2))
    if differences:raise ValueError('Affection literal mismatch: '+', '.join(differences))
if __name__=='__main__':main()
