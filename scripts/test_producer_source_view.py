"""Provenance contracts; no Cargo, Java or translator execution."""
import copy
import json
from pathlib import Path
import tempfile
import unittest
import checkpoint_support as s


class ProducerViewContracts(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.owner = self.root / 'owner'
        self.consumer = self.root / 'consumer'
        for checkpoint, recipe in [(self.owner, 'old'), (self.consumer, 'new')]:
            source = checkpoint / 'source'
            (source / 'src').mkdir(parents=True)
            (source / 'scripts').mkdir()
            (source / 'src/lib.rs').write_text('production')
            (source / 'scripts/check.py').write_text(recipe)
            s.atomic_json(checkpoint / 'SOURCE-ROWS.json', s.frozen_tree_rows(source))
        self.roles = {'cli': {'path': 'compiler'}, 'regular-rlib': {'path': 'library'}}
        self.proof = dict(source_root=str(self.owner / 'source'), roles={
            'cli': dict(dependencies={str(self.owner / 'source/src/lib.rs'): s.sha(self.owner / 'source/src/lib.rs')})})
        self.owner_result = dict(source=str(self.owner / 'source'), status='FAIL_PRESERVED', final_guards_equal=True,
            all_started_children_reaped=True, commands=[dict(label='build', outcome=dict(
                started=True, exit_code=0, direct_child_reaped=True, error=None,
                pending_signal=None, cleanup=[]))])
        for checkpoint in [self.owner, self.consumer]:
            s.atomic_json(checkpoint / 'ROLES.json', self.roles)
            s.atomic_json(checkpoint / 'DEP-INFO-PROOF.json', self.proof)
        s.atomic_json(self.owner / 'RESULT.json', self.owner_result)
        (self.owner / 'build.stdout').write_text('normal build')
        self.result = dict(producer_reuse=dict(checkpoint=str(self.owner), source=str(self.owner / 'source'),
            reviewed_delta=['scripts/check.py'], provenance=self.receipts()))

    def receipts(self):
        return s.file_rows(self.owner / p for p in
            ['RESULT.json', 'ROLES.json', 'DEP-INFO-PROOF.json', 'SOURCE-ROWS.json', 'build.stdout'])

    def view(self):
        return s.producer_source_view(self.consumer, self.result, self.roles, self.proof)

    def test_reuse_keeps_both_trees_and_failed_owner_status(self):
        view = self.view()
        self.assertEqual(view['source'], str(self.owner / 'source'))
        self.assertEqual(view['snapshot'], str(self.consumer / 'source'))
        s.guard_producer_source_view(view)
        self.assertEqual(json.loads((self.owner / 'RESULT.json').read_text())['status'], 'FAIL_PRESERVED')
        (self.consumer / 'source/scripts/check.py').write_text('drift')
        with self.assertRaises(RuntimeError): s.guard_producer_source_view(view)

    def test_refuses_missing_or_changed_receipts(self):
        for mutate in [lambda: self.result['producer_reuse']['provenance'].pop(str(self.owner / 'RESULT.json')),
                       lambda: (self.owner / 'build.stdout').write_text('changed')]:
            saved = copy.deepcopy(self.result)
            mutate()
            with self.assertRaises(RuntimeError): self.view()
            self.result = saved

    def test_exact_charset_harness_reuse_still_checks_compiled_inputs(self):
        relative = 'tests/native_charset_deferred_conversion_contracts.rs'
        for checkpoint, text in [(self.owner, 'old harness'), (self.consumer, 'public resolver')]:
            path = checkpoint / 'source' / relative
            path.parent.mkdir(exist_ok=True)
            path.write_text(text)
            s.atomic_json(checkpoint / 'SOURCE-ROWS.json', s.frozen_tree_rows(checkpoint / 'source'))
        self.result['producer_reuse']['reviewed_delta'].append(relative)
        self.result['producer_reuse']['provenance'] = self.receipts()
        self.view()
        path = self.owner / 'source' / relative
        self.proof['roles']['cli']['dependencies'][str(path)] = s.sha(path)
        s.atomic_json(self.owner / 'DEP-INFO-PROOF.json', self.proof)
        self.result['producer_reuse']['provenance'] = self.receipts()
        with self.assertRaisesRegex(RuntimeError, 'compiled input'):
            self.view()

    def test_unreviewed_test_recipe_remains_rejected(self):
        path = self.consumer / 'source/tests/another_contract.rs'
        path.parent.mkdir()
        path.write_text('unreviewed')
        s.atomic_json(self.consumer / 'SOURCE-ROWS.json', s.frozen_tree_rows(self.consumer / 'source'))
        self.result['producer_reuse']['reviewed_delta'].append('tests/another_contract.rs')
        with self.assertRaisesRegex(RuntimeError, 'recipe-only delta'):
            self.view()

    def test_refuses_compiled_input_even_when_declared_recipe(self):
        (self.consumer / 'source/src/lib.rs').write_text('different compiler')
        s.atomic_json(self.consumer / 'SOURCE-ROWS.json', s.frozen_tree_rows(self.consumer / 'source'))
        self.result['producer_reuse']['reviewed_delta'] += ['src/lib.rs']
        with self.assertRaises(RuntimeError): self.view()

    def test_refuses_compiled_include_under_scripts(self):
        path = self.owner / 'source/scripts/check.py'
        self.proof['roles']['cli']['dependencies'][str(path)] = s.sha(path)
        s.atomic_json(self.owner / 'DEP-INFO-PROOF.json', self.proof)
        self.result['producer_reuse']['provenance'] = self.receipts()
        with self.assertRaisesRegex(RuntimeError, 'compiled input'): self.view()

    def test_refuses_false_origin_undeclared_delta_and_swapped_roles(self):
        for key, value in [('source', str(self.consumer / 'source')), ('reviewed_delta', [])]:
            saved = copy.deepcopy(self.result)
            self.result['producer_reuse'][key] = value
            with self.assertRaises(RuntimeError): self.view()
            self.result = saved
        self.roles['cli']['path'] = 'another compiler'
        with self.assertRaises(RuntimeError): self.view()

    def test_refuses_nonterminal_or_failed_build_owner(self):
        for key in ['final_guards_equal', 'all_started_children_reaped']:
            changed = copy.deepcopy(self.owner_result)
            changed[key] = False
            s.atomic_json(self.owner / 'RESULT.json', changed)
            self.result['producer_reuse']['provenance'] = self.receipts()
            with self.assertRaises(RuntimeError): self.view()
        changed = copy.deepcopy(self.owner_result)
        changed['commands'][0]['outcome']['exit_code'] = 1
        s.atomic_json(self.owner / 'RESULT.json', changed)
        self.result['producer_reuse']['provenance'] = self.receipts()
        with self.assertRaises(RuntimeError): self.view()

    def test_nonreuse_requires_matching_proof_root(self):
        self.result = {}
        with self.assertRaises(RuntimeError): self.view()
        view = s.producer_source_view(self.owner, self.owner_result, self.roles, self.proof)
        s.guard_producer_source_view(view)


if __name__ == '__main__':
    unittest.main()
