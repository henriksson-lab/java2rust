#!/usr/bin/env python3
"""Strict 21-row marked-buffer parity through the shared authenticated verifier.

This finite adapter supplies a fixed caller/census and output contract. The
shared verifier owns producer/dependency/source/JDK/generated-code guards,
managed child lifecycles, offline native assembly, linkage checks and JVM-free
execution. Passing proves these observations, never whole-Hex body admission.
"""
import argparse
import importlib.util
from pathlib import Path
import sys

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
PROBE = 'codec-hex-marked-buffers'
OBSERVER = 'CodecHexMarkedBufferOracle.java'
OBSERVER_SHA256 = 'c6c6a39c7eefd0e41afdbdf7426d6ccb7776b92c8a4d139b6879cdf23e300a5c'
EXPECTED_ROWS = tuple(
    f'{label}-{kind}=true'
    for kind in range(4)
    for label in ('encode', 'object-encode', 'decode', 'object-decode', 'failed-decode')
) + ('invalidation-and-priority=true',)
EXPECTED_OUTPUT = ('\n'.join(EXPECTED_ROWS) + '\n').encode('utf-8')
RUST_MAIN = '''use translated::CodecHexMarkedBufferOracle;
fn main() {
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    translated::java_native_process_install_classpath_properties(vec![])
        .expect("native marked-buffer classpath bootstrap");
    translated::JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install()
        .expect("explicit JDK19 ordinary-classpath deployment");
    let _ = translated::java_class_initialization_register_current_thread_name("main".into());
    CodecHexMarkedBufferOracle::main(&[]).expect("translated marked-buffer observer");
}
'''


def load_verifier():
    path = ROOT / 'scripts/verify-commons-statistics-ranking.py'
    spec = importlib.util.spec_from_file_location('codec_marked_shared_verifier', path)
    if spec is None or spec.loader is None:
        raise RuntimeError('Shared authenticated verifier unavailable')
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    return verifier


def configure(verifier, arguments):
    """Install only the fixed marked-buffer contract; retain shared execution."""
    verifier.PROBES = {
        PROBE: ('org.apache.commons.codec.binary.CodecHexMarkedBufferOracle',
                '<inline-thin-main>', 'CODEC_HEX_MARKED_BUFFERS21'),
    }

    def inputs(repo, base, baseline, probe):
        verifier.require(probe == PROBE and repo == ROOT, 'Wrong fixed marked-buffer recipe/repository')
        source = repo / 'scripts/corpus-observers' / OBSERVER
        verifier.require(set(baseline['sources']) == verifier.CODEC_HEX_SOURCES
                         and not baseline['resources'], 'Exact untouched ten-file Hex packet required')
        verifier.require(verifier.sha(source) == OBSERVER_SHA256, 'Reviewed observer bytes differ')
        relative = 'acceptance/' + OBSERVER
        verifier.require(set(baseline['extensions']) == {relative}, 'Exactly the marked-buffer observer required')
        row = baseline['extensions'][relative]
        verifier.require(Path(row['path']).resolve() == source.resolve()
                         and row['sha256'] == OBSERVER_SHA256
                         and verifier.sha(base / 'staged' / relative) == OBSERVER_SHA256,
                         'Original/staged observer identity differs')
        verifier.require(baseline['original_declarations']['input_count'] == 11
                         and baseline['pipeline_summary']['files'] == '11',
                         'Complete original/generated input census required')
        verifier.require(baseline['original_declarations']['counts'] == {
            'production': {'type': 8, 'field': 13, 'constructor': 12, 'method': 32},
            'observer': {'type': 1, 'method': 8},
        }, 'Production/observer declaration census differs')
        parser = argparse.ArgumentParser(add_help=False)
        parser.add_argument('--out', type=Path, required=True)
        selected, _ = parser.parse_known_args(arguments)
        # Preserve the exact inline bootstrap as evidence outside the output
        # tree, which the shared verifier requires to be fresh. Its bytes and
        # copied main enter the shared guarded-input map before any build.
        bootstrap = selected.out.absolute().with_name(selected.out.name + '-bootstrap')
        bootstrap.mkdir(parents=True, exist_ok=False)
        main = bootstrap / 'main.rs'
        main.write_text(RUST_MAIN)
        return verifier.PROBES[PROBE][0], source, main, verifier.PROBES[PROBE][2]

    def corpus(probe):
        verifier.require(probe == PROBE, 'Wrong fixed marked-buffer probe')
        return 'commons-codec-hex-1.17.1', '965109705c5236b05011e1c45f47d991abfa521e'

    def output(original, native, probe):
        verifier.require(probe == PROBE, 'Wrong fixed marked-buffer output contract')
        verifier.require(original == EXPECTED_OUTPUT, 'Original must report the exact reviewed 21 rows')
        verifier.require(native == EXPECTED_OUTPUT, 'Native must report the exact reviewed 21 rows')
        return len(EXPECTED_ROWS)

    def cases(outputs, probe):
        verifier.require(set(outputs) == {'default'}, 'Exactly one fixed launch required')
        row = outputs['default']
        verifier.require(tuple(row['arguments']) == (), 'Caller arguments are fixed empty')
        verifier.require(row['original_stderr'] == row['native_stderr'] == b'',
                         'Original/native stderr must both be empty')
        output(row['original'], row['native'], probe)
        return row['original'], row['native']

    verifier.probe_inputs = inputs
    verifier.probe_corpus = corpus
    verifier.verify_probe_output = output
    verifier.verify_case_outputs = cases
    verifier.__doc__ = __doc__


def main():
    arguments = sys.argv[1:]
    if any(arg == '--probe' or arg.startswith('--probe=') or arg == '--repo'
           or arg.startswith('--repo=') for arg in arguments):
        raise SystemExit('Probe and repository are fixed by this marked-buffer recipe')
    verifier = load_verifier()
    configure(verifier, arguments)
    sys.argv = [sys.argv[0], '--probe', PROBE, *arguments]
    return verifier.main()


if __name__ == '__main__':
    raise SystemExit(main())
