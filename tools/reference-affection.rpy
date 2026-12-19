## Validation-only original affection function/screen-expression oracle.
init 1001 python:
    import os as _aff_os
    import json as _aff_json
    import hashlib as _aff_hash
    def _capture_native_affection_policy():
        out=_aff_os.path.abspath(_aff_os.path.join(config.basedir,".."))
        validation_root=_aff_os.path.normcase(out)
        for save_path in [config.savedir,_aff_os.path.join(config.gamedir,"saves")]+list(config.extra_savedirs):
            resolved=_aff_os.path.normcase(_aff_os.path.abspath(save_path))
            assert _aff_os.path.commonpath([validation_root,resolved])==validation_root,save_path
        profiles=NEAR_HEROINE_PROFILES+FAR_HEROINE_PROFILES
        saved_scores={p[3]:getattr(store,p[3],0) for p in profiles}
        saved_flags={k:getattr(persistent,k,0) for k,_,_ in CANONICAL_ENDINGS}
        saved_seen=persistent._seen_ever
        saved_master=persistent.unlock_all_routes
        rows=[]
        try:
            with open(_aff_os.path.join(out,"affection-policy-cases.json"),encoding="utf-8") as f:
                cases=_aff_json.load(f)
            for case in cases:
                for var in saved_scores:
                    setattr(store,var,case['scores'].get(var,0))
                for flag in saved_flags:
                    setattr(persistent,flag,case['flags'].get(flag,0))
                persistent._seen_ever={label:True for label in case['seen']}
                persistent.unlock_all_routes=case['master']
                for live in [False,True]:
                    states=[]
                    for key,zh,en,var,color,endings in profiles:
                        hval=get_heroine_affection(var) if live else 0
                        hmax,hwarm=HEROINE_AFFECTION_SPEC[var]
                        any_clr=bool(persistent.unlock_all_routes or any(is_ending_cleared(pv,sl) for pv,sl,_,_ in endings))
                        state={'value':hval,'live':live,'warm':bool(hval>=hwarm or any_clr),'fraction':min(1.0,hval/float(hmax)),
                            'endings':[bool(persistent.unlock_all_routes or is_ending_cleared(pv,sl)) for pv,sl,_,_ in endings]}
                        states.append({'key':key,'state':state})
                    rows.append({'id':case['id'],'live':live,'profiles':states,'cleared_count':get_cleared_endings_count(),'eclipse':bool(is_tsukishoku_unlocked())})
            hashes={}
            for relative in ['ui/screens.rpy','core/engine_state.rpy']:
                with open(_aff_os.path.join(config.gamedir,relative),'rb') as f:
                    hashes[relative]=_aff_hash.sha256(f.read()).hexdigest()
            result={'cases':rows,'reference_source_sha256':hashes,'runtime':renpy.version(),
                'basedir':config.basedir,'gamedir':config.gamedir,'savedir':config.savedir,'extra_savedirs':config.extra_savedirs,'save_persistent':config.save_persistent}
            with open(_aff_os.path.join(out,'affection-reference.json'),'w',encoding='utf-8') as f:
                _aff_json.dump(result,f,ensure_ascii=False,indent=2)
        finally:
            for var,value in saved_scores.items():setattr(store,var,value)
            for flag,value in saved_flags.items():setattr(persistent,flag,value)
            persistent._seen_ever=saved_seen
            persistent.unlock_all_routes=saved_master

testsuite native_affection_reference:
    testcase heroine_states:
        pause until screen "main_menu" timeout 20.0
        run Function(_capture_native_affection_policy)
