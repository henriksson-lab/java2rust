import copy
import json
from pathlib import Path
import tempfile
import unittest
from runtime_fixture import RuntimeFixture, digest, launch_commands, load_manifest, run_observed_launch


class Fixtures(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='a1023-fixture-test-')
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.raw = {'version': 1, 'files': [{'path': 'cli-boundary-input.bin',
                    'content_hex': '4100', 'sha256': digest(b'A\x00')}],
                    'absent': ['does-not-exist.bin']}

    def spec(self, raw=None):
        path = self.base / 'manifest.json'
        path.write_text(json.dumps(raw or self.raw), encoding='utf-8')
        return load_manifest(path)

    def test_pair_reset_same_root_and_reaped_cleanup(self):
        fixture = RuntimeFixture(self.base / 'owned', self.spec())
        for label in ['original', 'native']:
            receipt = fixture.prepare(label)
            self.assertEqual((fixture.root / 'cli-boundary-input.bin').read_bytes(), b'A\x00')
            self.assertFalse((fixture.root / 'does-not-exist.bin').exists())
            self.assertEqual(receipt['root'], str(fixture.root))
            fixture.observe(label)
        fixture.cleanup(True)
        self.assertFalse(fixture.root.exists())
        self.assertEqual(len(fixture.events), 5)

    def test_mutation_absence_and_unexpected_file_rejected(self):
        fixture = RuntimeFixture(self.base / 'owned', self.spec())
        fixture.prepare('original')
        (fixture.root / 'cli-boundary-input.bin').write_bytes(b'wrong')
        with self.assertRaisesRegex(RuntimeError, 'mutated'):
            fixture.observe('original')
        fixture.prepare('native')
        (fixture.root / 'does-not-exist.bin').write_bytes(b'x')
        with self.assertRaisesRegex(RuntimeError, 'mutated'):
            fixture.observe('native')
        (fixture.root / 'alien').write_bytes(b'x')
        with self.assertRaisesRegex(RuntimeError, 'Unexpected'):
            fixture.prepare('another')
        fixture.cleanup(True)

    def test_failure_timeout_cleanup_requires_reaped(self):
        fixture = RuntimeFixture(self.base / 'owned', self.spec())
        fixture.prepare('timeout')
        with self.assertRaisesRegex(RuntimeError, 'reaping'):
            fixture.cleanup(False)
        self.assertTrue(fixture.root.exists())
        fixture.observe('timeout')
        fixture.cleanup(True)

    def test_manifest_rejects_escape_duplicate_prefix_bad_hash(self):
        for name in ['../escape', '/absolute', 'a/../b', 'a//b', 'a\\b', './a']:
            raw = copy.deepcopy(self.raw)
            raw['files'][0]['path'] = name
            with self.assertRaises(RuntimeError):
                self.spec(raw)
        for absent in [['cli-boundary-input.bin'], ['cli-boundary-input.bin/child']]:
            raw = copy.deepcopy(self.raw); raw['absent'] = absent
            with self.assertRaises(RuntimeError):
                self.spec(raw)
        raw = copy.deepcopy(self.raw); raw['files'][0]['sha256'] = '0' * 64
        with self.assertRaises(RuntimeError):
            self.spec(raw)

    def test_utf8_nested_name_and_symlink_rejection(self):
        raw = copy.deepcopy(self.raw); raw['files'][0]['path'] = 'données/α.bin'
        fixture = RuntimeFixture(self.base / 'owned', self.spec(raw))
        fixture.prepare('original'); fixture.observe('original')
        (fixture.root / 'link').symlink_to(self.base)
        with self.assertRaisesRegex(RuntimeError, 'symlink'):
            fixture.prepare('native')
        with self.assertRaisesRegex(RuntimeError, 'symlink'):
            fixture.cleanup(True)
        (fixture.root / 'link').unlink(); fixture.cleanup(True)

    def test_root_replacement_refused(self):
        fixture = RuntimeFixture(self.base / 'owned', self.spec())
        fixture.root.rename(self.base / 'moved')
        fixture.root.mkdir()
        with self.assertRaisesRegex(RuntimeError, 'identity'):
            fixture.prepare('original')

    def test_failed_launch_preserves_primary_and_records_secondary(self):
        for label in ['exit7', 'timeout']:
            fixture = RuntimeFixture(self.base / label, self.spec())
            primary = RuntimeError('primary launcher failure ' + label)
            secondary = {}
            snapshots = []
            def launch():
                (fixture.root / 'cli-boundary-input.bin').write_bytes(b'mutated')
                raise primary
            with self.assertRaises(RuntimeError) as caught:
                run_observed_launch(fixture, label, launch, lambda: True,
                    lambda: snapshots.append(dict(secondary)), secondary)
            self.assertIs(caught.exception, primary)
            self.assertIn('Runtime fixture mutated', secondary[label])
            self.assertEqual(snapshots[-1], secondary)
            fixture.cleanup(True)

    def test_successful_launch_mutation_fails_and_unreaped_never_observes(self):
        fixture = RuntimeFixture(self.base / 'success', self.spec())
        errors = {}
        def mutate():
            (fixture.root / 'does-not-exist.bin').write_bytes(b'bad')
            return 'success'
        with self.assertRaisesRegex(RuntimeError, 'mutated'):
            run_observed_launch(fixture, 'success', mutate, lambda: True, lambda: None, errors)
        self.assertIn('success', errors)
        # The maintained launcher is sole reaping authority; never read a live fixture.
        value = run_observed_launch(fixture, 'live', lambda: 42, lambda: False, lambda: None, errors)
        self.assertEqual(value, 42)
        self.assertNotIn('live', errors)
        self.assertFalse(any(row['phase'] == 'live-reaped-observation' for row in fixture.events))
        fixture.cleanup(True)

    def test_startup_property_and_native_contract_no_environment_guess(self):
        java = ['java', '-Xss8m', '-cp', 'classes', 'oracle.Main', 'caller-arg']
        native = ['native', 'caller-arg']
        original, translated = launch_commands(java, native, self.base / 'owned')
        self.assertEqual(original[1], '-Djava.io.tmpdir=' + str(self.base / 'owned'))
        self.assertEqual(original[2:], java[1:])
        self.assertEqual(translated[:-1], native)
        self.assertEqual(translated[-1], '--java2rust-runtime-fixture-root=' + str(self.base / 'owned'))
        self.assertEqual(java[1], '-Xss8m')


if __name__ == '__main__':
    unittest.main()
