"""Chinese-baseline scene/page/branch alignment. Candidates are never playable packs.

All source scripts are already plaintext. This module does not execute ONS code,
change control flow, or interpret archives. Reports contain references, not prose.
"""
import argparse
from collections import defaultdict
from difflib import SequenceMatcher
import hashlib
import json
from pathlib import Path
import re

from .localization import _native, parse_script, safe_output


def _plain(text):
    return re.sub(r'\{[^{}]*\}', '', text)


def _key(text):
    return re.sub(r'\s+', '', _plain(text))


def native_pages(program):
    scenes = defaultdict(list)
    owner, pcs, parts, texts = '', [], [], []

    def flush():
        if pcs:
            scenes[owner].append({'pcs':pcs.copy(), 'parts':parts.copy(), 'text':'\n'.join(texts)})
        pcs.clear(); parts.clear(); texts.clear()

    for pc, instruction in enumerate(program['ops']):
        op = instruction['op']
        if op['kind'] == 'label':
            flush()
            owner = op['name'].lower()
        elif op['kind'] == 'text':
            pcs.append(pc)
            parts.append(len(_plain(op['text']).split('\n')))
            texts.append(op['text'])
        elif op['kind'] in {'clear_page', 'choice', 'jump', 'return', 'end'}:
            flush()
    flush()
    return dict(scenes)


def source_pages(section):
    pages, rows = [], []
    for row in section.text:
        rows.append(row)
        if row.terminator == '\\':
            pages.append(rows)
            rows = []
    if rows:
        pages.append(rows)
    return pages


def chinese_page_candidates(native, chinese):
    """Unique full Chinese text anchors, permitting 1:2 / 2:1 page grouping.

    No fuzzy text score or equal-row-count fallback. Even exact Chinese matches
    only locate source segments; the foreign prose still needs review.
    """
    def groups(values, text):
        index = defaultdict(list)
        for i in range(len(values)):
            for width in (1, 2):
                if i + width <= len(values):
                    key = _key(''.join(text(v) for v in values[i:i + width]))
                    if key:
                        index[key].append(list(range(i, i + width)))
        return index
    left = groups(native, lambda p: p['text'])
    right = groups(chinese, lambda page: ''.join(row.body for row in page))
    possible = []
    for key in left.keys() & right.keys():
        if len(left[key]) == len(right[key]) == 1:
            possible.append((left[key][0], right[key][0]))
    # Prefer atomic page anchors over wider duplicate coverage. Reject crossing
    # anchors: reordered or ambiguous passages must not silently be transplanted.
    possible.sort(key=lambda pair: (sum(map(len, pair)), pair[0], pair[1]))
    accepted, used_left, used_right = [], set(), set()
    for a, b in possible:
        if used_left.intersection(a) or used_right.intersection(b):
            continue
        if any((a[-1] < x[0]) != (b[-1] < y[0]) for x, y in accepted):
            continue
        accepted.append((a, b)); used_left.update(a); used_right.update(b)
    return [{'native_pages':a, 'source_pages':b, 'method':'exact-page-text', 'reviewed':False}
            for a,b in sorted(accepted)]


def align_choices(program, scripts):
    """Resolve duplicated target vectors by explicit fNN -> skipNN ownership."""
    _, menus = _native(program)
    result = []
    for owner, rows in menus.items():
        for pc, targets in rows:
            found = {}
            for lang, script in scripts.items():
                owners = [owner]
                wrapper = re.sub(r'^f(?=\d)', 'skip', owner)
                if wrapper != owner:
                    owners.append(wrapper)
                candidates = [(section.name, menu) for name in owners
                              if (section := script.sections.get(name)) is not None
                              and not any(e[0] == 'unsupported_menu' for e in section.events)
                              for menu in section.menus
                              if menu.kind == 'select' and menu.targets == targets
                              and all(t in script.sections for t in targets)]
                if lang == 'zh':
                    captions = [item['caption'].strip() for item in program['ops'][pc]['op']['items']]
                    candidates = [(name, menu) for name, menu in candidates
                                  if [text.strip() for text in menu.captions] == captions]
                if len(candidates) == 1:
                    label, menu = candidates[0]
                    found[lang] = {'label':label, 'line':menu.line}
            if set(found) == {'zh', 'ja', 'en'} and targets and '<dynamic>' not in targets:
                result.append({'pc':pc, 'native_label':owner, 'targets':list(targets),
                               'sources':found, 'reviewed':False})
    return sorted(result, key=lambda row:row['pc'])


def _prompt_wrappers(program, scripts, choices):
    """The replay question belongs to ONS, the subsequent choice to the IR.

    Accept only a single prompt before an already matched menu in skipNN,
    linked from the same fNN via the ordered replay/scene pair in every edition.
    """
    wrappers = {}
    ops = program['ops']
    for choice in choices:
        owner, pc = choice['native_label'], choice['pc']
        if not re.fullmatch(r'f[0-9]+[a-z]*', owner) or pc < 2:
            continue
        wrapper = 'skip' + owner[1:]
        if any(source['label'] != wrapper for source in choice['sources'].values()):
            continue
        prompt = ops[pc - 2]['op']
        if prompt['kind'] != 'text' or ops[pc - 1]['op']['kind'] != 'clear_page':
            continue
        for lang, script in scripts.items():
            parent = script.sections.get(owner)
            child = script.sections[wrapper]
            if (not parent or len(parent.menus) != 1 or parent.menus[0].kind != 'selgosub'
                    or parent.menus[0].targets != (wrapper, 's' + owner[1:])
                    or len(child.text) != 1 or child.text[0].line >= choice['sources'][lang]['line']
                    or (lang == 'zh' and _key(child.text[0].body) != _key(prompt['text']))):
                break
        else:
            wrappers[owner] = wrapper
    return wrappers


def _page_shape(page):
    # Weak cross-language structure only. Never treated as semantic approval.
    return tuple(row.body.lstrip().startswith(('「', '『', '"')) for row in page)


def propose(program, scripts):
    native = native_pages(program)
    choices = align_choices(program, scripts)
    wrappers = _prompt_wrappers(program, scripts, choices)
    scenes = []
    for label, pages in native.items():
        source_label = wrappers.get(label, label)
        sections = {l:s.sections.get(source_label) for l,s in scripts.items()}
        if any(s is None for s in sections.values()):
            scenes.append({'label':label, 'blocker':'missing-source-label'})
            continue
        source = {l:source_pages(s) for l,s in sections.items()}
        anchors = chinese_page_candidates(pages, source['zh'])
        foreign = {}
        for lang in ('ja','en'):
            matcher = SequenceMatcher(None, [_page_shape(p) for p in source['zh']],
                                      [_page_shape(p) for p in source[lang]], autojunk=False)
            mapping = {}
            for block in matcher.get_matching_blocks():
                for offset in range(block.size):
                    mapping[block.a + offset] = block.b + offset
            foreign[lang] = mapping
        candidates = []
        for anchor in anchors:
            indices = anchor['source_pages']
            if not all(all(i in foreign[l] for i in indices) for l in ('ja','en')):
                continue
            rows = {'zh':[t for i in indices for t in source['zh'][i]]}
            for lang in ('ja','en'):
                rows[lang] = [t for i in indices for t in source[lang][foreign[lang][i]]]
            np = anchor['native_pages']
            pcs = [pc for i in np for pc in pages[i]['pcs']]
            part_sizes = [n for i in np for n in pages[i]['parts']]
            if any(len(v) != sum(part_sizes) for v in rows.values()):
                continue
            offset = 0
            for pc, count in zip(pcs, part_sizes):
                candidates.append({'pc':pc, 'native_pages':np,
                    'sources':{l:[r.line for r in values[offset:offset+count]] for l,values in rows.items()},
                    'method':'exact-chinese-page+foreign-page-shape-only', 'reviewed':False})
                offset += count
        scenes.append({'label':label, 'source_label':source_label, 'native_pages':len(pages),
            'source_pages':{l:len(v) for l,v in source.items()},
            'chinese_page_anchors':len(anchors),
            'source_control_skeleton_equal': {l:[e for e in sections['zh'].events if e[0] not in ('text','break')] == [e for e in sections[l].events if e[0] not in ('text','break')] for l in ('ja','en')},
            'dialogue_candidates':candidates})
    return {'version':1,'source_id':program['source_id'],
        'source_hashes':{l:s.sha256 for l,s in scripts.items()},
        'native_text_rows':sum(len(p['pcs']) for v in native.values() for p in v),
        'dialogue_candidate_count':sum(len(s.get('dialogue_candidates',[])) for s in scenes),
        'choices':choices,'scenes':scenes,'runtime_ready':False,
        'scope':'Exact Chinese page anchors + foreign page structure candidates; not semantic translation approval.'}


def _fragment(index, ref, owner):
    """Half-open code point offsets in the parsed plaintext, before display cleanup."""
    if type(ref) is int:
        line, start, end = ref, 0, None
    elif isinstance(ref, dict) and set(ref) == {'line', 'start', 'end'}:
        line, start, end = ref['line'], ref['start'], ref['end']
        if type(start) is not int or type(end) is not int:
            raise ValueError('Invalid source fragment offsets')
    else:
        raise ValueError('Invalid source fragment reference')
    if type(line) is not int or line not in index or index[line][0] != owner:
        raise ValueError('Reviewed source row crosses scene label')
    body = index[line][1].body
    if end is None:
        end = len(body)
    if not 0 <= start < end <= len(body) or not body[start:end].strip():
        raise ValueError('Invalid or empty source fragment')
    return line, start, end, body[start:end]


def _source_only_tails(program, scripts, review, native, complete):
    """Account for whole ONS pages beyond an earlier native scene return.

    These page references are never displayed, counted as native rows, or
    appended to another scene. Partial lines and interior gaps are forbidden.
    """
    tails = review.get('source_only_tails', {})
    if not isinstance(tails, dict) or not set(tails).issubset(complete):
        raise ValueError('Unknown source-only tail')
    result = {}
    ops = program['ops']
    for owner, tail in tails.items():
        if (not isinstance(tail, dict) or tail.get('reviewed') is not True
                or not isinstance(tail.get('reason'), str) or not tail['reason'].strip()):
            raise ValueError('Source-only tail must be explicitly reviewed')
        start, end = tail.get('after_pc'), tail.get('return_pc')
        if (type(start) is not int or type(end) is not int or not 0 <= start < end < len(ops)
                or start != max(pc for pc, label in native.items() if label == owner)
                or ops[end]['op']['kind'] != 'return'
                or any(row['op']['kind'] not in ('command', 'clear_page', 'wait')
                       for row in ops[start+1:end])):
            raise ValueError('Invalid native return boundary')
        evidence = json.dumps(ops[start:end+1], sort_keys=True, ensure_ascii=False).encode()
        if hashlib.sha256(evidence).hexdigest() != tail.get('native_sha256'):
            raise ValueError('Native return boundary changed')
        pages = tail.get('pages')
        if (not isinstance(pages, list) or not pages
                or any(not isinstance(pg, dict) or set(pg) != set(scripts) for pg in pages)):
            raise ValueError('Missing source-only page evidence')
        for lang, script in scripts.items():
            section = script.sections.get(owner)
            source = source_pages(section) if section else []
            if len(source) <= len(pages):
                raise ValueError('Source-only tail cannot replace an entire scene')
            for pg, expected in zip(pages, source[-len(pages):]):
                if (pg[lang] != [t.line for t in expected] or any(type(i) is not int for i in pg[lang])
                        or expected[-1].terminator != '\\'):
                    raise ValueError('Source-only pages must be an exact complete suffix')
            result[owner, lang] = source[-len(pages)][0].line
    return result


def _consume_waits(original, row, parts, ops=None):
    """Check ONS milliseconds against IR seconds, then keep only native tags.

    Offsets and source coverage are checked before this step. A wait must
    end its reviewed span, even when several waits share one source line.
    """
    observed, boundaries = {}, {}
    for lang, fragments in parts.items():
        for index, fragment in enumerate(fragments):
            if '!w' not in fragment:
                continue
            match = re.fullmatch(r'(.+?)!w(\d+)\s*', fragment)
            if not match or '!w' in match[1] or not match[1].strip():
                raise ValueError('Source wait needs a reviewed span boundary')
            observed.setdefault(lang, []).append(int(match[2]))
            boundaries.setdefault(lang, []).append(index + 1)
            fragments[index] = match[1]
    if not observed and 'source_waits_ms' not in row and 'native_wait_pc' not in row:
        return
    declared = row.get('source_waits_ms')
    if (not observed or declared != observed
            or any(type(v) is not int for values in declared.values() for v in values)):
        raise ValueError('Unexpected or missing reviewed source waits')
    from decimal import Decimal
    native, positions, count = [], [], 0
    for span in re.findall(r'[^{}\n]+|\{[^{}\n]+\}', original):
        wait = re.fullmatch(r'\{w=(\d+(?:\.\d+)?)\}', span)
        if wait:
            native.append(Decimal(wait[1]) * 1000)
            positions.append(count)
        elif not span.startswith('{') and span.strip():
            count += 1
    if 'native_wait_pc' in row:
        # Some ONS suffixes correspond to a standalone native Wait. Bind the
        # exact next PC, never a later pause reached after a jump or a page.
        pc = row['native_wait_pc']
        if (native or not ops or type(pc) is not int or pc != row['pc'] + 1
                or not 0 < pc < len(ops)):
            raise ValueError('Invalid native wait PC')
        wait = ops[pc]['op']
        seconds = wait.get('seconds')
        if wait.get('kind') == 'text' and isinstance(wait.get('text'), str):
            # A wait-only Text is a distinct event. Never fold it into prose.
            tag = re.fullmatch(r'\{w=(\d+(?:\.\d+)?)\}', wait['text'])
            if not tag:
                raise ValueError('Expected an isolated native wait tag')
            native.append(Decimal(tag[1]) * 1000)
        elif (wait.get('kind') == 'wait' and isinstance(seconds, dict)
              and seconds.get('kind') == 'literal' and type(seconds.get('value')) in (int, float)):
            native.append(Decimal(str(seconds['value'])) * 1000)
        else:
            raise ValueError('Expected a standalone native literal wait')
        positions.append(count)
    for lang, durations in observed.items():
        if durations != native:
            raise ValueError('Source waits differ from native timing')
        if len(parts[lang]) != count or boundaries[lang] != positions:
            raise ValueError('Source waits differ from native span boundaries')


def _join_english_break(row, parts, index, ops, complete):
    """An edition-only page split inside one native cue, not a second click."""
    pc, refs = row['pc'], row['sources']['en']
    boundary = row['en_join_break']
    following = ops[pc+1]['op'] if pc+1 < len(ops) else {}
    at_clear = boundary is True and following.get('kind') == 'clear_page'
    # When the original line continues on the same page, pin its successor
    # rather than allowing a generic break removal before arbitrary commands.
    mid_page = (isinstance(boundary, dict) and set(boundary) == {'next_pc','next_sha256'}
                and type(boundary['next_pc']) is int and boundary['next_pc'] == pc + 1
                and following.get('kind') == 'text' and isinstance(following.get('text'), str)
                and bool(_key(following['text']))
                and boundary['next_sha256'] == hashlib.sha256(following['text'].encode()).hexdigest())
    if (not complete or not (at_clear or mid_page) or len(refs) != 2
            or not all(isinstance(ref, dict) for ref in refs)
            or any(key in row for key in ('en_revision','en_page_boundary','en_repeat_at','en_span_counts'))
            or '\n' in ops[pc]['op']['text'] or '{w' in ops[pc]['op']['text']):
        raise ValueError(f'Invalid joined English page break at PC {pc}')
    left, right = refs
    first, second = parts['en']
    if (left['line'] != right['line'] or left['start'] != 0 or left['end'] != right['start']
            or right['end'] != len(index[left['line']][1].body)
            or not first.endswith('\\') or not first[:-1].strip() or not second.strip()):
        raise ValueError(f'English fragments do not straddle a page break at PC {pc}')
    parts['en'] = [first[:-1].rstrip() + ' ' + second.lstrip()]


def _consume_ja_page_pause(row, parts, index, ops, complete):
    """The Japanese edition alone can pause on the final line of a page."""
    pause, pc = row['ja_page_pause'], row['pc']
    refs = row['sources']['ja']
    if (not complete or not isinstance(pause, dict) or not refs or type(refs[-1]) is not int
            or type(pause.get('line')) is not int or pause['line'] != refs[-1]
            or type(pause.get('ms')) is not int or pause['ms'] <= 0
            or not isinstance(pause.get('reason'), str) or not pause['reason'].strip()
            or index[refs[-1]][1].terminator != '\\'
            or pc + 1 >= len(ops) or ops[pc+1]['op']['kind'] != 'clear_page'
            or '{w' in ops[pc]['op']['text'] or 'native_wait_pc' in row or 'source_waits_ms' in row):
        raise ValueError('Invalid Japanese-only page pause')
    marker = f"!w{pause['ms']}"
    text = parts['ja'][-1]
    if not text.endswith(marker) or not text.removesuffix(marker).strip():
        raise ValueError('Japanese page pause must end its reviewed line')
    parts['ja'][-1] = text.removesuffix(marker)


def _native_echo(row, checked, ops, owner, native):
    """Repeat presentation only, never consume the same foreign row twice."""
    pcs = row['native_echo']
    if (not isinstance(pcs, list) or not pcs or any(type(pc) is not int for pc in pcs)
            or pcs != sorted(set(pcs)) or len(pcs) > 3 or not checked
            or any(row['sources'][l] != [] for l in ('ja', 'en'))
            or set(row) - {'pc','reviewed','before_sha256','sources','native_echo','zh_variant','en_ellipsis'}):
        raise ValueError('Invalid native echo declaration')
    recent = {source['pc']:(source, parts) for source, parts in checked[-4:]}
    pc = row['pc']
    if (any(src not in recent or native[src] != owner for src in pcs)
            or any(ops[i]['op']['kind'] not in ('text','clear_page') for i in range(pcs[0], pc))):
        raise ValueError('Native echo crosses a scene or control instruction')
    def lines(index):
        return [_key(t).removesuffix('。') for t in ops[index]['op']['text'].splitlines() if _key(t)]
    cues = [cue for src in pcs for cue in lines(src)]
    if (not all(cues) or cues != lines(pc) or any(len(lines(src)) != 1 for src in pcs)
            or any('native_echo' in recent[src][0] or '{w' in ops[src]['op']['text'] for src in pcs)
            or any(len(recent[src][1][lang]) != 1 for src in pcs for lang in ('ja','en'))):
        raise ValueError('Native echo does not match preceding cues')
    return {l:[recent[src][1][l][0] for src in pcs] for l in ('ja','en')}


def _check_displaced_quote(move, refs, index, last, native, previous):
    """Bind one misplaced Chinese continuation without moving the source cursor."""
    if (not isinstance(move, dict) or set(move) != {'line', 'after', 'sha256'}
            or type(move['line']) is not int or type(move['after']) is not int
            or refs != [move['line']] or not move['line'] < move['after'] == last[0]):
        raise ValueError('Invalid displaced Chinese quote reference')
    before = index[last[0]][1].body
    body = index[move['line']][1].body
    if (last[1] != len(before) or hashlib.sha256(body.encode()).hexdigest() != move['sha256']
            or not all('「' in start and '」' not in start.rsplit('「', 1)[1]
                       for start in (before, previous))
            or not all('「' not in end and end.endswith('」') for end in (body, native))):
        raise ValueError('Displaced Chinese quote is not a matching continuation')


def _restore_native_note(row, text, parts, complete):
    """A standalone, parenthesized translator note may exist only in the IR."""
    note = row['native_note']
    cues = [_key(line) for line in text.splitlines() if _key(line)]
    if (not complete or not isinstance(note, dict) or set(note) != {'at','zh_source','en','ja'}
            or type(note['at']) is not int or not 0 <= note['at'] < len(cues)
            or type(note['zh_source']) is not bool or '{w' in text
            or set(row) - {'pc','reviewed','sources','before_sha256','native_note','zh_variant','en_ellipsis'}):
        raise ValueError('Invalid native note declaration')
    at = note['at']
    if (not re.fullmatch(r'（[^（）]+）', cues[at])
            or len(parts['zh']) != len(cues)-1+int(note['zh_source'])
            or any(len(parts[lang]) != len(cues)-1 for lang in ('en','ja'))):
        raise ValueError('Native note does not match the source spans')
    if note['zh_source']:
        if not re.fullmatch(r'（[^（）]+）', _key(parts['zh'][at])):
            raise ValueError('Expected a Chinese source note')
    else:
        parts['zh'].insert(at, cues[at])
    for lang, pattern in [('en', r'\([^()]+\)'), ('ja', r'（[^（）]+）')]:
        value = note[lang]
        if not isinstance(value, str) or not re.fullmatch(pattern, value) or '!w' in value:
            raise ValueError('Invalid translated native note')
        parts[lang].insert(at, _display(value, lang, {}))


def _checked_rows(program, scripts, review):
    if (set(scripts) != {'zh', 'ja', 'en'} or review.get('source_id') != program['source_id']
            or review.get('source_hashes') != {l:s.sha256 for l,s in scripts.items()}):
        raise ValueError('Reviewed mapping belongs to different inputs')
    indexed = {l:{r.line:(owner,r) for owner,section in s.sections.items() for r in section.text}
               for l,s in scripts.items()}
    wrappers = _prompt_wrappers(program, scripts, align_choices(program, scripts))
    complete = set(review.get('complete_scenes', []))
    native, owner = {}, ''
    for pc, row in enumerate(program['ops']):
        op = row['op']
        if op['kind'] == 'label':
            owner = op['name'].lower()
        elif op['kind'] == 'text':
            native[pc] = owner
    if not complete.issubset(native.values()):
        raise ValueError('Unknown complete scene')
    tails = _source_only_tails(program, scripts, review, native, complete)
    previous, checked, position, consumed = -1, [], {}, {}
    for row in review.get('dialogue', []):
        pc = row['pc']
        if type(pc) is not int or pc <= previous or pc not in native:
            raise ValueError('Duplicate, unordered or invalid reviewed PC')
        previous, owner = pc, native[pc]
        op = program['ops'][pc]['op']
        if row.get('before_sha256') != hashlib.sha256(op['text'].encode('utf8')).hexdigest():
            raise ValueError('Reviewed original text changed')
        if set(row['sources']) != set(scripts) or row.get('reviewed') is not True:
            raise ValueError('Only explicitly reviewed mappings with all three sources are accepted')
        if 'zh_displaced_quote' in row and (owner not in complete or not checked
                or native[checked[-1][0]['pc']] != owner or 'zh_displaced_quote' in checked[-1][0]):
            raise ValueError('Displaced Chinese quote needs a preceding cue in the same complete scene')
        if re.fullmatch(r'\{w(?:=\d+(?:\.\d+)?)?\}', op['text']):
            if (any(key in row for key in ('source_waits_ms','en_revision','en_repeat_at','en_page_boundary','en_join_break','zh_displaced_quote','ja_page_pause','native_echo','ja_intro','native_note'))
                    or any(refs != [] or lang + '_omission' in row for lang, refs in row['sources'].items())):
                raise ValueError('A wait-only instruction cannot consume prose')
            checked.append((row, {lang: [] for lang in scripts}))
            continue
        if ('native_echo' in row or 'ja_intro' in row) and owner not in complete:
            raise ValueError('Native echo or introduction requires a complete scene')
        parts = _native_echo(row, checked, program['ops'], owner, native) if 'native_echo' in row else {}
        for lang, refs in row['sources'].items():
            if lang in parts:
                continue
            omission = row.get(lang + '_omission')
            if omission is not None:
                if (lang not in ('en', 'ja') or refs != [] or not isinstance(omission, dict)
                        or not isinstance(omission.get('reason'), str) or not omission['reason'].strip()
                        or not isinstance(omission.get('translation'), str)
                        or not omission['translation'].strip() or owner not in complete):
                    raise ValueError('Invalid reviewed omission')
                parts[lang] = [omission['translation']]
                continue
            if 'native_note' in row and refs == []:
                parts[lang] = []
                continue
            if not isinstance(refs, list) or not refs:
                raise ValueError('Missing source fragments')
            parts[lang] = []
            for ref in refs:
                line, start, end, body = _fragment(indexed[lang], ref, wrappers.get(owner, owner))
                boundary = tails.get((owner, lang))
                if boundary is not None and line >= boundary:
                    raise ValueError('Source-only pages overlap runtime dialogue')
                last = position.get((lang, owner), (-1, 0))
                displaced = lang == 'zh' and 'zh_displaced_quote' in row
                if displaced:
                    _check_displaced_quote(row['zh_displaced_quote'], refs, indexed[lang], last,
                                           _key(op['text']), _key(program['ops'][checked[-1][0]['pc']]['op']['text']))
                if (not displaced and (line, start) < last) or start != consumed.get((lang, line), 0):
                    raise ValueError('Overlapping, skipped or reordered source fragments')
                consumed[lang, line] = end
                if not displaced:
                    position[lang, owner] = line, end
                parts[lang].append(body)
        if 'native_note' in row:
            _restore_native_note(row, op['text'], parts, owner in complete)
        if 'ja_intro' in row:
            intro = row['ja_intro']
            size = sum(bool(_key(line)) for line in op['text'].splitlines())
            if (not isinstance(intro, dict) or not isinstance(intro.get('reason'), str)
                    or not intro['reason'].strip() or not isinstance(intro.get('translation'), str)
                    or 'ja_omission' in row or 'ja_span_counts' in row or '{w' in op['text']
                    or len(parts['ja']) + 1 != size or len(parts['en']) != size):
                raise ValueError('Japanese introduction does not match native spans')
            parts['ja'].insert(0, _display(intro['translation'], 'ja', {}))
        if 'en_join_break' in row:
            _join_english_break(row, parts, indexed['en'], program['ops'], owner in complete)
        # Consume a foreign inline page mark only after verifying both its
        # source offset and the native page change. No new IR op is inserted.
        if 'en_page_boundary' in row:
            refs = row['sources']['en']
            ref = refs[-1] if refs else None
            if (row['en_page_boundary'] is not True or owner not in complete
                    or not isinstance(ref, dict) or 'en_revision' in row or 'en_repeat_at' in row
                    or ref['end'] >= len(indexed['en'][ref['line']][1].body)
                    or not parts['en'][-1].endswith('\\') or not parts['en'][-1][:-1].strip()
                    or pc + 1 >= len(program['ops']) or program['ops'][pc+1]['op']['kind'] != 'clear_page'):
                raise ValueError(f'Invalid English page boundary at PC {pc}')
            parts['en'][-1] = parts['en'][-1][:-1]
        if any('\\' in part for part in parts['en']):
            raise ValueError(f'Unreviewed English page boundary at PC {pc}')
        if 'ja_page_pause' in row:
            _consume_ja_page_pause(row, parts, indexed['ja'], program['ops'], owner in complete)
        _consume_waits(op['text'], row, parts, program['ops'])
        # The three native cicada calls share a single Text instruction. One
        # edition has only two. Repeat presentation, never a source reference.
        if 'en_repeat_at' in row:
            at = row['en_repeat_at']
            cues = [_key(line) for line in op['text'].splitlines() if _key(line)]
            if (owner not in complete or type(at) is not int or not 2 <= at < len(cues)
                    or 'en_revision' in row or 'en_omission' in row
                    or len(cues) != len(parts['en']) + 1
                    or len(set(cues[at-2:at+1])) != 1
                    or len(parts['ja']) != len(cues) or len(set(parts['ja'][at-2:at+1])) != 1
                    or parts['en'][at-2] != parts['en'][at-1]):
                raise ValueError(f'Invalid repeated cue at PC {pc}')
            parts['en'].insert(at, parts['en'][at-1])
        # Retain the conflicting edition's original references and consume
        # them in order. A replacement is not an omission or a generic fallback.
        if 'en_revision' in row:
            edit = row['en_revision']
            if (owner not in complete or 'en_omission' in row or not isinstance(edit, dict)
                    or not isinstance(edit.get('reason'), str) or not edit['reason'].strip()
                    or edit.get('sha256') != hashlib.sha256(''.join(parts['en']).encode()).hexdigest()):
                raise ValueError('Invalid reviewed English revision')
            if 'quote_tail' in edit:
                # Keep the player's English script out of the review file.
                # Only reopen a continued quote or restore a short reply.
                tail = edit['quote_tail']
                cue = _key(op['text'])
                if ('translation' in edit or len(parts['en']) != 1 or not isinstance(tail, str)
                        or not parts['en'][0].endswith('"') or not cue.startswith('「')
                        or (not tail and '」' in cue)
                        or (tail and ('」「' not in cue or not re.fullmatch(r'" "[^"{}@|`]{1,32}"', tail)))):
                    raise ValueError('Invalid English quote boundary')
                parts['en'][0] = parts['en'][0][:-1] + tail
            elif isinstance(edit.get('translation'), str) and edit['translation'].strip():
                parts['en'] = [edit['translation']]
            else:
                raise ValueError('Invalid reviewed English revision')
        chinese = ''.join(parts['zh'])
        if _key(chinese) != _key(op['text']):
            variant = row.get('zh_variant', {})
            if (not isinstance(variant, dict) or not str(variant.get('reason', '')).strip()
                    or variant.get('sha256') != hashlib.sha256(chinese.encode()).hexdigest()):
                raise ValueError('Chinese text anchor differs from the corrected native baseline')
        checked.append((row, parts))
    mapped = {row['pc'] for row, _ in checked}
    if any(owner in complete and pc not in mapped for pc,owner in native.items()):
        raise ValueError('Reviewed dialogue coverage is incomplete in scene')
    for owner in complete:
        for lang, script in scripts.items():
            section = script.sections.get(wrappers.get(owner, owner))
            boundary = tails.get((owner, lang))
            if not section or any(consumed.get((lang, t.line)) != len(t.body) for t in section.text
                                  if boundary is None or t.line < boundary):
                raise ValueError(f'Unconsumed source in complete scene {owner} ({lang})')
    return checked


def verify_review(program, scripts, review):
    """Verify source hashes, native identity and per-scene non-overlapping coverage."""
    return [row for row, _ in _checked_rows(program, scripts, review)]


def chinese_baseline(program, overlay):
    """Apply an existing validated Chinese prose correction in memory only."""
    import copy
    base = copy.deepcopy(program)
    if overlay.get('source_id') != base['source_id'] or overlay.get('version') not in (1,2):
        raise ValueError('Chinese baseline overlay version mismatch')
    previous = -1
    for row in overlay.get('replacements',[]):
        pc = row['pc']
        if type(pc) is not int or not previous < pc < len(base['ops']):
            raise ValueError('Unordered Chinese baseline patch')
        previous = pc
        op = base['ops'][pc]['op']
        if op['kind'] != 'text' or op['text'] != row['before']:
            raise ValueError('Chinese baseline text mismatch')
        if re.findall(r'\{[^{}]+\}',row['before']) != re.findall(r'\{[^{}]+\}',row['after']):
            raise ValueError('Chinese baseline patch altered markup')
        op['text'] = row['after']
    previous = (-1,-1)
    for row in overlay.get('choices',[]):
        pc, item = row['pc'],row['item']
        if type(pc) is not int or type(item) is not int or not 0 <= pc < len(base['ops']) or item < 0 or (pc,item) <= previous:
            raise ValueError('Unordered Chinese baseline choice patch')
        previous = pc,item
        op = base['ops'][pc]['op']
        if op['kind'] != 'choice' or item >= len(op['items']) or op['items'][item]['caption'] != row['before']:
            raise ValueError('Chinese baseline choice mismatch')
        op['items'][item]['caption'] = row['after']
    return base


def _display(text, language, row):
    # Expand after source-offset verification, never in the indexed script.
    text = text.replace('\t', ' ' if language == 'en' else '\u3000')
    if language == 'en':
        # Foreign click stops are presentation only. Keep the Chinese IR timing.
        text = text.replace('@', '')
        if row.get('en_ellipsis') is True:
            text = re.sub(r'\|+', '…', text)
        if '|' in text:
            raise ValueError('English font punctuation needs explicit review')
    if any(c in text for c in '{}\\`\r\n') or not text.strip():
        raise ValueError('Unreviewed source markup or empty prose')
    return text.strip()


def _restore_layout(original, values, pc):
    """Keep native layout and wait markers at the reviewed fragment boundaries."""
    spans = list(re.finditer(r'[^{}\n]+|\{[^{}\n]+\}', original))
    if ''.join(m.group() for m in spans) != original.replace('\n', ''):
        raise ValueError(f'Invalid native markup at PC {pc}')
    prose = [m for m in spans if not m.group().startswith('{') and m.group().strip()]
    if len(prose) != len(values):
        # Only a single uninterrupted cue may absorb additional source lines.
        # Never move a wait, a styled span or a paragraph break by guessing.
        if len(prose) != 1 or not values:
            raise ValueError(f'Fragment count does not match native spans at PC {pc}')
        values = ['\n'.join(values)]
    out, cursor = [], 0
    for match, value in zip(prose, values):
        start, end = match.span()
        while original[start] == '\u3000':
            start += 1
        while original[end - 1] == '\u3000':
            end -= 1
        out.extend((original[cursor:start], value))
        cursor = end
    out.append(original[cursor:])
    return ''.join(out)


def reviewed_dialogue(program, scripts, review, language):
    """Materialize reviewed rows only. This result is not an installable pack."""
    result = []
    for row, parts in _checked_rows(program, scripts, review):
        pc = row['pc']
        original = program['ops'][pc]['op']['text']
        values = [_display(part, language, row) for part in parts[language]]
        # Several foreign sentences may correspond to one native span. Group
        # only as explicitly reviewed, before restoring colors and paragraph gaps.
        field = language + '_span_counts'
        if field in row:
            counts = row[field]
            if (not isinstance(counts, list) or not counts
                    or any(type(n) is not int or n < 1 for n in counts)
                    or sum(counts) != len(values)):
                raise ValueError(f'Invalid source grouping at PC {pc}')
            grouped, start = [], 0
            for count in counts:
                grouped.append((' ' if language == 'en' else '').join(values[start:start+count]))
                start += count
            values = grouped
        text = _restore_layout(original, values, pc)
        result.append({'pc':pc, 'text':text})
    return result


def reviewed_choices(program, scripts, review, language):
    proposed={row['pc']:row for row in align_choices(program,scripts)}
    result=[]
    previous=-1
    for row in review.get('choices',[]):
        pc=row['pc']
        if row.get('reviewed') is not True:
            raise ValueError('Only explicitly reviewed choice mappings are accepted')
        if type(pc) is not int or pc<=previous or pc not in proposed:
            raise ValueError('Invalid reviewed choice PC')
        previous=pc
        if row.get('sources')!=proposed[pc]['sources'] or row.get('targets')!=proposed[pc]['targets']:
            raise ValueError('Reviewed choice no longer matches sources or branch targets')
        op=program['ops'][pc]['op']
        if row.get('before_sha256')!=hashlib.sha256(json.dumps(op,sort_keys=True,ensure_ascii=False).encode()).hexdigest():
            raise ValueError('Reviewed choice changed')
        source=row['sources'][language]
        menu=next(m for m in scripts[language].sections[source['label']].menus if m.line==source['line'])
        for item,(native,text) in enumerate(zip(op['items'],menu.captions)):
            text = _display(text, language, row)
            result.append({'pc':pc,'item':item,'target':native['target'],'text':text})
    return result


def export_catalogue(program, scripts, review, language):
    if language not in ('en','ja'):
        raise ValueError('Only translated catalogues can be exported')
    verify_review(program, scripts, dict(review, complete_scenes=list(native_pages(program))))
    if len(review.get('dialogue',[])) != sum(r['op']['kind']=='text' for r in program['ops']):
        raise ValueError('Reviewed dialogue coverage is incomplete; no language pack written')
    if len(review.get('choices',[])) != sum(r['op']['kind']=='choice' for r in program['ops']):
        raise ValueError('Reviewed choice coverage is incomplete; no language pack written')
    from .catalogue import validate_catalogue
    payload={'version':1,'source_id':program['source_id'],'language':language,
             'dialogue':reviewed_dialogue(program,scripts,review,language),
             'choices':reviewed_choices(program,scripts,review,language),
             'ui':json.loads(Path(__file__).with_name('ui').joinpath(language+'.json').read_text(encoding='utf8'))}
    validate_catalogue(program,payload,language)
    return payload

def make_test_slice(program, scripts, review):
    """Private host VM test fixture. An unreviewed text instruction stops the VM.

    Retain the original PC space and branch instructions; never produce an
    executable game pack or present this fixture as a full language catalogue.
    """
    from .catalogue import validate_catalogue
    if not review.get('complete_scenes'):
        raise ValueError('A test slice needs at least one complete scene')
    verified = {row['pc'] for row in verify_review(program, scripts, review)}
    fixture_id = 'test-slice:' + program['source_id']
    stop = {'file': 'test-boundary', 'line': 0, 'op': {'kind': 'end'}}
    ops = [stop if row['op']['kind'] == 'text' and pc not in verified else row
           for pc, row in enumerate(program['ops'])]
    sample = dict(program, ops=ops, source_id=fixture_id)
    result = {'scope': 'private host VM test slice only', 'program': sample}
    for language in ('en', 'ja'):
        table = Path(__file__).with_name('ui') / (language + '.json')
        payload = {'version': 1, 'language': language, 'source_id': fixture_id,
                   'dialogue': reviewed_dialogue(program, scripts, review, language),
                   'choices': reviewed_choices(program, scripts, review, language),
                   'ui': json.loads(table.read_text(encoding='utf8'))}
        validate_catalogue(sample, payload, language)
        result[language] = payload
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--story', required=True, type=Path)
    for lang in ('zh', 'ja', 'en'):
        parser.add_argument('--' + lang, required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--review', type=Path)
    parser.add_argument('--overlay', type=Path, help='Existing Hawkwin JSON overlay; applied in memory')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--export', choices=['en', 'ja'], help='Write a complete reviewed catalogue')
    mode.add_argument('--test-slice', action='store_true', help='Private, non-installable Rust VM test JSON')
    args = parser.parse_args(argv)
    paths = {l: getattr(args, l) for l in ('zh', 'ja', 'en')}
    try:
        inputs = [args.story, *paths.values(), args.review, args.overlay]
        output = safe_output(args.output, [path for path in inputs if path is not None])
        if (args.export or args.test_slice) and not args.review:
            raise ValueError('Export and test slice require --review')
        program = json.loads(args.story.read_text(encoding='utf8'))
        if args.overlay:
            program = chinese_baseline(program, json.loads(args.overlay.read_text(encoding='utf8')))
        scripts = {l: parse_script(f.read_bytes(), l) for l, f in paths.items()}
        review = json.loads(args.review.read_text(encoding='utf8')) if args.review else None
        if args.export:
            report = export_catalogue(program, scripts, review, args.export)
            kind = 'reviewed language catalogue'
        elif args.test_slice:
            report = make_test_slice(program, scripts, review)
            kind = 'private VM test slice (not installable)'
        else:
            report = propose(program, scripts)
            kind = 'candidate alignment (not a language pack)'
            if review is not None:
                for lang in ('en', 'ja'):
                    dialogue = reviewed_dialogue(program, scripts, review, lang)
                    captions = reviewed_choices(program, scripts, review, lang)
                report['source_only_pages'] = {owner: len(tail['pages']) for owner, tail in
                                               review.get('source_only_tails', {}).items()}
                report.update(reviewed_dialogue_count=len(dialogue),
                              reviewed_choice_count=len(review.get('choices', [])),
                              reviewed_caption_count=len(captions),
                              complete_scenes=review.get('complete_scenes', []))
        output.parent.mkdir(parents=True, exist_ok=True)
        with output.open('x', encoding='utf8', newline='\n') as f:
            json.dump(report, f, ensure_ascii=False, indent=None if args.test_slice else 2)
            f.write('\n')
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(1, f'Alignment failed: {error}\n')
    print(f'Wrote {kind}: {output}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
