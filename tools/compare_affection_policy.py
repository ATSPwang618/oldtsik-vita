"""Compare actually executed original affection helpers/screen expressions with native states."""
import hashlib
import json
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1] / 'native'
def main():
    native=json.loads((ROOT/'validation/affection-native.json').read_text(encoding='utf-8'))
    reference=json.loads((ROOT/'validation/affection-reference.json').read_text(encoding='utf-8'))
    differences=[]
    for a,b in zip(native['cases'],reference['cases']):
        if a!=b:differences.append(a['id']+':'+str(a['live']))
    if len(native['cases'])!=len(reference['cases']):differences.append('row count')
    original=ROOT.parent/'old-game/BlueGlassHD-2.2.1-win/game'
    for relative,checksum in reference['reference_source_sha256'].items():
        if hashlib.sha256((original/relative).read_bytes()).hexdigest()!=checksum:differences.append('source:'+relative)
    validation=(ROOT/'validation').resolve()
    for path in [reference['savedir'],str(Path(reference['gamedir'])/'saves'),*reference['extra_savedirs']]:
        if not Path(path).resolve().is_relative_to(validation):raise ValueError('Unsafe oracle save path: '+path)
    if reference['save_persistent']:raise ValueError('Oracle persistent writes enabled')
    report={'source_id':native['source_id'],'reference_runtime':reference['runtime'],'synthetic_progression_states':len(native['cases'])//2,
        'live_and_menu_rows':len(native['cases']),'heroine_state_comparisons':len(native['cases'])*5,'differences':differences,
        'reference_source_sha256':reference['reference_source_sha256'],'save_isolation':{k:reference[k] for k in ['basedir','gamedir','savedir','extra_savedirs','save_persistent']},
        'scope':'Actual original get_heroine_affection/is_ending_cleared/ending count/Eclipse functions and copied original screen portrait/bar expressions under synthetic state inputs; not pixel/UI/full-route/Vita equivalence.'}
    (ROOT/'validation/affection-policy-comparison.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(json.dumps(report,indent=2))
    if differences:raise ValueError('Affection oracle differences: '+', '.join(differences))
if __name__=='__main__':main()
