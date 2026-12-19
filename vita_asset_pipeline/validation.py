"""Validate IR/resource closure for a prepared local data directory."""
from pathlib import Path
import argparse
import json

ROOT = Path(__file__).resolve().parents[1] / 'native'


def validate(data):
    data = Path(data)
    program = json.loads((data / 'story.json').read_text(encoding='utf-8'))
    errors, refs, optional = [], set(), []
    masks = 'gui/transitions/bands-v1.bin'
    refs.add(masks)
    mask_data = (data / masks).read_bytes() if (data / masks).is_file() else b''
    if len(mask_data) != 9848 or mask_data[:8] != b'BGMSK01\0':
        errors.append(f'Missing or invalid {masks}; rebuild with python -m vita_asset_pipeline')
    for title in ('gui/title-handheld-eclipse.png', 'gui/title-handheld-corona.png'):
        refs.add(title)
        if not (data / title).is_file():
            errors.append(f'Missing {title}; rebuild with python -m vita_asset_pipeline')
    for row in program['ops']:
        op = row['op']
        if op['kind'] != 'command':
            continue
        name, args = op['name'], op['args']
        value = lambda i: args[i].get('value') if len(args) > i else None
        kind = {'tsuki_bg': 'bg', 'tsuki_cg': 'cg', 'tsuki_word_bg': 'word', 'tsuki_ld': 'tachi'}.get(name)
        if kind:
            asset = value(1 if kind == 'tachi' else 0)
            rel = f'images/{kind}/{asset}.png'
            refs.add(rel)
            if not (data / rel).is_file():
                errors.append(f"{row['file']}:{row['line']} missing {rel}")
        if name.startswith('tsuki_play_'):
            stem = value(0)
            found = next((f'audio/{stem}.{ext}' for ext in ('wav', 'flac', 'ogg', 'mp3')
                          if (data / f'audio/{stem}.{ext}').is_file()), None)
            if found:
                refs.add(found)
            else:
                optional.append(stem)
    for node in program['metadata']['FLOWCHART_NODES']:
        if node['branch_label'] not in program['labels']:
            errors.append('Chart missing target ' + node['id'])
        if node['seen_label'] not in program['labels']:
            errors.append('Chart missing seen label ' + node['id'])
    for row in program['ops']:
        op = row['op']
        targets = ([op['target']] if op['kind'] in ('jump', 'call', 'branch')
                   else [item['target'] for item in op['items']] if op['kind'] == 'choice' else [])
        for target in targets:
            if not 0 <= target < len(program['ops']):
                errors.append('Bad target ' + repr(row))
    report = {
        'source_id': program['source_id'], 'labels': len(program['labels']),
        'commands': len(program['ops']), 'required_assets': len(refs),
        'missing_optional_audio': sorted(set(optional)), 'errors': errors,
        'scope': 'Static source/asset closure only; no gameplay equivalence implied.',
    }
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--data-dir', type=Path, default=ROOT / 'local-data')
    parser.add_argument('--report', type=Path, default=ROOT / 'validation/closure.json')
    args = parser.parse_args()
    report = validate(args.data_dir)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding='utf-8')
    print(json.dumps(report, indent=2, ensure_ascii=False))
    if report['errors']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
