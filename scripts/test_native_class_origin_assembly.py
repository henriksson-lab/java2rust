#!/usr/bin/env python3
"""The external native deployment selector survives actual crate assembly."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

REPO = Path(__file__).resolve().parents[1]


class NativeClassOriginAssemblyTests(unittest.TestCase):
    def test_external_profile_method_survives_shared_function_dependency_closure(self):
        source = (REPO / 'src/runtime_class_origin.rs').read_text()
        runtime = source.split('const RUNTIME: &str = r#"', 1)[1].split('"#;', 1)[0]
        # Fixture origin rows only: source/backend authentication is covered by
        # compiler contracts. This test isolates real assembler reachability.
        runtime = runtime.replace('/* BLOCKED_SOURCE_ORIGIN_ARMS */', '')
        runtime = runtime.replace('/* KNOWN_CLASS_ORIGIN_ARMS */', '''
        "byte" | "char" => Some(JavaRuntimeClassOrigin::Jdk19JavaBaseBootstrap),''')
        env = dict(os.environ, RUST_MIN_STACK='8388608')
        with tempfile.TemporaryDirectory(prefix='native-origin-assembly-') as directory:
            root = Path(directory)
            generated = root / 'generated'
            generated.mkdir()
            for index, owner in enumerate(('OwnerA', 'OwnerB'), 1):
                (generated / f'{index:05}_{owner}.rs').write_text(runtime + f'''
pub struct {owner};
impl {owner} {{
    pub fn value() -> bool {{ java_implicit_class_cast_message("[C", "[B").is_ok() }}
}}
''')
            shared = root / 'shared.rs'
            merged = subprocess.run([
                'python3', str(REPO / 'scripts/merge-shared-support-facades.py'),
                '--generated-dir', str(generated), '--shared-support', str(shared),
                '--shared-types', str(root / 'types.tsv'), '--conflicts', str(root / 'conflicts.tsv'),
            ], capture_output=True, text=True, env=env)
            self.assertEqual(merged.returncode, 0, merged.stderr)
            library = root / 'lib.rs'
            library.write_text(shared.read_text() + '\n' + '\n'.join(
                f'pub mod unit{index} {{ use crate::*; include!({str(path)!r}); }}'.replace("'", '"')
                for index, path in enumerate(sorted(generated.glob('*.rs')))
            ))
            artifact = root / 'liborigin_retention.rlib'
            compiled = subprocess.run([
                'rustc', '--edition=2021', '--crate-name=origin_retention', '--crate-type=lib',
                str(library), '-o', str(artifact),
            ], capture_output=True, text=True, env=env)
            self.assertEqual(compiled.returncode, 0, compiled.stderr)
            main = root / 'main.rs'
            main.write_text('''use origin_retention::*;
fn main() {
    assert_eq!(java_implicit_class_cast_message("[C", "[B"),
        Err(JavaNativeClassOriginError::StartupProfileNotSelected));
    JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
    assert_eq!(java_implicit_class_cast_message("[C", "[B").unwrap(),
        "class [C cannot be cast to class [B ([C and [B are in module java.base of loader 'bootstrap')");
    assert!(unit0::OwnerA::value() && unit1::OwnerB::value());
}
''')
            executable = root / 'native'
            linked = subprocess.run([
                'rustc', '--edition=2021', str(main), '--extern', f'origin_retention={artifact}',
                '-o', str(executable),
            ], capture_output=True, text=True, env=env)
            self.assertEqual(linked.returncode, 0, linked.stderr)
            observed = subprocess.run([str(executable)], capture_output=True, text=True, env=env)
            self.assertEqual((observed.returncode, observed.stdout, observed.stderr), (0, '', ''))


if __name__ == '__main__':
    unittest.main()
