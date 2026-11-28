#!/usr/bin/env python3
"""Verify the isolated Native URL constructor/Object-operation component against pinned JDK19.

This is not translator integration, generic Object-operation admission, or full
Commons CLI acceptance. Handler selection and IP policy are explicit inputs.
"""
import sys
sys.dont_write_bytecode = True
import argparse
import json
import os
from pathlib import Path
import shutil

from checkpoint_support import sha, atomic_json, cargo_records, catalogue, verdict, lifecycle_ok
from checkpoint_process import run_child
from jvm_component_dep_info import make_rules

ROOT = Path(__file__).resolve().parents[1]
SCOPES = ('runtime/java-net-url', 'runtime/java-text-case', 'tests/fixtures/native_url')
EMITTED_LEAVES = ('src/java_text.rs', 'src/java_string_identity.rs', 'src/java_utf16_string.rs',
                  'src/java_casefold_table.rs', 'src/java_case_insensitive_order.rs',
                  'src/java_net_url_native.rs')
RECIPES = ('scripts/verify-native-url-runtime.py', 'scripts/checkpoint_support.py',
           'scripts/checkpoint_process.py', 'scripts/jvm_component_dep_info.py')


def rows(root):
    result = {}
    for scope in SCOPES:
        for folder, dirs, files in os.walk(root / scope, followlinks=False):
            dirs[:] = sorted(d for d in dirs if d not in ('target', '__pycache__', '.git'))
            for name in dirs + files:
                if (Path(folder) / name).is_symlink():
                    raise RuntimeError('source symlink: ' + str(Path(folder) / name))
            for name in sorted(files):
                path = Path(folder) / name
                if path.is_file():
                    result[str(path.relative_to(root))] = sha(path)
    for rel in RECIPES + EMITTED_LEAVES:
        result[rel] = sha(root / rel)
    return dict(sorted(result.items()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True, help='Fresh evidence directory')
    parser.add_argument('--jdk-home', type=Path, default=Path('/usr/lib/jvm/java-19-openjdk-amd64'))
    args = parser.parse_args()
    work = args.out.resolve()
    if work.exists() or any(work.is_relative_to(ROOT / p) for p in ('src', 'scripts', 'runtime', 'tests')):
        parser.error('output must be fresh and outside source scopes')
    work.mkdir(parents=True)
    source = work / 'source'
    manifest = rows(ROOT)
    for rel in manifest:
        destination = source / rel
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / rel, destination)
    if rows(ROOT) != manifest or rows(source) != manifest:
        raise RuntimeError('source changed during freeze')
    atomic_json(work / 'SOURCE-ROWS.json', manifest)
    jdk = args.jdk_home.resolve()
    toolchain = Path('/home/mahogny/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin').resolve()
    tools = {str(p): sha(p) for p in [jdk / 'bin/java', jdk / 'bin/javac', jdk / 'lib/modules',
                                    toolchain / 'cargo', toolchain / 'rustc', toolchain / 'rustdoc']}
    pinned = json.loads((source / 'runtime/java-net-url/data/MANIFEST.json').read_text())
    if tools[str(jdk / 'lib/modules')] != pinned['jdk_modules_sha256']:
        raise RuntimeError('original JDK image differs from the pinned constructor profile')
    environment = {k: v for k, v in os.environ.items()
                   if not k.startswith(('JAVA2RUST_', 'NEW_JAVA2RUST_', 'CARGO_', 'RUST'))
                   and k not in ('JAVA_TOOL_OPTIONS', '_JAVA_OPTIONS', 'JDK_JAVA_OPTIONS',
                                 'JDK_JAVAC_OPTIONS', 'CLASSPATH')}
    environment.update(PATH=f'{toolchain}:/usr/bin:/bin', JAVA_HOME=str(jdk),
                       CARGO=str(toolchain / 'cargo'), RUSTC=str(toolchain / 'rustc'),
                       RUSTDOC=str(toolchain / 'rustdoc'), RUST_MIN_STACK='8388608',
                       CARGO_TARGET_DIR=str(work / 'target'), CARGO_HOME=str(work / 'cargo-home'),
                       CARGO_NET_OFFLINE='true',
                       CARGO_INCREMENTAL='0', CARGO_PROFILE_DEV_OPT_LEVEL='0',
                       CARGO_PROFILE_TEST_OPT_LEVEL='0', CARGO_PROFILE_DEV_DEBUG='0',
                       CARGO_PROFILE_TEST_DEBUG='0', CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='true',
                       CARGO_PROFILE_TEST_DEBUG_ASSERTIONS='true',
                       CARGO_PROFILE_DEV_OVERFLOW_CHECKS='true',
                       CARGO_PROFILE_TEST_OVERFLOW_CHECKS='true',
                       PYTHONDONTWRITEBYTECODE='1', LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC')
    native_environment = dict(environment, PATH='', JAVA_HOME='/__native_url_no_jvm__',
                              CLASSPATH='', LD_LIBRARY_PATH='')
    result = dict(status='RUNNING', whole_cli_accepted=False,
                  scope='Native URL constructor/owner and Object kernel; explicit native services, no provider/translator admission',
                  source=str(source), tools=tools, environment=environment,
                  native_test_environment=native_environment, roles={}, commands=[])
    provenance = json.loads((source / 'runtime/java-net-url/tests/fixtures/PROVENANCE.json').read_text())
    for name, digest in provenance['sha256'].items():
        if sha(source / 'runtime/java-net-url/tests/fixtures' / name) != digest:
            raise RuntimeError('fixture provenance mismatch: ' + name)
    classes = work / 'original-classes'
    classes.mkdir()
    artifacts = {}

    def save():
        atomic_json(work / 'RESULT.json', result)

    def guard():
        if rows(ROOT) != manifest or rows(source) != manifest:
            raise RuntimeError('source scope changed')
        for path, digest in {**tools, **artifacts}.items():
            if sha(path) != digest:
                raise RuntimeError('tool or artifact changed: ' + path)

    def run(label, command, env=environment, timeout=180):
        guard()
        outcome = run_child(command, source, env, work / (label + '.stdout'),
                            work / (label + '.stderr'), timeout)
        entry = dict(label=label, command=command, outcome=outcome)
        result['commands'].append(entry)
        guard()
        entry['guards_equal'] = True
        save()
        if not lifecycle_ok(outcome):
            raise RuntimeError(label + ' failed')
        return entry

    save()
    try:
        java_sources = [source / 'tests/fixtures/native_url' / name
                        for name in ('UrlParserOracle.java', 'UrlCharacterProfile.java',
                                     'UrlGetterIdentityOracle.java', 'UrlObjectOracle.java', 'UrlTextOracle.java')]
        run('original-javac', [str(jdk / 'bin/javac'), '-J-Xss8m', '-encoding', 'UTF-8',
                               '-d', str(classes), *map(str, java_sources)])
        for path in classes.rglob('*.class'):
            artifacts[str(path)] = sha(path)
        cases = source / 'runtime/java-net-url/tests/fixtures/absolute-inputs.tsv'
        case_ids = [line.split('\t')[0] for line in cases.read_text().splitlines()
                    if line and not line.startswith('#')]
        if len(case_ids) != 201 or len(set(case_ids)) != len(case_ids):
            raise RuntimeError('constructor case census changed')
        for label, flag, expected in [
            ('original-default', 'false', 'absolute-expected.tsv'),
            ('original-ambiguous', 'true', 'absolute-ambiguous-expected.tsv')]:
            run(label, [str(jdk / 'bin/java'), '-Xss8m',
                        '-Djdk.net.allowAmbiguousIPAddressLiterals=' + flag,
                        '-Duser.language=en', '-Duser.country=US', '-cp', str(classes),
                        'UrlParserOracle', str(cases)])
            actual = (work / (label + '.stdout')).read_bytes()
            golden = source / 'runtime/java-net-url/tests/fixtures' / expected
            if actual != golden.read_bytes():
                raise RuntimeError('fresh original constructor observations differ: ' + label)
            if [row.split('\t')[0] for row in actual.decode().splitlines()] != case_ids:
                raise RuntimeError('original observation census differs')
        run('original-getter-identities', [str(jdk / 'bin/java'), '-Xss8m',
                '-Djdk.net.allowAmbiguousIPAddressLiterals=false', '-cp', str(classes),
                'UrlGetterIdentityOracle', str(cases)])
        getter_fixture = source / 'runtime/java-net-url/tests/fixtures/getter-identities.tsv'
        if (work / 'original-getter-identities.stdout').read_bytes() != getter_fixture.read_bytes():
            raise RuntimeError('fresh original getter identities differ')
        object_inputs = source / 'runtime/java-net-url/tests/fixtures/object-inputs.tsv'
        object_ids = [row.split('\t')[0] for row in object_inputs.read_text().splitlines()]
        if len(object_ids) != 32 or len(set(object_ids)) != len(object_ids):
            raise RuntimeError('Object operation case census changed')
        run('original-object-operations', [str(jdk / 'bin/java'), '-Xss8m',
                '-Djdk.net.hosts.file=' + str(source / 'runtime/java-net-url/tests/fixtures/object-hosts.txt'),
                '-Djava.net.preferIPv4Stack=false', '-Djava.net.preferIPv6Addresses=false',
                '-cp', str(classes), 'UrlObjectOracle', str(object_inputs)])
        object_fixture = source / 'runtime/java-net-url/tests/fixtures/object-expected.tsv'
        if (work / 'original-object-operations.stdout').read_bytes() != object_fixture.read_bytes():
            raise RuntimeError('fresh original Object operations differ')
        if [row.split('\t')[0] for row in object_fixture.read_text().splitlines()] != object_ids:
            raise RuntimeError('original Object observation census differs')
        text_inputs = source / 'runtime/java-net-url/tests/fixtures/text-inputs.tsv'
        if len(text_inputs.read_text().splitlines()) != 14:
            raise RuntimeError('native text input census changed')
        run('original-text-services', [str(jdk / 'bin/java'), '-Xss8m',
                '-Djdk.net.hosts.file=' + str(source / 'runtime/java-net-url/tests/fixtures/object-hosts.txt'),
                '-cp', str(classes), 'UrlTextOracle', str(text_inputs)])
        text_fixture = source / 'runtime/java-net-url/tests/fixtures/text-expected.tsv'
        if (work / 'original-text-services.stdout').read_bytes() != text_fixture.read_bytes():
            raise RuntimeError('fresh original text/locale observations differ')
        if len(text_fixture.read_text().splitlines()) != 19:
            raise RuntimeError('native text observation census changed')
        run('original-properties', [str(jdk / 'bin/java'), '-Xss8m', '-cp', str(classes),
                                    'UrlCharacterProfile'])
        properties = source / 'runtime/java-net-url/data/jdk19-url-characters.bin'
        if (work / 'original-properties.stdout').read_bytes() != properties.read_bytes():
            raise RuntimeError('pinned character data differs from the actual JDK')
        if sha(properties) != pinned['sha256'] or properties.stat().st_size != pinned['bytes']:
            raise RuntimeError('character asset differs from its manifest')
        cargo_manifest = source / 'runtime/java-net-url/Cargo.toml'
        cargo = [str(toolchain / 'cargo'), '--manifest-path', str(cargo_manifest)]
        # Cargo's subcommand precedes manifest options.
        run('native-build', [cargo[0], 'test', *cargo[1:], '--offline', '--locked',
                             '--test', 'constructor', '--test', 'object', '--test', 'bridge', '--no-run', '--message-format=json'], timeout=600)
        records = cargo_records(work / 'native-build.stdout')
        if {Path(r['manifest_path']).relative_to(source).as_posix() for r in records} != {
                'runtime/java-net-url/Cargo.toml', 'runtime/java-text-case/Cargo.toml'}:
            raise RuntimeError('unexpected native component dependency closure')
        for role, kind, test, name in [('regular-rlib', ['lib'], False, 'java_net_url_runtime'),
                                      ('test-host', ['test'], True, 'constructor'),
                                      ('object-host', ['test'], True, 'object'),
                                      ('bridge-host', ['test'], True, 'bridge')]:
            choices = [r for r in records if Path(r['manifest_path']) == cargo_manifest
                       and r['target']['kind'] == kind and r['profile']['test'] is test
                       and r['target']['name'] == name]
            if len(choices) != 1:
                raise RuntimeError('missing or ambiguous Cargo artifact: ' + role)
            record = choices[0]
            if record['profile']['opt_level'] != '0' or record['profile']['debuginfo'] != 0:
                raise RuntimeError('unexpected component build profile')
            path = (record['executable'] if role != 'regular-rlib' else
                    next(p for p in record['filenames'] if p.endswith('.rlib')))
            artifacts[path] = sha(path)
            result['roles'][role] = dict(path=path, sha256=artifacts[path], cargo_artifact=record,
                                        cargo_json_sha256=sha(work / 'native-build.stdout'))
        # Keep dependency receipts and prove the native library does not contain
        # the golden URL observations. Those belong exclusively to its test host.
        dependencies = {}
        for role, row in result['roles'].items():
            artifact = Path(row['path'])
            depinfo = (artifact.with_name(artifact.name[3:-5] + '.d')
                       if role == 'regular-rlib' else artifact.with_suffix('.d'))
            rules, _ = make_rules(depinfo.read_bytes())
            paths = sorted({str((Path(p) if Path(p).is_absolute() else cargo_manifest.parent / p).resolve())
                            for _, inputs in rules for p in inputs})
            if not paths or any(not Path(p).is_relative_to(source) for p in paths):
                raise RuntimeError('missing or foreign native source dependency')
            if str(Path(row['cargo_artifact']['target']['src_path']).resolve()) not in paths:
                raise RuntimeError('crate source missing from dep-info under actual Cargo cwd')
            row['dependency_cwd'] = str(cargo_manifest.parent)
            dependencies[role] = {p: sha(p) for p in paths}
            if role == 'regular-rlib' and any('/tests/fixtures/' in p for p in paths):
                raise RuntimeError('golden observations leaked into the native implementation')
            dest = work / (role + '.d')
            shutil.copy2(depinfo, dest)
            artifacts[str(dest)] = sha(dest)
        atomic_json(work / 'DEPENDENCIES.json', dependencies)
        cohorts = {}
        for role, cohort in [('test-host', 'constructor'), ('object-host', 'object'), ('bridge-host', 'bridge')]:
            host = result['roles'][role]['path']
            run('native-' + cohort + '-list', [host, '--list'], native_environment)
            names = catalogue((work / ('native-' + cohort + '-list.stdout')).read_text())
            if len(names) != {'constructor': 10, 'object': 15, 'bridge': 9}[cohort]:
                raise RuntimeError('native ' + cohort + ' contract census changed')
            entry = run('native-' + cohort + '-contracts',
                        [host, '--exact', *names, '--nocapture', '--test-threads=1'], native_environment)
            entry['verdict'] = verdict((work / ('native-' + cohort + '-contracts.stdout')).read_text(), names)
            if not entry['verdict']['exact_nonzero_pass']:
                raise RuntimeError('native ' + cohort + ' contracts failed')
            cohorts[cohort] = names
        run('native-doc-contracts', [cargo[0], 'test', *cargo[1:], '--offline', '--locked', '--doc',
                                     '--', '--test-threads=1'], timeout=600)
        doc = (work / 'native-doc-contracts.stdout').read_text()
        if '2 passed; 0 failed;' not in doc:
            raise RuntimeError('missing compile-fail API contracts')
        result.update(status='PASS_NATIVE_URL_COMPONENT_NOT_CLI_ACCEPTANCE',
                      original_rows_per_profile=len(case_ids), original_profiles=2,
                      native_contracts=sum(map(len, cohorts.values())), compile_fail_contracts=2,
                      native_contract_cohorts=cohorts, original_object_cases=len(object_ids),
                      original_object_scalar_observations=6 * len(object_ids),
                      platform_resolver_and_unicode_services_verified=False,
                      actual_string_carrier_bridge_verified=True,
                      unicode_text_and_generic_locale_kernel_verified=True,
                      actual_shared_process_locale_binding_verified=False,
                      original_text_locale_cases=19, original_text_locale_scalar_observations=36,
                      native_field_node_checked_cases=len(case_ids),
                      native_field_node_success_vectors=sum(row.split('\t')[1] == 'OK'
                          for row in getter_fixture.read_text().splitlines()),
                      input_java_string_header_bridge_verified=True,
                      native_host_java_unavailable=True)
    except BaseException as error:
        result.update(status='FAIL_PRESERVED', error=repr(error))
    finally:
        try:
            guard()
            result['final_guards_equal'] = True
        except BaseException as error:
            result.update(status='FAIL_PRESERVED', final_guard_error=repr(error))
        result['all_started_children_reaped'] = all(c['outcome']['direct_child_reaped']
                                                   for c in result['commands'])
        result['artifacts'] = artifacts
        save()
    print(json.dumps({k: result.get(k) for k in ('status', 'error', 'final_guards_equal',
                                                'all_started_children_reaped')}, indent=2))
    return 0 if result['status'] == 'PASS_NATIVE_URL_COMPONENT_NOT_CLI_ACCEPTANCE' else 1


if __name__ == '__main__':
    raise SystemExit(main())
