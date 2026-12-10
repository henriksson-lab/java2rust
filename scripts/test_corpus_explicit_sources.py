"""Exact production slices preserve named inputs rather than filtering a corpus."""
import importlib.util
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest


spec = importlib.util.spec_from_file_location(
    'explicit_corpus_runner', Path(__file__).with_name('run-apache-commons-corpus.py'))
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class ExplicitSourceContracts(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.checkout = Path(self.temporary.name)
        (self.checkout / 'src').mkdir()
        for name in ('BinaryCodec.java', 'package-info.java', 'Unselected.java'):
            (self.checkout / 'src' / name).write_text('// original ' + name)
        self.recipe = dict(source_roots=[], resource_files=0,
                           source_files=['src/package-info.java', 'src/BinaryCodec.java'])

    def test_exact_files_include_package_metadata_without_siblings(self):
        selected = runner.explicit_source_paths(self.checkout, self.recipe)
        self.assertEqual(selected, [self.checkout / 'src/BinaryCodec.java',
                                    self.checkout / 'src/package-info.java'])

    def test_whole_root_recipe_does_not_use_slice_selection(self):
        self.assertEqual(runner.explicit_source_paths(
            self.checkout, dict(source_roots=['src'])), [])
        self.assertEqual(set(runner.files_below(self.checkout / 'src')),
                         {'BinaryCodec.java', 'package-info.java', 'Unselected.java'})

    def test_missing_explicit_file_is_failure_not_filtered_out(self):
        self.recipe['source_files'].append('src/Absent.java')
        with self.assertRaisesRegex(RuntimeError, 'Missing explicit'):
            runner.explicit_source_paths(self.checkout, self.recipe)

    def test_ambiguous_mixed_or_resource_bearing_recipe_is_rejected(self):
        for change in (dict(source_roots=['src']), dict(resource_files=1),
                       dict(resource_files=None)):
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                runner.explicit_source_paths(self.checkout, dict(self.recipe, **change))

    def test_invalid_noncanonical_or_duplicate_paths_are_rejected(self):
        for names in ([], 'src/BinaryCodec.java', [None],
                      ['src/BinaryCodec.java'] * 2, ['/src/BinaryCodec.java'],
                      ['../BinaryCodec.java'], ['src/../src/BinaryCodec.java'],
                      ['src//BinaryCodec.java'], ['./src/BinaryCodec.java'], ['src/readme.txt']):
            with self.subTest(names=names), self.assertRaises(RuntimeError):
                runner.explicit_source_paths(self.checkout, dict(self.recipe, source_files=names))

    def test_symlink_file_and_parent_are_rejected(self):
        (self.checkout / 'src/Link.java').symlink_to('BinaryCodec.java')
        (self.checkout / 'linked').symlink_to('src', target_is_directory=True)
        for name in ('src/Link.java', 'linked/BinaryCodec.java'):
            with self.subTest(name=name), self.assertRaisesRegex(RuntimeError, 'symlink'):
                runner.explicit_source_paths(self.checkout, dict(self.recipe, source_files=[name]))

    def test_codec_slice_is_separate_from_complete_codec_recipe(self):
        registry = json.loads(Path(__file__).with_name('corpus-sweep-candidates.json').read_text())
        entries = registry['first_sweep'] + registry['later_gathered']
        full = next(row for row in entries if row['id'] == 'commons-codec-1.17.1')
        sliced = next(row for row in entries if row['id'] == 'commons-codec-binary-1.17.1')
        self.assertEqual(full['closure_files'], 80)
        self.assertEqual(full['resource_files'], 128)
        self.assertNotIn('source_files', full)
        self.assertEqual(sliced['commit'], full['commit'])
        self.assertEqual(sliced['checkout'], full['checkout'])
        self.assertEqual(sliced['closure_files'], len(sliced['source_files']))
        self.assertEqual(sliced['closure_files'], 9)
        self.assertEqual(sum(name.endswith('package-info.java') for name in sliced['source_files']), 2)
        self.assertEqual(sliced['source_roots'], [])
        self.assertEqual(sliced['resource_files'], 0)
        self.assertIn('not whole Commons Codec acceptance', sliced['scope'])

    def test_explicit_git_blob_pin_is_independent_of_checkout_edits(self):
        source = self.checkout / 'src/BinaryCodec.java'
        original = source.read_bytes()
        git = ['git', '-C', str(self.checkout)]
        subprocess.run([*git, 'init', '-q'], check=True)
        subprocess.run([*git, 'add', str(source)], check=True)
        subprocess.run([*git, '-c', 'user.name=Corpus Test', '-c', 'user.email=corpus@example.invalid',
                        'commit', '-qm', 'Pin source'], check=True)
        commit = subprocess.check_output([*git, 'rev-parse', 'HEAD'], text=True).strip()
        name = 'src/BinaryCodec.java'
        recipe = dict(source_files=[name], resource_files=0, commit=commit,
                      source_sha256={name: hashlib.sha256(original).hexdigest()})
        source.write_bytes(b'changed checkout bytes')
        self.assertEqual(list(runner.pinned_source_blobs(self.checkout, recipe)), [(name, original)])
        recipe['source_sha256'][name] = hashlib.sha256(source.read_bytes()).hexdigest()
        with self.assertRaisesRegex(RuntimeError, 'differs from pinned SHA-256'):
            list(runner.pinned_source_blobs(self.checkout, recipe))


if __name__ == '__main__':
    unittest.main()
