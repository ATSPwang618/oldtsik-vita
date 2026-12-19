"""Make a local text-only overlay from the original and Hawkwin ONS scripts."""
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import subprocess

LABEL = re.compile(r'^\s*\*([a-zA-Z0-9_]+)\s*(?:;.*)?$')
CJK = re.compile(r'[\u3400-\u9fff]')
HUNK = re.compile(rb'^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@', re.M)
WRAPPER = re.compile(r'^((?:\{(?:color=#[0-9a-fA-F]{6}|vspace=\d+)\})*)([^{}\n]+)((?:\{/color\}|\{w(?:=[\d.]+)?\})*)$')


def labels(lines):
    section = None
    for text in lines:
        match = LABEL.fullmatch(text)
        if match:
            section = match[1].lower()
        yield section


def prose(line):
    # Whole physical ONS line only. Commands (including if/select/textgosub),
    # click/page markers, variables and line joins are not copied into Rust.
    s = line.strip()
    if not s or not CJK.search(s) or not re.match(r'^[\u3400-\u9fff「『（…—―？！　]', s):
        return None
    if any(c in s for c in '\\/@{}[]<>%$~^`|*;"'):
        return None
    return s


def native_text(raw):
    m = WRAPPER.fullmatch(raw)
    if not m:
        return None
    prefix, body, suffix = m.groups()
    indent = body[:len(body)-len(body.lstrip())]
    return prefix + indent, body.strip(), suffix


def ons_prose(line):
    s = line.strip()
    marker = s[-1:] if s.endswith(('\\', '@')) else ''
    body = prose(s[:-1] if marker else s)
    return (body, marker) if body else None


SELECT = re.compile(r'\s*(select\s+)?"([^"\\]+)",\s*\*([a-zA-Z0-9_]+)\s*(,?)\s*', re.I)


def select_items(lines):
    owner = None
    continuation = False
    for line in lines:
        label = LABEL.fullmatch(line)
        if label and not label[1].lower().startswith('skip'):
            owner = label[1].lower()
        match = SELECT.fullmatch(line)
        if match and (match[1] or continuation) and owner and CJK.search(match[2]):
            yield owner, match[2].strip(), match[3].lower(), bool(match[1]), bool(match[4])
            continuation = bool(match[4])
        else:
            yield None
            continuation = False


def make_overlay(base, patched, story):
    base_raw, patch_raw, story_raw = (path.read_bytes() for path in (base, patched, story))
    lines = [raw.decode('gb18030').split('\n') for raw in (base_raw, patch_raw)]
    a, b = ([s.removesuffix('\r') for s in seq] for seq in lines)
    al, bl = list(labels(a)), list(labels(b))
    diff = subprocess.run(['git','diff','--no-index','--text','--no-color','--no-ext-diff','--unified=0','--',str(base),str(patched)],capture_output=True,check=False)
    if diff.returncode != 1:
        raise ValueError(f'Expected nonidentical readable ONS inputs: diff status {diff.returncode}')
    program = json.loads(story_raw)
    locations = defaultdict(list)
    menu_locations = defaultdict(list)
    section = None
    for index, row in enumerate(program['ops']):
        op = row['op']
        if op['kind'] == 'label':
            section = op['name'].lower()
        if op['kind'] == 'text' and (parts := native_text(op['text'])):
            locations[section, parts[1]].append((index, row, parts))
        if op['kind'] == 'choice':
            for item, option in enumerate(op['items']):
                target = program['ops'][option['target']]['op']
                if target['kind'] == 'jump':
                    label = program['ops'][target['target']]['op']
                    if label['kind'] == 'label':
                        menu_locations[section, option['caption'].strip(), label['name'].lower()].append((index,item,row,option))
    occurrences = Counter((l, parts[0]) for l, ln in zip(al,a) if (parts:=ons_prose(ln)))
    sa, sb = list(select_items(a)), list(select_items(b))
    menu_occurrences = Counter(x[:3] for x in sa if x is not None)
    counts = Counter(); changes = []; choices = []; audit = []
    for m in HUNK.finditer(diff.stdout):
        start_a, len_a, start_b, len_b = [int(x or 1) for x in m.groups()]
        if len_a != len_b or len_a == 0:
            counts['unpaired_original_lines'] += len_a
            counts['unpaired_patched_lines'] += len_b
            continue
        indices = list(zip(range(start_a-1,start_a-1+len_a),range(start_b-1,start_b-1+len_b)))
        for i,j in indices:
            left, right = sa[i], sb[j]
            if left is None and right is None:
                continue
            if not left or not right or (left[0],*left[2:]) != (right[0],*right[2:]):
                counts['select_structure_differs'] += 1; continue
            targets = menu_locations[left[:3]]
            if menu_occurrences[left[:3]] != 1 or len(targets) != 1:
                counts['select_no_unique_native_match'] += 1; continue
            index,item,row,option = targets[0]
            if left[1] == right[1]: continue
            choices.append({'pc':index,'item':item,'before':option['caption'],'after':right[1]})
            audit.append({'kind':'choice','pc':index,'item':item,'label':left[0],'jump_label':left[2],
                          'ons_line':i+1,'patch_line':j+1,'native_file':row['file'],'native_line':row['line']})
            counts['choices_applied'] += 1

        candidates = []
        for i,j in indices:
            old, new = ons_prose(a[i]), ons_prose(b[j]); section = al[i]
            if not old or not new or old[1] != new[1] or not section or section != bl[j]:
                counts['not_safe_prose'] += 1; continue
            original, replacement = old[0], new[0]
            targets = locations[section, original]
            if occurrences[section, original] != 1 or len(targets) > 1:
                counts['ambiguous'] += 1; continue
            if len(targets) != 1:
                counts['no_exact_native_match'] += 1; continue
            index,row,(prefix,_,suffix) = targets[0]
            candidates.append(({'pc':index,'before':row['op']['text'],'after':prefix+replacement+suffix},
                {'kind':'text','pc':index,'label':section,'ons_line':i+1,'patch_line':j+1,'native_file':row['file'],'native_line':row['line']}))
        # Whole aligned block, or nothing. No isolated partial replacement in a
        # larger edit, even if an individual old line happens to match.
        positions = [entry['pc'] for entry,_ in candidates]
        same_section = len({entry['label'] for _,entry in candidates}) == 1
        contiguous = all(x < y and all(program['ops'][z]['op']['kind']=='clear_page' for z in range(x+1,y))
                         for x,y in zip(positions,positions[1:]))
        if len(candidates) != len_a or not same_section or not contiguous:
            counts['block_not_completely_aligned'] += len(candidates)
            continue
        for entry,record in candidates:
            if entry['before'] == entry['after']:
                counts['whitespace_only'] += 1; continue
            changes.append(entry); audit.append(record)
            counts['applied'] += 1
            counts['applied_multiline' if len_a > 1 else 'applied_single_line'] += 1
    changes.sort(key=lambda c:c['pc']); choices.sort(key=lambda c:(c['pc'],c['item'])); audit.sort(key=lambda c:(c['pc'],c.get('item',-1)))
    if (not changes and not choices or len(changes) != len({r['pc'] for r in changes})
            or len(choices) != len({(r['pc'],r['item']) for r in choices})):
        raise ValueError('No unique safe mappings or overlapping patch entries')
    sha = lambda payload: hashlib.sha256(payload).hexdigest()
    return {'version':2,'source_id':program['source_id'],'replacements':changes,'choices':choices}, {'base_ons_sha256':sha(base_raw),'hawkwin_ons_sha256':sha(patch_raw),'native_story_sha256':sha(story_raw),'counts':dict(counts),'mappings':audit}
