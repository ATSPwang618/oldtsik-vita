"""Execute bundled PushMove geometry with recording stubs, never launch Ren'Py."""
import ast
from hashlib import sha256
import json
from pathlib import Path
import re
from types import SimpleNamespace


ROOT = Path(__file__).resolve().parents[1]
REFERENCE = ROOT / 'old-game/BlueGlassHD-2.2.1-win'


class Transition:
    def __init__(self, time, **kwargs):
        self.delay = time


class Widget:
    def __init__(self, name):
        self.name = name

    def subsurface(self, crop, **kwargs):
        return self.name, crop


class RecordingRender:
    def __init__(self, width, height):
        self.blits = []

    def blit(self, region, pos, **kwargs):
        scene, crop = region
        self.blits.append({'scene': scene, 'crop': crop, 'destination': pos})


def main():
    transition = REFERENCE / 'renpy/display/transition.py'
    helper = REFERENCE / 'game/core/stage_engine.rpy'
    tree = ast.parse(transition.read_text(encoding='utf-8'))
    names = {'PushMove', 'interpolate_tuple'}
    selected = [node for node in tree.body if isinstance(node, (ast.ClassDef, ast.FunctionDef)) and node.name in names]
    assert {node.name for node in selected} == names
    # Only the exact transition class and interpolation function; mock the two
    # rendering calls to record rectangular crops and destinations.
    scope = dict(Transition=Transition, render=lambda widget, *_: widget,
                 renpy=SimpleNamespace(game=SimpleNamespace(less_updates=False),
                 display=SimpleNamespace(render=SimpleNamespace(Render=RecordingRender, redraw=lambda *_: None))))
    exec(compile(ast.Module(body=selected, type_ignores=[]), str(transition), 'exec'), scope)
    rows = []
    for width, height in [(1920, 1080), (960, 540), (960, 544)]:
        for direction in ('left', 'right', 'up', 'down'):
            for progress in (0.0, 0.125, 0.349, 0.3496, 0.5, 0.75, 0.999):
                push = scope['PushMove'](1.0, 'push' + direction, old_widget=Widget('old'), new_widget=Widget('new'))
                rendered = push.render(width, height, progress, progress)
                axis = 0 if direction in ('left', 'right') else 1
                extent = (width, height)[axis]
                leading = direction in ('left', 'up')
                split = round(extent * (1 - progress if leading else progress))
                order = ('old', 'new') if leading else ('new', 'old')
                expected = [(order[0], 0, split), (order[1], split, extent-split)]
                observed = sorted([(b['scene'], b['destination'][axis], b['crop'][axis+2]) for b in rendered.blits],
                                  key=lambda row: (row[1], order.index(row[0])))
                assert observed == expected, (width, height, direction, progress, expected, observed)
                rows.append({'canvas': [width,height], 'direction': direction, 'progress': progress, 'blits': rendered.blits})
            assert push.render(width,height,1.0,1.0).name == 'new'
    sites = []
    for path in sorted((REFERENCE / 'game/story').glob('*.rpy')):
        for i, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
            name = re.search(r'\b([lrtb]scroll_(?:fst|mid|slw))\b', line)
            if name:
                sites.append({'file': path.name, 'line': i, 'transition': name[1]})
    print(json.dumps({'scope':'Executed local original PushMove source with recording render stubs. This is a geometry oracle, not RenPy renderer output or a launch of the original game.',
                      'source_sha256': {p.relative_to(REFERENCE).as_posix(): sha256(p.read_bytes()).hexdigest() for p in (transition, helper)},
                      'geometry_cases': rows, 'story_sites': sites}, indent=2))


if __name__ == '__main__':
    main()
