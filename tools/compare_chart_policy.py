"""Compare native chart policy/callbacks with the isolated actual Ren'Py oracle output."""
import json
import hashlib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1] / 'native'
def main():
    native=json.loads((ROOT/'validation/chart-policy-native.json').read_text(encoding='utf-8'))
    reference=json.loads((ROOT/'validation/chart-policy-reference.json').read_text(encoding='utf-8'))
    catalog=json.loads((ROOT/'validation/chart-catalog.json').read_text(encoding='utf-8'))
    differences=[]
    original=ROOT.parent/'old-game/BlueGlassHD-2.2.1-win/game'
    for relative,checksum in reference['reference_source_sha256'].items():
        if hashlib.sha256((original/relative).read_bytes()).hexdigest()!=checksum:
            differences.append('reference copy source hash: '+relative)
    if native['cases']!=reference['cases']:differences.append('unlock vectors / cleared counts')
    if native['unavailable_with_master']!=reference['unavailable_with_master']:differences.append('availability before master')
    if catalog['label_map']!=reference['label_callbacks']:differences.append('actual label callback results')
    validation=(ROOT/'validation').resolve()
    for path in [reference['savedir'],str(Path(reference['gamedir'])/'saves'),*reference['extra_savedirs']]:
        resolved=Path(path).resolve()
        if not resolved.is_relative_to(validation):raise ValueError('Reference save isolation failed: '+path)
    if reference['save_persistent']:raise ValueError('Reference persistent writes enabled')
    report={'source_id':native['source_id'],'reference_runtime':reference['runtime'],'scenarios':len(native['cases']),
        'node_unlock_checks':len(native['cases'])*len(catalog['nodes']),'actual_label_callback_checks':len(reference['label_callbacks']),
        'availability_before_master':not reference['unavailable_with_master'],'differences':differences,
        'reference_source_sha256':reference['reference_source_sha256'],
        'save_isolation':{key:reference[key] for key in ['basedir','gamedir','savedir','extra_savedirs','save_persistent']},
        'scope':'Actual reference is_fc_node_unlocked/get_cleared_endings_count and label callback execution under synthetic progression states. Not all real routes, dispatcher/audio/visual equivalence or Vita execution.'}
    (ROOT/'validation/chart-policy-comparison.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(report,indent=2))
    if differences:raise ValueError('Reference policy differences: '+', '.join(differences))
if __name__=='__main__':main()
