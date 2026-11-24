"""Audit driver receipt contracts. No Cargo/JDK/translator commands are launched."""
import sys
sys.dont_write_bytecode = True
import copy
import importlib.util
from pathlib import Path
import tempfile
import unittest

_spec = importlib.util.spec_from_file_location('commons_audit_driver', Path(__file__).with_name('audit-commons-cli-jvm.py'))
driver = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(driver)


def cargo_rows():
    base = {'manifest_path': '/source/Cargo.toml', 'package_id': 'path+file:///source#new-java2rust@0.1.0',
            'profile': {'test': False, 'opt_level': '0', 'debuginfo': 0}}
    return [{**base, 'target': {'name': 'new-java2rust', 'kind': ['bin'], 'crate_types': ['bin']},
             'executable': '/target/debug/new-java2rust', 'filenames': ['/target/debug/new-java2rust']},
            {**base, 'target': {'name': 'new_java2rust', 'kind': ['lib'], 'crate_types': ['lib']},
             'executable': None, 'filenames': ['/target/debug/libnew_java2rust.rlib', '/target/debug/libnew_java2rust.rmeta']}]


def report_fixture():
    java = {f'/pin/src/main/java/C{i}.java': 'a' * 64 for i in range(26)}
    source = next(iter(java))
    report = {'schema': 1, 'tier': 'jvm_callback_lowering_inspection', 'status': 'complete_with_frontiers',
              'whole_cli_accepted': False, 'rust_compilation': 'not_attempted', 'behavioral_parity': 'not_attempted',
              'final_inputs_unchanged': True, 'global_diagnostics': [], 'metadata_dependencies': {},
              'non_callback_frontiers': [], 'timings_ms': {},
              'sources': [{'path': p, 'raw_sha256': h, 'encoding': 'UTF-8'} for p, h in java.items()],
              'definitions': {f'package.C{i}': 'b' * 64 for i in range(32)}, 'rows': []}
    for i in range(420):
        stages = {name: {'status': 'ok', 'diagnostics': [], 'not_attempted_reason': None} for name in driver.STAGES}
        if i == 0:
            stages['planning'] = {'status': 'frontier', 'diagnostics': [{'code': 'test_frontier', 'detail': 'unsupported original operation'}], 'not_attempted_reason': None}
            stages['lowering'] = {'status': 'not_attempted', 'diagnostics': [], 'not_attempted_reason': 'blocked by planning'}
        report['rows'].append({'id': i, 'source': source, 'raw_sha256': java[source], 'encoding': 'UTF-8',
                               'stages': stages,
                               'callers': [{'binary_name': 'package.C0', 'method_name': 'm', 'method_descriptor': '()V', 'bci': i}]})
    for i in range(3):
        report['rows'][i]['callers'].append({'binary_name': 'package.C0', 'method_name': 'other', 'method_descriptor': '()V', 'bci': i})
    return report, java


class AuditDriverContracts(unittest.TestCase):
    def test_normal_roles_refuse_libtest_package_or_ambiguous_rlib(self):
        rows = cargo_rows()
        cli, library, rlib = driver.normal_roles(rows, '/source/Cargo.toml')
        self.assertEqual(rlib, '/target/debug/libnew_java2rust.rlib')
        self.assertIsNone(library['executable'])
        for mutate in ['libtest', 'package', 'profile', 'duplicate', 'extra_rlib']:
            broken = copy.deepcopy(rows)
            if mutate == 'libtest': broken[1]['profile']['test'] = True
            if mutate == 'package': broken[1]['package_id'] = 'different-package'
            if mutate == 'profile': broken[1]['profile']['opt_level'] = '1'
            if mutate == 'duplicate': broken.append(copy.deepcopy(broken[1]))
            if mutate == 'extra_rlib': broken[1]['filenames'].append('/other.rlib')
            with self.subTest(mutate=mutate), self.assertRaises(RuntimeError):
                driver.normal_roles(broken, '/source/Cargo.toml')

    def test_complete_frontier_exit_one_is_diagnostic_not_acceptance(self):
        report, java = report_fixture()
        verdict = driver.validate_report(report, java, 1)
        self.assertEqual(verdict['callbacks'], 420)
        self.assertEqual(verdict['physical_callers'], 423)
        self.assertFalse(verdict['whole_cli_accepted'])
        with self.assertRaises(RuntimeError): driver.validate_report(report, java, 0)

    def test_global_failure_or_scope_claim_cannot_pass(self):
        report, java = report_fixture()
        for key, value in [('status', 'global_failure'), ('final_inputs_unchanged', False),
                           ('whole_cli_accepted', True), ('rust_compilation', 'passed'),
                           ('global_diagnostics', [{'code': 'failure'}]), ('metadata_dependencies', {'/dep.jar': 'a' * 64})]:
            broken = copy.deepcopy(report)
            broken[key] = value
            with self.subTest(key=key), self.assertRaises(RuntimeError): driver.validate_report(broken, java, 1)

    def test_missing_rows_callers_and_stages_cannot_pass(self):
        report, java = report_fixture()
        for mutate in ['row', 'duplicate_id', 'caller', 'duplicate_caller', 'source', 'stage']:
            broken = copy.deepcopy(report)
            if mutate == 'row': broken['rows'].pop()
            if mutate == 'duplicate_id': broken['rows'][1]['id'] = 0
            if mutate == 'caller': broken['rows'][0]['callers'].pop()
            if mutate == 'duplicate_caller': broken['rows'][1]['callers'][0] = broken['rows'][0]['callers'][0]
            if mutate == 'source': broken['sources'][0]['raw_sha256'] = 'c' * 64
            if mutate == 'stage': broken['rows'][0]['stages'].pop('lowering')
            with self.subTest(mutate=mutate), self.assertRaises(RuntimeError): driver.validate_report(broken, java, 1)

    def test_clean_summary_must_match_actual_stage_inventory(self):
        report, java = report_fixture()
        report['status'] = 'complete_without_detected_frontiers'
        with self.assertRaises(RuntimeError): driver.validate_report(report, java, 0)
        for stage in report['rows'][0]['stages'].values():
            stage.update(status='ok', diagnostics=[], not_attempted_reason=None)
        self.assertEqual(driver.validate_report(report, java, 0)['diagnostic_status'], report['status'])

    def test_stage_status_cannot_hide_diagnostics_or_missing_blockers(self):
        report, java = report_fixture()
        for mutate in ['ok_error', 'ok_reason', 'frontier_empty', 'frontier_reason', 'not_attempted_none', 'not_attempted_blank', 'missing_diagnostics']:
            broken = copy.deepcopy(report)
            stages = broken['rows'][0]['stages']
            if mutate == 'ok_error': stages['selection']['diagnostics'] = [{'code': 'jvm_lowered_compile_error', 'detail': 'failed'}]
            if mutate == 'ok_reason': stages['selection']['not_attempted_reason'] = 'not actually selected'
            if mutate == 'frontier_empty': stages['planning']['diagnostics'] = []
            if mutate == 'frontier_reason': stages['planning']['not_attempted_reason'] = 'pending'
            if mutate == 'not_attempted_none': stages['lowering']['not_attempted_reason'] = None
            if mutate == 'not_attempted_blank': stages['lowering']['not_attempted_reason'] = '  '
            if mutate == 'missing_diagnostics': stages['selection'].pop('diagnostics')
            with self.subTest(mutate=mutate), self.assertRaises(RuntimeError):
                driver.validate_report(broken, java, 1)

    def test_clean_status_cannot_hide_compile_error_diagnostics(self):
        report, java = report_fixture()
        report['status'] = 'complete_without_detected_frontiers'
        for stage in report['rows'][0]['stages'].values():
            stage.update(status='ok', diagnostics=[], not_attempted_reason=None)
        report['rows'][0]['stages']['lowering']['diagnostics'] = [{'code': 'jvm_lowered_compile_error', 'detail': 'failed'}]
        with self.assertRaises(RuntimeError): driver.validate_report(report, java, 0)

    def test_caller_binary_must_belong_to_expected_definition_closure(self):
        report, java = report_fixture()
        report['rows'][0]['callers'][0]['binary_name'] = 'foreign.SameLookingCaller'
        with self.assertRaises(RuntimeError): driver.validate_report(report, java, 1)

    def test_production_resources_and_dependencies_are_not_assumed_absent(self):
        with tempfile.TemporaryDirectory() as tmp:
            pin = Path(tmp)
            java = pin / 'src/main/java'
            java.mkdir(parents=True)
            for i in range(26): (java / f'C{i}.java').write_text(f'class C{i} {{}}')
            (java / 'overview.html').write_text('documentation')
            (pin / 'pom.xml').write_text('<project xmlns="http://maven.apache.org/POM/4.0.0"><dependencies><dependency><groupId>test</groupId><artifactId>test</artifactId><scope>test</scope></dependency></dependencies></project>')
            census = driver.production_census(pin)
            self.assertEqual(len(census['other_production_files']), 1)
            self.assertEqual(census['runtime_resources'], {})
            resources = pin / 'src/main/resources'
            resources.mkdir()
            (resources / 'required.properties').write_text('required=true')
            with self.assertRaises(RuntimeError): driver.production_census(pin)


if __name__ == '__main__':
    unittest.main()
