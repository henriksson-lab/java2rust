#!/usr/bin/env python3
"""Sequence full RNG8+observer compile/parity packets; never semantic admission."""
import argparse
import hashlib
import importlib.util
import json
import os
import re
import sys
from pathlib import Path

sys.dont_write_bytecode = True
COHORT = 'native-rng-stream-physical-slots'
WORLDS = (('stream', 'ClientApiStreamOracle.java'),
          ('provider', 'ClientApiProviderOracle.java'),
          ('scalar', 'ClientApiScalarOracle.java'))


def require(value, message):
    if not value:
        raise RuntimeError(message)


def sha(path):
    digest = hashlib.sha256()
    with Path(path).open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def load(path):
    return json.loads(Path(path).read_bytes())


def terminal(result, passing=False):
    require(result.get('status') not in ('PREPARING', 'RUNNING')
            and result.get('final_guards_equal') is True
            and result.get('all_started_children_reaped') is True,
            'Terminal guards and complete child reaping required')
    if passing:
        require(result.get('status', '').startswith('PASS_'), 'Passing component required; no failed-component waiver')


def load_module(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def validate_roles(roles, expected):
    require(set(roles) == set(expected) == {'cli', 'regular-rlib'}, 'Exact two normal roles required')
    for key, row in roles.items():
        require(row['sha256'] == expected[key] == sha(row['path']), 'Wrong normal role bytes/hash: ' + key)
        profile = row['cargo_artifact']['profile']
        require(profile.get('test') is False and profile.get('opt_level') == '1'
                and profile.get('debuginfo') == 0, 'Non-normal role profile: ' + key)


def validate_delta(old, live, compiled, receipt, recipe_only_path):
    delta = {p: {'producer': old.get(p), 'current': live.get(p)}
             for p in sorted(old.keys() | live.keys()) if old.get(p) != live.get(p)}
    require(receipt == delta, 'Explicit reviewed recipe delta differs from ALL actual source differences')
    require(all(recipe_only_path(p, compiled) for p in delta), 'Delta includes compiled or unreviewed inputs')
    require(compiled and all(live.get(p) == digest for p, digest in compiled.items()), 'Compiled producer input drift')
    return delta


def validate_runs(component, record, frozen_recipe, guarded, support):
    require(record.get('status') == 'PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE'
            and record.get('cohort') == COHORT, 'Full selected normal cohort required')
    hosts = frozen_recipe.COHORTS[COHORT]
    units = frozen_recipe.UNIT_CONTRACTS[COHORT]
    require(len(hosts) == 13 and len(units) == len(set(units)) == 93, 'Frozen cohort is not exact13+93')
    require(set(record['hosts']) == set(hosts), 'Exact native host census differs')
    commands = record['commands']
    cargo_paths = [path for path in record['tools'] if Path(path).name == 'cargo']
    require(len(cargo_paths) == 1, 'Unique authenticated component Cargo tool required')
    cargo = cargo_paths[0]
    require(sha(cargo) == record['tools'][cargo], 'Recorded Cargo tool bytes changed')
    guarded[cargo] = record['tools'][cargo]
    for label, wanted in [*hosts.items(), ('compiler-late-empty-units', units)]:
        runs = [row for row in commands if row.get('label') == label]
        require(len(runs) == 1, 'Required selection missing/duplicated: ' + label)
        row = runs[0]
        require(support.lifecycle_ok(row['outcome']) and row.get('guards_equal') is True, 'Failed cohort lifecycle: ' + label)
        effective = {**record['environment'], **row.get('environment_overrides', {})}
        require(effective.get('RUST_MIN_STACK') == '8388608', 'Wrong actual cohort stack: ' + label)
        if wanted is None:
            listing = component / (label + '-list.stdout')
            guarded[str(listing)] = sha(listing)
            wanted = support.catalogue(listing.read_text())
        if label == 'compiler-late-empty-units':
            expected_command = [cargo, 'test', '--offline', '--locked', '--config', 'profile.test.opt-level=0',
                                '--config', 'profile.test.debug=0', '--lib', '--', '--exact', *wanted, '--nocapture', '--test-threads=1']
        else:
            expected_command = [record['hosts'][label]['path'], '--exact', *wanted, '--nocapture', '--test-threads=1']
        require(row.get('command') == expected_command, 'Actual cohort command/selection differs: ' + label)
        stdout = component / (label + '.stdout')
        guarded[str(stdout)] = sha(stdout)
        replayed = support.verdict(stdout.read_text(), wanted)
        require(json.loads(json.dumps(replayed)) == row.get('verdict') and replayed['exact_nonzero_pass'], 'Exact nonempty test verdict differs: ' + label)
    return {'native_hosts': hosts, 'compiler_selectors': units}


def validate_output_prefix(prefix, repo, source_files):
    prefix, repo = Path(prefix).resolve(), Path(repo).resolve()
    require(not any(prefix.is_relative_to(repo / root) for root in ('src', 'scripts', 'runtime', 'tests', '.cargo')),
            'Output prefix enters a guarded source root')
    require(not any(prefix.is_relative_to(repo / relative) for relative in source_files),
            'Output prefix enters a tracked/guarded source file')
    return prefix


def execute_step(record, label, argv, timeout, repo, env, driver, guarded, support, runner, guard, save):
    guard()
    stdout, stderr = driver / (label + '.stdout'), driver / (label + '.stderr')
    outcome = runner(argv, repo, env, stdout, stderr, timeout)
    entry = dict(label=label, command=argv, timeout_sec=timeout, outcome=outcome)
    record['commands'].append(entry)
    save()  # A failing child outcome survives later lifecycle/guard failures.
    guarded[str(stdout)] = sha(stdout)
    guarded[str(stderr)] = sha(stderr)
    guard()
    entry['guards_equal'] = True
    save()
    require(support.lifecycle_ok(outcome), 'Step failed; primary outcome retained: ' + label)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, required=True)
    parser.add_argument('--component', type=Path, required=True)
    parser.add_argument('--expected-component-result-sha256', required=True)
    parser.add_argument('--expected-cli-sha256', required=True)
    parser.add_argument('--expected-regular-sha256', required=True)
    parser.add_argument('--out-prefix', type=Path, required=True)
    parser.add_argument('--jdk-home', type=Path, required=True)
    parser.add_argument('--rust-tools', type=Path, required=True)
    parser.add_argument('--approved-recipe-delta', type=Path, required=True)
    parser.add_argument('--expected-recipe-delta-sha256', required=True)
    args = parser.parse_args(argv)
    for key, value in vars(args).items():
        if key.startswith('expected_'):
            require(re.fullmatch('[0-9a-f]{64}', value or ''), 'Explicit SHA256 required: ' + key)
    repo, component = args.repo.resolve(), args.component.resolve()
    sys.path.insert(0, str(repo / 'scripts'))
    import checkpoint_support as support
    from checkpoint_process import run_child
    from jvm_component_dep_info import recreate_proof
    # All selection catalogues come from the authenticated frozen recipe, not current mutable metadata.
    guarded = {}
    def keep(path, expected=None):
        path = Path(path).resolve()
        require(path.is_file() and (expected is None or sha(path) == expected), 'Missing/stale input: ' + str(path))
        guarded[str(path)] = sha(path)
        return path
    receipt_path = keep(args.approved_recipe_delta, args.expected_recipe_delta_sha256)
    keep(component / 'RESULT.json', args.expected_component_result_sha256)
    record_component = load(component / 'RESULT.json')
    terminal(record_component, passing=True)
    source = component / 'source'
    old = load(keep(component / 'SOURCE-ROWS.json'))
    support.check_frozen_tree(source, old)
    frozen_path = keep(source / 'scripts/verify-native-translator-contracts.py', old['scripts/verify-native-translator-contracts.py'])
    frozen_recipe = load_module(frozen_path, 'rng_frozen_native_recipe')
    cohort = validate_runs(component, record_component, frozen_recipe, guarded, support)
    for host in record_component['hosts'].values():
        keep(host['path'], host['sha256'])
    roles = load(keep(component / 'ROLES.json'))
    expected_roles = {'cli': args.expected_cli_sha256, 'regular-rlib': args.expected_regular_sha256}
    validate_roles(roles, expected_roles)
    for role in roles.values():
        keep(role['path'], role['sha256'])
    proof = load(keep(component / 'DEP-INFO-PROOF.json'))
    build_log = keep(component / 'build.stdout')
    require(recreate_proof(proof, roles, build_log, source, proof['waived_roots']), 'Normal compiled dependency proof differs')
    paths = support.source_paths(repo)
    live = support.relative_rows(repo, paths)
    compiled = {}
    for role in proof['roles'].values():
        for raw, digest in role['dependencies'].items():
            dependency = Path(raw)
            if dependency.is_relative_to(source):
                compiled[str(dependency.relative_to(source))] = digest
    baseline_tool = load_module(repo / 'scripts/run-apache-commons-corpus.py', 'rng_baseline_recipe')
    delta = validate_delta(old, live, compiled, load(receipt_path), baseline_tool.recipe_only_path)
    jdk, tools = args.jdk_home.resolve(), args.rust_tools.resolve()
    require(re.search(r'^JAVA_VERSION="19(?:[.+-][^"]*)?"$', (jdk / 'release').read_text(), re.M), 'Explicit JDK19 required')
    for executable in [tools / 'cargo', tools / 'rustc']:
        require(executable.is_file() and executable.name != 'rustup', 'Explicit real Rust toolchain required')
        wanted = {digest for path, digest in record_component['tools'].items() if Path(path).name == executable.name}
        require(wanted == {sha(executable)}, 'Rust tools differ from authenticated component')
    cargo_home = Path(record_component['environment']['CARGO_HOME']).resolve()
    require(cargo_home.is_dir(), 'Authenticated offline Cargo home missing')
    prefix = validate_output_prefix(args.out_prefix, repo, paths)
    driver = Path(str(prefix) + '-driver')
    packets = {mode: (Path(str(prefix) + '-' + mode), Path(str(prefix) + '-' + mode + '-parity')) for mode, _ in WORLDS}
    for path in [driver, *(p for pair in packets.values() for p in pair)]:
        require(not path.exists() and not path.is_relative_to(component) and not component.is_relative_to(path), 'Fresh separate output required: ' + str(path))
    for mode, observer in WORLDS:
        keep(repo / 'tests/corpus/rng/client-api-acceptance' / observer)
    for path in [Path(__file__), *(repo / 'scripts' / name for name in
                 ['run-apache-commons-corpus.py', 'verify-commons-statistics-ranking.py', 'checkpoint_support.py', 'checkpoint_process.py', 'jvm_component_dep_info.py']),
                 jdk / 'bin/java', jdk / 'bin/javac', jdk / 'release', tools / 'cargo', tools / 'rustc']:
        keep(path)
    env = {key: value for key, value in os.environ.items() if key in ('HOME', 'USER', 'LOGNAME')}
    env.update(PATH=str(tools) + ':/usr/bin:/bin', JAVA_HOME=str(jdk), CARGO=str(tools / 'cargo'),
               RUSTC=str(tools / 'rustc'), CARGO_HOME=str(cargo_home), CARGO_NET_OFFLINE='true',
               CARGO_INCREMENTAL='0', CARGO_BUILD_JOBS='4', RUST_MIN_STACK='8388608',
               PYTHONDONTWRITEBYTECODE='1', LC_ALL='C.UTF-8', LANG='C.UTF-8', TZ='UTC')
    def guard():
        require(support.source_paths(repo) == paths and support.relative_rows(repo, paths) == live, 'Root source drift')
        support.check_frozen_tree(source, old)
        require(support.relative_rows(repo, compiled) == compiled, 'Compiled producer input drift')
        require(all(sha(path) == digest for path, digest in guarded.items()), 'Input/recipe/tool/role drift')
    guard()
    driver.mkdir(parents=True, exist_ok=False)
    result = dict(status='RUNNING', scope='Three complete client-api8+observer Native compile/parity packets; not final body/goal admission',
                  native_translation_accepted=False, component=str(component), component_result_sha256=args.expected_component_result_sha256,
                  expected_roles=expected_roles, producer_live_recipe_delta=delta, approved_recipe_delta_sha256=args.expected_recipe_delta_sha256,
                  frozen_cohort=cohort, order=[mode for mode, _ in WORLDS], environment=env, commands=[], packets={}, guarded_inputs=guarded)
    def save():
        support.atomic_json(driver / 'RESULT.json', result)
    save()
    try:
        for mode, observer in WORLDS:
            baseline, parity = packets[mode]
            execute_step(result, mode + '-baseline', [sys.executable, str(repo / 'scripts/run-apache-commons-corpus.py'),
                         'commons-rng-client-api-1.6', '--producer-checkpoint', str(component), '--producer-build-log', str(build_log),
                         '--approved-recipe-delta', str(receipt_path), '--extra-source', str(repo / 'tests/corpus/rng/client-api-acceptance' / observer),
                         '--jdk-home', str(jdk), '--jobs', '2', '--timeout-sec', '3600', '--profile-lowering', '--out', str(baseline)],
                         5400, repo, env, driver, guarded, support, run_child, guard, save)
            b = load(keep(baseline / 'RESULT.json'))
            terminal(b)
            require(b.get('native_translation_accepted') is False and b['pipeline_summary']['cargo_check'] == 'ok'
                    and b['pipeline_summary']['files'] == '9' and b['pipeline_status_census_valid'] is True, 'Complete9 compile required')
            require(len(b['sources']) == 8 and len(b['extensions']) == 1 and not b['resources'] and not b['corpus']['production_dependencies'], 'Full production8+one observer closure required')
            require(b['original_declarations']['counts']['production'] == {'type': 12, 'field': 15, 'constructor': 6, 'method': 85}, 'Exact production118 census required')
            execute_step(result, mode + '-parity', [sys.executable, str(repo / 'scripts/verify-commons-statistics-ranking.py'),
                         '--probe', 'rng-' + mode, '--baseline', str(baseline), '--component', str(component),
                         '--expected-cli-sha256', args.expected_cli_sha256, '--expected-regular-sha256', args.expected_regular_sha256,
                         '--jdk-home', str(jdk), '--rust-tools', str(tools), '--out', str(parity)],
                         1800, repo, env, driver, guarded, support, run_child, guard, save)
            p = load(keep(parity / 'RESULT.json'))
            terminal(p, passing=True)
            require(p.get('native_translation_accepted') is False and p.get('verified_cases'), 'Nonempty diagnostic parity proof required')
            result['packets'][mode] = dict(baseline=str(baseline), baseline_result_sha256=sha(baseline / 'RESULT.json'), parity=str(parity), parity_result_sha256=sha(parity / 'RESULT.json'))
            save()
        result['status'] = 'PASS_THREE_WORLD_DIAGNOSTIC_NOT_BODY_ADMISSION'
    except BaseException as error:
        result.update(status='FAIL_PRESERVED', error=repr(error))
    finally:
        try:
            guard()
            result['final_guards_equal'] = True
        except BaseException as error:
            result.update(status='FAIL_PRESERVED', final_guards_equal=False, final_guard_error=repr(error))
        result['all_started_children_reaped'] = all(c['outcome'].get('direct_child_reaped') is True
            and all(row.get('terminal_reaped') is True for row in c['outcome'].get('cleanup', [])) for c in result['commands'])
        save()
    print(json.dumps({key: result[key] for key in ('status', 'native_translation_accepted', 'final_guards_equal', 'all_started_children_reaped')}))
    return 0 if result['status'] == 'PASS_THREE_WORLD_DIAGNOSTIC_NOT_BODY_ADMISSION' else 1


if __name__ == '__main__':
    sys.exit(main())
