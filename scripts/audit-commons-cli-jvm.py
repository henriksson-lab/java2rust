#!/usr/bin/env python3
"""Pinned full-manifest JVM lowering audit; diagnostic coverage is not CLI acceptance."""
import sys
sys.dont_write_bytecode = True
import argparse
import json
import os
import re
from pathlib import Path
import shutil
import signal
import traceback
import xml.etree.ElementTree as ET

import checkpoint_support as support
from checkpoint_process import run_child

PIN_COMMIT = '698b238276c0e22e97e4aec703a0b00201d29666'
PIN_SHA = '9387a9189fe43bbacb538b0c626b7b1c68c09ec94ec0409dca3f138da5594fa1'
STAGES = {'caller_metadata', 'selection', 'planning', 'metadata', 'binding', 'lowering'}


def tool(name):
    value = shutil.which(name)
    if not value:
        raise RuntimeError('missing tool: ' + name)
    return str(Path(value).absolute())  # Preserve rustup proxy argv[0] until selection.


def producer_profile_environment(opt_level):
    """Only producer optimization varies; keep the checked dev-profile recipe."""
    if opt_level not in ('0', '1'):
        raise RuntimeError('unsupported producer opt level')
    return {'CARGO_PROFILE_DEV_OPT_LEVEL': opt_level,
            'CARGO_PROFILE_DEV_DEBUG': '0', 'CARGO_PROFILE_DEV_INCREMENTAL': 'false',
            'CARGO_PROFILE_DEV_DEBUG_ASSERTIONS': 'true',
            'CARGO_PROFILE_DEV_OVERFLOW_CHECKS': 'true', 'CARGO_INCREMENTAL': '0'}


def normal_roles(records, manifest, expected_opt_level='0'):
    """Authenticate one normal CLI and one regular library in ONE Cargo JSON epoch."""
    cli = support.cargo_role(records, manifest, 'new-java2rust', ['bin'], False, expected_opt_level=expected_opt_level)
    libraries = [r for r in records
                 if Path(r.get('manifest_path', '')).resolve() == Path(manifest).resolve()
                 and r.get('target', {}).get('name') == 'new_java2rust'
                 and r['target'].get('kind') == ['lib']
                 and r['target'].get('crate_types') == ['lib']
                 and r.get('profile', {}).get('test') is False
                 and r.get('executable') is None]
    if len(libraries) != 1:
        raise RuntimeError(f'expected one regular library Cargo role, got {len(libraries)}')
    library = libraries[0]
    if (library.get('package_id') != cli.get('package_id') or not cli.get('package_id')
            or any(record['profile'].get('opt_level') != expected_opt_level
                   or record['profile'].get('debuginfo') != 0
                   or record['profile'].get('debug_assertions') is not True
                   or record['profile'].get('overflow_checks') is not True
                   for record in (cli, library))):
        raise RuntimeError('normal CLI/regular library package/profile mismatch')
    files = [path for path in library.get('filenames', []) if Path(path).suffix == '.rlib']
    if len(files) != 1:
        raise RuntimeError('regular library must have exactly one .rlib output')
    return cli, library, files[0]


def production_census(pin):
    main = pin / 'src/main'
    files = support.frozen_tree_rows(main)
    java = {str((main / p).resolve()): h for p, h in files.items() if p.endswith('.java')}
    resources = {p: h for p, h in files.items() if Path(p).parts[0] == 'resources'}
    other = {p: h for p, h in files.items() if not p.endswith('.java') and p not in resources}
    ns = {'m': 'http://maven.apache.org/POM/4.0.0'}
    pom = ET.fromstring((pin / 'pom.xml').read_bytes())
    dependencies = []
    for dep in pom.findall('m:dependencies/m:dependency', ns):
        row = {key: dep.findtext('m:' + key, namespaces=ns)
               for key in ['groupId', 'artifactId', 'version', 'scope', 'optional']}
        row['scope'] = row['scope'] or 'compile'
        dependencies.append(row)
    production = [d for d in dependencies if d['scope'] not in {'test', 'provided'}]
    if len(java) != 26 or resources or production:
        raise RuntimeError('pinned production closure differs: expected26 Java/0 runtime resources/0 direct runtime dependencies')
    return {'main_rows': files, 'java_rows': java, 'runtime_resources': resources,
            'other_production_files': other, 'direct_pom_dependencies': dependencies,
            'direct_runtime_dependencies': production, 'pom_sha256': support.sha(pin / 'pom.xml'),
            'dependency_scope': 'direct pinned POM declarations plus actual audit metadata classpath; not a reconstructed Maven parent graph'}


# Original named definitions plus SourceBridge at the immutable CLI pin.
CLI_SOURCE_DEFINITIONS = frozenset(['java2rust.generated.SourceBridge', 'org.apache.commons.cli.AlreadySelectedException', 'org.apache.commons.cli.AmbiguousOptionException', 'org.apache.commons.cli.BasicParser', 'org.apache.commons.cli.Char', 'org.apache.commons.cli.CommandLine', 'org.apache.commons.cli.CommandLine$Builder', 'org.apache.commons.cli.CommandLineParser', 'org.apache.commons.cli.Converter', 'org.apache.commons.cli.DefaultParser', 'org.apache.commons.cli.DefaultParser$Builder', 'org.apache.commons.cli.DeprecatedAttributes', 'org.apache.commons.cli.DeprecatedAttributes$Builder', 'org.apache.commons.cli.GnuParser', 'org.apache.commons.cli.HelpFormatter', 'org.apache.commons.cli.HelpFormatter$Builder', 'org.apache.commons.cli.HelpFormatter$OptionComparator', 'org.apache.commons.cli.MissingArgumentException', 'org.apache.commons.cli.MissingOptionException', 'org.apache.commons.cli.Option', 'org.apache.commons.cli.Option$Builder', 'org.apache.commons.cli.OptionBuilder', 'org.apache.commons.cli.OptionGroup', 'org.apache.commons.cli.OptionValidator', 'org.apache.commons.cli.Options', 'org.apache.commons.cli.ParseException', 'org.apache.commons.cli.Parser', 'org.apache.commons.cli.PatternOptionBuilder', 'org.apache.commons.cli.PosixParser', 'org.apache.commons.cli.TypeHandler', 'org.apache.commons.cli.UnrecognizedOptionException', 'org.apache.commons.cli.Util'])


def validate_stage(value):
    state = value['status']
    diagnostics = value.get('diagnostics')
    reason = value.get('not_attempted_reason')
    if state not in {'ok', 'frontier', 'not_attempted'} or not isinstance(diagnostics, list):
        raise RuntimeError('unfinished/unknown audit stage or missing diagnostics')
    if state == 'ok' and (diagnostics or reason is not None):
        raise RuntimeError('ok audit stage retains diagnostics or pending reason')
    if state == 'frontier' and (not diagnostics or reason is not None):
        raise RuntimeError('frontier audit stage lacks diagnostics or retains pending reason')
    if state == 'not_attempted' and (not isinstance(reason, str) or not reason.strip()):
        raise RuntimeError('not-attempted audit stage lacks explicit blocker reason')
    return state


def validate_report(report, java_rows, exit_code):
    """A complete diagnostic is useful even with frontiers; no execution PASS."""
    status = report.get('status')
    if status not in {'complete_with_frontiers', 'complete_without_detected_frontiers'}:
        raise RuntimeError('audit did not complete its diagnostic tier: ' + str(status))
    if exit_code != (1 if status == 'complete_with_frontiers' else 0):
        raise RuntimeError('audit exit status disagrees with report frontiers')
    if (report.get('schema') != 1 or report.get('tier') != 'jvm_callback_lowering_inspection'
            or report.get('whole_cli_accepted') is not False
            or report.get('rust_compilation') != 'not_attempted'
            or report.get('behavioral_parity') != 'not_attempted'
            or report.get('final_inputs_unchanged') is not True
            or report.get('global_diagnostics') != []
            or report.get('metadata_dependencies') != {}):
        raise RuntimeError('audit scope/bookend/dependency contract mismatch')
    sources = report.get('sources', [])
    source_rows = {str(Path(s['path']).resolve()): s['raw_sha256'] for s in sources}
    if len(sources) != 26 or source_rows != java_rows or any(s['encoding'] != 'UTF-8' for s in sources):
        raise RuntimeError('audit original source/codec census mismatch')
    definitions = report.get('definitions', {})
    mechanical = report.get('mechanical_definitions', {})
    functional = report.get('functional_definitions')
    functional_bodies = report.get('functional_bodies')
    if not isinstance(functional, dict) or not isinstance(functional_bodies, list):
        raise RuntimeError('audit lacks explicit functional definition/body inventories')
    if (not isinstance(definitions, dict) or not isinstance(mechanical, dict)
            or not set(functional).issubset(mechanical)
            or len(set(mechanical) - set(functional)) > 1 or set(mechanical) & CLI_SOURCE_DEFINITIONS
            or set(definitions) != CLI_SOURCE_DEFINITIONS | set(mechanical)
            or any(definitions.get(name) != digest for name, digest in mechanical.items())
            or any(not isinstance(h, str) or re.fullmatch('[0-9a-f]{64}', h) is None for h in definitions.values())):
        raise RuntimeError('audit original/mechanical definition census mismatch')
    functional_operations = {}
    functional_tuples = set()
    for binary, records in functional.items():
        if not isinstance(records, list) or not records:
            raise RuntimeError('functional definition lacks actual body evidence')
        for record in records:
            source = str(Path(record['source']).resolve())
            operation = record['body_operation']
            span = record['original_range']
            if (source not in java_rows or record['raw_sha256'] != java_rows[source]
                    or type(operation) is not int or operation < 420 or operation in functional_operations
                    or not isinstance(record.get('site_identity'), str) or not record['site_identity']
                    or set(span) != {'start', 'end'} or type(span['start']) is not int
                    or type(span['end']) is not int or not 0 <= span['start'] < span['end']
                    or not record.get('callers')):
                raise RuntimeError('invalid or duplicated functional definition provenance')
            for call in record['callers']:
                key = (call['binary_name'], call['method_name'], call['method_descriptor'], call['bci'])
                if (call['binary_name'] != binary or type(call['bci']) is not int
                        or not 0 <= call['bci'] <= 65535 or key in functional_tuples):
                    raise RuntimeError('invalid or duplicate authenticated functional caller')
                functional_tuples.add(key)
            functional_operations[operation] = (binary, record)
    rows = report.get('rows', [])
    if len(rows) != 420 or {r['id'] for r in rows} != set(range(420)):
        raise RuntimeError('audit must retain exactly all420 manifest IDs')
    child_rows = {}
    for child in functional_bodies:
        root = child['root_callback']
        operation = child['body_operation']
        definition = functional_operations.get(operation)
        if type(root) is not int or not 0 <= root < 420 or definition is None or (root, operation) in child_rows:
            raise RuntimeError('unknown/duplicate functional body dependency')
        binary, record = definition
        if (child['definition_binary'] != binary
                or any(child[name] != record[name] for name in ('source', 'raw_sha256', 'original_range'))
                or set(child['stages']) != {'planning', 'metadata', 'binding', 'lowering'}):
            raise RuntimeError('functional body differs from authenticated definition')
        for value in child['stages'].values():
            validate_stage(value)
        child_rows[root, operation] = child
    tuples = set()
    stage_counts = {stage: {} for stage in sorted(STAGES)}
    for row in rows:
        path = str(Path(row['source']).resolve())
        if (path not in java_rows or row['raw_sha256'] != java_rows[path]
                or row['encoding'] != 'UTF-8' or set(row['stages']) != STAGES):
            raise RuntimeError('audit row source/stage census mismatch')
        for stage, value in row['stages'].items():
            state = validate_stage(value)
            stage_counts[stage][state] = stage_counts[stage].get(state, 0) + 1
        operations = row.get('functional_operations', [])
        if (not isinstance(operations, list) or len(set(operations)) != len(operations)
                or any(type(op) is not int or op not in functional_operations for op in operations)):
            raise RuntimeError('root functional closure inventory differs')
        for operation in operations:
            child = child_rows.get((row['id'], operation))
            if child is None:
                raise RuntimeError('root claims functional creation without child body evidence')
            for phase, value in child['stages'].items():
                if value['status'] != 'ok' and row['stages'][phase]['status'] == 'ok':
                    raise RuntimeError('root ok conceals a functional body frontier')
        # Consistency only, never an execution grant from source ranges. A clean
        # root covering a catalog site cannot silently omit its dependency.
        if row['stages']['planning']['status'] == 'ok':
            outer = row.get('original_range')
            for operation, (_, record) in functional_operations.items():
                inner = record['original_range']
                if (record['source'] == row['source'] and outer
                        and outer['start'] <= inner['start'] and inner['end'] <= outer['end']
                        and operation not in operations):
                    raise RuntimeError('clean root omitted a contained functional creation')
        if row['stages']['caller_metadata']['status'] != 'ok' or not row['callers']:
            raise RuntimeError('incomplete original callback caller census')
        for call in row['callers']:
            if call['binary_name'] not in definitions:
                raise RuntimeError('callback caller is outside actual expected definition closure')
            key = (call['binary_name'], call['method_name'], call['method_descriptor'], call['bci'])
            if key in tuples or not isinstance(call['bci'], int) or not 0 <= call['bci'] <= 65535:
                raise RuntimeError('duplicate/invalid physical callback site')
            tuples.add(key)
    if set(child_rows) != {(row['id'], op) for row in rows for op in row.get('functional_operations', [])}:
        raise RuntimeError('orphan functional body evidence')
    if tuples & functional_tuples:
        raise RuntimeError('functional and original callback caller tuples overlap')
    if len(tuples) != 423:
        raise RuntimeError('audit must retain all423 physical callback sites')
    detected = bool(report.get('non_callback_frontiers')) or any(
        s['status'] != 'ok' for r in rows for s in r['stages'].values()) or any(
        s['status'] != 'ok' for child in functional_bodies for s in child['stages'].values())
    if detected != (status == 'complete_with_frontiers'):
        raise RuntimeError('audit summary conceals or invents detected frontiers')
    return {'diagnostic_status': status, 'sources': len(sources), 'callbacks': len(rows),
            'definitions': len(definitions), 'physical_callers': len(tuples),
            'metadata_dependencies': 0, 'stages': stage_counts,
            'functional_definitions': len(functional), 'functional_bodies': len(functional_bodies),
            'timings_ms': report.get('timings_ms', {}), 'whole_cli_accepted': False,
            'rust_compilation': 'not_attempted', 'behavioral_parity': 'not_attempted'}


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ['root', 'workspace', 'cargo-home', 'jdk-home', 'commons-cli-source']:
        parser.add_argument('--' + name, type=Path, required=True)
    parser.add_argument('--build-target', type=Path)
    parser.add_argument('--producer-opt-level', choices=('0', '1'), default='0',
                        help='Normal CLI/regular-rlib dev optimization; debug0, assertions/overflow checks on')
    parser.add_argument('--build-timeout', type=int, default=1200)
    parser.add_argument('--audit-timeout', type=int, default=1800)
    parser.add_argument('--min-free-gib', type=float, default=2)
    args = parser.parse_args(argv)
    if args.build_timeout < 1 or args.audit_timeout < 1 or args.min_free_gib < 0:
        parser.error('timeouts must be positive and free-space floor nonnegative')
    return args


def main(argv=None):
    a = arguments(argv)
    root, work, pin = a.root.resolve(), a.workspace.resolve(), a.commons_cli_source.resolve()
    protected = [root / p for p in ['src', 'runtime', 'tests', 'scripts', '.git']] + [pin]
    build = (a.build_target or work / 'normal-target').resolve()
    for target in [work, build]:
        if target == root or any(target == p or target.is_relative_to(p) or p.is_relative_to(target) for p in protected):
            raise SystemExit('output overlaps protected source/pin')
    if work.exists() or build.exists():
        raise SystemExit('evidence workspace and normal target must be fresh')
    work.mkdir(parents=True, exist_ok=False)
    result = {'status': 'RUNNING', 'scope': 'pinned whole-manifest JVM lowering diagnostic, not execution acceptance',
              'whole_cli_accepted': False, 'commands': [], 'roles': {}, 'artifacts': {}, 'guards': {}}
    save = lambda: support.atomic_json(work / 'RESULT.json', result)
    guard = None
    guard_ok = False
    exception = None
    verdict = None
    commands, artifacts = result['commands'], result['artifacts']
    def halt(sig, frame):
        raise KeyboardInterrupt('audit driver signal ' + str(sig))
    previous = {sig: signal.signal(sig, halt) for sig in (signal.SIGINT, signal.SIGTERM)}
    try:
        build.mkdir(parents=True, exist_ok=False)
        (work / 'tmp').mkdir()
        (work / 'producer').mkdir()
        jdk = a.jdk_home.resolve()
        if 'JAVA_VERSION="19' not in (jdk / 'release').read_text():
            raise RuntimeError('pinned audit requires JDK19')
        cargo, rustc, rustdoc, git = [tool(n) for n in ['cargo', 'rustc', 'rustdoc', 'git']]
        cc, ar = tool(os.environ.get('CC', 'cc')), tool(os.environ.get('AR', 'ar'))
        support.GIT = git
        env = {k: v for k, v in os.environ.items() if k in ['HOME', 'USER', 'LOGNAME', 'SYSTEMROOT', 'LD_LIBRARY_PATH', 'RUSTUP_HOME']}
        env.update(PATH=str(Path(cargo).parent) + ':' + str(jdk / 'bin') + ':/usr/local/bin:/usr/bin:/bin',
                   CARGO=cargo, RUSTC=rustc, RUSTDOC=rustdoc, CC=cc, AR=ar,
                   CARGO_HOME=str(a.cargo_home.resolve()), CARGO_TARGET_DIR=str(build),
                   CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0',
                   RUST_MIN_STACK='8388608', RUSTUP_AUTO_INSTALL='0', TMPDIR=str(work / 'tmp'),
                   JAVA_HOME=str(jdk), JAVA2RUST_JVM_JDK=str(jdk), PYTHONDONTWRITEBYTECODE='1',
                   JAVA2RUST_JVM_COMPONENT_PROFILE='1', LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC')
        env.update(producer_profile_environment(a.producer_opt_level))
        result['producer_profile'] = {'opt_level': a.producer_opt_level, 'debuginfo': 0,
                                      'debug_assertions': True, 'overflow_checks': True, 'incremental': False}
        result['environment'] = dict(env)
        tool_rows = support.file_rows([cargo, rustc, rustdoc, git, cc, ar,
                                      jdk / 'bin/java', jdk / 'bin/javac', jdk / 'lib/modules', jdk / 'release',
                                      *Path(__file__).resolve().parent.glob('*.py')])
        source = work / 'source'
        rows = support.freeze(root, source)
        support.atomic_json(work / 'SOURCE-ROWS.json', rows)
        result['source'] = {'snapshot': str(source), 'rows': len(rows), 'guard_live_main': True}
        result['guards']['tools'] = tool_rows
        pin_rows = support.relative_rows(pin, [os.fsdecode(p) for p in support.git(pin, 'ls-files', '-z').split(b'\0') if p])
        if (support.git(pin, 'rev-parse', 'HEAD').decode().strip() != PIN_COMMIT
                or support.git(pin, 'status', '--porcelain') or len(pin_rows) != 116
                or support.sha_bytes(json.dumps(pin_rows, sort_keys=True, separators=(',', ':')).encode()) != PIN_SHA):
            raise RuntimeError('CLI pin116 commit/content/status mismatch')
        support.atomic_json(work / 'PIN-ROWS.json', pin_rows)
        census = production_census(pin)
        result['production_census'] = census
        save()
        def guard():
            support.check_frozen_tree(source, rows)
            if support.source_paths(root) != sorted(rows) or support.relative_rows(root, rows) != rows:
                raise RuntimeError('live source drift')
            support.check_rows(tool_rows, 'tool/input')
            support.check_rows(artifacts, 'immutable producer/report')
            if (support.relative_rows(pin, pin_rows) != pin_rows
                    or support.git(pin, 'rev-parse', 'HEAD').decode().strip() != PIN_COMMIT
                    or support.git(pin, 'status', '--porcelain') or production_census(pin) != census):
                raise RuntimeError('CLI pin/production closure drift')
        def run(label, command, timeout, allowed=(0,)):
            guard()
            free = {str(p): shutil.disk_usage(p).free for p in [work, build]}
            if any(v < a.min_free_gib * 2**30 for v in free.values()):
                raise RuntimeError('insufficient free target/workspace space')
            entry = {'label': label, 'command': list(map(str, command)), 'cwd': str(source),
                     'environment': dict(env), 'volume_free_before': free}
            commands.append(entry)
            save()
            print('START ' + label, flush=True)
            entry['outcome'] = run_child(entry['command'], source, env, work / (label + '.stdout'), work / (label + '.stderr'), timeout)
            save()  # Retain lifecycle result before potentially failing postguards.
            try:
                guard()
                entry['guards_equal'] = True
            except BaseException as error:
                entry['guards_equal'] = False
                entry['guard_error'] = repr(error)
                save()
                raise
            save()
            # Only the documented audit exit1 may be a successful diagnostic.
            checked = {**entry['outcome'], 'exit_code': 0}
            if entry['outcome']['exit_code'] not in allowed or not support.lifecycle_ok(checked):
                raise RuntimeError('command lifecycle failed: ' + label)
            print('END ' + label + ' ' + str(entry['outcome']['exit_code']), flush=True)
            return entry
        selected = {}
        for name, proxy in [('cargo', cargo), ('rustc', rustc), ('rustdoc', rustdoc)]:
            query = support.rust_tool_resolution(name, proxy)
            if query:
                tool_rows.update(support.file_rows([query[0]]))
                run('select-' + name, query, 60)
                actual = support.selected_rust_tool(proxy, (work / ('select-' + name + '.stdout')).read_text())
            else:
                actual = str(Path(proxy).resolve())
            tool_rows.update(support.file_rows([actual]))
            selected[name] = actual
        cargo, rustc, rustdoc = (selected[n] for n in ['cargo', 'rustc', 'rustdoc'])
        env.update(CARGO=cargo, RUSTC=rustc, RUSTDOC=rustdoc, PATH=str(Path(cargo).parent) + ':' + env['PATH'])
        result['environment'] = dict(env)
        result['roles']['selected-toolchain'] = selected
        run('normal-build', [cargo, 'build', '--offline', '--locked', '--lib', '--bin', 'new-java2rust', '--message-format=json'], a.build_timeout)
        cli, library, rlib = normal_roles(support.cargo_records(work / 'normal-build.stdout'), source / 'Cargo.toml', a.producer_opt_level)
        for name, path, record in [('cli', cli['executable'], cli), ('regular-rlib', rlib, library)]:
            dest = work / 'producer' / ('new-java2rust' if name == 'cli' else 'libnew_java2rust.rlib')
            copied = support.copy_artifact(path, dest, artifacts)
            result['roles'][name] = {'path': copied, 'sha256': artifacts[copied], 'actual_cargo_path': path, 'cargo_artifact': record,
                                     'build_epoch': 'normal-build.stdout', 'cargo_json_sha256': support.sha(work / 'normal-build.stdout')}
        support.atomic_json(work / 'ROLES.json', result['roles'])
        save()
        report_path = work / 'full-audit.json'
        entry = run('full-audit', [result['roles']['cli']['path'], 'jvm-audit', '--primary', pin / 'src/main/java',
                                  '--jdk-home', jdk, '--workspace', work / 'audit', '--report', report_path], a.audit_timeout, (0, 1))
        report = json.loads(report_path.read_text())
        result['audit_report'] = {'path': str(report_path), 'sha256': support.sha(report_path),
                                  'status': report.get('status'), 'rows': len(report.get('rows', []))}
        artifacts[str(report_path)] = support.sha(report_path)
        save()
        verdict = validate_report(report, census['java_rows'], entry['outcome']['exit_code'])
        result['audit'] = verdict
        guard()
        guard_ok = True
    except BaseException as error:
        exception = repr(error)
        result['error'] = exception
        result['traceback'] = traceback.format_exc()
    finally:
        if guard is not None:
            try:
                guard()
                guard_ok = True
                result['bookends_after'] = {'tools': support.file_rows(tool_rows), 'artifacts': support.file_rows(artifacts),
                                            'source_rows': support.frozen_tree_rows(source), 'pin_rows': support.relative_rows(pin, pin_rows)}
            except BaseException as error:
                guard_ok = False
                result['final_guard_error'] = repr(error)
        # Keep any terminal/partial library progress visible even when the CLI
        # was interrupted or failed before writing the requested final report.
        result['retained_reports'] = {}
        for candidate in [work / 'full-audit.json', work / 'audit/audit-progress.json']:
            if candidate.is_file():
                result['retained_reports'][str(candidate)] = {'sha256': support.sha(candidate)}
        result['final_guards_equal'] = guard_ok
        result['status'] = 'COMPLETE_PINNED_DIAGNOSTIC_NOT_ACCEPTANCE' if exception is None and guard_ok and verdict else 'FAIL_PRESERVED'
        result['all_started_children_reaped'] = all(c.get('outcome', {}).get('direct_child_reaped') is True
                                                   for c in commands if c.get('outcome', {}).get('started'))
        try:
            save()
        finally:
            for sig, handler in previous.items():
                signal.signal(sig, handler)
    print(json.dumps({'status': result['status'], 'workspace': str(work), 'whole_cli_accepted': False}), flush=True)
    return 0 if result['status'] == 'COMPLETE_PINNED_DIAGNOSTIC_NOT_ACCEPTANCE' else 1


if __name__ == '__main__':
    raise SystemExit(main())
