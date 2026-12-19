## Instrumentation for the isolated local Ren'Py runtime only.
init 1010 python:
    import os as _nvl_os
    import json as _nvl_json
    config.save_persistent = False
    config.autosave_on_choice = False
    config.autosave_on_quit = False
    _preferences.transitions = 2
    _preferences.show_empty_window = True
    persistent.enable_nvl_ctc = False
    _native_nvl_rows = []
    _native_nvl_probe = None

    def _native_nvl_observe():
        tag = store._native_nvl_probe
        if tag is None:
            return
        iface = renpy.game.interface
        trans = iface.ongoing_transition.get(None)
        duration = getattr(trans, 'delay', None)
        if trans is None:
            return
        current = renpy.get_screen('nvl', layer='screens')
        old = iface.transition_from.get(None)
        old_layers = getattr(old, 'layers', {})
        old_nvl = []
        if 'screens' in old_layers:
            def visit(widget):
                if hasattr(widget, 'screen_name') and tuple(widget.screen_name) == ('nvl',):
                    old_nvl.append(len(widget.scope.get('dialogue', [])))
            old_layers['screens'].visit_all(visit)
        store._native_nvl_rows.append(dict(tag=tag, whole_transition=type(trans).__name__, duration=duration,
                    layer_transitions=sorted(str(k) for k in iface.ongoing_transition if k is not None),
                    old_dialogue_counts=old_nvl, current_dialogue_count=(len(current.scope.get('dialogue', [])) if current is not None else None),
                    nvl_list_count=len(nvl_list), window=bool(store._window)))

    config.interact_callbacks.append(_native_nvl_observe)

    def _native_nvl_assert_isolated():
        root = _nvl_os.path.normcase(_nvl_os.path.realpath(_nvl_os.path.join(config.basedir, '..')))
        locations = [config.savedir, _nvl_os.path.join(config.gamedir, 'saves')] + list(config.extra_savedirs)
        for path in locations:
            assert _nvl_os.path.commonpath([root, _nvl_os.path.normcase(_nvl_os.path.realpath(path))]) == root, path
        assert not config.save_persistent
        assert _nvl_os.path.basename(config.basedir) == 'reference-runtime'

label native_nvl_compositing_probe:
    $ _native_nvl_assert_isolated()
    $ persistent.aspect_mode = '4x3_ambient'
    $ tsuki_solid('#000000', 'nowaitdisp')
    n "Reference NVL retained.{nw=0.1}"
    $ _native_nvl_probe = 'retain-dissolve'
    $ tsuki_solid('#220044', 'crossfade_fst')
    $ _native_nvl_probe = 'retain-layered'
    $ tsuki_solid('#330044', 'lcartain_fst')
    $ _native_nvl_probe = 'retain-cut'
    $ tsuki_solid('#440044', 'nowaitdisp')
    $ _native_nvl_probe = None
    n "Reference NVL clear for dissolve.{nw=0.1}"
    nvl clear
    $ _native_nvl_probe = 'clear-dissolve'
    $ tsuki_solid('#550044', 'crossfade_fst')
    $ _native_nvl_probe = None
    n "Reference NVL clear for directional.{nw=0.1}"
    nvl clear
    $ _native_nvl_probe = 'clear-layered'
    $ tsuki_solid('#660044', 'lcartain_fst')
    $ _native_nvl_probe = None
    $ persistent.aspect_mode = '16x9_full'
    n "Reference NVL clear for full directional.{nw=0.1}"
    nvl clear
    $ _native_nvl_probe = 'clear-full-directional'
    $ tsuki_solid('#770044', 'lcartain_fst')
    $ _native_nvl_probe = None
    python:
        with open(_nvl_os.environ['BG_NVL_RESULT'], 'w', encoding='utf-8') as f:
            _nvl_json.dump(_native_nvl_rows, f, indent=2)
    show screen native_nvl_compositing_done
    $ renpy.pause(5.0)
    return

screen native_nvl_compositing_done():
    text 'done'

testsuite native_nvl_compositing:
    testcase observations:
        pause until screen "main_menu" timeout 20.0
        run Start("native_nvl_compositing_probe")
        pause until screen "native_nvl_compositing_done" timeout 30.0
        assert screen "native_nvl_compositing_done"
