## Execute original audio helper bodies with controlled loadability and observed play calls.
## This is not an audible playback/decoder/timing test. Copied only into validation.
init 1000 python:
    import json as _audio_json
    import os as _audio_os
    import hashlib as _audio_hashlib

    def _capture_native_audio_resolution():
        validation = _audio_os.path.normcase(_audio_os.path.realpath(_audio_os.path.join(config.basedir, "..")))
        for path in [config.basedir, config.gamedir, config.savedir, _audio_os.path.join(config.gamedir, "saves")] + list(config.extra_savedirs):
            resolved = _audio_os.path.normcase(_audio_os.path.realpath(path))
            assert _audio_os.path.commonpath([validation, resolved]) == validation, path
        assert not config.save_persistent
        with open(_audio_os.path.join(validation, "audio-resolution-cases.json"), "rb") as f:
            case_bytes = f.read()
        cases = _audio_json.loads(case_bytes)
        case_hash = _audio_hashlib.sha256(case_bytes).hexdigest()
        old_loadable, old_play, old_is_playing = renpy.loadable, renpy.music.play, renpy.music.is_playing
        old_rr = store._tsuki_se_rr_idx
        rows = []
        try:
            for case in cases:
                available = set(case["available"])
                calls = []
                def loadable(path):
                    return path in available
                def play(path, **kwargs):
                    calls.append(dict(path=path, **kwargs))
                renpy.loadable = loadable
                renpy.music.play = play
                renpy.music.is_playing = lambda channel: False
                store._tsuki_se_rr_idx = 0
                if case["kind"] == "music":
                    resolved = tsuki_bgm_path(case["asset"])
                    tsuki_play_bgm(case["asset"])
                elif case["kind"] == "ambient":
                    resolved = tsuki_se_path(case["asset"])
                    tsuki_play_ambient(case["asset"])
                else:
                    resolved = tsuki_se_path(case["asset"])
                    tsuki_play_se(case["asset"])
                rows.append({"id":case["id"], "resolved":resolved, "calls":calls})
        finally:
            renpy.loadable, renpy.music.play, renpy.music.is_playing = old_loadable, old_play, old_is_playing
            store._tsuki_se_rr_idx = old_rr
        relative = "core/engine_state.rpy"
        with open(_audio_os.path.join(config.gamedir, relative), "rb") as f:
            checksum = _audio_hashlib.sha256(f.read()).hexdigest()
        result = {"runtime":renpy.version(), "cases":rows, "cases_sha256":case_hash, "source_sha256":{relative:checksum},
            "basedir":config.basedir, "gamedir":config.gamedir, "savedir":config.savedir,
            "extra_savedirs":list(config.extra_savedirs), "save_persistent":config.save_persistent,
            "scope":"Actual original helper execution with intercepted loadable/play/is_playing calls. Canonical IDs used by converted story; not sound output, decoder behavior, busy SFX pool, fade envelopes or Vita validation."}
        with open(_audio_os.path.join(validation, "audio-resolution-reference.json"), "w", encoding="utf-8") as f:
            _audio_json.dump(result, f, ensure_ascii=False, indent=2)

testsuite native_audio_resolution:
    testcase original_helper_format_choices:
        pause until screen "main_menu" timeout 20.0
        run Function(_capture_native_audio_resolution)
