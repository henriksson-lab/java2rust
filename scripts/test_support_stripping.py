#!/usr/bin/env python3
"""Executable regressions for literal-safe shared runtime stripping."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from rust_item_utils import rust_structural_brace_counts, rust_structural_brace_lines

REPO = Path(__file__).resolve().parents[1]


class SupportStrippingTests(unittest.TestCase):
    def test_shared_nested_runtime_module_moves_whole_and_keeps_source_module(self):
        script = (REPO / 'scripts/translate-focused-package.sh').read_text()
        start = script.index('strip_shared_support_items() {')
        end = script.index('\nstrip_source_type_facade_stubs()', start)
        with tempfile.TemporaryDirectory(prefix='java2rust-strip-module-') as directory:
            root = Path(directory)
            generated = root / '00001_Owner.rs'
            generated.write_text('mod runtime_core {\n//! Internal component.\n'
                                 'pub struct Internal;\nimpl Internal {pub fn value()->i32 {7}}\n}\n'
                                 'mod source_nested {pub fn value()->i32 {3}}\n'
                                 'pub struct Owner;\nimpl Owner {pub fn value()->i32 {source_nested::value()}}\n')
            shared = root / 'shared.tsv'
            shared.write_text('runtime_core\n')
            harness = root / 'strip.sh'
            harness.write_text('set -eu\n' + script[start:end] + '\nstrip_shared_support_items "$1" "$2" "$3"\n')
            result = subprocess.run(['bash', str(harness), str(generated), str(shared), str(REPO / 'scripts')], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            stripped = generated.read_text()
            self.assertNotIn('runtime_core', stripped)
            self.assertNotIn('Internal', stripped)
            self.assertIn('mod source_nested', stripped)
            compiled = subprocess.run(['rustc', '--edition=2024', '--crate-type=lib', str(generated), '-o', str(root / 'fixture.rlib')], capture_output=True, text=True)
            self.assertEqual(compiled.returncode, 0, compiled.stderr)

    def test_literal_comment_and_lifetime_braces_are_not_code(self):
        self.assertEqual(rust_structural_brace_counts('fn value() { let message = "missing }"; }'), (1, 1))
        self.assertEqual(rust_structural_brace_counts(r"let unit = '\u{007b}';"), (0, 0))
        self.assertEqual(rust_structural_brace_counts("fn borrow<'a>(value: &'a str) {"), (1, 0))
        lines = ['fn value() {\n', 'let message = br##"\n', ' { " } unbalanced {{{\n',
                 '"##;\n', '/* { /* } */ still } */\n', '}\n']
        self.assertEqual(list(rust_structural_brace_lines(lines)), [(1, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 1)])

    def test_shared_impl_literals_preserve_following_private_state_and_source(self):
        script = (REPO / 'scripts/translate-focused-package.sh').read_text()
        start = script.index('strip_shared_support_items() {')
        end = script.index('\nstrip_source_type_facade_stubs()', start)
        function = script[start:end]
        messages = ['"missing trailing }"', '"missing opening {"', 'r##"\n unmatched {{{ and a quote \"\n"##']
        for message in messages:
            with self.subTest(message=message), tempfile.TemporaryDirectory(prefix='java2rust-strip-', dir=os.environ.get('TMPDIR')) as directory:
                root = Path(directory)
                generated = root / '00001_Owner.rs'
                source = ('#[derive(Clone)]\npub struct Shared;\nimpl Shared {\n'
                          '    pub fn message() {\n        let _ = ' + message + ';\n    }\n}\n'
                          'struct PrivateState { value: i32 }\n'
                          'pub struct Owner { state: PrivateState }\n'
                          'impl Owner { pub fn value(&self) -> i32 { self.state.value } }\n')
                generated.write_text(source)
                shared = root / 'shared.tsv'
                shared.write_text('Shared\n')
                harness = root / 'strip.sh'
                harness.write_text('set -eu\n' + function + '\nstrip_shared_support_items "$1" "$2" "$3"\n')
                result = subprocess.run(['bash', str(harness), str(generated), str(shared), str(REPO / 'scripts')], capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                stripped = generated.read_text()
                self.assertNotIn('pub struct Shared', stripped)
                self.assertIn('struct PrivateState', stripped)
                self.assertIn('pub struct Owner', stripped)
                compiled = subprocess.run(['rustc', '--edition=2021', '--crate-type=lib', str(generated), '-o', str(root / 'fixture.rlib')], capture_output=True, text=True)
                self.assertEqual(compiled.returncode, 0, compiled.stderr)


if __name__ == '__main__':
    unittest.main()
