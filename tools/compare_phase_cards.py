"""Read-only inventory of chapter-card cues and named resources in the local reference."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'old-game/BlueGlassHD-2.2.1-win'
LOCAL = ROOT / 'native/local-data'


def main():
    helper = REF / 'game/core/stage_engine.rpy'
    warper = REF / 'renpy/common/000atl.rpy'
    helper_text = helper.read_text(encoding='utf-8')
    warper_text = warper.read_text(encoding='utf-8')
    assert 'easein 0.55 alpha 1.0' in helper_text
    assert 'return math.cos((1.0 - x) * math.pi / 2.0)' in warper_text
    captures = {}
    for side, bg, title, next_side in [('left', 'lcartain_fst', 'rcartain_fst', 'right'),
                                       ('right', 'rcartain_fst', 'lcartain_fst', 'center')]:
        block = helper_text.split(f'label tsuki_{side}_phase:', 1)[1].split(f'label tsuki_{next_side}_phase:', 1)[0]
        steps = ['nvl clear', f'tsuki_cg(phase_bg, "{bg}")', 'renpy.show("phase_a"',
                 f'_apply_trans("{title}")', 'renpy.show("phase_b"', 'renpy.pause(2.2)',
                 'renpy.hide("phase_a")', 'renpy.hide("phase_b")',
                 'tsuki_solid("#000000", "crossfade_fst")', 'renpy.pause(0.35)']
        cursor = 0
        for step in steps:
            cursor = block.index(step, cursor) + len(step)
        captures[side] = steps
    assert 'call tsuki_right_phase' in helper_text.split('label tsuki_center_phase:', 1)[1]
    sites, assignments = [], {}
    for path in sorted((REF/'game/story').glob('*.rpy')):
        for line_num, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
            site = re.fullmatch(r'\s*call tsuki_(left|right|center)_phase\s*', line)
            if site:
                sites.append({'file': path.name, 'line': line_num, 'side': site[1]})
            item = re.fullmatch(r'\s*\$ (phase_bg|phase_title_a|phase_title_b)\s*=\s*"([^"\n]+)"\s*', line)
            if item:
                assignments.setdefault(item[1], set()).add(item[2])
    assets = {}
    for layer, names in assignments.items():
        kind = ('bg','cg') if layer == 'phase_bg' else ('word',)
        paths = {name:[f'images/{k}/{name}.png' for k in kind if (LOCAL/f'images/{k}/{name}.png').is_file()] for name in sorted(names)}
        assert all(paths.values()), {name for name, paths in paths.items() if not paths}
        assets[layer] = paths
    print(json.dumps({'scope':'Local chapter helper/ATL source and layer resource inventory; no original game execution.',
                      'source_sha256':{p.relative_to(REF).as_posix():sha256(p.read_bytes()).hexdigest() for p in (helper,warper)},
                      'call_counts':Counter(site['side'] for site in sites), 'sites':sites,
                      'source_operations':captures,'local_layer_resources':assets},indent=2))


if __name__ == '__main__':
    main()
