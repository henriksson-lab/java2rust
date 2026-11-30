"""Recipe classification cannot waive authenticated compiler dependencies."""
import importlib.util
from pathlib import Path
import unittest


spec = importlib.util.spec_from_file_location(
    'corpus_recipe_runner', Path(__file__).with_name('run-apache-commons-corpus.py'))
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class RecipeDeltaContracts(unittest.TestCase):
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


if __name__ == '__main__':
    unittest.main()
