"""Audit driver receipt contracts. No Cargo/JDK/translator commands are launched."""
import sys
sys.dont_write_bytecode = True
import copy
import contextlib
import io
import importlib.util
from pathlib import Path
import tempfile
import unittest

_spec = importlib.util.spec_from_file_location('commons_audit_driver', Path(__file__).with_name('audit-commons-cli-jvm.py'))
driver = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(driver)


def cargo_rows(opt_level='0'):
    base = {'manifest_path': '/source/Cargo.toml', 'package_id': 'path+file:///source#new-java2rust@0.1.0',
            'profile': {'test': False, 'opt_level': opt_level, 'debuginfo': 0,
                        'debug_assertions': True, 'overflow_checks': True}}
    return [{**base, 'profile': dict(base['profile']), 'target': {'name': 'new-java2rust', 'kind': ['bin'], 'crate_types': ['bin']},
             'executable': '/target/debug/new-java2rust', 'filenames': ['/target/debug/new-java2rust']},
            {**base, 'profile': dict(base['profile']), 'target': {'name': 'new_java2rust', 'kind': ['lib'], 'crate_types': ['lib']},
             'executable': None, 'filenames': ['/target/debug/libnew_java2rust.rlib', '/target/debug/libnew_java2rust.rmeta']}]


def report_fixture():
    java = {f'/pin/src/main/java/C{i}.java': 'a' * 64 for i in range(26)}
    source = next(iter(java))
    report = {'schema': 1, 'tier': 'jvm_callback_lowering_inspection', 'status': 'complete_with_frontiers',
              'whole_cli_accepted': False, 'rust_compilation': 'not_attempted', 'behavioral_parity': 'not_attempted',
              'final_inputs_unchanged': True, 'global_diagnostics': [], 'metadata_dependencies': {},
              'non_callback_frontiers': [], 'timings_ms': {}, 'functional_definitions': {}, 'functional_bodies': [],
              'sources': [{'path': p, 'raw_sha256': h, 'encoding': 'UTF-8'} for p, h in java.items()],
              'definitions': {name: 'b' * 64 for name in driver.CLI_SOURCE_DEFINITIONS}, 'rows': []}
    for i in range(420):
        stages = {name: {'status': 'ok', 'diagnostics': [], 'not_attempted_reason': None} for name in driver.STAGES}
        if i == 0:
            stages['planning'] = {'status': 'frontier', 'diagnostics': [{'code': 'test_frontier', 'detail': 'unsupported original operation'}], 'not_attempted_reason': None}
            stages['lowering'] = {'status': 'not_attempted', 'diagnostics': [], 'not_attempted_reason': 'blocked by planning'}
        report['rows'].append({'id': i, 'source': source, 'raw_sha256': java[source], 'encoding': 'UTF-8',
                               'stages': stages, 'functional_operations': [], 'original_range': {'start': i*10, 'end': i*10+10},
                               'callers': [{'binary_name': 'org.apache.commons.cli.Option', 'method_name': 'm', 'method_descriptor': '()V', 'bci': i}]})
    for i in range(3):
        report['rows'][i]['callers'].append({'binary_name': 'org.apache.commons.cli.Option', 'method_name': 'other', 'method_descriptor': '()V', 'bci': i})
    return report, java


def functional_report_fixture():
    report, java = report_fixture()
    binary = 'java2rust.generated.FunctionalFactory1'
    source = report['rows'][1]['source']
    record = {'source': source, 'raw_sha256': java[source],
              'original_range': {'start': 11, 'end': 19}, 'site_identity': 'actual-site',
              'body_operation': 420,
              'callers': [{'binary_name': binary, 'method_name': 'delegate', 'method_descriptor': '(Ljava/lang/Object;)V', 'bci': 7}]}
    report['definitions'][binary] = 'c' * 64
    report['mechanical_definitions'] = {binary: 'c' * 64}
    report['functional_definitions'] = {binary: [record]}
    report['rows'][1]['functional_operations'] = [420]
    report['functional_bodies'] = [{'root_callback': 1, 'body_operation': 420, 'definition_binary': binary,
                                    **{k:record[k] for k in ('source', 'raw_sha256', 'original_range')},
                                    'stages': {phase: {'status': 'ok', 'diagnostics': [], 'not_attempted_reason': None}
                                               for phase in ('planning', 'metadata', 'binding', 'lowering')}}]
    return report, java


class AuditDriverContracts(unittest.TestCase):
    def test_functional_factory_definitions_and_lowered_body_are_separate_evidence(self):
        report, java = functional_report_fixture()
        # One cast helper AND a separately authenticated functional factory.
        report['definitions']['java2rust.generated.CheckedReferenceCasts'] = 'd' * 64
        report['mechanical_definitions']['java2rust.generated.CheckedReferenceCasts'] = 'd' * 64
        verdict = driver.validate_report(report, java, 1)
        self.assertEqual(verdict['functional_bodies'], 1)
        wrong = copy.deepcopy(report)
        wrong['functional_definitions'] = {}
        with self.assertRaises(RuntimeError): driver.validate_report(wrong, java, 1)

    def test_root_cannot_hide_missing_or_failed_functional_body(self):
        report, java = functional_report_fixture()
        for phase in ('planning', 'metadata', 'binding', 'lowering'):
            with self.subTest(phase=phase):
                wrong = copy.deepcopy(report)
                wrong['functional_bodies'][0]['stages'][phase] = {
                    'status': 'frontier', 'diagnostics': [{'code': 'child', 'detail': 'actual failure'}],
                    'not_attempted_reason': None}
                with self.assertRaises(RuntimeError): driver.validate_report(wrong, java, 1)
                wrong['rows'][1]['stages'][phase] = copy.deepcopy(wrong['functional_bodies'][0]['stages'][phase])
                driver.validate_report(wrong, java, 1)
        wrong = copy.deepcopy(report)
        wrong['functional_bodies'] = []
        with self.assertRaises(RuntimeError): driver.validate_report(wrong, java, 1)
        wrong = copy.deepcopy(report)
        wrong['rows'][1]['functional_operations'] = []
        with self.assertRaises(RuntimeError): driver.validate_report(wrong, java, 1)

    def test_functional_operation_alias_foreign_source_and_wrong_caller_are_rejected(self):
        report, java = functional_report_fixture()
        for mutation in ('alias', 'source', 'caller', 'hash', 'original_id'):
            wrong = copy.deepcopy(report)
            binary = next(iter(wrong['functional_definitions']))
            record = wrong['functional_definitions'][binary][0]
            if mutation == 'alias': wrong['functional_definitions'][binary].append(copy.deepcopy(record))
            if mutation == 'source': record['source'] = '/foreign/File.java'
            if mutation == 'caller': record['callers'][0]['binary_name'] = 'org.apache.commons.cli.Option'
            if mutation == 'hash': record['raw_sha256'] = 'f' * 64
            if mutation == 'original_id': record['body_operation'] = 1
            with self.subTest(mutation=mutation), self.assertRaises(RuntimeError):
                driver.validate_report(wrong, java, 1)

    def test_mechanical_definition_cannot_replace_or_hide_an_original(self):
        report, java = report_fixture()
        helper = 'java2rust.generated.CheckedReferenceCasts'
        report['definitions'][helper] = 'c' * 64
        report['mechanical_definitions'] = {helper: 'c' * 64}
        driver.validate_report(report, java, 1)
        wrong = copy.deepcopy(report)
        del wrong['definitions']['org.apache.commons.cli.Option']
        wrong['definitions']['unrelated.Replacement'] = 'b' * 64
        with self.assertRaises(RuntimeError): driver.validate_report(wrong, java, 1)
        wrong = copy.deepcopy(report)
        wrong['mechanical_definitions'][helper] = 'd' * 64
        with self.assertRaises(RuntimeError): driver.validate_report(wrong, java, 1)
        wrong = copy.deepcopy(report)
        wrong['mechanical_definitions'] = {'org.apache.commons.cli.Option': 'b' * 64}
        with self.assertRaises(RuntimeError): driver.validate_report(wrong, java, 1)
        wrong = copy.deepcopy(report)
        wrong['mechanical_definitions'] = {}
        with self.assertRaises(RuntimeError): driver.validate_report(wrong, java, 1)

    def test_producer_opt_level_is_explicit_and_finite(self):
        base = ['--root', '/source', '--workspace', '/fresh', '--cargo-home', '/cargo',
                '--jdk-home', '/jdk', '--commons-cli-source', '/pin']
        self.assertEqual(driver.arguments(base).producer_opt_level, '0')
        self.assertEqual(driver.arguments(base + ['--producer-opt-level', '1']).producer_opt_level, '1')
        for bad in ('2', '3', 's', '-1'):
            with self.subTest(bad=bad), contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as error:
                driver.arguments(base + ['--producer-opt-level', bad])
            self.assertEqual(error.exception.code, 2)

    def test_producer_environment_changes_only_optimization(self):
        zero = driver.producer_profile_environment('0')
        one = driver.producer_profile_environment('1')
        self.assertEqual(zero, {**one, 'CARGO_PROFILE_DEV_OPT_LEVEL': '0'})
        self.assertEqual(one['CARGO_PROFILE_DEV_OPT_LEVEL'], '1')
        self.assertEqual(one['CARGO_PROFILE_DEV_DEBUG'], '0')
        self.assertEqual(one['CARGO_PROFILE_DEV_DEBUG_ASSERTIONS'], 'true')
        self.assertEqual(one['CARGO_PROFILE_DEV_OVERFLOW_CHECKS'], 'true')
        self.assertEqual(one['CARGO_PROFILE_DEV_INCREMENTAL'], 'false')
        self.assertEqual(one['CARGO_INCREMENTAL'], '0')
        self.assertFalse(any('TEST' in key for key in one))
        with self.assertRaises(RuntimeError): driver.producer_profile_environment('2')

    def test_normal_roles_accept_only_the_requested_coherent_profile(self):
        for requested in ('0', '1'):
            rows = cargo_rows(requested)
            self.assertIsNot(rows[0]['profile'], rows[1]['profile'])
            cli, library, rlib = driver.normal_roles(rows, '/source/Cargo.toml', requested)
            self.assertEqual(cli['profile']['opt_level'], requested)
            self.assertEqual(library['profile']['opt_level'], requested)
            self.assertEqual(rlib, '/target/debug/libnew_java2rust.rlib')
            for index in (0, 1):
                for key, value in [('opt_level', '1' if requested == '0' else '0'),
                                   ('debuginfo', 1), ('debug_assertions', False),
                                   ('overflow_checks', False)]:
                    broken = copy.deepcopy(rows)
                    broken[index]['profile'][key] = value
                    with self.subTest(requested=requested, index=index, key=key), self.assertRaises(RuntimeError):
                        driver.normal_roles(broken, '/source/Cargo.toml', requested)
                for missing in ('debug_assertions', 'overflow_checks'):
                    broken = copy.deepcopy(rows)
                    del broken[index]['profile'][missing]
                    with self.subTest(requested=requested, index=index, missing=missing), self.assertRaises(RuntimeError):
                        driver.normal_roles(broken, '/source/Cargo.toml', requested)
        with self.assertRaises(RuntimeError): driver.normal_roles(cargo_rows('1'), '/source/Cargo.toml')
        with self.assertRaises(RuntimeError): driver.normal_roles(cargo_rows(), '/source/Cargo.toml', '1')
        with self.assertRaises(RuntimeError): driver.normal_roles(cargo_rows(), '/source/Cargo.toml', '2')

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
