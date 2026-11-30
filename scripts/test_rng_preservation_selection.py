"""Pure receipt-protocol controls; no translator, Rust compiler or Java execution."""
import copy
import importlib.util
import json
from pathlib import Path
import re
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('preservation_candidate', HERE / 'verify_rng_client_api_delivery.py')
candidate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(candidate)
from checkpoint_support import lifecycle_ok, verdict


class PreservationSelection(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cohorts = candidate.preservation_cohorts()

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='rng-preservation-protocol-', dir='/tmp')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.real_repo = candidate.REPO
        self.maintained = self.root / 'maintained'
        self.maintained.mkdir()
        repo_patch = patch.object(candidate, 'REPO', self.maintained)
        repo_patch.start(); self.addCleanup(repo_patch.stop)
        # Fixture-only miniature authority, never a production lookup override.
        paths_patch = patch('checkpoint_support.source_paths', lambda root: sorted(
            path.relative_to(root).as_posix() for path in root.rglob('*') if path.is_file()))
        paths_patch.start(); self.addCleanup(paths_patch.stop)

    def fixture(self, cohort='native-rng-retained-varargs'):
        source = self.root / 'source'
        source.mkdir()
        rows = {}
        roles = {}
        for name in ('cli', 'regular-rlib'):
            path = self.root / name
            path.write_bytes(b'protocol-only fixture artifact, never executable')
            roles[name] = dict(path=str(path), sha256=candidate.file_sha(path))
        result = dict(status='PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE', cohort=cohort,
                      source=str(source), roles=roles, hosts={}, commands=[], environment={'RUST_MIN_STACK':'8388608'})
        outcome = dict(started=True, exit_code=0, direct_child_reaped=True, error=None,
                       pending_signal=None, cleanup=[dict(terminal_reaped=True)])
        def command(label, argv, **kwargs):
            row = dict(label=label, command=argv, outcome=copy.deepcopy(outcome), guards_equal=True, **kwargs)
            result['commands'].append(row)
            return row
        for host, selection in self.cohorts[cohort].items():
            relative = 'tests/'+host+'.rs'
            maintained = self.maintained / relative
            maintained.parent.mkdir(parents=True, exist_ok=True)
            maintained.write_bytes((self.real_repo / relative).read_bytes())
            test = source / relative
            test.parent.mkdir(exist_ok=True)
            test.write_bytes(maintained.read_bytes())
            rows[relative] = candidate.file_sha(test)
            executable = self.root / host
            executable.write_bytes(b'protocol fixture host bytes, not run')
            result['hosts'][host] = dict(path=str(executable), sha256=candidate.file_sha(executable))
            command(host+'-build', ['rustc','--test',str(test),'--crate-name',host,
                                   '--extern','new_java2rust='+roles['regular-rlib']['path'],'-o',str(executable)])
            command(host+'-list', [str(executable),'--list'])
            names = sorted(set(re.findall(r'#\[test\]\s*fn\s+(\w+)', maintained.read_text())))
            self.assertTrue(names, host)
            (self.root / (host+'-list.stdout')).write_text(''.join(name+': test\n' for name in names))
            wanted = names if selection is None else list(selection)
            text = ''.join('test '+name+' ... ok\n' for name in sorted(wanted))
            text += f'test result: ok. {len(wanted)} passed; 0 failed; 0 ignored;\n'
            (self.root / (host+'.stdout')).write_text(text)
            (self.root / (host+'.stderr')).write_text('')
            command(host, [str(executable),'--exact',*wanted,'--nocapture','--test-threads=1'],
                    verdict=verdict(text,wanted))
        for relative in ('tests/common/mod.rs', 'tests/fixtures/ProtocolProbe.java'):
            original = self.maintained / relative
            original.parent.mkdir(parents=True, exist_ok=True)
            original.write_text('// miniature maintained receipt test input, not executed\n')
            retained = source / relative
            retained.parent.mkdir(parents=True, exist_ok=True)
            retained.write_bytes(original.read_bytes())
            rows[relative] = candidate.file_sha(retained)
        (self.root / 'SOURCE-ROWS.json').write_text(json.dumps(rows))
        return json.loads(json.dumps(result))

    def inspect(self, record):
        guarded = {}
        observed = candidate.preservation_test_selection(record, self.root, guarded, lifecycle_ok, self.cohorts)
        candidate.check_file_guards(guarded)
        return observed, guarded

    def test_real_selection_shared_receipt_covers_only_actual_contracts(self):
        record = self.fixture()
        observed, guarded = self.inspect(record)
        for label in candidate.PRESERVATION_TESTS:
            candidate.require_preservation_coverage(label, observed)
        self.assertIn(str(self.root / 'statistics_lowering_contracts.stdout'), guarded)
        self.assertIn(str(self.root / 'source/tests/statistics_lowering_contracts.rs'), guarded)
        self.assertIn(record['roles']['regular-rlib']['path'], guarded)

    def test_unrelated_pass_reused_for_six_labels_is_rejected(self):
        observed, _ = self.inspect(self.fixture('native-cli-static-field-trace'))
        for label in candidate.PRESERVATION_TESTS:
            with self.subTest(label=label), self.assertRaises(RuntimeError):
                candidate.require_preservation_coverage(label, observed)

    def test_missing_and_forged_cohort_are_rejected(self):
        record = self.fixture()
        for changed in (None, 'not-a-real-cohort', 'native-cli-character-capture-preservation'):
            other = copy.deepcopy(record); other['cohort'] = changed
            with self.subTest(cohort=changed), self.assertRaises(RuntimeError): self.inspect(other)

    def test_forged_actual_selector_command_is_rejected(self):
        record = self.fixture()
        run = next(row for row in record['commands'] if row['label']=='numbers_contracts')
        run['command'][2] = 'unrelated_test'
        with self.assertRaises(RuntimeError): self.inspect(record)

    def test_reported_pass_does_not_override_actual_stdout(self):
        record = self.fixture()
        path = self.root / 'numbers_contracts.stdout'
        path.write_text(path.read_text().replace(' ... ok',' ... FAILED',1))
        with self.assertRaises(RuntimeError): self.inspect(record)

    def test_missing_catalogue_or_stale_host_is_rejected(self):
        record = self.fixture()
        missing = copy.deepcopy(record)
        missing['commands'] = [row for row in missing['commands'] if row['label']!='numbers_contracts-list']
        with self.assertRaises(RuntimeError): self.inspect(missing)
        Path(record['hosts']['numbers_contracts']['path']).write_bytes(b'changed host')
        with self.assertRaises(RuntimeError): self.inspect(record)

    def test_changed_test_body_with_same_names_is_rejected(self):
        record = self.fixture()
        path = self.root / 'source/tests/numbers_contracts.rs'
        path.write_text(path.read_text()+'\n// stale/changed contract SOURCE\n')
        rows = json.loads((self.root / 'SOURCE-ROWS.json').read_text())
        rows['tests/numbers_contracts.rs'] = candidate.file_sha(path)
        (self.root / 'SOURCE-ROWS.json').write_text(json.dumps(rows))
        with self.assertRaises(RuntimeError): self.inspect(record)

    def test_changed_common_or_java_fixture_with_matching_manifest_is_rejected(self):
        record = self.fixture()
        manifest_path = self.root / 'SOURCE-ROWS.json'
        original_manifest = manifest_path.read_bytes()
        for relative in ('tests/common/mod.rs', 'tests/fixtures/ProtocolProbe.java'):
            with self.subTest(relative=relative):
                path = self.root / 'source' / relative
                original = path.read_bytes()
                path.write_bytes(original+b'// counterfeit helper or fixture body\n')
                rows = json.loads(original_manifest)
                rows[relative] = candidate.file_sha(path)
                manifest_path.write_text(json.dumps(rows))
                with self.assertRaises(RuntimeError): self.inspect(record)
                path.write_bytes(original); manifest_path.write_bytes(original_manifest)

    def test_old_frozen_fixture_does_not_match_changed_maintained_fixture(self):
        record = self.fixture()
        path = self.maintained / 'tests/fixtures/ProtocolProbe.java'
        path.write_text('// changed current assertion input; host names stayed the same\n')
        with self.assertRaises(RuntimeError): self.inspect(record)

    def test_wrong_rlib_build_binding_is_rejected(self):
        record = self.fixture()
        build = next(row for row in record['commands'] if row['label']=='numbers_contracts-build')
        build['command'][build['command'].index('--extern')+1] = 'new_java2rust=/unrelated/lib.rlib'
        with self.assertRaises(RuntimeError): self.inspect(record)

    def test_stale_normal_artifact_is_rejected(self):
        record = self.fixture()
        Path(record['roles']['regular-rlib']['path']).write_bytes(b'changed regular artifact')
        with self.assertRaises(RuntimeError): self.inspect(record)

    def test_expected_role_text_in_nonextern_flag_does_not_bind_rlib(self):
        record = self.fixture()
        build = next(row for row in record['commands'] if row['label']=='numbers_contracts-build')
        expected = 'new_java2rust='+record['roles']['regular-rlib']['path']
        build['command'][build['command'].index('--extern')+1] = 'new_java2rust=/unrelated/lib.rlib'
        build['command'].extend(['--cfg',expected])
        with self.assertRaises(RuntimeError): self.inspect(record)

    def test_actual_environment_uses_top_record_and_overrides(self):
        record = self.fixture()
        self.inspect(record)  # Actual receipt schema has no command.environment.
        run = next(row for row in record['commands'] if row['label']=='numbers_contracts')
        run['environment_overrides'] = {'RUST_MIN_STACK':'8388607'}
        with self.assertRaises(RuntimeError): self.inspect(record)


if __name__ == '__main__': unittest.main()
