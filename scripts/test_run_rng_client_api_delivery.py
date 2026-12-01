import copy
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = next(parent for parent in HERE.parents if (parent / 'scripts/checkpoint_support.py').is_file())
sys.path.insert(0, str(REPO / 'scripts'))
import checkpoint_support as support
spec = importlib.util.spec_from_file_location('rng_runner_draft', HERE / 'run_rng_client_api_delivery.py')
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)
baseline = runner.load_module(REPO / 'scripts/run-apache-commons-corpus.py', 'rng_baseline_guard_tests')


def outcome(code=0):
    return dict(started=True, exit_code=code, direct_child_reaped=True,
                error=None, pending_signal=None, cleanup=[])


def output(names):
    return '\n'.join('test ' + name + ' ... ok' for name in names) + '\n' + (
        'test result: ok. %d passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n' % len(names))


class Guards(unittest.TestCase):
    def test_terminal_failure_and_unreaped_rejected(self):
        for row in [dict(status='RUNNING'), dict(status='FAIL_PRESERVED', final_guards_equal=True, all_started_children_reaped=True),
                    dict(status='PASS_X', final_guards_equal=True, all_started_children_reaped=False)]:
            with self.subTest(row=row), self.assertRaises(RuntimeError):
                runner.terminal(row, passing=True)

    def test_terminal_failed_preflight_creates_no_outputs_or_children(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp); component = tmp / 'component'; component.mkdir()
            receipt = tmp / 'delta.json'; receipt.write_text('{}')
            result = component / 'RESULT.json'
            result.write_text(json.dumps(dict(status='FAIL_PRESERVED', final_guards_equal=True, all_started_children_reaped=True)))
            prefix = tmp / 'packets'
            with self.assertRaisesRegex(RuntimeError, 'Passing component'):
                runner.main(['--repo', str(REPO), '--component', str(component),
                             '--expected-component-result-sha256', runner.sha(result),
                             '--expected-cli-sha256', 'a' * 64, '--expected-regular-sha256', 'b' * 64,
                             '--out-prefix', str(prefix), '--jdk-home', str(tmp), '--rust-tools', str(tmp),
                             '--approved-recipe-delta', str(receipt), '--expected-recipe-delta-sha256', runner.sha(receipt)])
            self.assertEqual(list(tmp.glob('packets*')), [])

    def test_role_hash_and_normal_profile_are_actual_not_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            rows = {}
            for key in ('cli', 'regular-rlib'):
                path = Path(tmp) / key; path.write_text(key)
                rows[key] = dict(path=str(path), sha256=runner.sha(path), cargo_artifact=dict(profile=dict(test=False, opt_level='1', debuginfo=0)))
            expected = {key: row['sha256'] for key, row in rows.items()}
            runner.validate_roles(rows, expected)
            with self.assertRaises(RuntimeError):
                runner.validate_roles(rows, {**expected, 'cli': '0' * 64})
            Path(rows['cli']['path']).write_text('changed')
            with self.assertRaises(RuntimeError):
                runner.validate_roles(rows, expected)
            Path(rows['cli']['path']).write_text('cli')
            rows['regular-rlib']['cargo_artifact']['profile']['test'] = True
            with self.assertRaises(RuntimeError):
                runner.validate_roles(rows, expected)

    def test_exact_uncompiled_script_delta_and_compiled_dep_equality(self):
        old = {'src/lib.rs': 'compiler', 'scripts/old.py': 'old'}
        live = {**old, 'scripts/run_rng_client_api_delivery.py': 'new'}
        receipt = {'scripts/run_rng_client_api_delivery.py': {'producer': None, 'current': 'new'}}
        self.assertEqual(runner.validate_delta(old, live, {'src/lib.rs': 'compiler'}, receipt, baseline.recipe_only_path), receipt)
        with self.assertRaises(RuntimeError):
            runner.validate_delta(old, live, {'src/lib.rs': 'compiler'}, {}, baseline.recipe_only_path)
        with self.assertRaises(RuntimeError):
            runner.validate_delta(old, live, {'src/lib.rs': 'stale'}, receipt, baseline.recipe_only_path)

    def test_even_script_compiled_inputs_cannot_be_waived(self):
        path = 'scripts/included.txt'
        with self.assertRaises(RuntimeError):
            runner.validate_delta({path: 'old'}, {path: 'new'}, {path: 'old'},
                                  {path: {'producer': 'old', 'current': 'new'}}, baseline.recipe_only_path)

    def test_unlisted_fixture_change_cannot_be_waived(self):
        path = 'tests/fixtures/Nearby.java'
        with self.assertRaises(RuntimeError):
            runner.validate_delta({path: 'old', 'src/lib.rs': 'same'}, {path: 'new', 'src/lib.rs': 'same'}, {'src/lib.rs': 'same'},
                                  {path: {'producer': 'old', 'current': 'new'}}, baseline.recipe_only_path)

    def cohort(self, directory):
        # Miniature parser receipts ONLY, not claimed production evidence.
        hosts = {'host' + str(i): ['probe' + str(i)] for i in range(13)}
        hosts['host0'] = None
        units = ['unit' + str(i) for i in range(93)]
        recipe = SimpleNamespace(COHORTS={runner.COHORT: hosts}, UNIT_CONTRACTS={runner.COHORT: units})
        cargo = directory / 'cargo'; cargo.write_text('fixture Cargo identity only')
        tools = {str(cargo): runner.sha(cargo)}
        commands = []
        host_rows = {name: {'path': str(directory / (name + '-binary'))} for name in hosts}
        for label, wanted in [*hosts.items(), ('compiler-late-empty-units', units)]:
            wanted = wanted or ['probe0']
            text = output(wanted)
            (directory / (label + '.stdout')).write_text(text)
            if hosts.get(label, True) is None:
                (directory / (label + '-list.stdout')).write_text('probe0: test\n')
            command = ([str(cargo), 'test', '--offline', '--locked', '--config', 'profile.test.opt-level=0',
                        '--config', 'profile.test.debug=0', '--lib', '--', '--exact', *wanted, '--nocapture', '--test-threads=1']
                       if label == 'compiler-late-empty-units' else
                       [host_rows[label]['path'], '--exact', *wanted, '--nocapture', '--test-threads=1'])
            commands.append(dict(label=label, command=command, outcome=outcome(), guards_equal=True,
                                 verdict=json.loads(json.dumps(support.verdict(text, wanted)))))
        record = dict(status='PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE', cohort=runner.COHORT,
                      hosts=host_rows, tools=tools, environment={'RUST_MIN_STACK': '8388608'}, commands=commands)
        return record, recipe

    def test_exact_frozen_catalogue_replays_all13_and93_verdicts(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp); record, recipe = self.cohort(tmp)
            guarded = {}
            proof = runner.validate_runs(tmp, record, recipe, guarded, support)
            self.assertEqual(len(proof['native_hosts']), 13)
            self.assertEqual(len(proof['compiler_selectors']), 93)
            self.assertIn(str(tmp / 'host0-list.stdout'), guarded)
            self.assertEqual(len(guarded), 16)

    def test_forged_verdict_or_missing_selector_or_stack_override_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp); record, recipe = self.cohort(tmp)
            for change in ('stdout', 'selector', 'stack'):
                with self.subTest(change=change):
                    edited = copy.deepcopy(record)
                    if change == 'stdout':
                        (tmp / 'host1.stdout').write_text(output(['unrelated']))
                    elif change == 'selector':
                        recipe.UNIT_CONTRACTS[runner.COHORT] = recipe.UNIT_CONTRACTS[runner.COHORT][:-1]
                    else:
                        edited['commands'][0]['environment_overrides'] = {'RUST_MIN_STACK': '99999'}
                    with self.assertRaises(RuntimeError):
                        runner.validate_runs(tmp, edited, recipe, {}, support)
                    record, recipe = self.cohort(tmp)

    def test_actual_execution_command_must_match_native_and_compiler_selection(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp); record, recipe = self.cohort(tmp)
            for label in ('host1', 'compiler-late-empty-units'):
                with self.subTest(label=label):
                    forged = copy.deepcopy(record)
                    row = next(row for row in forged['commands'] if row['label'] == label)
                    row['command'] = ['unrelated-binary', '--exact', 'unrelated']
                    with self.assertRaisesRegex(RuntimeError, 'Actual cohort command'):
                        runner.validate_runs(tmp, forged, recipe, {}, support)
            forged = copy.deepcopy(record)
            second = tmp / 'different' / 'cargo'
            second.parent.mkdir(); second.write_text('second identity')
            forged['tools'][str(second)] = runner.sha(second)
            with self.assertRaisesRegex(RuntimeError, 'Unique authenticated'):
                runner.validate_runs(tmp, forged, recipe, {}, support)

    def test_output_prefix_refuses_guarded_roots_and_tracked_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp); repo = tmp / 'repo'; repo.mkdir()
            for path in [repo / root / 'nested' for root in ('src', 'scripts', 'runtime', 'tests', '.cargo')]:
                with self.subTest(path=path), self.assertRaisesRegex(RuntimeError, 'guarded source root'):
                    runner.validate_output_prefix(path, repo, ['Cargo.toml'])
            for path in (repo / 'Cargo.toml', repo / 'Cargo.toml' / 'nested'):
                with self.assertRaisesRegex(RuntimeError, 'source file'):
                    runner.validate_output_prefix(path, repo, ['Cargo.toml'])
            outside = tmp / 'packets'
            self.assertEqual(runner.validate_output_prefix(outside, repo, ['Cargo.toml']), outside.resolve())

    def test_failed_step_keeps_primary_outcome_before_raising(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp); record = {'commands': []}; saved = []
            def child(argv, cwd, env, stdout, stderr, timeout):
                stdout.write_text('partial evidence'); stderr.write_text('failure')
                return outcome(7)
            with self.assertRaisesRegex(RuntimeError, 'primary outcome retained'):
                runner.execute_step(record, 'failed', ['command'], 10, tmp, {}, tmp, {}, support,
                                    child, lambda: None, lambda: saved.append(copy.deepcopy(record)))
            self.assertEqual(record['commands'][0]['outcome']['exit_code'], 7)
            self.assertTrue(saved[0]['commands'][0]['outcome']['direct_child_reaped'])
            self.assertTrue(record['commands'][0]['guards_equal'])
            self.assertEqual((tmp / 'failed.stdout').read_text(), 'partial evidence')

    def test_post_child_guard_failure_does_not_replace_primary_outcome(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp); record = {'commands': []}; saved = []; checks = []
            def guard():
                checks.append(True)
                if len(checks) == 2:
                    raise RuntimeError('post-child drift')
            def child(argv, cwd, env, stdout, stderr, timeout):
                stdout.write_text('stdout'); stderr.write_text('stderr'); return outcome(9)
            with self.assertRaisesRegex(RuntimeError, 'post-child drift'):
                runner.execute_step(record, 'failed', ['command'], 10, tmp, {}, tmp, {}, support,
                                    child, guard, lambda: saved.append(copy.deepcopy(record)))
            self.assertEqual(saved[0]['commands'][0]['outcome']['exit_code'], 9)
            self.assertEqual(record['commands'][0]['outcome']['exit_code'], 9)


if __name__ == '__main__':
    unittest.main()
