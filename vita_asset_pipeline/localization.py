"""Read-only structural audit for supplied multilingual ONS scripts.

The audit never emits dialogue/captions and never compiles ONS commands into the
native game. It measures label/text/menu/control-flow alignment only.
"""
import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass, field
import hashlib
import json
from pathlib import Path
import re

LABEL = re.compile(r'^\s*\*([a-zA-Z0-9_]+)\s*(?:;.*)?$')
QUOTED = r'("(?:[^"\\]|\\.)*"|`[^`]*`)'
MENU = re.compile(r'^\s*(select|selgosub)\s+' + QUOTED + r'\s*,\s*\*([a-zA-Z0-9_]+)\s*(,?)\s*$', re.I)
CONTINUATION = re.compile(r'^\s*' + QUOTED + r'\s*,\s*\*([a-zA-Z0-9_]+)\s*(,?)\s*$')
ENGLISH_TEXT = re.compile(r'^`(.*)$')
# Some Japanese lines have no newline after the sprite transition. Keep
# the command separate from the prose; do not match comments or quoted paths.
JOINED_SPRITE = re.compile(
    r'^(ld\s+[lcr]\s*,\s*"[^"\r\n]*"\s*,\s*%type_[a-z0-9_]+)(?:\u3000|(?=「))([^;`"]+)$', re.I)
CJK_TEXT = re.compile(r'^[\u2010-\u2027\u2500\u3000-\u30ff\u3400-\u9fff\uff00-\uffef].*$')

@dataclass(frozen=True)
class TextLine:
    line: int
    body: str = field(repr=False)
    terminator: str = ''

@dataclass(frozen=True)
class Menu:
    line: int
    kind: str
    captions: tuple[str, ...] = field(repr=False)
    targets: tuple[str, ...]

@dataclass
class Section:
    name: str
    text: list[TextLine] = field(default_factory=list)
    menus: list[Menu] = field(default_factory=list)
    events: list[tuple] = field(default_factory=list, repr=False)

@dataclass
class Script:
    language: str
    encoding: str
    sections: dict[str, Section]
    unsupported: list[int]
    sha256: str


def _decode(raw: bytes, language: str) -> tuple[str, str]:
    if language == 'zh':
        return raw.decode('gb18030'), 'gb18030'
    if language not in ('ja', 'en'):
        raise ValueError('Language must be zh, ja or en')
    return raw.decode('utf-8-sig'), 'utf-8-sig'


def _caption(token: str) -> str:
    token = token.strip()
    if token.startswith('"'):
        # ONS double quoted captions are literal; escaped delimiters are retained
        # rather than evaluated as Python or another host language.
        return token[1:-1].replace('\\"', '"').replace('\\\\', '\\')
    return token[1:-1]


def _text_line(line: str, number: int, language: str) -> TextLine | None:
    s = line.strip()
    if language == 'en':
        match = ENGLISH_TEXT.fullmatch(s)
        if not match:
            return None
        body = match[1]
        terminator = body[-1:] if body.endswith(('@', '\\')) else ''
        if terminator:
            body = body[:-1]
        return TextLine(number, body.replace('\\@', '@'), terminator)
    # A few Chinese quotations continue with a Latin interjection and a
    # full-width comma. Do not treat commands with quoted CJK arguments as prose.
    mixed = language == 'zh' and re.fullmatch(r'[A-Za-z]+，[^;"`]*[一-龥][^;"`]*」\\?', s)
    # The Chinese classroom scenes also have Latin greetings after an
    # ideographic indent. Limit this to the observed punctuation, not commands.
    if language == 'zh' and line.lstrip(' \t').startswith('\u3000'):
        mixed = mixed or re.fullmatch(r'[0-9]{4}年。', s.removesuffix('\\'))
        mixed = mixed or s.removesuffix('\\') == 'Shiki ？'
        mixed = mixed or re.fullmatch(
            r'(?:Bonjour\s*！|Merci\s*～?！|[Hh]i，|Arc\s+(?:小姐|！))[^;"`\\]*\\?', s)
        mixed = mixed or re.fullmatch(
            r'(?:(?:Shiki|akiha)\s+(?=[、，一-龥])|Ok，|Okayー，|If……|Bye-Bye\s+|Nanaya。|Ar、)'
            r'[^;"`\\]*[一-龥][^;"`\\]*\\?', s)
    if line.lstrip(' \t').startswith('\u3000') and s.removesuffix('\\') == '○月×日。':
        mixed = True
    if not CJK_TEXT.match(s) and not mixed:
        return None
    terminator = s[-1:] if s.endswith('\\') else ''
    if terminator:
        s = s[:-1]
    return TextLine(number, s, terminator)


def parse_script(raw: bytes, language: str) -> Script:
    text, encoding = _decode(raw, language)
    sections: dict[str, Section] = {}
    owner: Section | None = None
    unsupported: list[int] = []
    lines = text.splitlines()
    i = 0
    while i < len(lines):
        number = i + 1
        line = lines[i]
        label = LABEL.fullmatch(line)
        if label:
            name = label[1].lower()
            if name in sections:
                raise ValueError(f'Duplicate case-insensitive label at line {number}')
            owner = sections[name] = Section(name)
            i += 1
            continue
        if owner is None:
            i += 1
            continue
        stripped = line.strip()
        if re.match(r'^(?:if\s+.+?\s+)?(?:select|selgosub)\b', stripped, re.I):
            first = MENU.fullmatch(line)
            if not first:
                unsupported.append(number)
                owner.events.append(('unsupported_menu', language))
                i += 1
                continue
            kind = first[1].lower()
            captions = [_caption(first[2])]
            targets = [first[3].lower()]
            trailing = bool(first[4])
            i += 1
            while trailing and i < len(lines) and not LABEL.fullmatch(lines[i]):
                continuation = CONTINUATION.fullmatch(lines[i])
                if not continuation:
                    break
                captions.append(_caption(continuation[1]))
                targets.append(continuation[2].lower())
                trailing = bool(continuation[3])
                i += 1
            if trailing:
                unsupported.append(number)
                owner.events.append(('unsupported_menu', language))
                continue
            owner.menus.append(Menu(number, kind, tuple(captions), tuple(targets)))
            owner.events.append(('menu', kind, tuple(targets)))
            continue
        joined = JOINED_SPRITE.fullmatch(stripped) if language == 'ja' else None
        if joined and CJK_TEXT.match(joined[2]):
            owner.events.append(('command', re.sub(r'"[^"]*"', '<str>', joined[1]).lower()))
            line = joined[2]
        item = _text_line(line, number, language)
        if item:
            # English inline typewriter/line-break markup changes presentation,
            # not target structure. Keep only locations and markers in output.
            owner.text.append(item)
            owner.events.append(('text',))
        elif stripped.lower() == 'br':
            owner.events.append(('break',))
        elif stripped and not stripped.startswith(';'):
            # Preserve command/control structure internally while removing all
            # quoted content. This signature is never written to the audit file.
            signature = re.sub(r'"(?:[^"\\]|\\.)*"|`[^`]*`', '<str>', stripped)
            signature = re.sub(r"'(?:[^'\\]|\\.)*'", '<str>', signature)
            signature = signature.lower()
            owner.events.append(('command', signature))
        i += 1
    return Script(language, encoding, sections, unsupported, hashlib.sha256(raw).hexdigest())


def safe_output(output: Path, sources: list[Path]) -> Path:
    output = output.resolve()
    if output.exists():
        raise ValueError('Audit output must be a fresh path')
    for source in sources:
        source = source.resolve()
        if output == source or source in output.parents or output in source.parents:
            raise ValueError('Audit output cannot overlap an input path')
    return output


def _wrapped(text: str) -> str:
    return re.sub(r'^(?:\{(?:color=#[0-9a-fA-F]{6}|vspace=\d+)\})*', '', text).replace('{/color}', '').strip()


def _native(program: dict) -> tuple[dict[str, list[str]], dict[str, list[tuple[int, tuple[str, ...]]]]]:
    dialogue: dict[str, list[str]] = {}
    menus: dict[str, list[tuple[int, tuple[str, ...]]]] = {}
    owner = ''
    ops = program['ops']
    for pc, row in enumerate(ops):
        op = row.get('op', {})
        if op.get('kind') == 'label':
            owner = op['name'].lower()
        elif op.get('kind') == 'text':
            dialogue.setdefault(owner, []).append(_wrapped(op['text']))
        elif op.get('kind') == 'choice':
            targets = []
            for item in op.get('items', []):
                target = item.get('target')
                if isinstance(target, int) and 0 <= target < len(ops):
                    jump = ops[target].get('op', {})
                    dest = jump.get('target') if jump.get('kind') == 'jump' else None
                    label = ops[dest].get('op', {}) if isinstance(dest, int) and 0 <= dest < len(ops) else {}
                    targets.append(label['name'].lower() if label.get('kind') == 'label' else '<dynamic>')
                else:
                    targets.append('<dynamic>')
            menus.setdefault(owner, []).append((pc, tuple(targets)))
    return dialogue, menus


def audit(program: dict, scripts: dict[str, Script]) -> dict:
    if set(scripts) != {'zh', 'ja', 'en'}:
        raise ValueError('Audit requires zh, ja and en scripts')
    native_text, native_menus = _native(program)
    common = set.intersection(*(set(script.sections) for script in scripts.values()))
    active = set(native_text)
    aligned_menus = skeleton_labels = skeleton_rows = active_skeletons = active_rows = equal_rows = 0
    common_equal_counts = 0
    native_target_counts = Counter(targets for menus in native_menus.values() for _, targets in menus)
    by_targets = {}
    for lang, script in scripts.items():
        index = defaultdict(list)
        for label, section in script.sections.items():
            for menu in section.menus:
                if (menu.kind == 'select' and all(target in script.sections for target in menu.targets)
                        and not any(event[0] == 'unsupported_menu' for event in section.events)):
                    index[menu.targets].append({'label': label, 'line': menu.line})
        by_targets[lang] = index
    candidates = []
    row_details = []
    for label in sorted(active | set(native_menus)):
        native_rows = native_text.get(label, [])
        sections = [scripts[lang].sections.get(label) for lang in ('zh', 'ja', 'en')]
        detail = {'label': label, 'native_text_rows': len(native_rows),
                  'source_text_rows': {lang: len(scripts[lang].sections[label].text)
                                       if label in scripts[lang].sections else None
                                       for lang in ('zh', 'ja', 'en')}}
        detail['equal_row_counts'] = all(section is not None and len(section.text) == len(native_rows)
                                         for section in sections)
        detail['identical_source_skeleton'] = all(section is not None for section in sections) and all(
            section.events == sections[0].events for section in sections[1:])
        if label in active and detail['equal_row_counts']:
            common_equal_counts += 1
        for pc, targets in native_menus.get(label, []):
            # Entry wrappers can move a menu between owner labels. An identical
            # ordered target vector is a candidate, not proof of equivalence.
            if (targets and '<dynamic>' not in targets and native_target_counts[targets] == 1
                    and all(len(index.get(targets, ())) == 1 for index in by_targets.values())):
                candidates.append({'pc': pc, 'native_label': label, 'targets': list(targets),
                                   'sources': {lang: index[targets][0] for lang, index in by_targets.items()}})
        row_details.append(detail)
    for label in sorted(common):
        sections = [scripts[lang].sections[label] for lang in ('zh', 'ja', 'en')]
        sequences = [[(menu.kind, menu.targets) for menu in section.menus] for section in sections]
        if all(sequence == sequences[0] for sequence in sequences[1:]):
            aligned_menus += len(sequences[0])
        if all(section.events == sections[0].events for section in sections[1:]):
            rows = len(sections[0].text)
            skeleton_labels += 1
            skeleton_rows += rows
            if label in active:
                active_skeletons += 1
                active_rows += rows
                if rows == len(native_text[label]):
                    equal_rows += rows
    counts = {}
    for lang, script in scripts.items():
        exact = unique = equal = 0
        for label, rows in native_text.items():
            section = script.sections.get(label)
            if section is None:
                continue
            source_freq = Counter(_wrapped(t.body) for t in section.text)
            native_freq = Counter(rows)
            exact += sum((source_freq & native_freq).values())
            unique += sum(n == 1 and native_freq.get(body, 0) == 1 for body, n in source_freq.items())
            equal += len(section.text) == len(rows)
        counts[lang] = {
            'encoding': script.encoding, 'sha256': script.sha256, 'labels': len(script.sections),
            'text_labels_present': len(active & set(script.sections)),
            'source_text_rows': sum(len(section.text) for section in script.sections.values()),
            'exact_native_text_rows': exact, 'unique_exact_text_rows': unique,
            'equal_row_count_labels': equal,
            'menu_blocks': sum(len(section.menus) for section in script.sections.values()),
            'unsupported_menu_lines': sorted(set(script.unsupported)),
        }
    return {
        'version': 1, 'source_id': program['source_id'], 'languages': counts,
        'scope': 'Source structure only; no translated runtime data or semantic equivalence certified.',
        'active_text_labels': len(active), 'native_text_rows': sum(map(len, native_text.values())),
        'all_language_label_presence': len(active & common),
        'unique_chinese_text_anchors': counts['zh']['unique_exact_text_rows'],
        'equal_dialogue_row_count_candidates': common_equal_counts,
        'choice_target_candidates': aligned_menus,
        'native_choice_count': sum(map(len, native_menus.values())),
        'unique_native_choice_target_candidates': len(candidates),
        'native_choice_candidates': sorted(candidates, key=lambda row: row['pc']),
        'identical_three_language_control_skeleton_labels': skeleton_labels,
        'text_rows_on_identical_control_skeletons': skeleton_rows,
        'active_native_labels_on_identical_skeleton': active_skeletons,
        'active_native_rows_on_identical_skeleton': active_rows,
        'active_native_equal_row_count_candidates': equal_rows,
        'unsupported_menu_lines': sum(len(set(script.unsupported)) for script in scripts.values()),
        'details': row_details, 'runtime_ready': False,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--story', required=True, type=Path, help='Current compiled story.json (read only)')
    parser.add_argument('--zh', required=True, type=Path, help='GB18030 Hawkwin Chinese script')
    parser.add_argument('--ja', required=True, type=Path, help='UTF-8 Japanese script')
    parser.add_argument('--en', required=True, type=Path, help='UTF-8 English script')
    parser.add_argument('--output', required=True, type=Path, help='Fresh JSON report, outside inputs')
    args = parser.parse_args(argv)
    paths = {lang: getattr(args, lang) for lang in ('zh', 'ja', 'en')}
    try:
        output = safe_output(args.output, [args.story, *paths.values()])
        scripts = {lang: parse_script(path.read_bytes(), lang) for lang, path in paths.items()}
        program = json.loads(args.story.read_text(encoding='utf-8-sig'))
        report = audit(program, scripts)
        output.parent.mkdir(parents=True, exist_ok=True)
        with output.open('x', encoding='utf-8', newline='\n') as file:
            json.dump(report, file, ensure_ascii=False, indent=2)
            file.write('\n')
    except (OSError, UnicodeError, ValueError, KeyError, TypeError) as error:
        parser.exit(1, f'Localization audit failed: {error}\n')
    print(f'Localization structure report: {output} (runtime_ready=false)')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
