#!/usr/bin/env python3
"""Three-source native Codec cause-text contract diagnostic; NOT Hex admission.

Uses one authenticated PASS component, a validated pinned Hex baseline receipt,
and the committed unchanged thin Java observer. Production Java is read only
from the baseline's exact source rows and is never stored in this repository.
No focused/emit flags: exact three-file packet is the entire Primary universe.
No emitted production Rust is edited. Java runs only as a separate oracle.
"""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
sys.dont_write_bytecode = True

PIN = '965109705c5236b05011e1c45f47d991abfa521e'
OBSERVER = Path(__file__).resolve().parent / 'corpus-observers/KnownCauseProbe.java'
SOURCES = {
    'acceptance/KnownCauseProbe.java': 'a7e62472765d36384918290efbbf69f433877807e396fc9af7ab39f230686013',
    'src/main/java/org/apache/commons/codec/EncoderException.java': '3d17d5822ff2646eee472c6f3c4db661fd676d8e7139bf0c5fd7be5b3a0d7145',
    'src/main/java/org/apache/commons/codec/DecoderException.java': '856666e789ef1b2b62860e9e47a5f99cc079d66cf98c9cc3e05da5bef8aed4d8',
}
SCOPE = 'THREE_SOURCE_PINNED_CODEC_CAUSE_TEXT_CONTRACT_DIAGNOSTIC_NOT_TEN_FILE_HEX_ADMISSION'

def sha(path):
    digest = hashlib.sha256()
    with Path(path).open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''): digest.update(chunk)
    return digest.hexdigest()

def require(value, message):
    if not value: raise RuntimeError(message)

def read_json(path): return json.loads(Path(path).read_text())
def write_json(path, value):
    target = Path(path); temporary = target.with_suffix(target.suffix + '.new')
    temporary.write_text(json.dumps(value, indent=2) + '\n'); temporary.replace(target)

def tree_rows(root):
    rows = {}
    for folder, dirs, files in os.walk(root, followlinks=False):
        for name in dirs + files:
            require(not (Path(folder) / name).is_symlink(), 'symlink in guarded tree')
        for name in files:
            item = Path(folder) / name
            require(item.is_file(), 'nonregular guarded tree input')
            rows[item.relative_to(root).as_posix()] = sha(item)
    return dict(sorted(rows.items()))

def tsv(path):
    with Path(path).open(newline='') as stream: return list(csv.DictReader(stream, delimiter='\t'))

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--component', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--expect-cli-sha256', required=True)
    parser.add_argument('--expect-regular-sha256', required=True)
    parser.add_argument('--pin-baseline', type=Path, required=True, help='authenticated pinned full Hex baseline RESULT.json')
    parser.add_argument('--expect-pin-baseline-sha256', required=True)
    parser.add_argument('--timeout', type=int, default=1800)
    args = parser.parse_args()
    for digest in (args.expect_cli_sha256, args.expect_regular_sha256, args.expect_pin_baseline_sha256):
        require(re.fullmatch('[0-9a-f]{64}', digest), 'expected SHA256 must be explicit lowercase hex')
    component = args.component.resolve(); out = args.out.resolve()
    require(not out.exists(), '--out already exists; choose a fresh path')
    require(not out.is_relative_to(component), '--out must be separate from component')
    checkpoint = read_json(component / 'RESULT.json')
    require(checkpoint['status'].startswith('PASS_'), 'component is not a terminal PASS')
    require(checkpoint['final_guards_equal'] is True and checkpoint['all_started_children_reaped'] is True,
            'component lacks terminal guard/lifecycle success')
    source = Path(checkpoint['source']).resolve()
    require(source == component / 'source', 'component source path mismatch')
    rows = read_json(component / 'SOURCE-ROWS.json')
    require(rows and tree_rows(source) == rows, 'component source census/content drift')
    roles = read_json(component / 'ROLES.json')
    require(roles == checkpoint['roles'], 'checkpoint role receipts differ')
    producer = Path(roles['cli']['path']).resolve()
    regular = Path(roles['regular-rlib']['path']).resolve()
    for name, artifact, expected in [('cli', producer, args.expect_cli_sha256), ('regular-rlib', regular, args.expect_regular_sha256)]:
        require(sha(artifact) == expected == roles[name]['sha256'], 'expected producer role hash mismatch: ' + name)
        cargo = roles[name]['cargo_artifact']
        require(Path(cargo['manifest_path']).resolve() == source / 'Cargo.toml', 'role manifest outside frozen source')
        require(cargo['profile']['test'] is False, 'normal producer role must not be a libtest host')
    dep_proof = read_json(component / 'DEP-INFO-PROOF.json')
    require(Path(dep_proof['source_root']).resolve() == source and dep_proof['waived_roots'] == [], 'invalid dependency proof world')
    dependencies = {}
    for name, artifact in [('cli', producer), ('regular-rlib', regular)]:
        proof = dep_proof['roles'][name]
        require(proof['artifact_sha256'] == sha(artifact), 'dependency proof artifact mismatch')
        require(Path(proof['role_path']).resolve() == artifact, 'dependency proof role mismatch')
        require(proof['cargo_artifact'] == roles[name]['cargo_artifact'], 'Cargo role proof mismatch')
        require(sha(proof['retained_dep_info']) == proof['dep_info_sha256'], 'retained dep-info drift')
        dependencies[proof['retained_dep_info']] = proof['dep_info_sha256']
        for path, digest in proof['dependencies'].items():
            require(sha(path) == digest, 'compiled dependency drift: ' + path)
            if path in dependencies: require(dependencies[path] == digest, 'conflicting dependency proofs')
            dependencies[path] = digest
    baseline_path = args.pin_baseline.resolve()
    require(sha(baseline_path) == args.expect_pin_baseline_sha256, 'expected pin baseline hash differs')
    baseline = read_json(baseline_path)
    require(baseline['corpus']['commit'] == PIN and baseline['final_guards_equal'] is True
            and baseline['all_started_children_reaped'] is True, 'invalid pinned baseline receipt')
    require(sha(OBSERVER) == SOURCES['acceptance/KnownCauseProbe.java'], 'committed observer content drift')
    packet_inputs = {'acceptance/KnownCauseProbe.java': OBSERVER}
    for relative, digest in SOURCES.items():
        if relative.startswith('src/main/'):
            row = baseline['sources'][relative]
            require(row['sha256'] == digest and sha(row['path']) == digest, 'pinned production source mismatch')
            packet_inputs[relative] = Path(row['path']).resolve()
    # Audit the ACTUAL frozen recipe, not the live repository. Exact branch
    # shape guarantees that omitting focus/emit does not add a Summary copy.
    script = source / 'scripts/translate-focused-package.sh'
    recipe = script.read_text()
    focus_branch = '''if [[ -n "$focus_list" ]]; then
    for java_file in "${java_files[@]}"; do
      batch_args+=("--primary-file" "$java_file")
    done
    batch_args+=("--context-source-summary-dir" "$primary")
  fi'''
    require(focus_branch in recipe, 'frozen focus/summary branch changed; review script before running')
    require('emit_java_files=()' in recipe and 'if [[ -n "$emit_list" ]]; then' in recipe,
            'frozen emit selection branch changed')
    require('batch_args=("translate-batch"' in recipe and '"--primary" "$primary"' in recipe,
            'frozen normal Primary emission branch changed')
    # Bind this separate oracle and the origin profile to the actual recorded
    # JDK inputs. No historical scratch receipt or guessed tool hash is used.
    jdk = Path(baseline['environment']['JAVA_HOME']).resolve()
    for key in ['JAVA_HOME', 'JAVA2RUST_ORIGINAL_ANALYSIS_JDK', 'JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK']:
        if key in checkpoint['environment']:
            require(Path(checkpoint['environment'][key]).resolve() == jdk, 'component owned analysis JDK differs')
    baseline_guards = baseline['guarded_inputs_sha256']
    jdk_rows = {}
    for item in ['bin/java', 'bin/javac', 'lib/modules', 'release']:
        path = jdk / item
        require(str(path) in baseline_guards, 'pin baseline omits the required JDK input: ' + item)
        digest = baseline_guards[str(path)]
        require(re.fullmatch('[0-9a-f]{64}', digest) and sha(path) == digest, 'recorded JDK input drift: ' + item)
        jdk_rows[str(path)] = digest
    release = (jdk / 'release').read_text()
    require(re.search(r'^JAVA_VERSION="19(?:\.|"|[-+])', release, re.M),
            'Jdk19OrdinaryClasspath native origin profile requires the recorded JDK19')
    guarded = {str(component / name): sha(component / name) for name in
               ['RESULT.json', 'ROLES.json', 'SOURCE-ROWS.json', 'DEP-INFO-PROOF.json']}
    guarded.update({str(Path(__file__).resolve()): sha(__file__), str(baseline_path): args.expect_pin_baseline_sha256,
                    str(producer): args.expect_cli_sha256,
                    str(regular): args.expect_regular_sha256})
    guarded.update(dependencies); guarded.update(jdk_rows); guarded.update(checkpoint['tools'])
    guarded['/usr/bin/readelf'] = sha('/usr/bin/readelf')
    for launcher in ['/bin/bash', str(Path(sys.executable).resolve())]:
        guarded[launcher] = sha(launcher)
    for key in ['CARGO', 'RUSTC']:
        tool = checkpoint['environment'][key]
        require(tool in checkpoint['tools'] and sha(tool) == checkpoint['tools'][tool],
                'selected build tool lacks a guarded component identity: ' + key)
    for relative, digest in SOURCES.items(): guarded[str(packet_inputs[relative])] = digest
    # Import the authenticated frozen lifecycle helper only after its complete
    # source tree was verified. Avoid .pyc writes inside the frozen snapshot.
    sys.path.insert(0, str(source / 'scripts'))
    from checkpoint_process import run_child
    from checkpoint_support import lifecycle_ok
    out.mkdir()
    (out / 'tmp').mkdir(); primary = out / 'java'; primary.mkdir()
    for relative, digest in SOURCES.items():
        destination = primary / relative; destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(packet_inputs[relative], destination)
        require(sha(destination) == digest, 'staged packet copy drift')
    commands = []; generated_before = {}; assembly_evidence = {}; error = None; passed = False
    env = dict(os.environ)
    for key in list(env):
        if key.startswith(('JAVA2RUST_', 'NEW_JAVA2RUST_', 'CARGO_', 'RUST')) or key in (
                'JAVA_TOOL_OPTIONS', 'JDK_JAVA_OPTIONS', 'JDK_JAVAC_OPTIONS', '_JAVA_OPTIONS', 'CLASSPATH',
                'BATCH_TRANSLATE', 'TRANSLATE_TIMEOUT_SEC'):
            env.pop(key, None)
    cargo = checkpoint['environment']['CARGO']; rustc = checkpoint['environment']['RUSTC']
    env.update(PATH=str(Path(cargo).parent) + ':/usr/bin:/bin', JAVA_HOME=str(jdk), RUSTC=rustc,
               JAVA2RUST_ORIGINAL_ANALYSIS_JDK=str(jdk), JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK=str(jdk),
               RUST_MIN_STACK='8388608', PYTHONDONTWRITEBYTECODE='1', BATCH_TRANSLATE='1',
               CARGO_HOME=checkpoint['environment']['CARGO_HOME'], CARGO_TARGET_DIR=str(out / 'target'),
               CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0', CARGO_BUILD_JOBS='1',
               CARGO_PROFILE_DEV_OPT_LEVEL='1', CARGO_PROFILE_DEV_DEBUG='0',
               CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='true', CARGO_PROFILE_DEV_OVERFLOW_CHECKS='true',
               TMPDIR=str(out / 'tmp'), NEW_JAVA2RUST_BIN=str(producer),
               NEW_JAVA2RUST_BUILD_PROFILE='authenticated-normal-Native')
    def guard():
        require(tree_rows(source) == rows, 'frozen component source changed')
        require(tree_rows(primary) == SOURCES, 'staged exact packet drift')
        for path, digest in guarded.items(): require(sha(path) == digest, 'guarded input drift: ' + path)
        for path, digest in generated_before.items(): require(sha(path) == digest, 'generated algorithm changed after assembly: ' + path)
    def save(status, **extra):
        receipt = dict(schema=1, status=status, scope=SCOPE, whole_hex_accepted=False,
            whole_codec_accepted=False, native_backend='Rust; no production JVM', corpus_pin=PIN,
            component=str(component), producer_roles=roles, inputs_sha256=guarded,
            pin_baseline=str(baseline_path), pin_baseline_sha256=args.expect_pin_baseline_sha256,
            packet_source_inputs={relative:str(path) for relative,path in packet_inputs.items()},
            original_jdk=str(jdk), origin_profile='Jdk19OrdinaryClasspath',
            source_packet=SOURCES, commands=commands, error=error,
            environment={key:env[key] for key in ['JAVA_HOME','JAVA2RUST_ORIGINAL_ANALYSIS_JDK','JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK','RUST_MIN_STACK','CARGO_HOME','CARGO_TARGET_DIR','CARGO_BUILD_JOBS','RUSTC']},
            emission_jdk_selection='New diagnostic emission explicitly selects the authenticated pinned-baseline JDK; absent component JDK environment is not inferred.',
            focus_emit_role_audit='No focus/emit flags. Exactly3 Primary files; no Summary duplicate.',
            assembled_production_hashes=generated_before, assembly_evidence=assembly_evidence)
        receipt.update(extra); write_json(out / 'RESULT.json', receipt)
    def run(label, argv, selected_env=None):
        guard(); save('RUNNING_' + label.upper())
        outcome = run_child(list(map(str, argv)), cwd=source, env=env if selected_env is None else selected_env,
                            stdout=out / (label + '.stdout'), stderr=out / (label + '.stderr'), timeout=args.timeout)
        commands.append(dict(label=label, command=list(map(str, argv)), outcome=outcome))
        guard(); save('RUNNING')
        require(lifecycle_ok(outcome), 'command failed or lifecycle incomplete: ' + label)
        return outcome
    save('PREPARED')
    try:
        classes = out / 'classes'; classes.mkdir()
        run('javac', [jdk / 'bin/javac', '-encoding', 'UTF-8', '-d', classes]
            + [primary / relative for relative in SOURCES])
        run('original', [jdk / 'bin/java', '-cp', classes, 'acceptance.KnownCauseProbe'])
        require((out / 'original.stdout').read_bytes() == b'0\n' and (out / 'original.stderr').read_bytes() == b'',
                'independent original Java oracle did not return zero/empty stderr')
        assembly = out / 'assembly'
        run('assembly', ['/bin/bash', script, '--primary', primary, '--out', assembly,
                         '--skip-resolver-bench', '--offline-cargo', '--jobs', '1'])
        provenance_path = assembly / 'translation-producer.tsv'
        with provenance_path.open(newline='') as stream:
            provenance = dict(csv.reader(stream, delimiter='\t'))
        require(provenance['sha256'] == args.expect_cli_sha256
                and Path(provenance['binary']).resolve() == producer, 'actual translation producer differs from authenticated role')
        expected = {str(primary / relative) for relative in SOURCES}
        statuses = tsv(assembly / 'status.tsv'); manifest = tsv(assembly / 'batch-manifest.tsv')
        for name, entries in [('status', statuses), ('manifest', manifest)]:
            require(len(entries) == 3 and {row['source'] for row in entries} == expected,
                    'incorrect or duplicated three-source ' + name + ' census')
        for row in statuses:
            require(row['translate_status'] in ['ok', 'diagnostics'], 'source generation failed')
            for field in ['invalid_patterns', 'unsupported_members', 'stubbed_constants']:
                require(int(row[field]) == 0, 'admitted source has explicit invalid/stub marker: ' + field)
        assembly_evidence.update(status_rows=statuses, manifest_rows=manifest, translation_producer=provenance)
        for name in ['status.tsv', 'batch-manifest.tsv', 'translation-producer.tsv', 'compile.log']:
            path = assembly / name
            require(path.is_file(), 'missing terminal assembly receipt: ' + name)
            guarded[str(path)] = sha(path)
        crate = assembly / 'generated-crate'
        for path in crate.rglob('*.rs'): generated_before[str(path)] = sha(path)
        require(generated_before, 'empty generated crate')
        caller = out / 'caller'; (caller / 'src').mkdir(parents=True)
        (caller / 'Cargo.toml').write_text('[package]\nname="pinned-codec-cause-text"\nversion="0.0.0"\nedition="2021"\n'
            '[dependencies]\ntranslated={package="new-java2rust-focused-output",path=' + json.dumps(str(crate)) + '}\n')
        (caller / 'src/main.rs').write_text('''use translated::*;
trait Exit { fn code(self)->i32; }
impl Exit for i32 { fn code(self)->i32 { self } }
impl<E:std::fmt::Debug> Exit for Result<i32,E> { fn code(self)->i32 { self.unwrap() } }
fn main() {
    unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_no_jvm__"); }
    JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
    java_class_initialization_register_current_thread_name("main".into());
    println!("{}", KnownCauseProbe::run().code());
}
''')
        guarded[str(caller / 'Cargo.toml')] = sha(caller / 'Cargo.toml')
        guarded[str(caller / 'src/main.rs')] = sha(caller / 'src/main.rs')
        run('native-build', [cargo, 'build', '--offline', '--jobs', '1', '--manifest-path', caller / 'Cargo.toml'])
        binary = out / 'target/debug/pinned-codec-cause-text'
        guarded[str(binary)] = sha(binary)
        run('native-linkage', ['/usr/bin/readelf', '-d', binary])
        linkage = (out / 'native-linkage.stdout').read_text()
        require(not re.search(r'NEEDED.*(?:jvm|jli|libjava)', linkage, re.I), 'JVM dynamic linkage detected')
        require((out / 'native-linkage.stderr').read_bytes() == b'', 'readelf stderr is not empty')
        native_env = dict(env); native_env.update(PATH='', JAVA_HOME='/__native_no_jvm__')
        run('native', [binary], native_env)
        require((out / 'native.stdout').read_bytes() == b'0\n' and (out / 'native.stderr').read_bytes() == b'',
                'native contract did not return zero/empty stderr')
        passed = True
    except BaseException as exc:
        error = repr(exc)
    finally:
        guards_equal = False
        try: guard(); guards_equal = True
        except BaseException as exc: error = (error or '') + '; final guards: ' + repr(exc)
        reaped = all(item['outcome'].get('direct_child_reaped') is True
                     and all(child.get('terminal_reaped') is True for child in item['outcome'].get('cleanup', []))
                     for item in commands)
        status = 'PASS_THREE_SOURCE_CAUSE_TEXT_DIAGNOSTIC' if passed and guards_equal and reaped and error is None else 'FAIL_PRESERVED'
        outputs = {str(path.relative_to(out)): sha(path) for path in out.iterdir()
                   if path.is_file() and path.name != 'RESULT.json'}
        save(status, final_guards_equal=guards_equal, all_started_children_reaped=reaped, output_sha256=outputs)
        print(json.dumps(dict(status=status, scope=SCOPE, result=str(out / 'RESULT.json'),
                              final_guards_equal=guards_equal, all_started_children_reaped=reaped)))
    return 0 if passed and guards_equal and reaped and error is None else 1

if __name__ == '__main__': raise SystemExit(main())
