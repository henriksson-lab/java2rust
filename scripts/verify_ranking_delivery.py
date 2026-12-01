#!/usr/bin/env python3
"""Replay an explicitly reviewed, exact Ranking packet. Never execute inputs."""
import argparse
from collections import Counter
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import sys
sys.dont_write_bytecode = True

PIN = '2937eb2e711483d8ea9dc216af45c16fd0066b77'
MODES = ('matrix', 'functional', 'random', 'boundary', 'reentry')
COUNTS = {'type': 6, 'field': 26, 'constructor': 9, 'method': 19}
DISPOSITIONS = {'type_representation', 'field_storage', 'enum_variant', 'constant_storage',
                'constructor_body', 'method_body', 'abstract_contract'}
ORACLE_TESTS = {'java-runtime-java-text-case/runtime/java-text-case/tests/' + name
                for name in ('defaults_oracle.rs', 'locale_oracle.rs', 'oracle.rs')}
PROCESS = re.compile(r'\b(?:std::process::Command|Command::new|JNIEnv|JavaVM|libjvm)\b')


def require(value, reason):
    if not value:
        raise RuntimeError(reason)


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def file_sha(path):
    return digest(Path(path).read_bytes())


def load(path):
    return json.loads(Path(path).read_text())


def safe_file(root, relative):
    root, relative = Path(root).resolve(), Path(relative)
    require(not relative.is_absolute() and relative.parts and '..' not in relative.parts,
            'foreign artifact path')
    candidate = root / relative
    require(candidate.is_file() and not candidate.is_symlink()
            and candidate.resolve().is_relative_to(root), 'artifact missing or escaped')
    return candidate


def manifest(root):
    root = Path(root)
    result = {}
    for path in root.rglob('*'):
        require(not path.is_symlink(), 'artifact tree symlink')
        if path.is_file():
            result[path.relative_to(root).as_posix()] = file_sha(path)
    return result


def terminal(result, passing=False):
    require(result.get('final_guards_equal') is True
            and result.get('all_started_children_reaped') is True, 'guard or reaping failure')
    require(isinstance(result.get('status'), str)
            and result['status'] not in ('PREPARING', 'RUNNING'), 'nonterminal packet')
    if passing:
        require(result['status'].startswith('PASS_'), 'passing component or parity required')


def exact_rows(review_rows, original_rows, id_key='id_sha256'):
    wanted = {row[id_key]: row for row in original_rows}
    require(len(wanted) == len(original_rows), 'duplicate original census ID')
    observed = {row['original_id']: row for row in review_rows}
    require(len(observed) == len(review_rows), 'duplicate reviewed original ID')
    require(set(observed) == set(wanted), 'missing or foreign original ID')
    for key, row in observed.items():
        require(row['original'] == wanted[key], 'stale original row or source span')
    return observed


def derived_key(row):
    return (row['owner_binary'], row['kind'], row['name'], row['erased_descriptor'])


def exact_derived(review_rows, census_rows):
    wanted = {derived_key(row): row for row in census_rows}
    observed = {derived_key(row['original']): row for row in review_rows}
    require(len(wanted) == len(census_rows) and len(observed) == len(review_rows),
            'duplicate derived enum member')
    require(set(wanted) == set(observed), 'missing or foreign derived enum member')
    for key, row in observed.items():
        require(row['original'] == wanted[key], 'stale derived enum member')
        require(row['disposition'] in ('enum_helper', 'enum_constructor_representation'),
                'unreviewed derived disposition')
        require(row.get('rationale') and row.get('artifacts'), 'derived member lacks reviewed mapping')


def masked(text):
    from rust_item_utils import rust_code_mask_lines
    return ''.join(rust_code_mask_lines(text.splitlines(keepends=True)))


def braced_end(code, opening):
    require(opening >= 0 and code[opening] == '{', 'braced item missing body')
    depth = 0
    for pos in range(opening, len(code)):
        if code[pos] == '{':
            depth += 1
        elif code[pos] == '}':
            depth -= 1
            if depth == 0:
                return pos + 1
    raise RuntimeError('unterminated Rust item')


def enclosing_owner(code, offset):
    regions = []
    pattern = re.compile(r'(?m)^[ \t]*(impl(?:\b|<)[^{;]*|(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|trait)\s+\w+[^\n{]*)\{')
    for match in pattern.finditer(code, 0, offset):
        opening = match.end() - 1
        if braced_end(code, opening) <= offset:
            continue
        header = match.group(1).strip()
        if header.startswith('impl'):
            # Header whitespace may span lines. Semicolon/body boundaries stay
            # bounded; the shared helper retains the exact trait and carrier.
            from rust_item_utils import impl_header_parts
            parts = impl_header_parts(' '.join(header.split()) + ' {')
            require(parts is not None, 'unrecognized owning impl header')
            owner, trait = parts[1], parts[0]
        else:
            owner = re.search(r'\b(?:struct|enum|trait)\s+(\w+)', header).group(1)
            trait = None
        regions.append((opening, owner, trait))
    if not regions:
        return None, None, None
    _, owner, trait = max(regions)
    return re.sub(r'\s+', '', owner), re.sub(r'\s+', '', trait) if trait else None, max(regions)[0]


def artifact(ref, packet_roots, expected_source_owner=None, *, allow_counter_items=False, allow_runtime_items=False):
    require(ref['packet'] in packet_roots, 'foreign packet link')
    if expected_source_owner is not None:
        require(ref.get('source_owner') == expected_source_owner, 'wrong original declaring owner')
    path = safe_file(packet_roots[ref['packet']], ref['path'])
    raw = path.read_bytes()
    require(digest(raw) == ref['file_sha256'], 'changed generated artifact')
    start, end = ref['start_utf8_byte'], ref['end_utf8_byte']
    require(type(start) is int and type(end) is int and 0 <= start < end <= len(raw), 'invalid item span')
    selected = raw[start:end]
    require(digest(selected) == ref['item_sha256'], 'changed reviewed item body/storage')
    # UTF8 boundaries and lexical masking are independently replayed. Quotes,
    # raw strings and comments cannot terminate the selected item prematurely.
    text, prefix = raw.decode('utf-8'), raw[:start].decode('utf-8')
    char_start, char_end = len(prefix), len(raw[:end].decode('utf-8'))
    code = masked(text)
    item = code[char_start:char_end]
    require(char_start == 0 or code[char_start-1] != "'", 'Rust lifetime token is not an item declaration')
    previous_code = code[:char_start].rstrip()
    require(not previous_code or previous_code[-1] in '{};]', 'span starts inside another declaration/item')
    symbol = re.escape(ref['symbol'])
    kind = ref['kind']
    require(allow_counter_items or (allow_runtime_items and kind == 'module')
            or kind not in ('impl', 'type_alias', 'macro_invocation', 'macro_definition', 'module'),
            'counter-only artifact kind is not a declaration/body receipt')
    if kind in ('method', 'trait_method'):
        require(re.match(r'(?:pub(?:\([^)]*\))?\s+)?(?:async\s+|unsafe\s+|const\s+)?fn\s+' + symbol + r'\b', item),
                'item is not selected function')
    elif kind == 'type':
        require(re.match(r'(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|trait)\s+' + symbol + r'\b', item),
                'item is not selected type')
    elif kind == 'impl':
        require(ref['symbol'] == 'impl' and re.match(r'impl(?:\b|<)', item), 'item is not selected impl')
    elif kind == 'type_alias':
        require(re.match(r'(?:pub(?:\([^)]*\))?\s+)?type\s+' + symbol + r'\b', item),
                'item is not selected type alias')
    elif kind == 'macro_invocation':
        require(re.match(symbol + r'\s*!\s*[({[]', item), 'item is not selected macro invocation')
    elif kind == 'macro_definition':
        require(re.match(r'macro_rules!\s*' + symbol + r'\s*[({[]', item), 'item is not selected macro definition')
    elif kind == 'module':
        require(re.match(r'(?:pub(?:\([^)]*\))?\s+)?mod\s+' + symbol + r'\b', item),
                'item is not selected inline module')
    elif kind in ('storage', 'const'):
        require(re.match(r'(?:pub(?:\([^)]*\))?\s+)?(?:static(?:\s+mut)?|const)\s+' + symbol + r'\b', item),
                'item is not selected storage/constant')
    else:
        raise RuntimeError('unsupported structural artifact kind')
    owner, trait, owner_opening = enclosing_owner(code, char_start)
    if kind == 'impl':
        from rust_item_utils import impl_header_parts
        opening = code.find('{', char_start, char_end)
        header = ' '.join(code[char_start:opening].split())
        parts = impl_header_parts(' '.join(header.split()) + ' {') if opening >= 0 else None
        require(parts is not None, 'invalid impl header')
        selected_trait, selected_owner = parts
        require(re.sub(r'\s+', '', selected_owner) == re.sub(r'\s+', '', ref.get('rust_owner') or '')
                and (re.sub(r'\s+', '', selected_trait) if selected_trait else None)
                == (re.sub(r'\s+', '', ref['rust_trait']) if ref.get('rust_trait') else None),
                'wrong selected impl owner or trait')
        require(owner_opening is None and code[:char_start].count('{') == code[:char_start].count('}'),
                'impl is not top-level')
    else:
        require(owner == (re.sub(r'\s+', '', ref['rust_owner']) if ref.get('rust_owner') else None)
                and trait == (re.sub(r'\s+', '', ref['rust_trait']) if ref.get('rust_trait') else None),
                'wrong Rust owning impl/type/trait')
        if owner_opening is None:
            require(code[:char_start].count('{') == code[:char_start].count('}'), 'item is not top-level')
        else:
            require(code[:owner_opening].count('{') == code[:owner_opening].count('}')
                    and code[owner_opening:char_start].count('{') - code[owner_opening:char_start].count('}') == 1,
                    'item is not a direct associated member of top-level owner')
        if kind in ('type_alias', 'macro_invocation', 'macro_definition', 'module'):
            require(owner_opening is None, 'alias/macro is not module-level')
    from rust_item_utils import attached_outer_item_start
    lines = text.splitlines(keepends=True)
    line = text.count('\n', 0, char_start)
    attributes_start = sum(map(len, lines[:attached_outer_item_start(lines, line)]))
    attributes = text[attributes_start:char_start].encode('utf-8')
    require(digest(attributes) == ref['outer_attributes_sha256'], 'type/item attributes differ')
    if kind in ('method', 'type', 'impl', 'module'):
        opening = code.find('{', char_start, char_end)
        require(braced_end(code, opening) == char_end, 'item span is not complete')
    elif kind in ('macro_invocation', 'macro_definition'):
        from rust_item_utils import top_level_macro_items
        candidates = top_level_macro_items(text)
        spans = []
        for row in candidates:
            if row['kind'] != kind or row['name'] != ref['symbol']:
                continue
            begin = sum(map(len, lines[:row['start']]))
            end = sum(map(len, lines[:row['end']]))
            begin += len(text[begin:end]) - len(text[begin:end].lstrip())
            end -= len(text[begin:end]) - len(text[begin:end].rstrip())
            spans.append((begin, end))
        require((char_start, char_end) in spans, 'macro span is not a complete top-level macro item')
    else:
        from rust_item_utils import rust_semicolon_item_span
        lines = text.splitlines(keepends=True)
        line = text.count('\n', 0, char_start)
        column = char_start - (text.rfind('\n', 0, char_start) + 1)
        finish_line, finish_column = rust_semicolon_item_span(lines, line, column)
        require(sum(map(len, lines[:finish_line])) + finish_column == char_end,
                'semicolon item span is not complete')
    if ref.get('member') is not None:
        require(kind == 'type', 'member locator requires complete type item')
        opening = item.find('{')
        member = re.escape(ref['member'])
        matches = re.finditer(r'\b' + member + r'\s*(?::|,|=|\(|\{)', item)
        require(any(item[opening:hit.start()].count('{') - item[opening:hit.start()].count('}') == 1
                    for hit in matches), 'reviewed storage/variant member absent from owning type')
    return selected.decode('utf-8')


def world_mappings(row, packet_roots, required_roles):
    refs = row['artifacts']
    worlds = set(packet_roots)
    notes = row['world_reviews']
    require(set(notes) == worlds, 'missing or extra world-specific review')
    require({ref['packet'] for ref in refs} == worlds, 'declaration/member mapping does not cover every world')
    fingerprints = {}
    for world in worlds:
        selected = [ref for ref in refs if ref['packet'] == world]
        require(required_roles <= {ref['role'] for ref in selected}, 'required artifact roles missing in world ' + world)
        note = notes[world]
        require(note.get('approved') is True and isinstance(note.get('rationale'), str) and note['rationale'].strip(),
                'world semantic review not approved')
        fingerprints[world] = sorted((ref['role'], ref['kind'], ref['symbol'], ref.get('member') or '',
            ref.get('rust_owner') or '', ref.get('rust_trait') or '', ref['item_sha256'], ref['outer_attributes_sha256'])
            for ref in selected)
    reference = fingerprints['matrix'] if 'matrix' in worlds else fingerprints[sorted(worlds)[0]]
    for world in worlds:
        changed = fingerprints[world] != reference
        require(type(notes[world].get('items_changed_from_matrix')) is bool
                and notes[world]['items_changed_from_matrix'] == changed,
                'changed world items lack matching explicit review note')


def declaration_rows(rows, packet_roots):
    for row in rows:
        original, disposition = row['original'], row['disposition']
        require(disposition in DISPOSITIONS and row.get('semantic_review'), 'missing explicit semantic disposition')
        allowed = {'type': {'type_representation'}, 'field': {'field_storage', 'constant_storage', 'enum_variant'},
                   'constructor': {'constructor_body'}, 'method': {'method_body', 'abstract_contract'}}
        require(disposition in allowed.get(original['kind'], set()), 'disposition does not match original declaration kind')
        if original.get('element_kind') == 'ENUM_CONSTANT':
            require(disposition == 'enum_variant', 'enum constant lacks variant representation')
        if disposition == 'constant_storage':
            require(original.get('constant_value') is not None, 'constant disposition lacks original ConstantValue')
        refs = row['artifacts']
        require(refs, 'declaration lacks complete reviewed artifacts')
        roles = {ref['role'] for ref in refs}
        required_roles = set()
        if original['kind'] in ('method', 'constructor'):
            abstract = disposition == 'abstract_contract'
            require(abstract == (not original['has_source_body_or_initializer']), 'body/abstract disposition mismatch')
            required_roles.add('contract' if abstract else 'body')
        elif original['kind'] == 'field':
            required_roles.add('enum_representation' if disposition == 'enum_variant' else 'storage')
            if original['has_source_body_or_initializer'] and disposition != 'enum_variant':
                required_roles.add('initializer')
        else:
            required_roles.add('representation')
        world_mappings(row, packet_roots, required_roles)
        for ref in refs:
            if ref['role'] in ('storage', 'enum_representation') and ref['kind'] == 'type':
                require(ref.get('member'), 'field/variant requires exact reviewed member locator')
            text = artifact(ref, packet_roots, original['owner_binary'])
            if ref['kind'] == 'method':
                require(not re.search(r'\b(?:compile_error|todo|unimplemented)\s*!', masked(text)),
                        'unsupported placeholder in reviewed production callable')
            if ref['role'] == 'body':
                require(ref['kind'] == 'method', 'body link contains only a signature')
                require(not re.search(r'\b(?:compile_error|todo|unimplemented)\s*!', masked(text)),
                        'unsupported placeholder in admitted body')
            if ref['role'] == 'contract':
                require(ref['kind'] == 'trait_method', 'abstract contract must be declaration-only')
        for delegated in row.get('delegates_to', []):
            require(delegated in {item['original_id'] for item in rows}, 'missing delegation endpoint')


def no_jvm_source(relative, text):
    require('java2rust_jvm::' not in text and (relative in ORACLE_TESTS or not PROCESS.search(text)),
            'production JVM/process marker')


def no_jvm_linkage(libraries):
    require(not any(re.search(r'^lib(?:jvm|java|jni)(?:[.\-_]|$)', library.lower())
                    for library in libraries), 'JVM library dependency')


def case_proof(parity, root, probe, verifier, lifecycle_ok):
    terminal(parity, passing=True)
    require(parity.get('probe') == probe and parity.get('native_translation_accepted') is False,
            'wrong probe or relabeled diagnostic')
    require(parity['status'] == 'PASS_' + verifier.PROBES[probe][2] + '_DIAGNOSTIC_NOT_BODY_ADMISSION',
            'wrong probe result label')
    commands = {row['label']: row for row in parity['commands']}
    require(len(commands) == len(parity['commands']), 'duplicate command label')
    expected_commands = {'javac', 'native-lock', 'native-build', 'native-linkage'}
    expected_commands.update(backend if case == 'default' else backend + '-' + case
                             for case, _ in verifier.probe_launches(probe)
                             for backend in ('original', 'native'))
    require(set(commands) == expected_commands, 'missing or extra parity subprocess')
    outputs, file_guards = {}, {}
    recorded = parity['verified_cases']
    expected_cases = {case for case, _ in verifier.probe_launches(probe)}
    case_rows = {row['name']: row for row in recorded}
    require(len(case_rows) == len(recorded) and set(case_rows) == expected_cases, 'verified-case census differs')
    for case, args in verifier.probe_launches(probe):
        labels = {backend: backend if case == 'default' else backend + '-' + case
                  for backend in ('original', 'native')}
        row = dict(arguments=list(args))
        for backend, label in labels.items():
            require(label in commands, 'missing actual case subprocess')
            command = commands[label]
            require(lifecycle_ok(command['outcome']), 'case lifecycle failed')
            if backend == 'original':
                require(command['command'] == [str(Path(parity['environment']['JAVA_HOME']) / 'bin/java'),
                    '-Xss8m', '-cp', str(Path(root) / 'classes'), verifier.PROBES[probe][0], *args],
                    'foreign original main/arguments/classpath')
            else:
                require(command['command'] == [str(Path(root) / 'target/debug/statistics-ranking-core-probe'), *args],
                        'foreign native executable')
            require(command['command'][-len(args):] == list(args) if args else True, 'case arguments differ')
            if backend == 'native':
                require(len(command['command']) == 1 + len(args), 'extra native arguments')
                env = command['environment']
                require(not env.get('LD_PRELOAD') and not env.get('LD_AUDIT'), 'native loader injection')
                require(env.get('PATH') == '' and env.get('JAVA_HOME') == '/__native_ranking_no_jvm__'
                        and env.get('RUST_MIN_STACK') == '8388608', 'native JVM/stack environment differs')
            if backend == 'original':
                require(not any(command['environment'].get(key) for key in
                    ('JAVA_TOOL_OPTIONS', '_JAVA_OPTIONS', 'JDK_JAVA_OPTIONS', 'CLASSPATH')), 'original Java option injection')
            for suffix, key in (('.stdout', backend), ('.stderr', backend + '_stderr')):
                path = safe_file(root, label + suffix)
                row[key] = path.read_bytes()
                file_guards[str(path)] = digest(row[key])
        claim = case_rows[case]
        require(set(claim) == {'name', 'arguments', 'exact_rows', 'stdout_sha256', 'stderr_sha256'}, 'unknown verified-case metadata')
        require(claim['arguments'] == list(args), 'verified-case arguments differ')
        for backend in ('original', 'native'):
            require(type(claim['exact_rows']) is int and claim['exact_rows'] == len(row[backend].splitlines()), 'verified-case row count differs')
            require(claim['stdout_sha256'] == digest(row[backend])
                    and claim['stderr_sha256'] == digest(row[backend + '_stderr']), 'verified-case output digest differs')
        outputs[case] = row
    original, native = verifier.verify_case_outputs(outputs, probe)
    verifier.verify_probe_output(original, native, probe)
    require(all(lifecycle_ok(row['outcome']) for row in commands.values()), 'prerequisite process failed')
    return outputs, file_guards


def check_file_guards(guards):
    for path, sha in guards.items():
        require(file_sha(path) == sha, 'end-of-review input drift: ' + path)


def run_artifacts(packet, parity, root, probe, verifier):
    required = {'native-linkage.stdout'}
    for case, _ in verifier.probe_launches(probe):
        for backend in ('original', 'native'):
            label = backend if case == 'default' else backend + '-' + case
            required.update(label + suffix for suffix in ('.stdout', '.stderr'))
    dep_rows = parity['native_dep_info']['files']
    for raw in dep_rows:
        path = Path(raw)
        require(path.is_absolute() and path.is_relative_to(Path(root)), 'foreign native dep-info')
        required.add(path.relative_to(root).as_posix())
    claimed = packet['run_artifacts_sha256']
    require(set(claimed) == required, 'missing or extra reviewed run artifacts')
    guards = {}
    for relative, sha in claimed.items():
        path = safe_file(root, relative)
        require(file_sha(path) == sha, 'reviewed run artifact differs')
        guards[str(path)] = sha
    for path, sha in dep_rows.items():
        require(guards[str(Path(path).resolve())] == sha, 'dep-info review/RESULT hash conflict')
    return guards


def packet_identity(result, parity, review, probe, base):
    terminal(result)
    require(result['corpus']['commit'] == PIN and result['corpus']['id'] == review['corpus']['id'], 'cross-corpus packet')
    require({p: row['sha256'] for p, row in result['sources'].items()} == review['corpus']['sources'], 'cross-packet production source mismatch')
    require(len(result['sources']) == 5 and not result['resources'], 'production closure mismatch')
    require(result['corpus'].get('production_dependencies') == [], 'unexpected production Java dependency closure')
    require({name: row['sha256'] for name, row in result['producer_roles'].items()} == review['producer']['sha256'], 'cross-producer packet')
    require(Path(parity['baseline']).resolve() == Path(base).resolve(), 'parity references another packet')
    require(parity['probe'] == probe, 'cross-mode parity packet')
    require({name: row['sha256'] for name, row in parity['roles'].items()} == review['producer']['sha256'], 'parity role mismatch')


def review_identity(review, raw, expected_sha):
    require(re.fullmatch('[0-9a-f]{64}', expected_sha or '') and digest(raw) == expected_sha, 'review SHA differs')
    require(review.get('schema') == 'ranking-reviewed-delivery-v1', 'unknown review schema')
    decision = review['decision']
    require(decision.get('approved') is True and decision.get('reviewer') and decision.get('rationale'),
            'explicit reviewer approval missing')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, required=True)
    parser.add_argument('--review', type=Path, required=True)
    parser.add_argument('--expected-review-sha256', required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    raw = args.review.read_bytes()
    review = json.loads(raw)
    review_identity(review, raw, args.expected_review_sha256)
    recipe_paths = {'$checker': Path(__file__).resolve()}
    for name in ('checkpoint_support.py', 'jvm_component_dep_info.py', 'source_declaration_census.py',
                 'rust_item_utils.py', 'verify-commons-statistics-ranking.py'):
        recipe_paths['scripts/' + name] = args.repo.resolve() / 'scripts' / name
    recipe_hashes = {name: file_sha(path) for name, path in recipe_paths.items()}
    require(recipe_hashes == review['recipe_sha256'], 'checker/helper recipe is not the reviewed version')
    sys.path.insert(0, str(args.repo.resolve() / 'scripts'))
    from checkpoint_support import check_frozen_tree, lifecycle_ok
    from jvm_component_dep_info import recreate_proof, make_rules
    from source_declaration_census import validate_census
    spec = importlib.util.spec_from_file_location('ranking_behavior', args.repo / 'scripts/verify-commons-statistics-ranking.py')
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    require(review['corpus']['id'] == 'commons-statistics-ranking-1.3' and review['corpus']['commit'] == PIN,
            'wrong Ranking scope/pin')
    expected_sources = {'commons-statistics-ranking/src/main/java/org/apache/commons/statistics/ranking/' + name
                        for name in ('NaturalRanking.java', 'RankingAlgorithm.java', 'NaNStrategy.java', 'TiesStrategy.java', 'package-info.java')}
    require(set(review['corpus']['sources']) == expected_sources, 'wrong production file set')
    require(set(review['packets']) == set(MODES), 'five exact packets required')
    component = Path(review['producer']['component'])
    component_result = load(component / 'RESULT.json')
    terminal(component_result, passing=True)
    roles = load(component / 'ROLES.json')
    require(set(roles) == {'cli', 'regular-rlib'}, 'wrong normal producer roles')
    for name, role in roles.items():
        require(file_sha(role['path']) == role['sha256'] == review['producer']['sha256'][name], 'producer artifact differs')
        profile = role['cargo_artifact']['profile']
        require(profile.get('test') is False and profile.get('opt_level') == '1' and profile.get('debuginfo') == 0,
                'not authenticated normal producer')
    source = component / 'source'
    check_frozen_tree(source, load(component / 'SOURCE-ROWS.json'))
    proof = load(component / 'DEP-INFO-PROOF.json')
    require(recreate_proof(proof, roles, component / 'build.stdout', source, proof['waived_roots']), 'producer dependency proof differs')
    roots, censuses, packet_results = {}, {}, {}
    guarded = {str(args.review): digest(raw)}
    guarded.update({str(path): recipe_hashes[name] for name, path in recipe_paths.items()})
    for name in ('RESULT.json', 'ROLES.json', 'DEP-INFO-PROOF.json', 'SOURCE-ROWS.json', 'build.stdout'):
        guarded[str(component / name)] = file_sha(component / name)
    for role in roles.values():
        guarded[role['path']] = role['sha256']
    for probe, packet in review['packets'].items():
        base, parity_root = Path(packet['baseline']), Path(packet['parity'])
        for label, directory in (('baseline', base), ('parity', parity_root)):
            path = directory / 'RESULT.json'
            require(file_sha(path) == packet[label + '_result_sha256'], 'changed packet result')
            guarded[str(path)] = file_sha(path)
        result, parity = load(base / 'RESULT.json'), load(parity_root / 'RESULT.json')
        packet_identity(result, parity, review, probe, base)
        baseline_commands = {row['label']: row for row in result['commands']}
        require(len(baseline_commands) == len(result['commands']) and
            set(baseline_commands) == {'javac', 'declaration-census-build', 'declaration-census', 'translation'},
            'unexpected compile-only baseline stages')
        require(all(lifecycle_ok(row['outcome']) and row.get('guards_equal') is True
                    for row in baseline_commands.values()), 'baseline stage lifecycle/guard failure')
        require(not result.get('diagnostic_output_markers')
            and result['pipeline_summary'].get('diagnostic_output_only') != 'true'
            and not any((base / 'translation').rglob('diagnostic-output-selection.json')), 'partial diagnostic output')
        jdk = Path(parity['environment']['JAVA_HOME'])
        require(re.search(r'^JAVA_VERSION="19(?:[.+-][^"]*)?"$', (jdk / 'release').read_text(), re.M), 'wrong original JDK profile')
        java_main, java_source, rust_source, _ = verifier.probe_inputs(args.repo.resolve(), base, result, probe)
        require(parity['original_main'] == java_main, 'wrong original main metadata')
        require(file_sha(parity_root / 'callers' / java_source.name) == file_sha(java_source), 'copied original caller differs')
        require(file_sha(parity_root / 'probe/src/main.rs') == file_sha(rust_source), 'copied thin native caller differs')
        require(manifest(parity_root / 'classes') == parity['java_classes'], 'original class manifest differs')
        require(result['pipeline_status_census_valid'] is True and result['pipeline_summary_producer_matches_roles_cli'] is True,
                'incomplete or foreign producer packet')
        summary = result['pipeline_summary']
        require(summary['cargo_check'] == 'ok', 'whole Rust crate did not compile')
        for metric in ('translate_failed_files', 'parse_failures', 'cargo_check_errors', 'unsupported_statements',
                       'unsupported_members', 'unsupported_expressions', 'stubbed_constants', 'invalid_pattern_files'):
            require(summary[metric] == '0', 'rejected translated packet: ' + metric)
        roots[probe] = Path(result['generated_evidence']['path'])
        require(roots[probe].resolve() == (base / 'translation/generated-crate').resolve(), 'foreign generated root')
        require(manifest(roots[probe]) == result['generated_evidence']['files'] == parity['generated_manifest'], 'generated manifest mismatch')
        for mapping in (result['guarded_inputs_sha256'], parity['guarded_inputs']):
            for path, sha in mapping.items():
                require(path not in guarded or guarded[path] == sha, 'conflicting guarded input across packets')
                require(file_sha(path) == sha, 'retained guarded input differs')
                guarded[path] = sha
        linkage_command = next((row for row in parity['commands'] if row['label'] == 'native-linkage'), None)
        binary = parity_root / 'target/debug/statistics-ranking-core-probe'
        require(binary.read_bytes()[:4] == b'\x7fELF', 'not a native ELF executable')
        require(linkage_command is not None and linkage_command['command'] == ['/usr/bin/readelf', '-d', str(binary)], 'foreign linkage query')
        libraries = re.findall(r'\(NEEDED\).*?\[([^]]+)\]', (parity_root / 'native-linkage.stdout').read_text())
        require(libraries == parity['needed'], 'linkage report differs from captured evidence')
        no_jvm_linkage(libraries)
        for relative, sha in result['generated_evidence']['files'].items():
            if relative.endswith('.rs'):
                text = safe_file(roots[probe], relative).read_text()
                no_jvm_source(relative, text)
        require('java2rust-jvm' not in (roots[probe] / 'Cargo.toml').read_text(), 'JVM crate dependency')
        dep_files = parity['native_dep_info']['files']
        require(dep_files, 'missing production dep-info')
        require({str(path) for path in (parity_root / 'target').rglob('*.d')} == set(dep_files), 'incomplete native dep-info census')
        dependencies = set()
        for path, sha in dep_files.items():
            require(file_sha(path) == sha, 'changed native dep-info')
            rules, _ = make_rules(Path(path).read_bytes())
            for _, names in rules:
                for name in names:
                    p = Path(name)
                    for cwd in (parity_root, parity_root / 'probe', roots[probe], Path(path).parent):
                        dependencies.add(str(p.resolve() if p.is_absolute() else (cwd / p).resolve()))
        require(not dependencies.intersection(str((roots[probe] / p).resolve()) for p in ORACLE_TESTS), 'Java oracle entered native dependencies')
        expected_sources = [str(base / 'staged' / name) for name in result['sources']]
        javac = next((row for row in parity['commands'] if row['label'] == 'javac'), None)
        require(javac is not None and javac['command'] == [str(Path(parity['environment']['JAVA_HOME']) / 'bin/javac'),
            '-proc:none', '-encoding', 'UTF-8', '-d', str(parity_root / 'classes'), *expected_sources,
            str(parity_root / 'callers' / java_source.name)], 'original compile input closure differs')
        guarded.update(run_artifacts(packet, parity, parity_root, probe, verifier))
        _, case_guards = case_proof(parity, parity_root, probe, verifier, lifecycle_ok)
        require(all(path not in guarded or guarded[path] == sha for path, sha in case_guards.items()), 'conflicting output evidence')
        guarded.update(case_guards)
        census_ref = result['original_declarations']
        require(file_sha(census_ref['path']) == census_ref['sha256'], 'census hash differs')
        census = load(census_ref['path'])
        inputs = {p: row['sha256'] for p, row in {**result['sources'], **result['extensions']}.items()}
        validate_census(census, base / 'staged', inputs, set(result['sources']), 'UTF-8')
        censuses[probe] = [row for row in census['explicit_rows'] if row['relative_path'] in result['sources']]
        require(Counter(row['kind'] for row in censuses[probe]) == COUNTS, 'original production declaration counts differ')
        exact_rows(review['declarations'], censuses[probe])
        enum_owners = {row['owner_binary'] for row in censuses[probe] if row.get('element_kind') == 'ENUM_CONSTANT'}
        derived = [row for row in census['derived_analyzed_members'] if row['owner_binary'] in enum_owners]
        require(len(derived) == 6, 'derived enum census differs')
        exact_derived(review['derived_enum_members'], derived)
        packet_results[probe] = dict(summary=summary, diagnostic_status=parity['status'])
    declaration_rows(review['declarations'], roots)
    for row in review['derived_enum_members']:
        world_mappings(row, roots, {'derived'})
        for ref in row['artifacts']:
            artifact(ref, roots, row['original']['owner_binary'])
    closure = review['closure_review']
    expected_roots = {row['original_id'] for row in review['declarations'] if row['original']['kind'] in ('method', 'constructor')}
    require(set(closure['original_roots']) == expected_roots and len(closure['original_roots']) == len(expected_roots), 'production callable root review incomplete')
    require(closure['all_production_declarations_considered'] is True and closure['no_reachable_unreviewed_placeholder'] is True,
            'closure semantic review incomplete')
    require(closure['items'], 'runtime and observer closure review missing')
    require({item['artifact']['packet'] for item in closure['items']} == set(MODES), 'observer-world closure review incomplete')
    for item in closure['items']:
        require(item['disposition'] in ('native_kernel', 'generated_adapter', 'source_contract', 'synthetic_representation', 'nonexecuted_support')
                and item.get('semantic_review'), 'closure item lacks explicit review')
        if item['disposition'] == 'nonexecuted_support':
            require(item.get('nonreachable_from_reviewed_roots') is True, 'support exclusion lacks explicit review')
        text = artifact(item['artifact'], roots)
        if item['disposition'] != 'nonexecuted_support' and item['artifact']['kind'] == 'method':
            require(not re.search(r'\b(?:compile_error|todo|unimplemented)\s*!', masked(text)),
                    'unsupported placeholder in reviewed reachable helper')
    package = review['package_info']
    require(package['path'].endswith('/package-info.java'), 'not package-info input')
    require(package['no_runtime_declarations'] is True and review['corpus']['sources'][package['path']] == package['sha256'], 'package-info receipt differs')
    require(not any(row['original']['relative_path'] == package['path'] for row in review['declarations']), 'package-info unexpectedly declares runtime members')
    check_file_guards(guarded)
    for name, root in roots.items():
        result = load(Path(review['packets'][name]['baseline']) / 'RESULT.json')
        require(manifest(root) == result['generated_evidence']['files'], 'end-of-review generated drift')
    check_frozen_tree(source, load(component / 'SOURCE-ROWS.json'))
    report = dict(status='PASS_REVIEWED_BOUNDED_RANKING_PACKET', review_sha256=digest(raw),
                  reviewer=review['decision']['reviewer'], recipe_sha256=recipe_hashes, explicit_original_count=60, derived_enum_count=6,
                  packets=packet_results, automatic_semantic_admission=False,
                  prior_results_modified=False, strict_runner_gates_modified=False)
    require(not args.out.exists(), 'review output must be fresh')
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['status'])


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, KeyError, ValueError, OSError, TypeError) as error:
        print('REVIEW_REFUSED: ' + str(error), file=sys.stderr)
        raise SystemExit(1)
