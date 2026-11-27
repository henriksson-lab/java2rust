#!/usr/bin/env python3
"""Build a normal producer and verify one external All-callback JVM component.

This is fixture delivery evidence, never whole-CLI acceptance. Producer reuse is
limited to an authenticated completed normal build. A failed pre-component disk-floor
recipe needs explicit recovery; it does not claim a fresh build.
"""
import sys
sys.dont_write_bytecode = True
import argparse
import importlib.util
import json
import os
from pathlib import Path
import shutil
import signal
import traceback

import checkpoint_support as support
import jvm_component_dep_info as dep_info
from checkpoint_process import run_child

_spec = importlib.util.spec_from_file_location('delivery_audit_helpers', Path(__file__).with_name('audit-commons-cli-jvm.py'))
audit = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(audit)


def arguments(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    for name in ('root', 'workspace', 'cargo-home', 'jdk-home', 'fixture'):
        p.add_argument('--' + name, type=Path, required=True)
    p.add_argument('--producer-checkpoint', type=Path)
    p.add_argument('--recover-built-checkpoint', action='store_true', help='Recover only a terminal disk-floor stop after a complete authenticated normal build and before component execution')
    p.add_argument('--producer-proof', type=Path, help='explicit supplemental dep-info proof for an older checkpoint')
    p.add_argument('--oracle-class', default='DeliveryOracle')
    p.add_argument('--expected-callbacks', type=int, default=10)
    p.add_argument('--expected-rows', type=int, default=9)
    p.add_argument('--expected-functional-bodies', type=int,
                   help='optional exact nested functional-body census (zero is valid)')
    p.add_argument('--build-timeout', type=int, default=1200)
    p.add_argument('--component-timeout', type=int, default=1800)
    a = p.parse_args(argv)
    if min(a.build_timeout, a.component_timeout, a.expected_callbacks, a.expected_rows) < 1:
        p.error('timeouts and expected counts must be positive')
    if a.expected_functional_bodies is not None and a.expected_functional_bodies < 0:
        p.error('--expected-functional-bodies must be nonnegative')
    if a.recover_built_checkpoint and not a.producer_checkpoint:
        p.error('--recover-built-checkpoint requires --producer-checkpoint')
    if a.producer_proof and not a.producer_checkpoint:
        p.error('--producer-proof requires --producer-checkpoint')
    return a


def validate_bundle(path, primary, rows, callbacks, expected_functional_bodies=None):
    manifest = json.loads(path.read_text())
    if (manifest.get('schema') != 1 or manifest.get('scope') != 'all_callbacks'
            or manifest.get('status') != 'generated_all_callbacks_not_execution_acceptance'
            or manifest.get('final_inputs_unchanged') is not True
            or manifest.get('whole_cli_accepted') is not False
            or manifest.get('non_callback_frontiers') != []
            or manifest.get('unbound_callbacks') != []):
        raise RuntimeError('bundle is not a complete guarded All-callback component')
    all_rows = manifest.get('callbacks', [])
    selected = manifest.get('selected_callbacks', [])
    if (len(all_rows) != callbacks or selected != all_rows
            or len({r['id'] for r in all_rows}) != callbacks):
        raise RuntimeError('bundle selected/all callback inventory mismatch')
    expected = {str((primary / p).resolve()): h for p, h in rows.items()}
    actual = {str(Path(r['path']).resolve()): r['raw_sha256'] for r in manifest['sources']}
    if len(manifest['sources']) != len(expected) or actual != expected:
        raise RuntimeError('bundle source inputs differ from exact fixture Java census')
    functional = manifest.get('functional_bodies')
    if not isinstance(functional, list):
        raise RuntimeError('bundle functional-body inventory is missing or malformed')
    if expected_functional_bodies is not None and len(functional) != expected_functional_bodies:
        raise RuntimeError('bundle functional-body count differs from expected fixture census')
    operations = set()
    callback_ids = {r['id'] for r in all_rows}
    definitions = manifest.get('definitions')
    if not isinstance(definitions, dict):
        raise RuntimeError('bundle definition inventory is missing or malformed')
    for body in functional:
        if not isinstance(body, dict) or body.get('selected') is not True:
            raise RuntimeError('All-callback bundle retains an unselected or malformed functional body')
        operation = body.get('body_operation')
        if (type(operation) is not int or operation < 0
                or operation in operations or operation in callback_ids):
            raise RuntimeError('bundle functional-body operation identity is invalid or duplicated')
        operations.add(operation)
        source = body.get('source')
        if not isinstance(source, str) or str(Path(source).resolve()) not in expected:
            raise RuntimeError('bundle functional-body source is outside exact fixture census')
        for field in ('factory_class', 'factory_method', 'factory_descriptor'):
            if not isinstance(body.get(field), str) or not body[field]:
                raise RuntimeError('bundle functional-body factory identity is missing or malformed')
        if body['factory_class'] not in definitions:
            raise RuntimeError('bundle functional-body factory is absent from owned definitions')
    output = path.parent
    if support.sha(output / 'component.rs') != manifest['component_sha256']:
        raise RuntimeError('bundle component hash mismatch')
    for name, digest in manifest['assets'].items():
        asset = Path(name)
        if asset.is_absolute() or '..' in asset.parts or not asset.parts:
            raise RuntimeError('unsafe bundle asset path')
        if support.sha(output / asset) != digest:
            raise RuntimeError('bundle asset hash mismatch: ' + name)
    return manifest


def eligible_normal_checkpoint(receipt, recover=False):
    if (receipt.get('final_guards_equal') is not True
            or receipt.get('all_started_children_reaped') is not True
            or receipt.get('producer_epoch', {}).get('kind') != 'fresh_normal_pair'):
        return False
    if not recover:
        return receipt.get('status') == 'VERIFIED_FIXTURE_DELIVERY'
    commands = receipt.get('commands', [])
    return (receipt.get('status') == 'FAIL_PRESERVED'
            and receipt.get('error') == "RuntimeError('less than 2GiB free workspace space')"
            and set(receipt.get('roles', {})) == {'cli', 'regular-rlib'}
            and bool(receipt.get('dep_info_proof'))
            and bool(commands) and commands[-1].get('label') == 'normal-build'
            and all(command.get('label') in {'select-cargo','select-rustc','select-rustdoc','normal-metadata','normal-build'}
                    and support.lifecycle_ok(command.get('outcome', {}))
                    and not command.get('outcome', {}).get('timed_out') for command in commands))


def main(argv=None):
    a = arguments(argv)
    root, work, fixture, jdk = [p.resolve() for p in (a.root, a.workspace, a.fixture, a.jdk_home)]
    protected = [root / p for p in ('src', 'runtime', 'scripts', 'tests', '.git')] + [fixture]
    if work.exists() or work == root or any(work == p or work.is_relative_to(p) or p.is_relative_to(work) for p in protected):
        raise SystemExit('workspace must be fresh and outside protected inputs')
    work.mkdir(parents=True)
    result = {'schema': 1, 'runner': 'verify-jvm-component-delivery', 'status': 'RUNNING',
              'whole_cli_accepted': False, 'commands': [], 'roles': {}, 'artifacts': {},
              'current_host_complete_contract_suite': False}
    save = lambda: support.atomic_json(work / 'RESULT.json', result)
    commands, artifacts = result['commands'], result['artifacts']
    guard = None
    error = None
    completed = False
    final_equal = False
    previous = {}
    def halt(sig, frame):
        raise KeyboardInterrupt('delivery runner signal ' + str(sig))
    for sig in (signal.SIGINT, signal.SIGTERM):
        previous[sig] = signal.signal(sig, halt)
    try:
        for name in ('tmp', 'producer', 'original-classes', 'empty-classpath', 'empty-sourcepath'):
            (work / name).mkdir()
        if 'JAVA_VERSION="19' not in (jdk / 'release').read_text():
            raise RuntimeError('delivery requires selected JDK19')
        fixture_rows = support.frozen_tree_rows(fixture)
        primary = fixture / 'source'
        java_rows = support.frozen_tree_rows(primary)
        if not java_rows or any(not p.endswith('.java') for p in java_rows):
            raise RuntimeError('fixture/source must contain only production Java inputs')
        oracle = fixture / 'oracle'
        oracle_rows = support.frozen_tree_rows(oracle)
        if not oracle_rows or any(not p.endswith('.java') for p in oracle_rows):
            raise RuntimeError('fixture/oracle must contain separate Java oracle inputs')
        if not (fixture / 'caller.rs').is_file():
            raise RuntimeError('fixture caller.rs missing')
        support.atomic_json(work / 'FIXTURE-ROWS.json', fixture_rows)
        result['fixture'] = {'path': str(fixture), 'rows': fixture_rows,
                             'input_epoch': 'current fixture; independent of producer source epoch'}
        cargo, rustc, rustdoc, git = [audit.tool(n) for n in ('cargo', 'rustc', 'rustdoc', 'git')]
        cc, ar = audit.tool(os.environ.get('CC', 'cc')), audit.tool(os.environ.get('AR', 'ar'))
        support.GIT = git
        env = {k: v for k, v in os.environ.items() if k in ('HOME', 'USER', 'LOGNAME', 'SYSTEMROOT', 'LD_LIBRARY_PATH', 'RUSTUP_HOME')}
        env.update(PATH=str(Path(cargo).parent) + ':' + str(jdk / 'bin') + ':/usr/local/bin:/usr/bin:/bin',
                   CARGO=cargo, RUSTC=rustc, RUSTDOC=rustdoc, CC=cc, AR=ar,
                   CARGO_HOME=str(a.cargo_home.resolve()), CARGO_TARGET_DIR=str(work / 'normal-target'),
                   CARGO_NET_OFFLINE='true', RUST_MIN_STACK='8388608', RUSTUP_AUTO_INSTALL='0',
                   TMPDIR=str(work / 'tmp'), JAVA_HOME=str(jdk), JAVA2RUST_JVM_JDK=str(jdk),
                   PYTHONDONTWRITEBYTECODE='1', LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC')
        env.update(audit.producer_profile_environment('1'))
        tool_rows = support.file_rows([cargo, rustc, rustdoc, git, cc, ar, jdk / 'bin/java', jdk / 'bin/javac',
                                      jdk / 'release', jdk / 'lib/modules', jdk / 'lib/server/libjvm.so',
                                      jdk / 'include/jni.h', jdk / 'include/linux/jni_md.h',
                                      *Path(__file__).resolve().parent.glob('*.py')])
        source = work / 'source'
        rows = support.freeze(root, source)
        support.atomic_json(work / 'SOURCE-ROWS.json', rows)
        result.update(source={'snapshot': str(source), 'rows': len(rows)}, tools=tool_rows)
        dependency_trees = {}
        result['dependency_trees'] = dependency_trees
        reused_guard = None
        def guard():
            support.check_frozen_tree(source, rows)
            if support.source_paths(root) != sorted(rows) or support.relative_rows(root, rows) != rows:
                raise RuntimeError('live Main source drift')
            support.check_frozen_tree(fixture, fixture_rows)
            support.check_rows(tool_rows, 'tools')
            support.check_rows(artifacts, 'immutable artifacts')
            for path, census in dependency_trees.items():
                support.check_frozen_tree(Path(path), census)
            if reused_guard:
                reused_guard()
        def run(label, command, cwd, timeout, target=None):
            guard()
            if shutil.disk_usage(work).free < 2 * 2**30:
                raise RuntimeError('less than 2GiB free workspace space')
            child_env = dict(env)
            if target:
                child_env['CARGO_TARGET_DIR'] = str(target)
            if label == 'generated-java':
                child_env['LD_LIBRARY_PATH'] = str(jdk / 'lib/server')
            entry = {'label': label, 'command': list(map(str, command)), 'cwd': str(cwd), 'environment': child_env}
            commands.append(entry)
            save()
            print('START ' + label, flush=True)
            entry['outcome'] = run_child(entry['command'], cwd, child_env, work / (label + '.stdout'), work / (label + '.stderr'), timeout)
            save()  # Preserve terminal/reap evidence even when the postguard fails.
            for suffix in ('.stdout', '.stderr'):
                log_path = work / (label + suffix)
                if log_path.is_file():
                    artifacts[str(log_path)] = support.sha(log_path)
            try:
                guard()
                entry['guards_equal'] = True
            except BaseException as exc:
                entry['guards_equal'] = False
                entry['guard_error'] = repr(exc)
                save()
                raise
            save()
            if not support.lifecycle_ok(entry['outcome']):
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
        result['environment'] = dict(env)
        if a.producer_checkpoint:
            old = a.producer_checkpoint.resolve()
            old_result = json.loads((old / 'RESULT.json').read_text())
            old_rows = support.validate_manifest(json.loads((old / 'SOURCE-ROWS.json').read_text()))
            if old_result.get('runner') != result['runner'] or not eligible_normal_checkpoint(old_result,a.recover_built_checkpoint):
                raise RuntimeError('reuse requires a successful checkpoint or explicit authenticated pre-component disk-floor recovery')
            # Finite recipe/fixture waiver requires actual compiled-input exclusion.
            relative_fixture = fixture.relative_to(root) if fixture.is_relative_to(root) else None
            archived_tools = dep_info.archived_tool_rows(
                old_result['tools'], tool_rows, root, old / 'source', old_rows)
            old_roles = {name: old_result['roles'][name] for name in ('cli', 'regular-rlib')}
            for name, role in old_roles.items():
                if old_result['artifacts'].get(role['path']) != role['sha256']:
                    raise RuntimeError('reused role not authenticated by old artifact inventory')
            log = old / 'normal-build.stdout'
            old_cli, old_lib, old_rlib = audit.normal_roles(support.cargo_records(log), old / 'source/Cargo.toml', '1')
            if (support.sha(log) != old_result['roles']['cli']['cargo_json_sha256']
                    or old_result['roles']['cli']['cargo_artifact'] != old_cli
                    or old_result['roles']['regular-rlib']['cargo_artifact'] != old_lib
                    or old_result['roles']['regular-rlib']['cargo_json_sha256'] != support.sha(log)):
                raise RuntimeError('reused Cargo JSON epoch drift')
            waiver_roots = ([str((old / 'source' / relative_fixture).resolve())]
                            if relative_fixture is not None else [])
            waiver_roots += [str(fixture)]
            waiver_roots += [str((old / 'source' / p).resolve()) for p in sorted(dep_info.RETRY_RECIPES)]
            if old_result.get('dep_info_proof'):
                if a.producer_proof:
                    raise RuntimeError('checkpoint already owns its dep-info proof; supplemental override refused')
                proof_meta = old_result['dep_info_proof']
                proof_path = Path(proof_meta['path'])
                if old_result['artifacts'].get(str(proof_path)) != proof_meta['sha256']:
                    raise RuntimeError('old proof not in authenticated artifact inventory')
                if support.sha(proof_path) != proof_meta['sha256']:
                    raise RuntimeError('old dep-info proof changed')
                proof_kind = 'prior_recorded_compiled_inputs'
            else:
                if not a.producer_proof:
                    raise RuntimeError('older checkpoint needs explicit --producer-proof supplemental evidence')
                proof_path = a.producer_proof.resolve()
                proof_kind = 'explicit_current_supplement_not_historical_bookend'
            artifacts[str(proof_path)] = support.sha(proof_path)
            proof = json.loads(proof_path.read_text())
            dep_info.recreate_proof(proof, old_roles, log, old / 'source', proof['waived_roots'])
            additional_roots = waiver_roots + [str(root / p) for p in sorted(dep_info.RETRY_RECIPES)]
            additional_exclusions = dep_info.validate_additional_exclusions(proof, additional_roots)
            dep_info.validate_source_delta(old_rows, rows, relative_fixture)
            if not old_result.get('dep_info_proof'):
                dep_info.validate_original_supplement(proof)
            for entry in proof['roles'].values():
                artifacts[entry['retained_dep_info']] = entry['dep_info_sha256']
            def reused_guard():
                support.check_frozen_tree(old / 'source', old_rows)
                support.check_rows(archived_tools, 'reused archived recipes/external tools')
                support.check_rows(old_result['artifacts'], 'reused producer artifacts')
                for path, census in old_result['dependency_trees'].items():
                    support.check_frozen_tree(Path(path), census)
            reused_guard()
            artifacts.update(support.file_rows([old / 'RESULT.json', old / 'SOURCE-ROWS.json']))
            result['reused_compiled_input_proof'] = {
                'path': str(proof_path), 'sha256': support.sha(proof_path), 'kind': proof_kind,
                'waived_roots': proof['waived_roots'],
                'additional_compiled_input_exclusions': additional_exclusions,
                'archived_recipe_tool_rows': archived_tools,
                'source_delta_policy': 'exact reviewed recipes and fixture only; all excluded from actual compiled inputs',
            }
            roles = [(name, old_result['roles'][name]['path'], record) for name, record in [('cli', old_cli), ('regular-rlib', old_lib)]]
            result['producer_epoch'] = {'kind': 'reused_normal_pair', 'checkpoint': str(old), 'fresh_main_compiler': False,
                                        'built_checkpoint_disk_recovery': bool(a.recover_built_checkpoint)}
            build_log_sha = support.sha(log)
        else:
            run('normal-metadata', [selected['cargo'], 'metadata', '--offline', '--locked', '--format-version=1'], source, 120)
            metadata = json.loads((work / 'normal-metadata.stdout').read_text())
            for package in metadata['packages']:
                directory = Path(package['manifest_path']).resolve().parent
                if not directory.is_relative_to(source):
                    dependency_trees[str(directory)] = support.frozen_tree_rows(directory)
            artifacts[str(work / 'normal-metadata.stdout')] = support.sha(work / 'normal-metadata.stdout')
            run('normal-build', [selected['cargo'], 'build', '--offline', '--locked', '--lib', '--bin', 'new-java2rust', '--message-format=json'], source, a.build_timeout)
            records = support.cargo_records(work / 'normal-build.stdout')
            cli, library, rlib = audit.normal_roles(records, source / 'Cargo.toml', '1')
            # Actual Cargo epoch dependency source roots, not a guessed registry list.
            for record in records:
                manifest_path = record.get('manifest_path')
                if manifest_path:
                    directory = Path(manifest_path).resolve().parent
                    if not directory.is_relative_to(source) and str(directory) not in dependency_trees:
                        raise RuntimeError('Cargo built a dependency outside the prebuild metadata census')
            roles = [('cli', cli['executable'], cli), ('regular-rlib', rlib, library)]
            result['producer_epoch'] = {'kind': 'fresh_normal_pair', 'fresh_main_compiler': True}
            build_log_sha = support.sha(work / 'normal-build.stdout')
            artifacts[str(work / 'normal-build.stdout')] = build_log_sha
        for name, path, record in roles:
            if a.producer_checkpoint:
                # Reuse the immutable, guarded copied artifact itself. Another
                # 400+ MiB copy adds no evidence; old artifacts stay in every
                # pre/post command guard and in the compiled-input proof.
                retained = str(Path(path).resolve())
                digest = old_result['roles'][name]['sha256']
                if support.sha(retained) != digest:
                    raise RuntimeError('reused producer artifact changed: ' + name)
                artifacts[retained] = digest
            else:
                dest = work / 'producer' / ('new-java2rust' if name == 'cli' else 'libnew_java2rust.rlib')
                retained = support.copy_artifact(path, dest, artifacts)
            result['roles'][name] = {'path': retained, 'sha256': artifacts[retained], 'cargo_artifact': record,
                                     'cargo_json_sha256': build_log_sha,
                                     'external_checkpoint_artifact': bool(a.producer_checkpoint)}
        support.atomic_json(work / 'ROLES.json', result['roles'])
        if not a.producer_checkpoint:
            relative_fixture = fixture.relative_to(root) if fixture.is_relative_to(root) else None
            waiver_roots = ([str((source / relative_fixture).resolve())]
                            if relative_fixture is not None else [])
            waiver_roots += [str(fixture)]
            waiver_roots += [str((source / p).resolve()) for p in sorted(dep_info.RETRY_RECIPES)]
            proof = dep_info.capture_proof(
                {name: result['roles'][name] for name in ('cli', 'regular-rlib')},
                work / 'normal-build.stdout', source, waiver_roots, work / 'dep-info')
            proof_path = work / 'DEP-INFO-PROOF.json'
            support.atomic_json(proof_path, proof)
            artifacts[str(proof_path)] = support.sha(proof_path)
            for entry in proof['roles'].values():
                artifacts[entry['retained_dep_info']] = entry['dep_info_sha256']
            result['dep_info_proof'] = {'path': str(proof_path), 'sha256': support.sha(proof_path),
                                       'kind': 'fresh_actual_normal_Cargo_dep_info',
                                       'waived_roots': sorted(set(waiver_roots))}
        save()
        project = work / 'generated'
        project.mkdir()  # Bundle output must be fresh with an existing parent.
        output = project / 'src'
        run('component', [result['roles']['cli']['path'], 'jvm-component', '--primary', primary,
                          '--jdk-home', jdk, '--workspace', work / 'analysis', '--out-dir', output], source, a.component_timeout)
        manifest = validate_bundle(output / 'component-manifest.json', primary, java_rows, a.expected_callbacks, a.expected_functional_bodies)
        generated_rows = support.frozen_tree_rows(output)
        for p, digest in generated_rows.items():
            artifacts[str(output / p)] = digest
        if (output / 'main.rs').exists():
            raise RuntimeError('bundle unexpectedly owns main.rs')
        shutil.copy2(fixture / 'caller.rs', output / 'main.rs')
        artifacts[str(output / 'main.rs')] = support.sha(output / 'main.rs')
        runtime = source / 'runtime/java-jvm'
        (project / 'Cargo.toml').write_text('[package]\nname="jvm-component-delivery"\nversion="0.0.0"\nedition="2024"\n[dependencies]\njava2rust-jvm={path=' + json.dumps(str(runtime)) + '}\n')
        artifacts[str(project / 'Cargo.toml')] = support.sha(project / 'Cargo.toml')
        java_inputs = [primary / p for p in java_rows] + [oracle / p for p in oracle_rows]
        run('original-javac', [jdk / 'bin/javac', '-J-Xss8m', '-proc:none', '-encoding', 'UTF-8', '-g',
                              '-classpath', work / 'empty-classpath', '-sourcepath', work / 'empty-sourcepath',
                              '-d', work / 'original-classes', *java_inputs], source, 120)
        class_rows = support.frozen_tree_rows(work / 'original-classes')
        artifacts.update({str(work / 'original-classes' / p): h for p, h in class_rows.items()})
        run('original-java', [jdk / 'bin/java', '-Xss8m', '-Xcheck:jni', '-cp', work / 'original-classes', a.oracle_class], source, 120)
        run('generated-build', [selected['cargo'], 'build', '--offline', '--manifest-path', project / 'Cargo.toml', '--message-format=json'], project, a.build_timeout, work / 'generated-target')
        host = support.cargo_role(support.cargo_records(work / 'generated-build.stdout'), project / 'Cargo.toml', 'jvm-component-delivery', ['bin'], False, '1')
        if (host['profile'].get('debug_assertions') is not True
                or host['profile'].get('overflow_checks') is not True):
            raise RuntimeError('generated host assertions/overflow checks missing')
        executable = support.copy_artifact(host['executable'], work / 'producer/delivery-host', artifacts)
        result['roles']['delivery-host'] = {'path': executable, 'sha256': artifacts[executable], 'cargo_artifact': host}
        # Original class directory is never passed to the generated process.
        run('generated-java', [executable], project, 120, work / 'generated-target')
        expected, actual = [(work / (label + '.stdout')).read_bytes() for label in ('original-java', 'generated-java')]
        if expected != actual or len(expected.splitlines()) != a.expected_rows:
            raise RuntimeError('original/generated stdout or expected row count differs')
        result['parity'] = {'rows': a.expected_rows, 'stdout_sha256': support.sha_bytes(actual),
                            'callbacks': a.expected_callbacks, 'functional_bodies': len(manifest['functional_bodies']), 'bundle_manifest_sha256': support.sha(output / 'component-manifest.json')}
        guard()
        completed = True
    except BaseException as exc:
        error = repr(exc)
        result.update(error=error, traceback=traceback.format_exc())
    finally:
        if guard:
            try:
                guard()
                final_equal = True
            except BaseException as exc:
                result['final_guard_error'] = repr(exc)
        result['final_guards_equal'] = final_equal
        result['all_started_children_reaped'] = all(c['outcome'].get('direct_child_reaped') is True and all(x.get('terminal_reaped') is True for x in c['outcome'].get('cleanup', [])) for c in commands if c.get('outcome', {}).get('started'))
        result['status'] = 'VERIFIED_FIXTURE_DELIVERY' if completed and error is None and final_equal else 'FAIL_PRESERVED'
        save()
        for sig, handler in previous.items():
            signal.signal(sig, handler)
    print(json.dumps({'status': result['status'], 'workspace': str(work), 'whole_cli_accepted': False}), flush=True)
    return 0 if result['status'] == 'VERIFIED_FIXTURE_DELIVERY' else 1


if __name__ == '__main__':
    raise SystemExit(main())
