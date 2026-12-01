#!/usr/bin/env python3
"""SCRATCH candidate: replay an explicit reviewed RNG118/three-world packet; never execute inputs."""
import argparse
from collections import Counter
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import sys
sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1] if HERE.parent.name == '.tmp' else HERE.parent
sys.path.insert(0, str(REPO / 'scripts'))
# Structural/type/member parsing and proof primitives remain maintained helpers.
from verify_ranking_delivery import (require, digest, file_sha, load, safe_file, manifest,
    terminal, exact_rows, exact_derived, artifact, world_mappings, declaration_rows,
    no_jvm_source, no_jvm_linkage, run_artifacts, case_proof, check_file_guards, masked, ORACLE_TESTS)
PIN = '618490cf3f072ddc327de90109fac04f404831cb'
MODES = ('rng-scalar', 'rng-stream', 'rng-provider')
COUNTS = {'type': 12, 'field': 15, 'constructor': 6, 'method': 85}
SOURCE_PATHS = {'commons-rng-client-api/src/main/java/org/apache/commons/rng/' + name
    for name in ('JumpableUniformRandomProvider.java','LongJumpableUniformRandomProvider.java',
      'RandomProviderState.java','RestorableUniformRandomProvider.java','SplittableUniformRandomProvider.java',
      'UniformRandomProvider.java','UniformRandomProviderSupport.java','package-info.java')}

# Finite affected-contract checks, not a claim of full library preservation.
# Full Ranking preservation still needs current corpus/parity or an explicitly
# substantive reviewed equivalence packet in the delivery review.
PRESERVATION_TESTS = {
    'Ranking': {'statistics_lowering_contracts': {
        'native_functional_parent_views_preserve_identity_nulls_and_array_domains',
        'functional_array_domains_preserve_source_inputs_results_and_retained_aliases'}},
    'Numbers': {'numbers_contracts': {
        'class_initializer_guard_does_not_discard_a_fallible_body_result',
        'anonymous_adapters_call_the_lexical_static_owner_not_rust_self'}},
    'RNG': {'sampling_value_contracts': {
        'retained_array_field_can_lend_its_existing_handle_to_a_constructor'}},
    'CSV': {'csv_erased_storage_contracts': {
        'erased_array_producers_retain_the_original_owner_through_fields_and_returns'}},
    'affected-CLI': {'native_callback_input_contracts': {
        'object_backed_consumer_preserves_null_and_original_actor_reentry',
        'stream_and_retained_inputs_preserve_null_capture_aliases_and_source_failure'}},
    'translator-runtime': {'native_retained_varargs_contracts': {
        'retained_primitive_varargs_preserve_packs_aliases_null_and_argument_completion'}},
}

BEHAVIOR_REQUIREMENTS = {
    'scalar_default_values': {'rng-scalar'},
    'all_scalar_range_overloads': {'rng-scalar'},
    'byte_fills_and_subranges': {'rng-scalar'},
    'rejection_paths': {'rng-scalar'},
    'exact_draw_consumption': {'rng-scalar'},
    'boundary_arithmetic': {'rng-scalar'},
    'floating_ranges': {'rng-scalar'},
    'invalid_null_arguments_exception_timing': {'rng-scalar', 'rng-stream', 'rng-provider'},
    'shared_state_reference_identity': {'rng-scalar', 'rng-stream', 'rng-provider'},
    'inherited_default_dispatch': {'rng-scalar', 'rng-stream', 'rng-provider'},
    'uniform_stream_factory_12_forms': {'rng-stream'},
    'splittable_stream_factory_12_forms': {'rng-stream'},
    'finite_unbounded_streams': {'rng-stream', 'rng-provider'},
    'stream_laziness': {'rng-stream', 'rng-provider'},
    'early_termination': {'rng-stream', 'rng-provider'},
    'spliterator_split_traversal': {'rng-stream'},
    'spliterator_size_characteristics': {'rng-stream'},
    'action_throw_commit': {'rng-stream'},
    'callback_reentry': {'rng-scalar', 'rng-stream'},
    'jump': {'rng-provider'},
    'long_jump': {'rng-provider'},
    'split_provider_contract': {'rng-provider'},
    'save_restore_contract': {'rng-provider'},
    'abstract_provider_ports_only': set(MODES),
    'no_algorithm_shims': set(MODES),
    'nondeterminism_justification': set(MODES),
}


def validate_behavior_requirements(ledger, observers, extensions, observer_reviews):
    require(set(ledger) == set(BEHAVIOR_REQUIREMENTS), 'behavior requirement ledger incomplete or unknown ID')
    for requirement, worlds in BEHAVIOR_REQUIREMENTS.items():
        decision = ledger[requirement]
        require(decision.get('approved') is True and decision.get('rationale'), 'behavior requirement unapproved: '+requirement)
        refs = decision['references']
        require(refs and {ref['packet'] for ref in refs} == worlds, 'behavior requirement world coverage differs: '+requirement)
        for ref in refs:
            world = ref['packet']
            originals = {row['id_sha256']:row for row in observers[world]}
            require(ref['original_id'] in originals and ref['original'] == originals[ref['original_id']], 'stale/foreign observer method census row')
            original = ref['original']
            require(original['kind'] == 'method' and original['has_source_body_or_initializer'] is True
                    and original['span']['valid'] is True and original['body_or_initializer_span']['valid'] is True,
                    'behavior reference requires complete original SOURCE method/body spans')
            require(original['relative_path'] in extensions[world]
                    and original['source_sha256'] == extensions[world][original['relative_path']]['sha256'],
                    'behavior source differs from exact baseline observer')
            require(ref.get('case_description'), 'behavior reference lacks exact tested case explanation')
            reviewed = {row['original_id']:row for row in observer_reviews[world]}
            require(ref['original_id'] in reviewed and ref.get('generated_artifacts')
                    and all(item in reviewed[ref['original_id']]['artifacts'] for item in ref['generated_artifacts']),
                    'behavior reference lacks reviewed generated observer callable body')



def review_identity(review, raw, expected_sha):
    require(re.fullmatch('[0-9a-f]{64}', expected_sha or '') and digest(raw) == expected_sha, 'review SHA differs')
    require(review.get('schema') == 'rng-client-api-reviewed-delivery-v1', 'unknown review schema')
    decision = review['decision']
    require(decision.get('approved') is True and decision.get('reviewer') and decision.get('rationale'), 'explicit reviewer approval missing')
    require(set(review['packets']) == set(MODES), 'three exact RNG packets required')


def packet_identity(result, parity, review, probe, base):
    terminal(result)
    require(result.get('backend') == 'Native' and result.get('native_translation_accepted') is False, 'native diagnostic packet required')
    require(result['corpus']['id'] == 'commons-rng-client-api-1.6' and result['corpus']['commit'] == PIN, 'cross-corpus packet')
    require({p:r['sha256'] for p,r in result['sources'].items()} == review['corpus']['sources'], 'production source map differs')
    require(set(result['sources']) == SOURCE_PATHS and not result['resources'], 'exact8/resources closure required')
    require(result['corpus'].get('production_dependencies') == [], 'unexpected Java production dependencies')
    require({n:r['sha256'] for n,r in result['producer_roles'].items()} == review['producer']['sha256'], 'producer mismatch')
    require(Path(parity['baseline']).resolve() == Path(base).resolve() and parity['probe'] == probe, 'cross-world parity')
    require({n:r['sha256'] for n,r in parity['roles'].items()} == review['producer']['sha256'], 'parity producer mismatch')


def counter_occurrences(base, key, guarded):
    path = REPO / 'scripts/sweep-generated-idioms.py'
    spec = importlib.util.spec_from_file_location('rng_counter_scanner', path)
    scanner = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = scanner
    spec.loader.exec_module(scanner)
    signal = next(row for row in scanner.SIGNALS if row.key == key)
    generated = Path(base) / 'translation/generated-crate/src/generated'
    files = scanner.scan_files(generated, [Path(base) / 'translation/generated-shared-support.rs'])
    found = []
    for path in files:
        require(path.is_relative_to(Path(base).resolve()) and not path.is_symlink(), 'foreign counter input')
        raw = path.read_bytes(); guarded[str(path)] = digest(raw)
        text = raw.decode('utf-8')
        if key == 'noop_facade_call_sites':
            require(scanner.count_noop_facade_call_sites(text) == 0,
                    'positive no-op-call counter requires an unsupported occurrence locator; not admitted')
            continue
        for match in scanner.signal_matches(signal, text):
            row = dict(signal=key, path=path.relative_to(Path(base).resolve()).as_posix(),
                       start_utf8_byte=len(text[:match.start()].encode()),
                       end_utf8_byte=len(text[:match.end()].encode()),
                       match_sha256=digest(match.group().encode()))
            row['id'] = digest(json.dumps(row, sort_keys=True).encode())
            found.append(row)
    return found


def validate_occurrence_groups(groups, actual, items):
    expected = {row['id']:row for row in actual}
    observed = []
    for group in groups:
        require(type(group['item_index']) is int and 0 <= group['item_index'] < len(items), 'counter group has no reviewed item')
        require(group.get('rationale') and group['occurrences'], 'empty counter occurrence group')
        for row in group['occurrences']:
            require(row['id'] in expected and row == expected[row['id']], 'foreign/stale counter occurrence')
            observed.append(row['id'])
    require(len(observed) == len(set(observed)) and set(observed) == set(expected), 'counter occurrence inventory incomplete or duplicate')


def validate_counter_occurrence_link(occurrence, ref, base, region):
    """Join an unchanged scanner span to one exact authenticated lexical region."""
    path = safe_file(base, ref['path'])
    raw = path.read_bytes()
    require(digest(raw) == ref['file_sha256'] and occurrence['path'] == ref['path'],
            'counter input/item file differs')
    start, end = occurrence['start_utf8_byte'], occurrence['end_utf8_byte']
    require(type(start) is int and type(end) is int and 0 <= start < end <= len(raw),
            'invalid counter occurrence span')
    require(digest(raw[start:end]) == occurrence['match_sha256'], 'counter match changed')
    low, high = ref['start_utf8_byte'], ref['end_utf8_byte']
    if region == 'item':
        require(low <= start and end <= high, 'counter occurrence lies outside linked complete item')
    elif region == 'outer_whitespace':
        match = raw[start:end]
        left = start + len(match) - len(match.lstrip(b' \t\r\n'))
        right = start + len(match.rstrip(b' \t\r\n'))
        require(left < right and low <= left and right <= high,
                'counter whitespace projection escapes exact item')
        require(not raw[start:min(end, low)].strip(b' \t\r\n')
                and not raw[max(start, high):end].strip(b' \t\r\n'),
                'counter projection includes foreign non-whitespace')
    elif region == 'attached_outer_doc':
        require(ref['kind'] in ('method', 'trait_method'), 'doc marker must bind exact associated callable')
        from rust_item_utils import attached_outer_item_start
        text = raw.decode('utf-8')
        char_start = len(raw[:low].decode('utf-8'))
        lines = text.splitlines(keepends=True)
        line = text.count('\n', 0, char_start)
        attr_start = len(''.join(lines[:attached_outer_item_start(lines, line)]).encode())
        require(attr_start <= start and end <= low, 'counter doc is not attached to selected item')
        line_start = raw.rfind(b'\n', 0, start) + 1
        line_end = raw.find(b'\n', end)
        if line_end < 0: line_end = len(raw)
        require(raw[line_start:line_end].lstrip().startswith(b'///')
                and not raw[line_start:line_end].lstrip().startswith(b'////'),
                'counter marker is not an attached Rust outer doc line')
        require(digest(raw[attr_start:low]) == ref['outer_attributes_sha256'], 'attached doc/attrs changed')
    else:
        raise RuntimeError('unsupported counter occurrence lexical region')


def validate_group_item_links(groups, items, base, root, world):
    for group in groups:
        raw_ref = group['raw_item']
        require(raw_ref['packet'] == world, 'counter raw-item world differs')
        artifact(raw_ref, {world:Path(base)}, allow_counter_items=True)
        current_ref = items[group['item_index']]['artifact']
        artifact(current_ref, {world:root}, allow_counter_items=True)
        require(all(raw_ref.get(key) == current_ref.get(key) for key in ('kind','symbol','rust_owner','rust_trait','member')),
                'counter raw/final owning item differs')
        require(raw_ref['item_sha256'] == current_ref['item_sha256']
                and raw_ref['outer_attributes_sha256'] == current_ref['outer_attributes_sha256'],
                'raw counter item differs from reviewed final item; explicit assembly lineage adapter missing')
        for occurrence in group['occurrences']:
            validate_counter_occurrence_link(occurrence, raw_ref, base, group.get('occurrence_region', 'item'))


def validate_observer_callables(reviewed, observers, roots):
    require(set(reviewed) == set(MODES), 'observer callable worlds missing')
    for world in MODES:
        callables = [row for row in observers[world] if row['kind'] in ('method','constructor')]
        exact_rows(reviewed[world], callables)
        declaration_rows(reviewed[world], {world:roots[world]})


def native_dependency_paths(raw, working_roots):
    from jvm_component_dep_info import make_rules
    rules, _ = make_rules(raw)
    paths = set()
    for _, names in rules:
        for name in names:
            value = Path(name)
            for cwd in working_roots:
                paths.add(str(value.resolve() if value.is_absolute() else (Path(cwd) / value).resolve()))
    return paths


def reject_original_java_dependencies(dependencies, result, parity, base, parity_root, generated):
    base, parity_root, generated = Path(base), Path(parity_root), Path(generated)
    forbidden = {str((generated / name).resolve()) for name in ORACLE_TESTS}
    for relative, row in {**result['sources'], **result['extensions']}.items():
        forbidden.add(str((base / 'staged' / relative).resolve()))
        forbidden.add(str(Path(row['path']).resolve()))
    for relative, row in result['extensions'].items():
        forbidden.add(str((parity_root / 'callers' / Path(relative).name).resolve()))
    forbidden.update(str((parity_root / 'classes' / name).resolve()) for name in parity['java_classes'])
    forbidden.update(str(Path(name).resolve()) for name in parity['native_dep_info']['declared_oracle_tests'])
    forbidden.update(str((generated / name).resolve()) for name in parity['declared_oracle_test_inputs'])
    forbidden.update(str((generated / row['path']).resolve()) for row in parity['process_marker_inventory'])
    classpath_roots = set()
    for command in parity['commands']:
        if command['label'] not in ('javac', 'original') and not command['label'].startswith('original-'):
            continue
        argv = command['command']
        for index, arg in enumerate(argv):
            if arg in ('-cp','-classpath','--class-path'):
                require(index + 1 < len(argv), 'missing recorded Java classpath')
                classpath_roots.update(Path(path).resolve() for path in argv[index+1].split(':') if path)
            elif arg.startswith('--class-path='):
                classpath_roots.update(Path(path).resolve() for path in arg.split('=',1)[1].split(':') if path)
    for raw in dependencies:
        path = Path(raw).resolve()
        require(path.suffix.lower() not in ('.java','.class'), 'Java SOURCE/classfile entered native dependencies')
        require(str(path) not in forbidden and not any(path == root or path.is_relative_to(root) for root in classpath_roots),
                'original/caller/classpath oracle entered native dependencies')


def validate_counter_review(packet, result, root, guarded):
    """Explicit raw-report classification, plus a complete final-item inventory.

    Aggregate counts are retained as observations; reviewer must supply each
    selected/nonexecuted item and exact full artifact, not a zero-counter claim.
    """
    review = packet['counter_review']
    report = Path(packet['baseline']) / 'translation/idiom-sweep.tsv'
    require(file_sha(report) == review['report_sha256'], 'counter report differs')
    guarded[str(report)] = review['report_sha256']
    attachment_path = Path(review['occurrence_accounting']['path'])
    require(file_sha(attachment_path) == review['occurrence_accounting']['sha256'], 'counter accounting attachment differs')
    guarded[str(attachment_path)] = review['occurrence_accounting']['sha256']
    accounting = load(attachment_path)
    require(accounting['schema'] == 'rng-diagnostic-occurrence-accounting-v1' and accounting['probe'] == packet['probe']
            and accounting['baseline_result_sha256'] == packet['baseline_result_sha256'], 'counter accounting belongs to another packet')
    keys = ('unmodelled_types','unmodelled_call_sites','noop_facade_methods','noop_facade_call_sites','unmodelled_upcast_conversions')
    require(set(review['signals']) == set(keys), 'counter classification census differs')
    require(set(accounting['signals']) == set(keys), 'counter attachment signal census differs')
    for key in keys:
        row = review['signals'][key]
        actual = counter_occurrences(Path(packet['baseline']).resolve(), key, guarded)
        require(len(actual) == int(row['observed_count']), 'current counter occurrence count differs')
        validate_occurrence_groups(accounting['signals'][key], actual, row['items'])
        validate_group_item_links(accounting['signals'][key], row['items'], packet['baseline'], root, packet['probe'])
        require(str(row['observed_count']) == result['pipeline_summary'][key], 'counter count differs')
        require(row.get('approved') is True and row.get('rationale'), 'counter semantic review missing')
        require(row.get('all_occurrences_accounted') is True, 'unclassified counter occurrences')
        if int(row['observed_count']):
            require(row['items'], 'nonzero signal lacks full-item disposition evidence')
        for item in row['items']:
            require(item['disposition'] in ('native_selected','source_selected','nonexecuted_support')
                    and item.get('rationale'), 'counter item disposition missing')
            require(item['artifact']['packet'] == packet['probe'], 'counter item cross-world')
            artifact(item['artifact'], {packet['probe']:root}, allow_counter_items=True)
            if item['disposition'] == 'nonexecuted_support':
                require(item.get('nonreachable_from_reviewed_roots') is True, 'unused counter item lacks explicit closure review')
            else:
                text = artifact(item['artifact'], {packet['probe']:root}, allow_counter_items=True)
                require(not re.search(r'\b(?:compile_error|todo|unimplemented)\s*!', masked(text)), 'reachable counter placeholder')


def validate_package_info(review):
    package = review['package_info']
    require(package['path'] in SOURCE_PATHS and package['path'].endswith('/package-info.java'), 'not exact package-info input')
    require(package['no_runtime_declarations'] is True and review['corpus']['sources'][package['path']] == package['sha256'], 'package-info receipt differs')
    require(not any(row['original']['relative_path'] == package['path'] for row in review['declarations']), 'package-info unexpectedly declares runtime members')


def preservation_cohorts():
    # Only import the maintained, separately hash-bound recipe, never arbitrary
    # executable Python from a receipt directory.
    path = REPO / 'scripts/verify-native-translator-contracts.py'
    spec = importlib.util.spec_from_file_location('rng_preservation_contract_recipe', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.COHORTS


def preservation_test_selection(record, root, guarded, lifecycle_ok, cohorts):
    """Replay which exact native contract tests ran, not a supplied label."""
    from checkpoint_support import catalogue, verdict
    cohort = record.get('cohort')
    require(record.get('status') == 'PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE'
            and cohort in cohorts and cohorts[cohort], 'unknown/non-native preservation cohort')
    configured = cohorts[cohort]
    require(set(record['hosts']) == set(configured), 'preservation host/cohort census differs')
    commands = {row['label']: row for row in record['commands']}
    require(len(commands) == len(record['commands']), 'duplicate preservation command labels')
    def keep(path):
        path = Path(path)
        require(path.is_file() and not path.is_symlink(), 'preservation artifact missing/symlink')
        value = file_sha(path)
        require(str(path) not in guarded or guarded[str(path)] == value, 'preservation artifact conflict')
        guarded[str(path)] = value
        return path
    frozen_path = keep(root / 'SOURCE-ROWS.json')
    frozen_rows = load(frozen_path)
    from checkpoint_support import check_frozen_tree
    check_frozen_tree(Path(record['source']), frozen_rows)
    from checkpoint_support import source_paths
    maintained_tests = {}
    for relative in source_paths(REPO):
        if relative.startswith('tests/'):
            path = keep(REPO / relative)
            maintained_tests[relative] = guarded[str(path)]
    require({path: value for path, value in frozen_rows.items() if path.startswith('tests/')}
            == maintained_tests, 'preservation tests/helper/fixture closure differs from reviewed maintained tree')
    for relative, value in frozen_rows.items():
        path = str(Path(record['source']) / relative)
        require(path not in guarded or guarded[path] == value, 'preservation source guard conflict')
        guarded[path] = value
    for role in record['roles'].values():
        path = keep(role['path'])
        require(guarded[str(path)] == role['sha256'], 'preservation normal role artifact differs')
    ran = set()
    for host_name, selection in configured.items():
        host = record['hosts'][host_name]
        executable = keep(host['path'])
        require(guarded[str(executable)] == host['sha256'], 'preservation host hash differs')
        require(all(name in commands for name in (host_name, host_name+'-list', host_name+'-build')),
                'preservation build/list/run missing')
        build, listing, run = [commands[name] for name in
                              (host_name+'-build', host_name+'-list', host_name)]
        require(all(lifecycle_ok(row['outcome']) and row.get('guards_equal') is True
                    for row in (build, listing, run)), 'preservation host stage failed')
        test_relative = 'tests/'+host_name+'.rs'
        test_source = keep(Path(record['source']) / test_relative)
        maintained = keep(REPO / test_relative)
        require(guarded[str(test_source)] == frozen_rows.get(test_relative) == guarded[str(maintained)],
                'preservation test SOURCE differs from reviewed maintained contract')
        command = build['command']
        externs = [command[index+1] for index, value in enumerate(command[:-1]) if value == '--extern']
        normal_externs = [value for value in externs if value.startswith('new_java2rust=')]
        require('--test' in command and command[command.index('--test')+1]
                == str(Path(record['source']) / 'tests' / (host_name+'.rs'))
                and '--crate-name' in command and command[command.index('--crate-name')+1] == host_name
                and '-o' in command and command[command.index('-o')+1] == str(executable)
                and normal_externs == ['new_java2rust='+record['roles']['regular-rlib']['path']],
                'preservation host build does not bind source/normal rlib')
        require(listing['command'] == [str(executable), '--list'], 'foreign preservation host catalogue')
        names = catalogue(keep(root / (host_name+'-list.stdout')).read_text())
        require(names and len(names) == len(set(names)), 'invalid preservation host catalogue')
        wanted = names if selection is None else list(selection)
        require(wanted and len(wanted) == len(set(wanted)) and set(wanted) <= set(names),
                'preservation selected test census differs')
        require(run['command'] == [str(executable), '--exact', *wanted, '--nocapture', '--test-threads=1'],
                'preservation actual test command differs from cohort selection')
        environment = dict(record['environment'])
        environment.update(run.get('environment_overrides', {}))
        require(environment.get('RUST_MIN_STACK') == '8388608', 'preservation test stack recipe differs')
        observed = verdict(keep(root / (host_name+'.stdout')).read_text(), wanted)
        require(observed['exact_nonzero_pass'] is True
                and json.loads(json.dumps(observed)) == run.get('verdict'), 'preservation test PASS verdict differs')
        keep(root / (host_name+'.stderr'))
        ran.update((host_name, name) for name in wanted)
    return ran


def require_preservation_coverage(label, observed):
    required = {(host, name) for host, names in PRESERVATION_TESTS[label].items() for name in names}
    require(required <= observed, 'preservation missing actual affected-contract selectors: '+label)
    return sorted(required)


def runtime_artifact(ref, roots, *, selected=True):
    """Replay whole native modules without admitting them as SOURCE bodies.

    This trusted runtime path permits exact top-level modules containing native
    functions and initializer macros. Ordinary declarations/observer callables
    still require their exact method/type/storage receipts.
    """
    text = artifact(ref, roots, allow_runtime_items=True)
    if selected and ref['kind'] in ('method', 'module'):
        require(not re.search(r'\b(?:compile_error|todo|unimplemented)\s*!', masked(text)),
                'unsupported placeholder in reviewed reachable helper')
    return text


def validate_runtime_item(item, roots):
    require(item['disposition'] in ('native_kernel', 'generated_adapter', 'source_contract', 'synthetic_representation', 'nonexecuted_support')
            and item.get('semantic_review'), 'closure item lacks explicit review')
    if item['disposition'] == 'nonexecuted_support':
        require(item.get('nonreachable_from_reviewed_roots') is True, 'support exclusion lacks explicit review')
    return runtime_artifact(item['artifact'], roots, selected=item['disposition'] != 'nonexecuted_support')


def validate_completion_extras(review, roots, guarded, lifecycle_ok):
    closure = review['closure_review']
    require(closure.get('items') and all(item.get('approved') is True for item in closure['items']), 'selected runtime item review unapproved')
    require(closure.get('initialization_review_complete') is True and closure.get('initialization_rationale'), 'initialization review missing')
    require(set(closure['initialization_items']) == set(MODES), 'per-world initialization evidence missing')
    for world, refs in closure['initialization_items'].items():
        require(refs, 'initialization items empty')
        for ref in refs:
            require(ref['packet'] == world, 'initialization item cross-world')
            runtime_artifact(ref, roots)
    preservation = review['preservation']
    required = set(PRESERVATION_TESTS)
    cohorts = preservation_cohorts()
    evidence = {}
    selections = {}
    require(set(preservation) == required, 'preservation requirement census differs')
    for label, row in preservation.items():
        require(row.get('approved') is True and row.get('rationale'), 'preservation review missing: '+label)
        observed_tests = set()
        if row['disposition'] == 'unaffected':
            raise RuntimeError('unaffected preservation equivalence is not implemented; current same-pair verified receipts required')
        else:
            require(row['disposition'] == 'verified' and row['results'], 'preservation run evidence missing')
            for proof in row['results']:
                path = Path(proof['path']);require(file_sha(path) == proof['sha256'], 'preservation result differs')
                record = load(path);terminal(record, passing=True)
                require({name: role['sha256'] for name, role in record['roles'].items()} == review['producer']['sha256'], 'preservation producer differs')
                require(record['commands'] and all(lifecycle_ok(command['outcome']) for command in record['commands']), 'preservation subprocess lifecycle failed')
                require(record.get('all_started_children_reaped') is True, 'preservation lifecycle failed')
                guarded[str(path)] = proof['sha256']
                key = (str(path.resolve()), proof['sha256'])
                if key not in selections:
                    selections[key] = preservation_test_selection(record, path.parent, guarded, lifecycle_ok, cohorts)
                observed_tests.update(selections[key])
        evidence[label] = dict(scope='bounded_affected_contracts_not_full_library_parity',
                               required_selectors=require_preservation_coverage(label, observed_tests))
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, required=True)
    parser.add_argument('--review', type=Path, required=True)
    parser.add_argument('--expected-review-sha256', required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    require(args.repo.resolve() == REPO.resolve(), 'requested repo differs from imported proof helper root')
    raw = args.review.read_bytes()
    review = json.loads(raw)
    review_identity(review, raw, args.expected_review_sha256)
    recipe_paths = {'$checker': Path(__file__).resolve()}
    for name in ('checkpoint_support.py', 'jvm_component_dep_info.py', 'source_declaration_census.py',
                 'rust_item_utils.py', 'verify-commons-statistics-ranking.py', 'verify_ranking_delivery.py', 'sweep-generated-idioms.py',
                 'verify-native-translator-contracts.py'):
        recipe_paths['scripts/' + name] = args.repo.resolve() / 'scripts' / name
    for host in {host for tests in PRESERVATION_TESTS.values() for host in tests}:
        recipe_paths['tests/'+host+'.rs'] = args.repo.resolve() / 'tests' / (host+'.rs')
    recipe_hashes = {name: file_sha(path) for name, path in recipe_paths.items()}
    require(recipe_hashes == review['recipe_sha256'], 'checker/helper recipe is not the reviewed version')
    sys.path.insert(0, str(args.repo.resolve() / 'scripts'))
    from checkpoint_support import check_frozen_tree, lifecycle_ok
    from jvm_component_dep_info import recreate_proof, make_rules
    from source_declaration_census import validate_census
    spec = importlib.util.spec_from_file_location('ranking_behavior', args.repo / 'scripts/verify-commons-statistics-ranking.py')
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    require(review['corpus']['id'] == 'commons-rng-client-api-1.6' and review['corpus']['commit'] == PIN,
            'wrong RNG client-api scope/pin')
    require(set(review['corpus']['sources']) == SOURCE_PATHS, 'wrong production file set')
    require(set(review['packets']) == set(MODES), 'three exact RNG packets required')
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
    observer_censuses, observer_extensions = {}, {}
    guarded = {str(args.review): digest(raw)}
    guarded.update({str(path): recipe_hashes[name] for name, path in recipe_paths.items()})
    for name in ('RESULT.json', 'ROLES.json', 'DEP-INFO-PROOF.json', 'SOURCE-ROWS.json', 'build.stdout'):
        guarded[str(component / name)] = file_sha(component / name)
    for role in roles.values():
        guarded[role['path']] = role['sha256']
    for probe, packet in review['packets'].items():
        require(packet['probe'] == probe, 'packet mode differs')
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
            dependencies.update(native_dependency_paths(Path(path).read_bytes(),
                (parity_root, parity_root / 'probe', roots[probe], Path(path).parent)))
        reject_original_java_dependencies(dependencies, result, parity, base, parity_root, roots[probe])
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
        observer_censuses[probe] = [row for row in census['explicit_rows'] if row['relative_path'] in result['extensions']]
        observer_extensions[probe] = result['extensions']
        require(Counter(row['kind'] for row in censuses[probe]) == COUNTS, 'original production declaration counts differ')
        exact_rows(review['declarations'], censuses[probe])
        production_owners = {row['owner_binary'] for row in censuses[probe]}
        derived = [row for row in census['derived_analyzed_members'] if row['owner_binary'] in production_owners]
        exact_derived(review['derived_members'], derived)
        validate_counter_review(packet, result, roots[probe], guarded)
        packet_results[probe] = dict(summary=summary, diagnostic_status=parity['status'])
    declaration_rows(review['declarations'], roots)
    for row in review['derived_members']:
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
        validate_runtime_item(item, roots)
    validate_observer_callables(review['observer_callable_reviews'], observer_censuses, roots)
    validate_behavior_requirements(review['behavior_requirements'], observer_censuses, observer_extensions, review['observer_callable_reviews'])
    validate_package_info(review)
    preservation_selection = validate_completion_extras(review, roots, guarded, lifecycle_ok)
    check_file_guards(guarded)
    for name, root in roots.items():
        result = load(Path(review['packets'][name]['baseline']) / 'RESULT.json')
        require(manifest(root) == result['generated_evidence']['files'], 'end-of-review generated drift')
    check_frozen_tree(source, load(component / 'SOURCE-ROWS.json'))
    report = dict(status='PASS_EXPLICITLY_REVIEWED_RNG_CLIENT_API_DELIVERY', review_sha256=digest(raw),
                  reviewer=review['decision']['reviewer'], recipe_sha256=recipe_hashes, explicit_original_count=118, derived_member_count=len(review['derived_members']),
                  native_translation_accepted=True, prior_diagnostic_acceptance_flags_unchanged=True,
                  packets=packet_results, automatic_semantic_admission=False,
                  prior_results_modified=False, strict_runner_gates_modified=False,
                  preservation_selection=preservation_selection)
    require(not args.out.exists(), 'review output must be fresh')
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['status'])


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, KeyError, ValueError, OSError, TypeError) as error:
        print('REVIEW_REFUSED: ' + str(error), file=sys.stderr)
        raise SystemExit(1)
