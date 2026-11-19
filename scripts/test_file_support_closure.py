#!/usr/bin/env python3
"""Producer File packaging contracts; no translator, Cargo or rustc invocation."""
from pathlib import Path
import subprocess
import importlib.util
import json
import re
import os
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent
ROOT = SCRIPTS.parent


class FileSupportClosure(unittest.TestCase):
    def merge(self, module, seed):
        with tempfile.TemporaryDirectory(prefix='file-support-') as directory:
            root = Path(directory)
            generated = root / 'generated'
            raw = root / 'raw'
            generated.mkdir()
            raw.mkdir()
            for path in [generated, raw]:
                (path / '00001_Probe.rs').write_text(module)
            shared = root / 'shared.rs'
            shared.write_text(seed)
            types = root / 'types.tsv'
            types.write_text('Path\n')
            result = subprocess.run([
                'python3', str(SCRIPTS / 'merge-shared-support-facades.py'),
                '--generated-dir', str(generated), '--merge-input-dir', str(raw),
                '--shared-support', str(shared), '--shared-types', str(types),
                '--conflicts', str(root / 'conflicts.tsv'),
            ], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            return shared.read_text(), (generated / '00001_Probe.rs').read_text()

    def test_complete_actual_file_owner_and_dependencies_move_together(self):
        # The selected String template substitution affects types, not File
        # bodies. Keep the exact producer's declaration/impl/function inventory.
        adapter = re.search(
            r'\.replace\("__JAVA_FILE_REFERENCE_ADAPTER__", if lossless \{ ("[^"\n]*") \}',
            (ROOT / 'src/stdlib.rs').read_text(),
        )
        self.assertIsNotNone(adapter, 'selected lossless producer adapter')
        file = (ROOT / 'src/java_file.rs').read_text().replace(
            '__JAVA_FILE_STRING__', 'JavaString').replace(
            '__JAVA_FILE_REFERENCE_ADAPTER__', json.loads(adapter.group(1)))
        shared, module = self.merge(
            'pub struct JavaString;\n' + file + '\npub struct Probe;\n'
            'impl Probe {\n pub fn consume(value: File) {}\n}\n',
            'pub struct Path { file: File }\n'
            'pub fn path_arg(value: JavaString) -> JavaFilePathString {\n'
            ' java_file_string_from_reference(value)\n}\n',
        )
        self.assertEqual(shared.count('pub struct File {'), 1)
        self.assertIn('original: Option<std::sync::Arc<JavaFileState>>', shared)
        self.assertIn('struct JavaFileState', shared)
        self.assertEqual(shared.count('type JavaFilePathString = JavaString;'), 1)
        self.assertIn('fn java_file_string_from_reference', shared)
        self.assertIn('fn java_file_user_directory', shared)
        self.assertIn('pub fn java_original_reference', shared)
        self.assertIn('pub fn from_java_string_result', shared)
        self.assertIn('impl PartialEq for File', shared)
        self.assertIn('impl std::fmt::Display for File', shared)
        self.assertIn('impl From<File> for std::path::PathBuf', shared)
        self.assertIn('impl From<&File> for std::path::PathBuf', shared)
        self.assertNotIn('pub struct File {', module)
        self.assertNotIn('struct JavaFileState', module)
        self.assertNotIn('type JavaFilePathString', module)
        self.assertIn('pub struct Probe;', module)
        self.assertNotIn('value: String', shared)

    def test_final_alias_reconciliation_requires_same_declaration_and_support_scope(self):
        spec = importlib.util.spec_from_file_location(
            'facades', SCRIPTS / 'merge-shared-support-facades.py')
        facades = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(facades)
        with tempfile.TemporaryDirectory(prefix='file-alias-') as directory:
            path = Path(directory) / '00001_Probe.rs'
            shared = {'JavaFilePathString': 'type JavaFilePathString = JavaString;'}
            path.write_text('type JavaFilePathString = JavaString;\npub struct Probe;\n')
            facades.remove_repeated_shared_aliases(path, shared, set())
            self.assertNotIn('type JavaFilePathString', path.read_text())
            # SOURCE aliases with a different target are not support duplicates.
            path.write_text('type JavaFilePathString = Probe_Local;\npub struct Probe;\n')
            facades.remove_repeated_shared_aliases(path, shared, {'Probe_Local'})
            self.assertIn('type JavaFilePathString = Probe_Local;', path.read_text())
            # Same spelling after the primary declaration belongs to SOURCE.
            path.write_text('pub struct Probe;\ntype JavaFilePathString = JavaString;\n')
            facades.remove_repeated_shared_aliases(path, shared, set())
            self.assertIn('type JavaFilePathString = JavaString;', path.read_text())

    def bootstrap(self, raw, source_names='', component=None):
        script = (SCRIPTS / 'translate-focused-package.sh').read_text()
        start = script.index('native_file_bootstrap_mode() {')
        end = script.index("\nif grep -R -q '^pub struct Path'", start)
        functions = script[start:end]
        with tempfile.TemporaryDirectory(prefix='file-bootstrap-') as directory:
            root = Path(directory)
            generated = root / 'generated'
            generated.mkdir()
            (generated / '00001_Probe.rs').write_text(raw)
            source_types = root / 'source.tsv'
            source_types.write_text(source_names)
            shared = root / 'shared.rs'
            shared.write_text('')
            shared_types = root / 'shared.tsv'
            shared_types.write_text('')
            supplied = root / 'component.rs'
            supplied.write_text(component or '')
            env = dict(os.environ, generated_dir=str(generated),
                       source_types_path=str(source_types), repo_root=str(ROOT),
                       out_dir=str(root), shared_support_path=str(shared),
                       shared_support_types_path=str(shared_types),
                       translation_producer_binary='pinned-test-boundary',
                       translation_producer_sha256='pinned-test-boundary',
                       FILE_TEST_COMPONENT=str(supplied), FILE_TEST_LOG=str(root / 'calls'))
            stub = ("\nfocused_emit_runtime_support() {\n"
                    ' printf "%s\\n" "$3" >> "$FILE_TEST_LOG"\n'
                    ' cp "$FILE_TEST_COMPONENT" "$4"\n cat "$4"\n}\n')
            command = ('bootstrap_native_file_support' if component is not None
                       else 'native_file_bootstrap_mode "$generated_dir" "$source_types_path" "$repo_root/scripts"')
            result = subprocess.run(['bash', '-c', 'set -eu\n' + functions + stub + command],
                                    env=env, capture_output=True, text=True)
            calls = (root / 'calls').read_text() if (root / 'calls').exists() else ''
            return result, shared.read_text(), shared_types.read_text(), calls

    def test_missing_file_selects_only_proven_actual_string_abi(self):
        managed = ('pub struct JavaUtf16String;\npub type JavaString = JavaUtf16String;\n'
                   'pub type JavaLogicalString = JavaString;\npub struct Probe;\n')
        result, _, _, _ = self.bootstrap(managed)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), 'native-file-reference')
        result, _, _, _ = self.bootstrap('pub type JavaLogicalString = String;\npub struct Probe;\n')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), 'native-file')
        for raw, source in [(managed, 'File\n'), (managed, 'JavaString\n'),
                            (managed + 'pub type JavaLogicalString = String;\n', ''),
                            ('pub struct Probe;\n', '')]:
            with self.subTest(raw=raw, source=source):
                result, shared, _, calls = self.bootstrap(raw, source)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(shared, '')
                self.assertEqual(calls, '')

    def test_bootstrap_exports_complete_producer_component_once_and_reuses_existing_file(self):
        # This stub tests the pinned export boundary and names closure, not
        # translator behavior. Runtime bodies still come from the real template.
        file = (ROOT / 'src/java_file.rs').read_text().replace('__JAVA_FILE_STRING__', 'String')
        file = file.replace('__JAVA_FILE_REFERENCE_ADAPTER__', '')
        raw = 'pub type JavaLogicalString = String;\npub struct Probe;\n'
        result, shared, names, calls = self.bootstrap(raw, component=file)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(shared, file)
        self.assertEqual(calls, 'native-file\n')
        self.assertTrue({'File', 'JavaFileState', 'JavaFilePathString',
                         'java_file_units', 'java_file_string', 'java_file_native_encoding'}
                        <= set(names.splitlines()))
        result, shared, names, calls = self.bootstrap('pub struct File;\npub struct Probe;\n', component=file)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((shared, names, calls), ('', '', ''))
        result, shared, names, calls = self.bootstrap('pub struct File;\npub struct Probe;\n',
                                                     'File\n', component=file)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('conflicts with SOURCE root File', result.stderr)
        self.assertEqual((shared, names, calls), ('', '', ''))

    def test_platform_assembler_has_no_independent_file_payload(self):
        script = (SCRIPTS / 'translate-focused-package.sh').read_text()
        self.assertNotIn('pub struct File {', script)
        self.assertNotIn('Path\\nURI\\nFile\\nURL', script)


if __name__ == '__main__':
    unittest.main()
