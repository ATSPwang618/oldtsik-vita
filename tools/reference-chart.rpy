## Only copied into the isolated validation reference runtime. Original game is never edited.
init 1000 python:
    import os as _chart_os
    import json as _chart_json
    import hashlib as _chart_hashlib
    def _capture_native_chart_policy():
        out = _chart_os.path.abspath(_chart_os.path.join(config.basedir, ".."))
        gamedir = _chart_os.path.abspath(config.gamedir)
        assert gamedir == _chart_os.path.join(_chart_os.path.abspath(config.basedir), "game")
        validation_root = _chart_os.path.normcase(_chart_os.path.abspath(out))
        for save_path in [config.savedir, _chart_os.path.join(config.gamedir,"saves")] + list(config.extra_savedirs):
            resolved = _chart_os.path.normcase(_chart_os.path.abspath(save_path))
            assert _chart_os.path.commonpath([validation_root,resolved]) == validation_root, save_path
        assert not _chart_os.path.islink(gamedir)
        saved_flags = {k:getattr(persistent,k,0) for k,_,_ in CANONICAL_ENDINGS}
        saved_seen = persistent._seen_ever
        saved_master = persistent.unlock_all_routes
        saved_node = store.current_fc_node_id
        saved_name = store.save_name
        rows = []
        try:
            with open(_chart_os.path.join(out,"chart-policy-cases.json"),encoding="utf-8") as f:
                cases = _chart_json.load(f)
            for case in cases:
                for key in saved_flags:
                    setattr(persistent,key,case["flags"].get(key,0))
                persistent.unlock_all_routes = case["master"]
                persistent._seen_ever = {label:True for label in case["seen"]}
                rows.append({"id":case["id"],"unlocked":[bool(is_fc_node_unlocked(n)) for n in FLOWCHART_NODES],"cleared_count":get_cleared_endings_count()})
            persistent.unlock_all_routes = True
            missing = dict(FLOWCHART_NODES[1])
            missing["seen_label"] = "native_reference_missing_label"
            unavailable = bool(is_fc_node_unlocked(missing))
            trackers = {}
            for label in FC_LABEL_TO_NODE:
                _tsuki_track_flowchart_label(label,False)
                trackers[label] = store.current_fc_node_id
            source_hashes = {}
            for relative in ["ui/flowchart.rpy", "core/engine_state.rpy"]:
                with open(_chart_os.path.join(config.gamedir,relative),"rb") as f:
                    source_hashes[relative] = _chart_hashlib.sha256(f.read()).hexdigest()
            result = {"reference_source_sha256":source_hashes,"cases":rows,"unavailable_with_master":unavailable,"label_callbacks":trackers,
                "runtime":renpy.version(),"basedir":config.basedir,"gamedir":config.gamedir,"savedir":config.savedir,
                "extra_savedirs":config.extra_savedirs,"save_persistent":config.save_persistent}
            with open(_chart_os.path.join(out,"chart-policy-reference.json"),"w",encoding="utf-8") as f:
                _chart_json.dump(result,f,ensure_ascii=False,indent=2)
        finally:
            for key,value in saved_flags.items():
                setattr(persistent,key,value)
            persistent._seen_ever = saved_seen
            persistent.unlock_all_routes = saved_master
            store.current_fc_node_id = saved_node
            store.save_name = saved_name

testsuite native_chart_reference:
    testcase policy_and_callbacks:
        pause until screen "main_menu" timeout 20.0
        run Function(_capture_native_chart_policy)
