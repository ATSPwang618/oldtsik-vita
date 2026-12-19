## Isolated reference instrumentation only; copied into validation/reference-runtime/game.
init 999 python:
    import json as _branch_json
    import os as _branch_os
    import hashlib as _branch_hashlib

    config.save_persistent = False
    config.save_directory = "BlueGlassNativeBranchTrace"
    _preferences.fullscreen = False
    _preferences.text_cps = 0
    _preferences.transitions = 0
    persistent.enable_cinematic_motion = False
    persistent.enable_nvl_ctc = False
    _branch_rows = []
    _branch_choices = []
    _branch_selected_index = int(_branch_os.environ.get("BG_NATIVE_BRANCH_INDEX", "2"))
    if _branch_selected_index not in (0, 1, 2):
        raise ValueError("BG_NATIVE_BRANCH_INDEX must be 0, 1, or 2")
    # Captions from the actual f24 source menu, independent of converted IR.
    _branch_selected_caption = ("１、到走廊再考虑吧。", "２、去食堂吃吧。", "３、留在教室里吃午饭。")[ _branch_selected_index ]

    class NativeBranchTraceNVL(TsukiNVLCharacter):
        def do_display(self, who, what, multiple=None, retain=None, **kwargs):
            _branch_rows.append({
                "text": what,
                "stage": {
                    "kind": store._stage_kind,
                    "name": store._stage_name,
                    "slots": {k: v for k, v in store._stage_slots.items() if v},
                    "monochrome": store._stage_monocro,
                },
                "vars": {k: getattr(store, k) for k in TSUKI_LOCAL_STORY_VARS},
            })
            return super().do_display(who, what, multiple=multiple, retain=retain, **kwargs)

    def _branch_assert_isolation():
        validation = _branch_os.path.normcase(_branch_os.path.realpath(_branch_os.path.join(config.basedir, "..")))
        paths = [config.basedir, config.gamedir, config.savedir, _branch_os.path.join(config.gamedir, "saves")]
        paths += list(config.extra_savedirs)
        paths += [_branch_os.environ["BG_NATIVE_BRANCH_TRACE"]]
        for path in paths:
            resolved = _branch_os.path.normcase(_branch_os.path.realpath(path))
            assert _branch_os.path.commonpath([validation, resolved]) == validation, path
        assert not config.save_persistent

    n = NativeBranchTraceNVL(None)

    def _branch_record_choice():
        screen = renpy.get_screen("choice")
        assert screen is not None
        _branch_choices.append([item.caption for item in screen.scope["items"]])

    def _write_native_branch_trace():
        path = _branch_os.environ.get("BG_NATIVE_BRANCH_TRACE")
        if not path:
            raise RuntimeError("BG_NATIVE_BRANCH_TRACE is required")
        _branch_assert_isolation()
        source_hashes = {}
        for directory in ["story", "core", "ui"]:
            for filename in sorted(_branch_os.listdir(_branch_os.path.join(config.gamedir, directory))):
                if filename.endswith(".rpy"):
                    relative = directory + "/" + filename
                    with open(_branch_os.path.join(config.gamedir, relative), "rb") as source:
                        source_hashes[relative] = _branch_hashlib.sha256(source.read()).hexdigest()
        result = {
            "version": 1, "start_label": "f21", "choice_indices": [_branch_selected_index],
            "texts": _branch_rows, "choices": _branch_choices,
            "runtime": renpy.version(), "reference_source_sha256": source_hashes,
            "basedir": config.basedir, "gamedir": config.gamedir,
            "savedir": config.savedir, "extra_savedirs": list(config.extra_savedirs),
            "save_persistent": config.save_persistent,
        }
        with open(path, "w", encoding="utf-8") as f:
            _branch_json.dump(result, f, ensure_ascii=False, indent=2)

testsuite native_reference_branch:
    testcase choose_branch_then_reach_next_choice:
        pause until screen "main_menu" timeout 20.0
        run Function(_branch_assert_isolation)
        run Start("f21")
        advance until screen "choice" timeout 120.0
        assert screen "choice"
        run Function(_branch_record_choice)
        click text _branch_selected_caption
        advance until screen "choice" timeout 120.0
        assert screen "choice"
        run Function(_branch_record_choice)
        run Function(_write_native_branch_trace)
