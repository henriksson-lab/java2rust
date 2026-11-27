"""Pure delivery manifest contracts; no Cargo/JVM/translator commands run."""
import sys
sys.dont_write_bytecode = True
import copy
import contextlib
import io
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

_spec = importlib.util.spec_from_file_location('component_delivery', Path(__file__).with_name('verify-jvm-component-delivery.py'))
driver = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(driver)


class FunctionalBundleContracts(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        self.primary = root / 'source'
        self.primary.mkdir()
        source = self.primary / 'Source.java'
        source.write_text('// source')
        self.rows = {'Source.java': driver.support.sha(source)}
        self.output = root / 'bundle'
        self.output.mkdir()
        (self.output / 'component.rs').write_text('// component')
        self.path = self.output / 'component-manifest.json'
        callbacks = [{'id': n} for n in range(5)]
        self.manifest = {
            'schema': 1, 'scope': 'all_callbacks',
            'status': 'generated_all_callbacks_not_execution_acceptance',
            'final_inputs_unchanged': True, 'whole_cli_accepted': False,
            'non_callback_frontiers': [], 'unbound_callbacks': [],
            'callbacks': callbacks, 'selected_callbacks': copy.deepcopy(callbacks),
            'sources': [{'path': str(source), 'raw_sha256': self.rows['Source.java']}],
            'component_sha256': driver.support.sha(self.output / 'component.rs'),
            'definitions': {'generated.Factory': 'd' * 64}, 'assets': {},
            'functional_bodies': [{
                'source': str(source), 'source_sha256': 'c' * 64,
                'original_range': {'start': 0, 'end': 1},
                'body_operation': 5, 'selected': True,
                'factory_class': 'generated.Factory', 'factory_method': 'create',
                'factory_descriptor': '()Ljava/util/function/Consumer;'}],
        }

    def validate(self, expected=1):
        self.path.write_text(json.dumps(self.manifest))
        return driver.validate_bundle(self.path, self.primary, self.rows, 5, expected)

    def test_complete_functional_all_and_optional_census(self):
        self.validate()
        self.validate(None)
        # The functional source hash is decoded UTF8, not the source raw-byte hash.
        self.assertNotEqual(self.manifest['functional_bodies'][0]['source_sha256'], self.rows['Source.java'])

    def test_explicit_zero_and_additional_functional_census(self):
        self.manifest['functional_bodies'] = []
        self.validate(0)
        with self.assertRaisesRegex(RuntimeError, 'count'):
            self.validate(1)

    def test_missing_or_nonlist_inventory_rejected(self):
        for value in (None, {}, 'missing'):
            with self.subTest(value=value):
                self.manifest['functional_bodies'] = value
                with self.assertRaisesRegex(RuntimeError, 'inventory'):
                    self.validate(None)
        del self.manifest['functional_bodies']
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.validate(None)

    def test_unbound_and_truthy_selection_rejected(self):
        for value in (False, 1, 'true', None):
            with self.subTest(value=value):
                self.manifest['functional_bodies'][0]['selected'] = value
                with self.assertRaisesRegex(RuntimeError, 'unselected'):
                    self.validate()

    def test_operation_identity_unique_and_distinct_from_core(self):
        for value in (-1, True, '5', 0):
            with self.subTest(value=value):
                self.manifest['functional_bodies'][0]['body_operation'] = value
                with self.assertRaisesRegex(RuntimeError, 'operation identity'):
                    self.validate()
        self.manifest['functional_bodies'][0]['body_operation'] = 5
        self.manifest['functional_bodies'].append(copy.deepcopy(self.manifest['functional_bodies'][0]))
        with self.assertRaisesRegex(RuntimeError, 'operation identity'):
            self.validate(2)

    def test_source_must_be_in_exact_census(self):
        self.manifest['functional_bodies'][0]['source'] = str(self.primary / 'Foreign.java')
        with self.assertRaisesRegex(RuntimeError, 'source'):
            self.validate()

    def test_factory_must_be_complete_and_owned(self):
        body = self.manifest['functional_bodies'][0]
        for field in ('factory_class', 'factory_method', 'factory_descriptor'):
            old = body[field]
            body[field] = ''
            with self.subTest(field=field), self.assertRaisesRegex(RuntimeError, 'factory identity'):
                self.validate()
            body[field] = old
        body['factory_class'] = 'foreign.Factory'
        with self.assertRaisesRegex(RuntimeError, 'owned definitions'):
            self.validate()

    def test_expected_functional_option_defaults_and_nonnegative(self):
        args = ['--' + key + '=unused' for key in ('root', 'workspace', 'cargo-home', 'jdk-home', 'fixture')]
        self.assertIsNone(driver.arguments(args).expected_functional_bodies)
        self.assertEqual(driver.arguments(args + ['--expected-functional-bodies=0']).expected_functional_bodies, 0)
        self.assertEqual(driver.arguments(args + ['--expected-functional-bodies=1']).expected_functional_bodies, 1)
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            driver.arguments(args + ['--expected-functional-bodies=-1'])


if __name__ == '__main__':
    unittest.main()
