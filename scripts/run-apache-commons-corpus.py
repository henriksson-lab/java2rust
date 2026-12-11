#!/usr/bin/env python3
"""Run a complete pinned corpus; optionally compare guarded original/native callers.

No generated Java/Rust algorithm is patched by this runner. A caller-provided Rust main owns the native Java entry/bootstrap recipe.
"""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / 'scripts'))
from checkpoint_process import run_child
from checkpoint_support import (atomic_json, check_frozen_tree, lifecycle_ok,
                                relative_rows, source_paths, producer_source_view, guard_producer_source_view)
from jvm_component_dep_info import recreate_proof
from source_declaration_census import validate_census
from runtime_fixture import RuntimeFixture, load_manifest, launch_commands, run_observed_launch


REVIEWED_STANDALONE_TEST_RECIPES = frozenset({
    # Public resolver harness correction and exact historical runtime closure;
    # neither changes the normal producer. Compiled dependencies stay excluded.
    'tests/native_charset_deferred_conversion_contracts.rs',
    'tests/string_charset_contracts.rs',
    'tests/native_reflection_production_contracts.rs',  # exact shared-runtime libtest census
    # Production assembly now requests the same original-Java analysis as the
    # standalone lane. Java inputs, native assertions and compiler code stay fixed.
    'tests/owning_source_producer_ingress_contracts.rs',
    # Reviewed observer/bootstrap recipe only; compiled dependency exclusion remains mandatory.
    'tests/corpus/cli/CliPublicBoundaryOracle.java',
    'tests/corpus/cli/cli-boundary-fixture.json',
    'tests/corpus/cli/native-main.rs',
    # Ranking observer-only constructor Result/bootstrap adaptation, independently
    # checked by the 207-row oracle. Compiled producer inputs remain ineligible.
    'tests/corpus/statistics/ranking-acceptance/ranking_oracle.rs',
    'tests/corpus/statistics/ranking-acceptance/ranking_boundary.rs',
    'tests/corpus/statistics/ranking-acceptance/ranking_reentry.rs',
    # Reviewed RNG observers contain assertions/scripted abstract ports, never
    # production algorithm replacements. Reuse still requires exact old/new
    # hashes and excludes every actual compiled producer dependency below.
    'tests/corpus/rng/client-api-acceptance/ClientApiScalarOracle.java',
    'tests/corpus/rng/client-api-acceptance/client_api_scalar.rs',
    'tests/corpus/rng/client-api-acceptance/ClientApiStreamOracle.java',
    'tests/corpus/rng/client-api-acceptance/client_api_stream.rs',
    'tests/corpus/rng/client-api-acceptance/ClientApiProviderOracle.java',
    'tests/corpus/rng/client-api-acceptance/client_api_provider.rs',
})


def recipe_only_path(path, compiled_inputs):
    return path not in compiled_inputs and (
        path.startswith(('scripts/', 'docs/'))
        or path == 'HANDOVER.txt'
        or path in REVIEWED_STANDALONE_TEST_RECIPES)


def sha(path):
    digest = hashlib.sha256()
    with Path(path).open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(block)
    return digest.hexdigest()


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def files_below(root):
    """Exact regular-file census; source/resource symlinks need explicit policy."""
    result = {}
    for folder, dirs, files in os.walk(root, followlinks=False):
        for name in dirs + files:
            require(not (Path(folder) / name).is_symlink(), 'symlink input: ' + str(Path(folder) / name))
        for name in files:
            path = Path(folder) / name
            require(path.is_file(), 'nonregular input: ' + str(path))
            result[str(path.relative_to(root))] = sha(path)
    return result


def explicit_source_names(component):
    """An exact, separately named production slice; never a full-root filter.

    Slice recipes currently support zero-resource closures only. Resource-bearing
    closures must retain the existing whole-root recipe until explicitly modeled.
    """
    if 'source_files' not in component:
        return []
    names = component['source_files']
    require(isinstance(names, list) and names, 'Explicit source_files must be a nonempty list')
    require(not component.get('source_roots'), 'Do not mix source_files and source_roots')
    require(component.get('resource_files') == 0,
            'Explicit source_files requires an audited zero-resource closure')
    require(all(isinstance(name, str) for name in names), 'Source file paths must be strings')
    require(len(names) == len(set(names)), 'Duplicate explicit source file')
    for name in names:
        relative = Path(name)
        require(not relative.is_absolute() and '..' not in relative.parts
                and str(relative) == name and relative.suffix == '.java',
                'Explicit source must be a canonical relative Java path: ' + name)
    return sorted(names)


def explicit_source_paths(checkout, component):
    result = []
    for name in explicit_source_names(component):
        relative = Path(name)
        raw = checkout / relative
        require(not any(path.is_symlink() for path in [raw, *raw.parents]
                        if path != checkout and checkout in path.parents),
                'Explicit source symlink requires input policy: ' + name)
        require(raw.is_file(), 'Missing explicit source file: ' + name)
        result.append(raw)
    return result


def pinned_source_blobs(checkout, component):
    """Read an explicit slice directly from immutable Git objects."""
    names = explicit_source_names(component)
    require(names and not component.get('dependencies'), 'Git blob pins require a standalone explicit slice')
    expected = component.get('source_sha256', {})
    require(set(expected) == set(names), 'Git blob pin digest census differs from source list')
    commit = component['commit']
    require(re.fullmatch(r'[0-9a-f]{40}', commit), 'Git blob pin requires a full commit ID')
    git = ['git', '--no-replace-objects', '--literal-pathspecs', '-C', str(checkout)]
    require(subprocess.check_output([*git, 'cat-file', '-t', commit]) == b'commit\n',
            'Git blob pin is not a commit')
    for name in names:
        entry = subprocess.check_output([*git, 'ls-tree', '-z', commit, '--', name])
        header, _, tree_name = entry.partition(b'\t')
        require(tree_name == os.fsencode(name) + b'\0'
                and header.startswith((b'100644 blob ', b'100755 blob ')),
                'Expected a regular pinned Git source: ' + name)
        contents = subprocess.check_output([*git, 'cat-file', 'blob', commit + ':' + name])
        require(hashlib.sha256(contents).hexdigest() == expected[name],
                'Explicit production source differs from pinned SHA-256: ' + name)
        yield name, contents


def deployment_source_audit(metadata, caller, generated):
    """Targeted normal-dependency audit, not a ban on Java oracle/resource text."""
    packages = {p['id']: p for p in metadata['packages']}
    nodes = {p['id']: p for p in metadata['resolve']['nodes']}
    pending, selected = [metadata['resolve']['root']], set()
    while pending:
        package = pending.pop()
        if package in selected:
            continue
        selected.add(package)
        pending.extend(dep['pkg'] for dep in nodes[package]['deps']
                       if any(kind['kind'] is None for kind in dep['dep_kinds']))
    known_names = {'jni', 'jni-sys', 'j4rs', 'java-locator', 'java2rust-jvm',
                   'java2rust_jvm', 'jvm-rs', 'rjni', 'robusta_jni'}
    patterns = {
        'jvm_backend': r'\bjava2rust_jvm\s*::',
        'jni_api': r'\b(?:jni|jni_sys|j4rs|java_locator)\s*::|\bJNI_(?:CreateJavaVM|GetCreatedJavaVMs|GetDefaultJavaVMInitArgs)\b',
        'libjvm': r'libjvm(?:\.so|\.dylib|\b)',
        'java_process': r'\bCommand\s*::\s*new\s*\(\s*"(?:java|[^"\n]*/java(?:\.exe)?)"',
    }
    review = r'\bCommand\s*::\s*new\s*\(|\blibloading\s*::|\b(?:dlopen|dlsym|LoadLibraryA|LoadLibraryW)\s*\('
    sources, manifests, findings = {Path(caller)}, {}, []
    for key in sorted(selected):
        package = packages[key]
        manifest = Path(package['manifest_path'])
        manifests[str(manifest)] = sha(manifest)
        if package.get('links') is not None:
            findings.append(dict(kind='unresolved_native_linkage_requires_review', package=package['name'], links=package['links']))
        if package['name'] in known_names:
            findings.append(dict(kind='known_jvm_or_jni_dependency', package=package['name']))
        for target in package['targets']:
            if not set(target['kind']) & {'custom-build', 'test', 'example', 'bench'}:
                sources.add(Path(target['src_path']))
        source_root = manifest.parent / 'src'
        if source_root.is_dir():
            sources.update(source_root.rglob('*.rs'))
    # Include the exported generated modules/runtime sources, not Java inputs,
    # build.rs oracle generators, tests, examples, resources or license prose.
    sources.update((Path(generated) / 'src').rglob('*.rs'))
    source_rows = {}
    for path in sorted(sources | {Path(path) for path in manifests}):
        source_rows[str(path)] = sha(path)
        for number, line in enumerate(path.read_text(errors='replace').splitlines(), 1):
            hits = [name for name, pattern in patterns.items() if re.search(pattern, line)]
            if not hits and re.search(review, line):
                hits = ['unresolved_process_or_dynamic_loading_requires_review']
            findings.extend(dict(kind=kind, path=str(path), line=number) for kind in hits)
    return dict(selected_normal_dependencies=sorted(selected), manifest_sha256=manifests,
                source_sha256=source_rows, findings=findings,
                assurance='Targeted authored entry/deployment source and dependency audit; unknown process/dynamic loading requires review. Empty PATH alone is not proof.')


class DiagnosticFailure(RuntimeError):
    pass


def observe_diagnostic_output_markers(translation_root, retain):
    """Retain the original marker evidence before the runner saves/guards it.

    Presence is authoritative for ineligibility; JSON contents are not parsed.
    Keep the returned rows even if a later filesystem observation loses a file.
    """
    rows = []
    for marker in sorted(Path(translation_root).rglob('diagnostic-output-selection.json')):
        retain(marker)
        rows.append(dict(path=str(marker), sha256=sha(marker)))
    return rows


def require_complete_output_scope(translation_root, summary, observed_markers=()):
    """Reject partial output; returning does not establish any acceptance gate.

    Historical observations cannot be erased by removing markers before this
    check. A newly appearing marker or the actual summary flag also refuses.
    """
    if (observed_markers or summary.get('diagnostic_output_only') == 'true'
            or any(Path(translation_root).rglob('diagnostic-output-selection.json'))):
        raise DiagnosticFailure('Diagnostic-only output is ineligible for full Native acceptance')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('corpus')
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--jobs', type=int, default=2)
    parser.add_argument('--extra-source', type=Path, action='append', default=[])
    parser.add_argument('--facts', type=Path, action='append', default=[])
    parser.add_argument('--jdk-home', type=Path, required=True)
    parser.add_argument('--producer-checkpoint', type=Path, required=True,
                        help='Published normal ROLES/SOURCE-ROWS/DEP-INFO-PROOF and source directory')
    parser.add_argument('--diagnostic-allow-failed-component', action='store_true',
                        help='Compile diagnostic only: allow a terminal failed component cohort with authenticated successful normal build')
    parser.add_argument('--producer-build-log', type=Path,
                        help='Normal Cargo JSON epoch; defaults to checkpoint/build.stdout')
    parser.add_argument('--approved-recipe-delta', type=Path,
                        help='Exact reviewed {path:{producer:SHA|null,current:SHA|null}}; scripts/docs only')
    parser.add_argument('--original-main', help='Original Java binary main name, paired with --native-main')
    parser.add_argument('--native-main', type=Path, help='Exact authored thin Rust main; copied unchanged')
    parser.add_argument('--runtime-fixture', type=Path,
                        help='Version1 input-file manifest; paired mains only; caller must consume final --java2rust-runtime-fixture-root=ABS and explicitly install java.io.tmpdir before SOURCE entry')
    parser.add_argument('--main-arg', action='append', default=[])
    parser.add_argument('--expected-row', action='append', default=[],
                        help='Optional exact stdout row-name sequence (prefix before =), nonempty parity required')
    parser.add_argument('--repeat-original', action='store_true',
                        help='Require two identical Java oracle runs and empty stderr on all launches')
    parser.add_argument('--timeout-sec', type=int, default=2400)
    parser.add_argument('--profile-lowering', action='store_true',
                        help='Enable producer lowering timings and retain their diagnostic log')
    parser.add_argument('--growth-reserve-mib', type=int, default=1100,
                        help='Additional free space beyond mandatory 2GiB on the output filesystem')
    args = parser.parse_args()
    if bool(args.original_main) != bool(args.native_main):
        parser.error('--original-main and --native-main must be supplied together')
    if args.runtime_fixture and not args.original_main:
        parser.error('--runtime-fixture requires paired mains; unavailable for compile-only')
    if any(arg.startswith('--java2rust-runtime-fixture-root=') for arg in args.main_arg):
        parser.error('Runtime fixture root argument is reserved for the runner')
    if args.diagnostic_allow_failed_component and args.original_main:
        parser.error('--diagnostic-allow-failed-component is forbidden with paired mains')
    if args.jobs < 1 or args.timeout_sec < 1 or args.growth_reserve_mib < 0:
        parser.error('jobs/timeout must be positive; growth reserve must be nonnegative')
    if (args.main_arg or args.expected_row or args.repeat_original) and not args.original_main:
        parser.error('--main-arg/--expected-row/--repeat-original require the paired main options')
    registry = REPO / 'scripts/corpus-sweep-candidates.json'
    entries = json.loads(registry.read_text())
    row = next((r for r in entries['first_sweep'] + entries['later_gathered'] if r['id'] == args.corpus), None)
    require(row is not None and 'closure_files' in row, 'Unknown/unaudited corpus closure')
    java_release = row.get('java_release')
    if java_release is not None:
        require(type(java_release) is int and java_release > 0, 'Invalid Java release')
        require(not row.get('dependencies'), 'Explicit Java release profile requires a standalone closure')
    out = args.out.resolve()
    require(not out.exists(), 'Evidence output must be fresh')
    checkpoint = args.producer_checkpoint.resolve()
    source = checkpoint / 'source'
    roles = json.loads((checkpoint / 'ROLES.json').read_text())
    require(set(roles) == {'cli', 'regular-rlib'}, 'Need exact normal CLI + regular rlib roles')
    old_rows = json.loads((checkpoint / 'SOURCE-ROWS.json').read_text())
    proof = json.loads((checkpoint / 'DEP-INFO-PROOF.json').read_text())
    component_result = json.loads((checkpoint / 'RESULT.json').read_text())
    producer_view = producer_source_view(checkpoint, component_result, roles, proof)
    source = Path(producer_view['source'])
    old_rows = producer_view['rows']
    build_log = (args.producer_build_log or Path(producer_view['build_log'])).resolve()
    component_status = component_result.get('status', '')
    require(component_result.get('final_guards_equal') is True
            and component_result.get('all_started_children_reaped') is True,
            'Producer component checkpoint requires terminal guards and complete process reaping')
    component_pass = component_status.startswith('PASS_')
    require(component_pass or (args.diagnostic_allow_failed_component and component_status.startswith('FAIL')),
            'Component PASS required, except explicitly requested failed-component compile diagnostics')
    live_paths = source_paths(REPO)
    live_rows = relative_rows(REPO, live_paths)
    # A reviewed script/doc delta must never waive an actual include_str! or
    # other normal-producer dependency. Replay every frozen source dependency
    # against the live Root path independently of recipe delta classification.
    compiled_live_rows = {}
    for entry in proof['roles'].values():
        for raw, digest in entry['dependencies'].items():
            dependency = Path(raw)
            if dependency.is_relative_to(source):
                relative = dependency.relative_to(source)
                require(sha(REPO / relative) == digest, 'Live compiled producer input differs: ' + str(relative))
                compiled_live_rows[str(relative)] = digest
    require(bool(compiled_live_rows), 'Normal proof has no compiled source inputs')
    delta = {p: {'producer': old_rows.get(p), 'current': live_rows.get(p)}
             for p in sorted(old_rows.keys() | live_rows.keys()) if old_rows.get(p) != live_rows.get(p)}
    if delta:
        require(args.approved_recipe_delta is not None, 'Producer/live source delta needs explicit reviewed recipe receipt')
        require(json.loads(args.approved_recipe_delta.read_text()) == delta, 'Reviewed recipe delta differs')
        require(all(recipe_only_path(p, compiled_live_rows) for p in delta),
                'Recipe reuse cannot waive compiled inputs, compiler/runtime/Cargo/fixtures or unreviewed test changes')
    for role in roles.values():
        profile = role['cargo_artifact']['profile']
        require(profile.get('test') is False and profile.get('opt_level') == '1'
                and profile.get('debuginfo') == 0, 'Producer must be authenticated normal opt1/debug0')
    jdk = args.jdk_home.resolve()
    javac, java = jdk / 'bin/javac', jdk / 'bin/java'
    cargo = Path(os.environ.get('CARGO') or shutil.which('cargo') or '').resolve()
    rustc = Path(os.environ.get('RUSTC') or shutil.which('rustc') or '').resolve()
    require(cargo.is_file() and rustc.is_file(), 'Explicit usable Cargo/rustc required')
    require(cargo.name != 'rustup' and rustc.name != 'rustup', 'Use resolved real toolchain binaries, not rustup proxies')
    producer_tools = component_result.get('tools', {})
    for executable in [cargo, rustc]:
        expected = {digest for path, digest in producer_tools.items() if Path(path).name == executable.name}
        require(len(expected) == 1 and sha(executable) in expected,
                'Selected native build tool differs from authenticated producer toolchain: ' + str(executable))
    release = dict(line.split('=', 1) for line in (jdk / 'release').read_text().splitlines() if '=' in line)
    java_major = release.get('JAVA_VERSION', '').strip('"').split('.')[0]
    allowed_java = {'19'}
    if java_release == 17 and row.get('source_pin') == 'git-blobs':
        allowed_java.add('17')
    require(java_major in allowed_java,
            'This native/original compatibility profile requires an explicit pinned JDK '
            + ' or '.join(sorted(allowed_java)))
    guarded = {}
    def retain(path):
        path = Path(path).resolve()
        guarded[str(path)] = sha(path)
        return path
    for path in [Path(__file__), registry, REPO / 'scripts/checkpoint_process.py',
                 REPO / 'scripts/checkpoint_support.py', REPO / 'scripts/jvm_component_dep_info.py',
                 REPO / 'scripts/source_declaration_census.py', REPO / 'scripts/SourceDeclarationCensus.java',
                 REPO / 'scripts/runtime_fixture.py',
                 checkpoint / 'RESULT.json', checkpoint / 'ROLES.json', checkpoint / 'SOURCE-ROWS.json',
                 checkpoint / 'DEP-INFO-PROOF.json', build_log, javac, java,
                 jdk / 'lib/modules', jdk / 'lib/libjava.so', jdk / 'lib/server/libjvm.so',
                 jdk / 'release', cargo, rustc]:
        retain(path)
    if args.approved_recipe_delta:
        retain(args.approved_recipe_delta)
    result = dict(schema=2, status='PREPARING', corpus=row, whole_cli_accepted=False,
                  backend='Native', producer_roles=roles, producer_source=str(source),
                  producer_source_view=producer_view,
                  producer_live_recipe_delta=delta, compiled_live_source_rows=compiled_live_rows,
                  component_checkpoint=dict(status=component_status, pass_required_for_execution=True,
                      diagnostic_failed_component_explicitly_allowed=args.diagnostic_allow_failed_component),
                  commands=[], sources={}, resources={}, extensions={},
                  facts=[], native_translation_accepted=False,
                  scope='Full production closure plus unchanged caller sources; selected main parity only',
                  unsupported_policy='Missing known-class native code is implementation work; incomplete catalogue does not prove class absence. Later arbitrary untranslated Java requires executable inputs outside this finite deployment.')
    snapshots = {}
    pin_commands = []
    blob_pins = []
    def guard():
        require(source_paths(REPO) == live_paths and relative_rows(REPO, live_paths) == live_rows, 'Live Root source drift')
        guard_producer_source_view(producer_view)
        require(relative_rows(REPO, compiled_live_rows) == compiled_live_rows, 'Live compiled producer input drift')
        require(recreate_proof(proof, roles, build_log, source, proof['waived_roots']), 'Normal producer dependency proof differs')
        for role in roles.values():
            require(sha(Path(role['path'])) == role['sha256'], 'Producer role drift')
        for path, digest in guarded.items():
            require(Path(path).is_file() and sha(Path(path)) == digest, 'Input/tool/recipe drift: ' + path)
        for root, expected in snapshots.items():
            require(files_below(Path(root)) == expected, 'Artifact census/content drift: ' + root)
        for checkout, commit in pin_commands:
            require(subprocess.check_output(['git', '-C', str(checkout), 'rev-parse', 'HEAD'], text=True).strip() == commit, 'Pin commit drift')
            require(not subprocess.check_output(['git', '-C', str(checkout), 'status', '--porcelain']), 'Pin checkout dirty')
        for checkout, component in blob_pins:
            for _ in pinned_source_blobs(checkout, component):
                pass
    env = {k: v for k, v in os.environ.items() if not k.startswith(('JAVA2RUST_', 'NEW_JAVA2RUST_', 'CARGO_', 'RUST'))
           and k not in ('JAVA_TOOL_OPTIONS', 'JDK_JAVA_OPTIONS', 'JDK_JAVAC_OPTIONS', '_JAVA_OPTIONS', 'CLASSPATH', 'LD_PRELOAD', 'LD_AUDIT')}
    # Immutable offline Cargo inputs are caller-selected and remain distinct
    # from the new output target. No Root target or source is overwritten.
    if 'CARGO_HOME' in os.environ:
        env['CARGO_HOME'] = os.environ['CARGO_HOME']
    env.update(PATH=os.pathsep.join([str(jdk / 'bin'), str(cargo.parent), '/usr/bin', '/bin']),
               CARGO=str(cargo), RUSTC=str(rustc), RUST_MIN_STACK='8388608',
               JAVA_HOME=str(jdk), JAVA2RUST_ORIGINAL_ANALYSIS_JDK=str(jdk),
               JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK=str(jdk), PYTHONDONTWRITEBYTECODE='1',
               CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0', CARGO_BUILD_JOBS=str(args.jobs),
               CARGO_PROFILE_DEV_OPT_LEVEL='0', CARGO_PROFILE_DEV_DEBUG='0',
               CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='true', CARGO_PROFILE_DEV_OVERFLOW_CHECKS='true',
               CARGO_TARGET_DIR=str(out / 'target'), TMPDIR=str(out / 'tmp'),
               NEW_JAVA2RUST_BIN=roles['cli']['path'], NEW_JAVA2RUST_BUILD_PROFILE='authenticated-normal-Native',
               BATCH_TRANSLATE='1', JOBS=str(args.jobs), LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC')
    if args.profile_lowering:
        env['NEW_JAVA2RUST_PROFILE_LOWERING'] = '1'
    out.mkdir(parents=True, exist_ok=False)
    (out / 'staged').mkdir()
    (out / 'tmp').mkdir()
    result['environment'] = env
    def save():
        atomic_json(out / 'RESULT.json', result)
    def stage_run(label, command, cwd, stage_env=None, heavy=False, allow_failure=False):
        if heavy:
            floor = 2 * 1024 ** 3
            require(shutil.disk_usage(REPO).free >= floor, 'Root below mandatory 2GiB build reserve')
            require(shutil.disk_usage(out).free >= floor + args.growth_reserve_mib * 1024 ** 2,
                    'Output filesystem lacks 2GiB reserve plus predicted build growth')
        guard()
        outcome = run_child(command, cwd, stage_env or env, out / (label + '.stdout'),
                            out / (label + '.stderr'), args.timeout_sec)
        entry = dict(label=label, command=list(map(str, command)), cwd=str(cwd),
                     environment=stage_env or env, outcome=outcome)
        result['commands'].append(entry)
        save()
        guard()
        entry['guards_equal'] = True
        if not allow_failure:
            require(lifecycle_ok(outcome), label + ' failed; inspect preserved logs')
        return out / (label + '.stdout'), out / (label + '.stderr')
    fixture = None
    save()
    try:
        java_sources, resource_classpath = [], []
        for component in [row, *row.get('dependencies', [])]:
            checkout = (REPO / component['checkout']).resolve()
            if component.get('source_pin') == 'git-blobs':
                require(component is row, 'Git blob pins require a standalone explicit slice')
                for name, contents in pinned_source_blobs(checkout, component):
                    target = out / 'staged' / name
                    target.parent.mkdir(parents=True, exist_ok=True)
                    with target.open('xb') as stream:
                        stream.write(contents)
                    retain(target)
                    result['sources'][name] = dict(path=str(target), sha256=guarded[str(target)],
                                                   git_checkout=str(checkout), git_commit=component['commit'])
                    java_sources.append(str(target))
                blob_pins.append((checkout, component))
                continue
            commit = subprocess.check_output(['git', '-C', str(checkout), 'rev-parse', 'HEAD'], text=True).strip()
            require(commit == component['commit'], 'Pin commit mismatch')
            require(not subprocess.check_output(['git', '-C', str(checkout), 'status', '--porcelain']), 'Pin dirty')
            pin_commands.append((checkout, commit))
            prefix = Path() if component is row else Path('dependencies') / component['id']
            for raw in explicit_source_paths(checkout, component):
                # Unlike a filter over a larger root, every selected file is
                # named in the guarded recipe and checked against its Git blob.
                original_relative = raw.relative_to(checkout)
                require(raw.read_bytes() == subprocess.check_output(
                    ['git', '-C', str(checkout), 'show', commit + ':' + str(original_relative)]),
                    'Explicit production source differs from pinned Git blob: ' + str(original_relative))
                relative = prefix / original_relative
                target = out / 'staged' / relative
                require(not target.exists(), 'Staged source path collision: ' + str(relative))
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(raw, target)
                retain(raw); retain(target)
                result['sources'][str(relative)] = dict(path=str(raw), sha256=sha(raw))
                java_sources.append(str(target))
            for source_root in component.get('source_roots', []):
                snapshots[str(checkout / source_root)] = files_below(checkout / source_root)
                for raw in sorted((checkout / source_root).rglob('*')):
                    if not raw.is_file():
                        continue
                    require(not raw.is_symlink(), 'Source symlink requires explicit input policy')
                    relative = prefix / raw.relative_to(checkout)
                    target = out / 'staged' / relative
                    require(not target.exists(), 'Staged source path collision: ' + str(relative))
                    target.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(raw, target)
                    retain(raw); retain(target)
                    if raw.suffix == '.java':
                        result['sources'][str(relative)] = dict(path=str(raw), sha256=sha(raw))
                        java_sources.append(str(target))
                resource_root = checkout / source_root.replace('/java', '/resources')
                if resource_root.is_dir():
                    snapshots[str(resource_root)] = files_below(resource_root)
                    destination = out / 'resources' / prefix / resource_root.relative_to(checkout)
                    resource_classpath.append(str(destination))
                    for raw in sorted(resource_root.rglob('*')):
                        if raw.is_file():
                            require(not raw.is_symlink(), 'Resource symlink requires explicit input policy')
                            relative = prefix / raw.relative_to(checkout)
                            target = out / 'resources' / relative
                            require(not target.exists(), 'Resource path collision: ' + str(relative))
                            target.parent.mkdir(parents=True, exist_ok=True)
                            shutil.copy2(raw, target)
                            retain(raw); retain(target)
                            result['resources'][str(relative)] = dict(path=str(raw), sha256=sha(raw))
        require(len(result['sources']) == row['closure_files'], 'Complete original production closure changed')
        if 'resource_files' in row:
            require(len(result['resources']) == row['resource_files'], 'Resource census changed')
        for raw in args.extra_source:
            raw = retain(raw)
            require(raw.suffix == '.java', 'Extra source is not Java')
            target = out / 'staged/acceptance' / raw.name
            require(not target.exists(), 'Acceptance source name collision')
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(raw, target); retain(target)
            result['extensions'][str(target.relative_to(out / 'staged'))] = dict(path=str(raw), sha256=sha(raw))
            java_sources.append(str(target))
        fact_arguments = []
        for index, raw in enumerate(args.facts):
            raw = retain(raw)
            target = out / 'facts' / (str(index) + '-' + raw.name)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(raw, target); retain(target)
            result['facts'].append(dict(path=str(raw), staged=str(target), sha256=sha(raw)))
            fact_arguments.extend(['--facts', str(target)])
        manifest = retain(REPO / 'runtime/java-math/manifests/big-integer.facts')
        snapshots[str(out / 'staged')] = files_below(out / 'staged')
        if (out / 'resources').exists():
            snapshots[str(out / 'resources')] = files_below(out / 'resources')
        if args.runtime_fixture:
            retained_manifest = retain(args.runtime_fixture)
            archived_manifest = out / 'inputs/runtime-fixture.json'
            archived_manifest.parent.mkdir(parents=True, exist_ok=True)
            archived_manifest.write_bytes(retained_manifest.read_bytes())
            retain(archived_manifest)
            require(sha(archived_manifest) == guarded[str(retained_manifest)], 'Runtime fixture manifest changed during archive')
            specification = load_manifest(archived_manifest)
            result['runtime_fixture'] = dict(manifest_path=str(retained_manifest), archived_manifest_path=str(archived_manifest),
                manifest_sha256=specification['manifest_sha256'],
                native_contract='Final --java2rust-runtime-fixture-root=ABS argument must be consumed by authored caller and explicitly installed as java.io.tmpdir before SOURCE entry; environment is not automatic installation')
        if args.native_main:
            # Provenance for the authored launcher's explicit selected catalogue.
            # Archive exact bytes; do not parse/emulate Java Security here.
            security_source = retain(jdk / 'conf/security/java.security')
            security_snapshot = out / 'inputs/jdk-java.security'
            security_snapshot.parent.mkdir(parents=True, exist_ok=True)
            security_snapshot.write_bytes(security_source.read_bytes())
            retain(security_snapshot)
            require(sha(security_snapshot) == guarded[str(security_source)],
                    'JDK security configuration changed during archive')
            result['jdk_security_configuration'] = dict(
                selected_path=str(jdk / 'conf/security/java.security'),
                resolved_path=str(security_source), archived_path=str(security_snapshot),
                sha256=guarded[str(security_source)],
                use='Exact input provenance for authored native startup catalogue; no automatic Security parsing/emulation')
            retain(args.native_main)
        save(); guard(); result['initial_guards_equal'] = True
        authority_flags = []
        census_flags = []
        if java_release is not None:
            empty = out / 'empty-java-path'
            empty.mkdir()
            snapshots[str(empty)] = {}
            authority_flags = ['--release', str(java_release), '-proc:none', '-implicit:none',
                               '-classpath', str(empty), '-sourcepath', str(empty)]
            census_flags = [str(java_release), str(empty)]
        stage_run('javac', [str(javac), *authority_flags, '-encoding', row.get('source_encoding', 'UTF-8'),
                           '-d', str(out / 'java-classes'), *java_sources], out)
        snapshots[str(out / 'java-classes')] = files_below(out / 'java-classes')
        # This independent metadata helper never generates or executes scanned
        # production classes. Capture original declarations before javac inserts
        # implicit members, and retain those derived members separately.
        helper_classes = out / 'declaration-census-helper'
        stage_run('declaration-census-build', [str(javac), '-encoding', 'UTF-8', '-proc:none',
                  '-d', str(helper_classes), str(REPO / 'scripts/SourceDeclarationCensus.java')], out)
        snapshots[str(helper_classes)] = files_below(helper_classes)
        census_path = out / 'original-declarations.json'
        stage_run('declaration-census', [str(java), '-cp', str(helper_classes),
                  'SourceDeclarationCensus', str(out / 'staged'), str(census_path),
                  row.get('source_encoding', 'UTF-8'), *census_flags], out)
        retain(census_path)
        expected_inputs = {path: value['sha256'] for path, value
                           in {**result['sources'], **result['extensions']}.items()}
        result['original_declarations'] = dict(path=str(census_path), sha256=sha(census_path),
            **validate_census(json.loads(census_path.read_text()), out / 'staged', expected_inputs,
                              set(result['sources']), row.get('source_encoding', 'UTF-8')))
        save()
        command = ['bash', str(REPO / 'scripts/translate-focused-package.sh'), '--primary',
                   str(out / 'staged'), '--out', str(out / 'translation'), '--jobs', str(args.jobs),
                   '--skip-resolver-bench', '--offline-cargo', '--external-pack-manifest', str(manifest), *fact_arguments]
        if 'source_encoding' in row:
            command += ['--source-encoding', row['source_encoding']]
        stage_run('translation', command, REPO, heavy=True, allow_failure=True)
        if args.profile_lowering:
            profile_log = out / 'translation/translation-logs/batch.stderr'
            result['lowering_profile'] = dict(enabled=True, path=str(profile_log),
                                             log_present=profile_log.is_file())
            if profile_log.is_file():
                retain(profile_log)
                result['lowering_profile']['sha256'] = sha(profile_log)
            save()
        translation_outcome = result['commands'][-1]['outcome']
        # Preserve every available diagnostic artifact before classifying a
        # nonzero/timeout/compile failure. A failed pipeline is never executed.
        summary_path = out / 'translation/summary.tsv'
        summary = {}
        if summary_path.is_file():
            retain(summary_path)
            summary = dict(line.split('\t', 1) for line in summary_path.read_text().splitlines() if '\t' in line)
        result['pipeline_summary'] = summary
        summary_producer_matches = bool(summary
            and summary.get('translation_producer_sha256') == roles['cli']['sha256']
            and summary.get('translation_producer_binary')
            and Path(summary['translation_producer_binary']).resolve() == Path(roles['cli']['path']).resolve())
        result['pipeline_summary_producer_matches_roles_cli'] = summary_producer_matches
        status_path = out / 'translation/status.tsv'
        status_census_valid = False
        if status_path.is_file():
            retain(status_path)
            status_lines = status_path.read_text().splitlines()
            status_census_valid = bool(status_lines and status_lines[0].startswith('source\t')
                and {line.split('\t', 1)[0] for line in status_lines[1:]} == set(java_sources)
                and len(status_lines) - 1 == len(java_sources))
        result['pipeline_status_census_valid'] = status_census_valid
        generated = out / 'translation/generated-crate'
        if generated.is_dir():
            snapshots[str(generated)] = files_below(generated)
            result['generated_evidence'] = dict(path=str(generated), files=snapshots[str(generated)])
        result['diagnostic_output_markers'] = observe_diagnostic_output_markers(
            out / 'translation', retain)
        save(); guard()
        require_complete_output_scope(out / 'translation', summary, result['diagnostic_output_markers'])
        if not lifecycle_ok(translation_outcome):
            raise DiagnosticFailure('Translation pipeline failed; summary/status/generated evidence preserved')
        if not summary or not summary_producer_matches or not status_census_valid or summary.get('cargo_check') != 'ok':
            raise DiagnosticFailure('Pipeline exit zero lacks complete successful Cargo/census evidence')
        require(generated.is_dir(), 'Missing generated crate after successful pipeline')
        require(not any('java2rust_jvm::' in p.read_text(errors='replace') for p in generated.rglob('*.rs')),
                'JVM execution backend is not Native acceptance')
        require('java2rust-jvm' not in (generated / 'Cargo.toml').read_text(), 'JVM runtime dependency forbidden')
        if not args.original_main:
            result['status'] = ('COMPLETE_NATIVE_FULL_CLOSURE_COMPILE_DIAGNOSTIC_NOT_EXECUTION_ACCEPTANCE'
                if component_pass else 'COMPLETE_DIAGNOSTIC_WITH_FAILED_COMPONENT_NOT_ACCEPTANCE')
        else:
            # A successful Cargo check alone permits silent placeholder bodies.
            # Preserve all counters, and refuse parity acceptance if any such
            # implementation gap remains in the generated complete packet.
            for metric in ['unsupported_statements', 'unsupported_members', 'unsupported_expressions', 'unmodelled_types',
                           'unmodelled_call_sites', 'noop_facade_methods', 'noop_facade_call_sites',
                           'unmodelled_upcast_conversions', 'stubbed_constants']:
                require(metric in summary, 'Missing pipeline correctness counter: ' + metric)
                require(int(summary[metric]) == 0, 'Unresolved generated implementation scope: ' + metric)
            probe = out / 'native-caller'
            (probe / 'src').mkdir(parents=True)
            (probe / 'Cargo.toml').write_text('[package]\nname="commons-native-parity-main"\nversion="0.0.0"\nedition="2024"\n[dependencies]\ntranslated={package="new-java2rust-focused-output",path=' + json.dumps(str(generated)) + '}\n')
            shutil.copy2(args.native_main, probe / 'src/main.rs')
            retain(probe / 'Cargo.toml'); retain(probe / 'src/main.rs')
            stage_run('native-lock', [str(cargo), 'generate-lockfile', '--offline', '--manifest-path', str(probe / 'Cargo.toml')], probe)
            retain(probe / 'Cargo.lock')
            host_stdout, _ = stage_run('rustc-host', [str(rustc), '-vV'], probe)
            hosts = [line.split(': ', 1)[1] for line in host_stdout.read_text().splitlines() if line.startswith('host: ')]
            require(len(hosts) == 1, 'Missing/ambiguous native rustc host triple')
            metadata_stdout, _ = stage_run('native-dependencies', [str(cargo), 'metadata', '--offline', '--locked',
                '--format-version', '1', '--filter-platform', hosts[0], '--manifest-path', str(probe / 'Cargo.toml')], probe)
            metadata = json.loads(metadata_stdout.read_text())
            audit = deployment_source_audit(metadata, probe / 'src/main.rs', generated)
            result['native_dependency_graph'] = dict(path=str(metadata_stdout), sha256=sha(metadata_stdout))
            result['native_source_audit'] = audit
            for path in [*audit['manifest_sha256'], *audit['source_sha256']]:
                retain(path)
            save()
            if audit['findings']:
                raise DiagnosticFailure('Deployment JVM/JNI/Java-launch markers or unresolved dynamic behavior require review before execution')
            stage_run('native-build', [str(cargo), 'build', '--offline', '--locked', '--manifest-path', str(probe / 'Cargo.toml')], probe, heavy=True)
            binary = retain(out / 'target/debug/commons-native-parity-main')
            result['native_executable'] = dict(path=str(binary), sha256=sha(binary))
            readelf = retain('/usr/bin/readelf')
            linkage_stdout, _ = stage_run('native-linkage', [str(readelf), '-d', str(binary)], probe)
            needed = re.findall(r'\(NEEDED\).*?\[([^]]+)\]', linkage_stdout.read_text())
            result['native_linkage'] = dict(path=str(linkage_stdout), sha256=sha(linkage_stdout), needed=needed)
            require(not any(re.search(r'^lib(?:jvm|java|jni)(?:[.\-_]|$)', name.lower()) for name in needed),
                    'Native binary links a known JVM/JNI runtime library')
            result['native_assurance'] = dict(source_audit_clear=True, actual_normal_dependency_graph_recorded=True,
                readelf_needed_recorded=True, known_jvm_jni_linkage_absent=True,
                authored_main_sha256=sha(probe / 'src/main.rs'),
                caller_review='Supplied thin bootstrap/Source-entry caller must be manually reviewed; runner authenticates bytes, not algorithmic thinness',
                empty_path_is_not_native_proof=True)
            original_command = [str(java), '-Xss8m', '-cp',
                os.pathsep.join([str(out / 'java-classes'), *resource_classpath]), args.original_main, *args.main_arg]
            native_command = [str(binary), *args.main_arg]
            if args.runtime_fixture:
                fixture = RuntimeFixture(out / 'runtime-fixture', specification)
                result['runtime_fixture']['root'] = str(fixture.root)
                result['runtime_fixture']['events'] = fixture.events
                original_command, native_command = launch_commands(original_command, native_command, fixture.root)
            def run_main(label, command, launch_env=None):
                def is_reaped():
                    launches = [entry for entry in result['commands'] if entry['label'] == label]
                    return bool(launches) and all(entry['outcome']['direct_child_reaped']
                        and all(row.get('terminal_reaped') is True for row in entry['outcome']['cleanup']) for entry in launches)
                observation_errors = result.setdefault('runtime_fixture_observation_errors', {}) if fixture else {}
                return run_observed_launch(fixture, label,
                    lambda: stage_run(label, command, out, launch_env), is_reaped, save, observation_errors)
            original_stdout, original_stderr = run_main('original-main', original_command)
            if args.repeat_original:
                replay_stdout, replay_stderr = run_main('original-replay', original_command)
                require(original_stdout.read_bytes() == replay_stdout.read_bytes(),
                        'Repeated Java oracle stdout bytes differ')
                require(not original_stderr.read_bytes() and not replay_stderr.read_bytes(),
                        'Java oracle wrote to stderr')
            native_env = dict(env, PATH='', JAVA_HOME='/__native_no_jvm__')
            for key in list(native_env):
                if key.startswith(('JAVA2RUST_', 'NEW_JAVA2RUST_', 'CARGO_', 'JAVA_TOOL_', 'JDK_')) or key in ('CARGO', 'RUSTC'):
                    del native_env[key]
            native_stdout, native_stderr = run_main('native-main', native_command, native_env)
            original_bytes = original_stdout.read_bytes()
            require(bool(original_bytes.strip()), 'Empty oracle output is not parity')
            require(original_bytes == native_stdout.read_bytes(), 'Original/native stdout bytes differ')
            require(original_stderr.read_bytes() == native_stderr.read_bytes(), 'Original/native stderr bytes differ')
            names = [line.partition('=')[0] for line in original_bytes.decode('utf-8').splitlines()]
            if args.expected_row:
                require(names == args.expected_row, 'Original/native row sequence differs from requested contract')
            result['parity'] = dict(stdout_sha256=sha(original_stdout), stderr_sha256=sha(original_stderr),
                                    rows=names, count=len(names), both_successful=True, byte_equal=True)
            if args.repeat_original:
                result['parity']['repeated_original_stdout_sha256'] = sha(replay_stdout)
            result['native_translation_accepted'] = True
            result['status'] = 'PASS_NATIVE_FULL_CLOSURE_SELECTED_MAIN_PARITY_NOT_WHOLE_API'
    except DiagnosticFailure as error:
        result.update(status='FAIL_DIAGNOSTIC_NOT_ACCEPTANCE', error=repr(error), native_translation_accepted=False)
    except BaseException as error:
        result.update(status='FAIL_PRESERVED', error=repr(error), native_translation_accepted=False)
    finally:
        try:
            guard(); result['final_guards_equal'] = True
        except BaseException as error:
            result.update(status='FAIL_PRESERVED', native_translation_accepted=False,
                          final_guards_equal=False, final_guard_error=repr(error))
        result['all_started_children_reaped'] = all(c['outcome']['direct_child_reaped']
            and all(r.get('terminal_reaped') is True for r in c['outcome']['cleanup']) for c in result['commands'])
        if fixture:
            try:
                fixture.cleanup(result['all_started_children_reaped'])
                result['runtime_fixture']['cleaned_after_reaping'] = True
            except BaseException as error:
                result.update(status='FAIL_PRESERVED', native_translation_accepted=False,
                              runtime_fixture_cleanup_error=repr(error))
        result['guarded_inputs_sha256'] = guarded
        save()
    print(f'{args.corpus}: {result["status"]}; artifacts: {out}', flush=True)
    return 0 if result['status'].startswith(('PASS_', 'COMPLETE_')) else 1


if __name__ == '__main__':
    raise SystemExit(main())
