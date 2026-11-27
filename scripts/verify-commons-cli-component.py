#!/usr/bin/env python3
"""Fresh normal-CLI selected Commons CLI component parity, not whole-CLI acceptance.

Requires a successful tiny-delivery normal-producer checkpoint. Discovery and
selected generation are fresh; no libtest translator or cached bundle is used.
"""
import sys
sys.dont_write_bytecode = True
import argparse
import importlib.util
import json
import os
import re
from pathlib import Path
import shutil
import signal
import traceback

import checkpoint_support as support
import jvm_component_dep_info as dep_info
from checkpoint_process import run_child

_spec = importlib.util.spec_from_file_location('delivery_runner', Path(__file__).with_name('verify-jvm-component-delivery.py'))
delivery = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(delivery)
audit = delivery.audit
EXPECTED131 = 'a06d7dcc60223a8d17669265439489a5bbb699db516059f993476baf60b51d8f'
PREFIX120 = 'fc5a81374074698bdc8477c412661e95511bc3035aecdfbb45fdf4e88ebcdefa'
IDENTITY_FIELDS = {'source', 'raw_sha256', 'encoding', 'kind', 'original_owner_identity',
                   'original_declaration_identity', 'original_range', 'action_index',
                   'argument_index', 'chain_kind', 'constructor_descriptor', 'id'}


FIXED_EXPECTED = {'callbacks':420,'selected':93,'unbound':327,'original_rows':131,
                  'original_stdout_sha256':EXPECTED131,'prior120_stdout_sha256':PREFIX120}

def _positive_int(value):
    return type(value) is int and value > 0


def _digest(value):
    return isinstance(value,str) and re.fullmatch(r'[0-9a-f]{64}',value) is not None


def validate_contract(contract, profile='fixed93', oracle_override=None):
    if (not isinstance(contract,dict) or contract.get('schema') != 1
            or contract.get('scope') != 'selected_diagnostic_demand_spec_not_execution_authority'
            or contract.get('source_base') != 'primary'):
        raise RuntimeError('selection contract schema/scope/source base differs')
    expected = contract.get('expected')
    if profile == 'fixed93':
        if expected != FIXED_EXPECTED:
            raise RuntimeError('fixed93 contract/count/output differs')
        selected = dict(expected)
        selected.update(profile=profile,oracle_class=oracle_override if oracle_override is not None else 'org.apache.commons.cli.CallbackOracle',
                        preserved_prefix={'rows':120,'sha256':PREFIX120})
    elif profile == 'external':
        if type(contract.get('schema')) is not int: raise RuntimeError('external schema must be integer1')
        if set(contract) - {'schema','scope','source_base','corpus','callbacks','expected','provenance'}:
            raise RuntimeError('unknown external contract field')
        required = {'callbacks','selected','unbound','original_rows','original_stdout_sha256','oracle_class'}
        if (not isinstance(expected,dict) or not required.issubset(expected)
                or set(expected)-required-{'preserved_prefix'}):
            raise RuntimeError('external expected contract schema differs')
        if (type(expected['callbacks']) is not int or expected['callbacks'] != 420
                or not _positive_int(expected['selected']) or expected['selected'] > 420
                or type(expected['unbound']) is not int or expected['unbound'] != 420-expected['selected']
                or not _positive_int(expected['original_rows']) or not _digest(expected['original_stdout_sha256'])):
            raise RuntimeError('external count/full-output demand invalid')
        name = expected['oracle_class']
        if (not isinstance(name,str) or re.fullmatch(r'[A-Za-z_$][A-Za-z0-9_$]*(?:\.[A-Za-z_$][A-Za-z0-9_$]*)*',name) is None
                or oracle_override is not None and oracle_override != name):
            raise RuntimeError('external oracle class differs/invalid')
        prefix = expected.get('preserved_prefix')
        if 'preserved_prefix' in expected and (not isinstance(prefix,dict) or set(prefix) != {'rows','sha256'}
                or not _positive_int(prefix['rows']) or prefix['rows'] > expected['original_rows']
                or not _digest(prefix['sha256'])):
            raise RuntimeError('external preserved prefix invalid')
        selected = dict(expected)
        selected.update(profile=profile,preserved_prefix=prefix)
    else:
        raise RuntimeError('unknown contract profile')
    requests = contract.get('callbacks')
    if not isinstance(requests,list) or len(requests) != selected['selected']:
        raise RuntimeError('contract selected cardinality differs')
    keys = set()
    ids = set()
    for row in requests:
        key = site_key(row)
        if key in keys:
            raise RuntimeError('duplicate full-identity demand')
        keys.add(key)
        identity = row['id']
        if identity is not None:
            if type(identity) is not int or not 0 <= identity < 420 or identity in ids:
                raise RuntimeError('invalid/duplicate callback ID consistency demand')
            ids.add(identity)
    return selected


def validate_corpus_sources(contract,census,pin):
    corpus=contract.get('corpus')
    if (not isinstance(corpus,dict) or corpus.get('git_commit')!=audit.PIN_COMMIT
            or corpus.get('pin116_sha256')!=audit.PIN_SHA or not isinstance(corpus.get('sources'),list)):
        raise RuntimeError('selection corpus pin demand differs')
    source_demands={}
    for row in corpus['sources']:
        relative=Path(row['source'])
        if relative.is_absolute() or '..' in relative.parts or not relative.parts or row['encoding']!='UTF-8':
            raise RuntimeError('unsafe source demand or unsupported codec')
        key=str((pin/'src/main/java'/relative).resolve())
        if key in source_demands: raise RuntimeError('duplicate source demand')
        source_demands[key]=row['raw_sha256']
    if len(corpus['sources'])!=26 or source_demands!=census['java_rows']:
        raise RuntimeError('selection demand must authenticate all26 production source bytes')
    return source_demands


def validate_original_output(original, expected):
    if (len(original.splitlines()) != expected['original_rows']
            or support.sha_bytes(original) != expected['original_stdout_sha256']):
        raise RuntimeError('original oracle row count/full-output hash differs')
    prefix = expected.get('preserved_prefix')
    if prefix is not None:
        actual_prefix = b''.join(original.splitlines(keepends=True)[:prefix['rows']])
        if support.sha_bytes(actual_prefix) != prefix['sha256']:
            raise RuntimeError('original preserved prefix differs')
    return {'rows':expected['original_rows'],'stdout_sha256':support.sha_bytes(original),
            'preserved_prefix':prefix}


def validate_parity(original, generated, expected):
    evidence = validate_original_output(original,expected)
    if original != generated:
        raise RuntimeError('generated stdout differs from guarded original oracle')
    return evidence


def site_key(row):
    if set(row) != IDENTITY_FIELDS:
        raise RuntimeError('callback identity schema differs')
    return json.dumps({k: v for k, v in row.items() if k != 'id'}, sort_keys=True, separators=(',', ':'))


def select_callbacks(discovered, demands, expected_selected=93):
    if not _positive_int(expected_selected) or expected_selected>420: raise RuntimeError("invalid selected count")
    if demands.get('schema') != 1 or set(demands) != {'schema', 'callbacks'}:
        raise RuntimeError('selection demands must be schema1 full callback identities')
    actual = discovered.get('callbacks', [])
    if len(actual) != 420 or any(type(r.get('id')) is not int for r in actual) or {r['id'] for r in actual} != set(range(420)):
        raise RuntimeError('fresh discovery must retain all420 distinct IDs')
    by_site = {}
    for row in actual:
        key = site_key(row)
        if key in by_site:
            raise RuntimeError('ambiguous discovered callback identity')
        by_site[key] = row
    selected = []
    for request in demands['callbacks']:
        current = by_site.get(site_key(request))
        if current is None or (request['id'] is not None and request['id'] != current['id']):
            raise RuntimeError('selection demand has no exact fresh callback match')
        selected.append(current)
    if len(selected) != expected_selected or len({r['id'] for r in selected}) != expected_selected:
        raise RuntimeError('requires exact configured distinct full-identity demands')
    return {'schema': 1, 'callbacks': selected}


def validate_component(path, discovery, selection, expected_selected=93):
    if not _positive_int(expected_selected) or expected_selected>420: raise RuntimeError("invalid selected count")
    value = json.loads(path.read_text())
    if (value.get('schema') != 1 or value.get('scope') != 'selected_diagnostic'
            or value.get('status') != 'generated_selected_diagnostic'
            or value.get('whole_cli_accepted') is not False
            or value.get('final_inputs_unchanged') is not True
            or value.get('callbacks') != discovery['callbacks']):
        raise RuntimeError('selected bundle manifest scope/census differs')
    chosen = {r['id']: r for r in selection['callbacks']}
    selected = value.get('selected_callbacks', [])
    if len(selected) != expected_selected or len(chosen)!=expected_selected or {r['id']: r for r in selected} != chosen:
        raise RuntimeError('bundle did not select exact configured requested identities')
    remaining = [r for r in discovery['callbacks'] if r['id'] not in chosen]
    if len(remaining) != 420-expected_selected or value.get('unbound_callbacks') != remaining:
        raise RuntimeError('unbound callbacks are not exact original complement')
    output = path.parent
    if support.sha(output / 'component.rs') != value['component_sha256']:
        raise RuntimeError('component hash differs')
    for name, digest in value['assets'].items():
        relative = Path(name)
        if relative.is_absolute() or not relative.parts or '..' in relative.parts:
            raise RuntimeError('unsafe component asset')
        if support.sha(output / relative) != digest:
            raise RuntimeError('component asset differs')
    return value


def arguments(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    for name in ('root', 'workspace', 'cargo-home', 'jdk-home', 'commons-cli-source', 'fixture', 'producer-checkpoint'):
        p.add_argument('--' + name, type=Path, required=True)
    p.add_argument('--oracle-class')
    p.add_argument('--contract-profile',choices=('fixed93','external'),default='fixed93')
    p.add_argument('--timeout', type=int, default=1800)
    a = p.parse_args(argv)
    if a.timeout < 1:
        p.error('timeout must be positive')
    return a


def main(argv=None):
    a = arguments(argv)
    root, work, jdk, pin, fixture, old = [x.resolve() for x in (a.root, a.workspace, a.jdk_home, a.commons_cli_source, a.fixture, a.producer_checkpoint)]
    protected = [root / p for p in ('src', 'scripts', 'runtime', 'tests', '.git')] + [pin, fixture, old]
    if work.exists() or work == root or any(work == p or work.is_relative_to(p) or p.is_relative_to(work) for p in protected):
        raise SystemExit('workspace must be fresh outside protected inputs')
    work.mkdir(parents=True)
    result = {'schema': 1, 'runner': 'verify-commons-cli-component', 'status': 'RUNNING',
              'whole_cli_accepted': False, 'fresh_main_compiler': False, 'fresh_discovery': False,
              'current_host_complete_contract_suite': False, 'contract_profile':a.contract_profile,
              'commands': [], 'artifacts': {}, 'roles': {}}
    artifacts, commands = result['artifacts'], result['commands']
    save = lambda: support.atomic_json(work / 'RESULT.json', result)
    guard = None
    completed = False
    exception = None
    equal = False
    previous = {}
    def halt(sig, frame):
        raise KeyboardInterrupt('commons component runner signal ' + str(sig))
    for sig in (signal.SIGINT, signal.SIGTERM):
        previous[sig] = signal.signal(sig, halt)
    try:
        for name in ('tmp', 'producer', 'empty-classpath', 'empty-sourcepath', 'original-classes'):
            (work / name).mkdir()
        if 'JAVA_VERSION="19' not in (jdk / 'release').read_text():
            raise RuntimeError('selected JDK19 required')
        fixture_rows = support.frozen_tree_rows(fixture)
        contract = json.loads((fixture / 'selection-contract.json').read_text())
        expected_contract=validate_contract(contract,a.contract_profile,a.oracle_class)
        demands = {'schema': contract['schema'], 'callbacks': []}
        if contract.get('source_base') != 'primary':
            raise RuntimeError('selection contract requires primary-relative sources')
        for row in contract['callbacks']:
            relative = Path(row['source'])
            if relative.is_absolute() or '..' in relative.parts or not relative.parts:
                raise RuntimeError('unsafe selection source')
            demands['callbacks'].append({**row, 'source': str((pin / 'src/main/java' / relative).resolve())})
        if not (fixture / 'caller.rs').is_file():
            raise RuntimeError('thin caller.rs missing')
        oracle_rows = support.frozen_tree_rows(fixture / 'oracle')
        if not oracle_rows or any(not p.endswith('.java') for p in oracle_rows):
            raise RuntimeError('separate oracle directory must contain Java sources only')
        cargo, rustc, rustdoc, git = [audit.tool(n) for n in ('cargo', 'rustc', 'rustdoc', 'git')]
        cc, ar = audit.tool(os.environ.get('CC', 'cc')), audit.tool(os.environ.get('AR', 'ar'))
        support.GIT = git
        source = work / 'source'
        rows = support.freeze(root, source)
        support.atomic_json(work / 'SOURCE-ROWS.json', rows)
        pin_rows = support.relative_rows(pin, [os.fsdecode(p) for p in support.git(pin, 'ls-files', '-z').split(b'\0') if p])
        if (support.git(pin, 'rev-parse', 'HEAD').decode().strip() != audit.PIN_COMMIT
                or support.git(pin, 'status', '--porcelain') or len(pin_rows) != 116
                or support.sha_bytes(json.dumps(pin_rows, sort_keys=True, separators=(',', ':')).encode()) != audit.PIN_SHA):
            raise RuntimeError('actual CLI pin commit/116rows/status/hash mismatch')
        census = audit.production_census(pin)
        validate_corpus_sources(contract,census,pin)
        support.atomic_json(work / 'PIN-ROWS.json', pin_rows)
        old_result = json.loads((old / 'RESULT.json').read_text())
        old_rows = support.validate_manifest(json.loads((old / 'SOURCE-ROWS.json').read_text()))
        if (old_result.get('runner') != 'verify-jvm-component-delivery'
                or old_result.get('status') != 'VERIFIED_FIXTURE_DELIVERY'
                or old_result.get('final_guards_equal') is not True
                or old_result.get('all_started_children_reaped') is not True
                or old_result.get('producer_epoch', {}).get('kind') != 'fresh_normal_pair'):
            raise RuntimeError('requires successful fresh-normal tiny-delivery producer checkpoint')
        relative_fixture = fixture.relative_to(root) if fixture.is_relative_to(root) else None
        tool_rows = support.file_rows([cargo, rustc, rustdoc, git, cc, ar, jdk / 'bin/java', jdk / 'bin/javac',
                                      jdk / 'release', jdk / 'lib/modules', jdk / 'lib/server/libjvm.so',
                                      jdk / 'include/jni.h', jdk / 'include/linux/jni_md.h',
                                      *Path(__file__).resolve().parent.glob('*.py')])
        env = {k: v for k, v in os.environ.items() if k in ('HOME', 'USER', 'LOGNAME', 'SYSTEMROOT', 'RUSTUP_HOME')}
        env.update(PATH=str(Path(cargo).parent) + ':' + str(jdk / 'bin') + ':/usr/local/bin:/usr/bin:/bin',
                   CARGO=cargo, RUSTC=rustc, RUSTDOC=rustdoc, CC=cc, AR=ar, CARGO_HOME=str(a.cargo_home.resolve()),
                   CARGO_TARGET_DIR=str(work / 'generated-target'), CARGO_NET_OFFLINE='true', RUSTUP_AUTO_INSTALL='0',
                   RUST_MIN_STACK='8388608', TMPDIR=str(work / 'tmp'), JAVA_HOME=str(jdk), JAVA2RUST_JVM_JDK=str(jdk),
                   PYTHONDONTWRITEBYTECODE='1', LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC')
        env.update(audit.producer_profile_environment('1'))
        archived_tools = {}
        def guard():
            support.check_frozen_tree(source, rows)
            if support.source_paths(root) != sorted(rows) or support.relative_rows(root, rows) != rows:
                raise RuntimeError('current Main source drift')
            support.check_frozen_tree(fixture, fixture_rows)
            support.check_rows(tool_rows, 'current tools')
            support.check_rows(artifacts, 'immutable artifacts')
            support.check_frozen_tree(old / 'source', old_rows)
            support.check_rows(old_result['artifacts'], 'old producer artifacts')
            support.check_rows(archived_tools, 'old tools and archived recipes')
            for path, tree in old_result['dependency_trees'].items():
                support.check_frozen_tree(Path(path), tree)
            if (support.relative_rows(pin, pin_rows) != pin_rows
                    or support.git(pin, 'rev-parse', 'HEAD').decode().strip() != audit.PIN_COMMIT
                    or support.git(pin, 'status', '--porcelain') or audit.production_census(pin) != census):
                raise RuntimeError('CLI pin/production census drift')
        def run(label, command, cwd, timeout, expected_exit=0):
            guard()
            if shutil.disk_usage(work).free < 2 * 2**30:
                raise RuntimeError('2GiB free-space floor')
            child_env = dict(env)
            if label == 'generated-java':
                child_env['LD_LIBRARY_PATH'] = str(jdk / 'lib/server')
            entry = {'label': label, 'command': list(map(str, command)), 'cwd': str(cwd), 'environment': child_env}
            commands.append(entry)
            save()
            print('START ' + label, flush=True)
            entry['outcome'] = run_child(entry['command'], cwd, child_env, work / (label + '.stdout'), work / (label + '.stderr'), timeout)
            save()
            for suffix in ('.stdout', '.stderr'):
                log = work / (label + suffix)
                if log.is_file():
                    artifacts[str(log)] = support.sha(log)
            try:
                guard()
                entry['guards_equal'] = True
            except BaseException as exc:
                entry.update(guards_equal=False, guard_error=repr(exc))
                save()
                raise
            save()
            if (entry['outcome']['exit_code'] != expected_exit
                    or not support.lifecycle_ok({**entry['outcome'], 'exit_code': 0})):
                raise RuntimeError('command failed: ' + label)
            print('END ' + label, flush=True)
        selected = {}
        for name, proxy in [('cargo', cargo), ('rustc', rustc), ('rustdoc', rustdoc)]:
            query = support.rust_tool_resolution(name, proxy)
            if query:
                tool_rows.update(support.file_rows([query[0]]))
                run('select-' + name, query, source, 60)
                actual = support.selected_rust_tool(proxy, (work / ('select-' + name + '.stdout')).read_text())
            else:
                actual = str(Path(proxy).resolve())
            tool_rows.update(support.file_rows([actual]))
            selected[name] = actual
        env.update(CARGO=selected['cargo'], RUSTC=selected['rustc'], RUSTDOC=selected['rustdoc'],
                   PATH=str(Path(selected['cargo']).parent) + ':' + env['PATH'])
        archived_tools.update(dep_info.archived_tool_rows(old_result['tools'], tool_rows, root, old / 'source', old_rows))
        old_roles = {k: old_result['roles'][k] for k in ('cli', 'regular-rlib')}
        log = old / 'normal-build.stdout'
        cli, library, _ = audit.normal_roles(support.cargo_records(log), old / 'source/Cargo.toml', '1')
        for name, record in [('cli', cli), ('regular-rlib', library)]:
            role = old_roles[name]
            if (role['cargo_artifact'] != record or role['cargo_json_sha256'] != support.sha(log)
                    or old_result['artifacts'].get(role['path']) != role['sha256']):
                raise RuntimeError('old normal-pair roles/epoch/artifact inventory mismatch')
        proof_meta = old_result.get('dep_info_proof')
        if not proof_meta or old_result['artifacts'].get(proof_meta['path']) != proof_meta['sha256']:
            raise RuntimeError('producer lacks retained authenticated dep-info proof')
        proof_path = Path(proof_meta['path'])
        proof = json.loads(proof_path.read_text())
        dep_info.recreate_proof(proof, old_roles, log, old / 'source', proof['waived_roots'])
        extra_fixture_roots = [fixture]
        if relative_fixture:
            extra_fixture_roots.append(old / 'source' / relative_fixture)
        extra_fixture_roots += [base / recipe for base in (root, old / 'source')
                                for recipe in sorted(dep_info.RETRY_RECIPES)]
        additional_exclusions = dep_info.validate_additional_exclusions(proof, extra_fixture_roots)
        dep_info.validate_source_delta(old_rows, rows, relative_fixture)
        result['additional_compiled_input_exclusions'] = additional_exclusions
        artifacts.update(support.file_rows([old / 'RESULT.json', old / 'SOURCE-ROWS.json', proof_path]))
        for entry in proof['roles'].values():
            artifacts[entry['retained_dep_info']] = entry['dep_info_sha256']
        for name, role in old_roles.items():
            # Retain/authenticate immutable checkpoint pair; do not copy 419MiB.
            artifacts[role['path']] = role['sha256']
            result['roles'][name] = {**role, 'external_checkpoint_artifact': True}
        support.atomic_json(work / 'ROLES.json', result['roles'])
        result.update(environment=dict(env), tools=tool_rows, fixture={'path': str(fixture), 'rows': fixture_rows,'contract_sha256':support.sha(fixture/'selection-contract.json'),'expected':expected_contract},
                      producer={'checkpoint': str(old), 'kind': 'authenticated_normal_pair_reuse', 'compiled_input_proof': str(proof_path)},
                      production_census=census, source_snapshot=str(source))
        expected_sources=census['java_rows']
        inputs = [Path(p) for p in sorted(expected_sources)] + [fixture / 'oracle' / p for p in oracle_rows]
        run('original-javac', [jdk / 'bin/javac', '-J-Xss8m', '-proc:none', '-encoding', 'UTF-8', '-g',
                              '-classpath', work / 'empty-classpath', '-sourcepath', work / 'empty-sourcepath',
                              '-d', work / 'original-classes', *inputs], source, 120)
        artifacts.update({str(work / 'original-classes' / p): h for p, h in support.frozen_tree_rows(work / 'original-classes').items()})
        run('original-java', [jdk / 'bin/java', '-Xss8m', '-Xcheck:jni', '-cp', work / 'original-classes', expected_contract['oracle_class']], source, 120)
        original_stdout=(work/'original-java.stdout').read_bytes()
        result['original_preflight']=validate_original_output(original_stdout,expected_contract)
        save()
        discovery_path = work / 'callbacks.json'
        producer = result['roles']['cli']['path']
        run('invalid-flag', [producer, 'jvm-callbacks', '--invalid-delivery-flag'], source, 60, 2)
        empty = work / 'empty-production'
        empty.mkdir()
        (empty / 'Empty.java').write_text('class Empty {}\n')
        artifacts[str(empty / 'Empty.java')] = support.sha(empty / 'Empty.java')
        run('empty-discovery', [producer, 'jvm-callbacks', '--primary', empty, '--jdk-home', jdk,
                                '--workspace', work / 'empty-discovery-analysis', '--out', work / 'empty-callbacks.json'], source, 120)
        if json.loads((work / 'empty-callbacks.json').read_text()) != {'schema': 1, 'callbacks': []}:
            raise RuntimeError('empty discovery did not preserve exact empty manifest')
        artifacts[str(work / 'empty-callbacks.json')] = support.sha(work / 'empty-callbacks.json')
        run('empty-component-rejected', [producer, 'jvm-component', '--primary', empty, '--jdk-home', jdk,
                                        '--workspace', work / 'empty-component-analysis', '--out-dir', work / 'empty-component'], source, 120, 1)
        if (work / 'empty-component/component-manifest.json').exists():
            raise RuntimeError('empty component published a ready manifest')
        run('discover', [producer, 'jvm-callbacks', '--primary', pin / 'src/main/java', '--jdk-home', jdk,
                         '--workspace', work / 'discovery', '--out', discovery_path], source, a.timeout)
        discovery = json.loads(discovery_path.read_text())
        expected_sources = census['java_rows']
        if set(discovery) != {'schema', 'callbacks'} or discovery.get('schema') != 1:
            raise RuntimeError('discovery schema differs')
        for row in discovery['callbacks']:
            if expected_sources.get(row['source']) != row['raw_sha256'] or row['encoding'] != 'UTF-8':
                raise RuntimeError('discovered callback has foreign source/codec/hash')
        selection = select_callbacks(discovery, demands,expected_contract['selected'])
        support.atomic_json(work / 'selection.json', selection)
        artifacts.update(support.file_rows([discovery_path, work / 'selection.json']))
        result['fresh_discovery'] = True
        project = work / 'generated'
        project.mkdir()
        output = project / 'src'
        run('component', [producer, 'jvm-component', '--primary', pin / 'src/main/java', '--jdk-home', jdk,
                          '--workspace', work / 'component-analysis', '--selection', work / 'selection.json', '--out-dir', output], source, a.timeout)
        bundle = validate_component(output / 'component-manifest.json', discovery, selection,expected_contract['selected'])
        bundle_sources = {str(Path(row['path']).resolve()): row['raw_sha256'] for row in bundle['sources']}
        if len(bundle['sources']) != 26 or bundle_sources != expected_sources:
            raise RuntimeError('bundle full26 source census differs')
        artifacts.update({str(output / p): h for p, h in support.frozen_tree_rows(output).items()})
        if (output / 'main.rs').exists():
            raise RuntimeError('bundle unexpectedly owns main.rs')
        shutil.copy2(fixture / 'caller.rs', output / 'main.rs')
        artifacts[str(output / 'main.rs')] = support.sha(output / 'main.rs')
        # Use exactly the producer's compiled source/runtime epoch.
        runtime = old / 'source/runtime/java-jvm'
        (project / 'Cargo.toml').write_text('[package]\nname="commons-cli-component-observer"\nversion="0.0.0"\nedition="2024"\n[dependencies]\njava2rust-jvm={path=' + json.dumps(str(runtime)) + '}\n')
        artifacts[str(project / 'Cargo.toml')] = support.sha(project / 'Cargo.toml')
        run('generated-build', [selected['cargo'], 'build', '--offline', '--manifest-path', project / 'Cargo.toml', '--message-format=json'], project, a.timeout)
        host = support.cargo_role(support.cargo_records(work / 'generated-build.stdout'), project / 'Cargo.toml', 'commons-cli-component-observer', ['bin'], False, '1')
        if host['profile'].get('debug_assertions') is not True or host['profile'].get('overflow_checks') is not True:
            raise RuntimeError('generated host checked profile differs')
        executable = support.copy_artifact(host['executable'], work / 'producer/observer', artifacts)
        result['roles']['observer'] = {'path': executable, 'sha256': artifacts[executable], 'cargo_artifact': host}
        run('generated-java', [executable], project, 120)
        expected=(work/'original-java.stdout').read_bytes()
        actual=(work/'generated-java.stdout').read_bytes()
        evidence=validate_parity(expected,actual,expected_contract)
        result['parity']={**evidence,'selected':expected_contract['selected'],'unbound':expected_contract['unbound'],
                          'contract_profile':a.contract_profile,'bundle_sha256':support.sha(output/'component-manifest.json')}
        if a.contract_profile=='fixed93':
            result['parity']['prior120_stdout_sha256']=PREFIX120
        guard()
        completed = True
    except BaseException as exc:
        exception = repr(exc)
        result.update(error=exception, traceback=traceback.format_exc())
    finally:
        if guard:
            try:
                guard()
                equal = True
            except BaseException as exc:
                result['final_guard_error'] = repr(exc)
        result['final_guards_equal'] = equal
        result['all_started_children_reaped'] = all(c['outcome'].get('direct_child_reaped') is True and all(x.get('terminal_reaped') is True for x in c['outcome'].get('cleanup', [])) for c in commands if c.get('outcome', {}).get('started'))
        success=completed and exception is None and equal and result['all_started_children_reaped']
        status=('VERIFIED_SELECTED_93_COMPONENT_131_ROWS_NOT_WHOLE_CLI' if a.contract_profile=='fixed93' else
                f"VERIFIED_EXTERNAL_SELECTED_{expected_contract['selected']}_COMPONENT_{expected_contract['original_rows']}_ROWS_NOT_WHOLE_CLI") if success else 'FAIL_PRESERVED'
        result['status']=status
        save()
        for sig, handler in previous.items():
            signal.signal(sig, handler)
    print(json.dumps({'status': result['status'], 'workspace': str(work), 'whole_cli_accepted': False}), flush=True)
    return 0 if result['status'].startswith('VERIFIED_') else 1


if __name__ == '__main__':
    raise SystemExit(main())
