"""Recipe classification cannot waive authenticated compiler dependencies."""
import importlib.util
from pathlib import Path
import unittest


spec = importlib.util.spec_from_file_location(
    'corpus_recipe_runner', Path(__file__).with_name('run-apache-commons-corpus.py'))
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class RecipeDeltaContracts(unittest.TestCase):
    def test_charset_harness_recipes_cannot_waive_compiled_dependencies(self):
        for path in ('tests/native_charset_deferred_conversion_contracts.rs',
                     'tests/string_charset_contracts.rs'):
            self.assertTrue(runner.recipe_only_path(path, {}))
            self.assertFalse(runner.recipe_only_path(path, {path: 'compiled digest'}))
        self.assertFalse(runner.recipe_only_path('tests/native_charset_contracts.rs', {}))

    def test_only_exact_reviewed_standalone_recipe_is_allowed(self):
        self.assertTrue(runner.recipe_only_path(
            'tests/owning_source_producer_ingress_contracts.rs', {}))
        for path in ('tests/common/mod.rs', 'tests/another_contract.rs',
                     'tests/fixtures/OwningProducerIngressProbe.java',
                     'src/lib.rs', 'runtime/java-math/src/lib.rs',
                     'Cargo.toml', 'Cargo.lock'):
            self.assertFalse(runner.recipe_only_path(path, {}), path)

    def test_compiled_dependency_always_prevents_recipe_reuse(self):
        for path in ('scripts/recipe.py', 'docs/checkpoint.txt', 'HANDOVER.txt',
                     'tests/owning_source_producer_ingress_contracts.rs'):
            self.assertFalse(runner.recipe_only_path(path, {path: 'recorded digest'}), path)

    def test_existing_script_and_document_recipes_remain_allowed(self):
        for path in ('scripts/recipe.py', 'docs/checkpoint.txt', 'HANDOVER.txt'):
            self.assertTrue(runner.recipe_only_path(path, {}), path)

    def test_rng_observer_recipes_require_exact_paths_and_uncompiled_inputs(self):
        directory = 'tests/corpus/rng/client-api-acceptance/'
        for name in ('ClientApiScalarOracle.java', 'client_api_scalar.rs',
                     'ClientApiStreamOracle.java', 'client_api_stream.rs',
                     'ClientApiProviderOracle.java', 'client_api_provider.rs'):
            path = directory + name
            self.assertTrue(runner.recipe_only_path(path, {}), path)
            self.assertFalse(runner.recipe_only_path(path, {path: 'compiled digest'}), path)
        for path in (directory + 'AnotherOracle.java',
                     directory + 'UniformRandomProvider.java',
                     'tests/fixtures/ClientApiScalarOracle.java',
                     'tests/corpus/rng/other/client_api_scalar.rs'):
            self.assertFalse(runner.recipe_only_path(path, {}), path)


if __name__ == '__main__':
    unittest.main()
