#!/usr/bin/env python3
"""Diagnostic observer selection guards; these tests do not prove native parity."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

SCRIPT = Path(__file__).with_name('verify-commons-statistics-ranking.py')
SPEC = importlib.util.spec_from_file_location('ranking_verifier', SCRIPT)
VERIFIER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(VERIFIER)


class RankingProbeGuards(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix='ranking-probe-guards-')
        self.addCleanup(self.temporary.cleanup)
        root = Path(self.temporary.name)
        self.repo, self.base = root / 'repo', root / 'baseline'
        self.callers = self.repo / 'tests/corpus/statistics/ranking-acceptance'
        self.callers.mkdir(parents=True)
        (self.base / 'staged/acceptance').mkdir(parents=True)
        for probe, (name, rust, _label) in VERIFIER.PROBES.items():
            callers = self.directory(probe)
            callers.mkdir(parents=True, exist_ok=True)
            simple = name.rsplit('.', 1)[-1]
            (callers / (simple + '.java')).write_text('class ' + simple + ' {}\n')
            (callers / rust).write_text('fn main() {}\n')

    def directory(self, probe):
        return (self.repo / 'tests/corpus/rng/client-api-acceptance'
                if probe in ('rng-scalar', 'rng-stream', 'rng-provider') else self.callers)

    def packet(self, probe):
        result = dict(sources={str(i): {} for i in range(5)}, resources={}, extensions={},
            original_declarations=dict(input_count=5, counts=dict(production=dict(
                type=6, field=26, constructor=9, method=19))), pipeline_summary=dict(files='5'))
        if probe != 'matrix':
            java = self.directory(probe) / (VERIFIER.PROBES[probe][0].rsplit('.', 1)[-1] + '.java')
            relative = 'acceptance/' + java.name
            (self.base / 'staged' / relative).write_bytes(java.read_bytes())
            result['extensions'][relative] = dict(path=str(java), sha256=VERIFIER.sha(java))
            result['original_declarations']['input_count'] = 6
            result['original_declarations']['counts']['observer'] = dict(type=1)
            result['pipeline_summary']['files'] = '6'
        if probe in ('rng-scalar', 'rng-stream', 'rng-provider'):
            result['sources'] = {str(i): {} for i in range(8)}
            result['original_declarations']['input_count'] = 9
            result['original_declarations']['counts']['production'] = dict(type=12, field=15, constructor=6, method=85)
            result['pipeline_summary']['files'] = '9'
        return result

    def select(self, packet, probe):
        return VERIFIER.probe_inputs(self.repo, self.base, packet, probe)

    def test_fixed_packets_require_complete_production_and_input_census(self):
        for probe in VERIFIER.PROBES:
            with self.subTest(probe=probe):
                self.select(self.packet(probe), probe)
            for target in ('original', 'status', 'production', 'resource', 'source'):
                with self.subTest(probe=probe, target=target):
                    packet = self.packet(probe)
                    if target == 'original':
                        packet['original_declarations']['input_count'] = 99
                    elif target == 'status':
                        packet['pipeline_summary']['files'] = '99'
                    elif target == 'production':
                        packet['original_declarations']['counts']['production']['method'] = 18
                    elif target == 'resource':
                        packet['resources']['unaccounted'] = {}
                    else:
                        packet['sources'].pop('0')
                    with self.assertRaises(RuntimeError):
                        self.select(packet, probe)

    def test_observer_cannot_use_missing_extra_changed_or_other_probe_input(self):
        for probe in ('functional', 'random', 'boundary', 'reentry', 'rng-scalar', 'rng-stream', 'rng-provider'):
            for change in ('missing', 'extra', 'name', 'path', 'hash', 'staged', 'census'):
                with self.subTest(probe=probe, change=change):
                    packet = self.packet(probe)
                    key = next(iter(packet['extensions']))
                    if change == 'missing':
                        packet['extensions'].clear()
                    elif change == 'extra':
                        packet['extensions']['acceptance/Other.java'] = packet['extensions'][key]
                    elif change == 'name':
                        packet['extensions']['acceptance/Other.java'] = packet['extensions'].pop(key)
                    elif change == 'path':
                        packet['extensions'][key]['path'] = str(self.callers / 'Other.java')
                    elif change == 'hash':
                        packet['extensions'][key]['sha256'] = '0' * 64
                    elif change == 'staged':
                        (self.base / 'staged' / key).write_text('changed')
                    else:
                        packet['original_declarations']['counts'].pop('observer')
                    with self.assertRaises(RuntimeError):
                        self.select(packet, probe)
        for actual in ('functional', 'random', 'boundary', 'reentry', 'rng-scalar', 'rng-stream', 'rng-provider'):
            for requested in ('functional', 'random', 'boundary', 'reentry', 'rng-scalar', 'rng-stream', 'rng-provider'):
                if actual != requested:
                    with self.subTest(actual=actual, requested=requested), self.assertRaises(RuntimeError):
                        self.select(self.packet(actual), requested)

    def test_rng_modes_are_exact_and_provider_has_fixed_main_and_packet(self):
        self.assertEqual({probe for probe in VERIFIER.PROBES if probe.startswith('rng-')},
                         {'rng-scalar', 'rng-stream', 'rng-provider'})
        self.assertEqual(self.select(self.packet('rng-provider'), 'rng-provider'),
                         ('ClientApiProviderOracle',
                          self.directory('rng-provider') / 'ClientApiProviderOracle.java',
                          self.directory('rng-provider') / 'client_api_provider.rs',
                          'RNG_CLIENT_API_PROVIDER'))
        for probe in ('rng-provider-extra', 'rng', 'provider', 'rng-unknown'):
            with self.subTest(probe=probe), self.assertRaises(RuntimeError):
                self.select(self.packet('rng-provider'), probe)
        for change in ('production_five', 'production_seven', 'input_eight', 'wrong_owner_file'):
            packet = self.packet('rng-provider')
            if change.startswith('production_'):
                count = 5 if change == 'production_five' else 7
                packet['sources'] = {str(i): {} for i in range(count)}
            elif change == 'input_eight':
                packet['original_declarations']['input_count'] = 8
            else:
                row = packet['extensions'].pop('acceptance/ClientApiProviderOracle.java')
                packet['extensions']['acceptance/org.apache.commons.rng.ClientApiProviderOracle.java'] = row
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                self.select(packet, 'rng-provider')

    def test_matrix_remains_production_only(self):
        with self.assertRaises(RuntimeError):
            self.select(self.packet('functional'), 'matrix')

    def test_output_equality_does_not_admit_nonzero_or_additional_observer_rows(self):
        for probe in ('functional', 'random', 'boundary', 'reentry', 'rng-scalar', 'rng-stream', 'rng-provider'):
            valid = b'0\n0\n' if probe == 'reentry' else b'0\n'
            self.assertEqual(VERIFIER.verify_probe_output(valid, valid, probe), len(VERIFIER.probe_launches(probe)))
            invalid = (b'1\n', b'0\n', b'0', b'', b'0\n0\n0\n') if probe == 'reentry' else (b'1\n', b'0\n0\n', b'0', b'')
            for output in invalid:
                with self.subTest(probe=probe, output=output):
                    with self.assertRaises(RuntimeError):
                        VERIFIER.verify_probe_output(output, output, probe)
        rows = b''.join(str(i).encode() + b'\n' for i in range(207))
        self.assertEqual(VERIFIER.verify_probe_output(rows, rows, 'matrix'), 207)
        with self.assertRaises(RuntimeError):
            VERIFIER.verify_probe_output(b'0\n', b'0\n', 'matrix')
        with self.assertRaises(RuntimeError):
            VERIFIER.verify_probe_output(rows, rows + b'wrong\n', 'matrix')

    def test_fixed_launches_preserve_existing_modes_and_require_both_reentry_cases(self):
        for probe in ('matrix', 'functional', 'random', 'boundary', 'rng-scalar', 'rng-stream', 'rng-provider'):
            self.assertEqual(VERIFIER.probe_launches(probe), (('default', ()),))
        self.assertEqual(VERIFIER.probe_launches('reentry'),
            (('primitive', ('primitive',)), ('ranking', ('ranking',))))
        with self.assertRaises(RuntimeError):
            VERIFIER.probe_launches('custom')

    def test_each_case_arguments_output_and_stderr_are_validated_before_aggregation(self):
        def good(probe):
            return {case: dict(arguments=list(arguments), original=b'0\n', native=b'0\n',
                               original_stderr=b'', native_stderr=b'')
                    for case, arguments in VERIFIER.probe_launches(probe)}
        for probe in ('functional', 'random', 'boundary', 'reentry', 'rng-scalar', 'rng-stream', 'rng-provider'):
            rows = len(VERIFIER.probe_launches(probe))
            self.assertEqual(VERIFIER.verify_case_outputs(good(probe), probe), (b'0\n' * rows, b'0\n' * rows))
            for change in ('missing', 'extra', 'arguments', 'native', 'equal_nonzero', 'stderr', 'equal_stderr', 'extra_rows'):
                with self.subTest(probe=probe, change=change):
                    outputs = good(probe)
                    case = next(iter(outputs))
                    if change == 'missing':
                        outputs.pop(case)
                    elif change == 'extra':
                        outputs['unchecked'] = outputs[case].copy()
                    elif change == 'arguments':
                        outputs[case]['arguments'] = ['unchecked']
                    elif change == 'native':
                        outputs[case]['native'] = b'1\n'
                    elif change == 'equal_nonzero':
                        outputs[case].update(original=b'1\n', native=b'1\n')
                    elif change == 'stderr':
                        outputs[case]['native_stderr'] = b'unexpected'
                    elif change == 'equal_stderr':
                        outputs[case].update(original_stderr=b'warning', native_stderr=b'warning')
                    else:
                        outputs[case].update(original=b'0\n0\n', native=b'0\n0\n')
                    with self.assertRaises(RuntimeError):
                        VERIFIER.verify_case_outputs(outputs, probe)
        # Equal concatenations cannot conceal which reentry half failed.
        outputs = good('reentry')
        outputs['primitive']['native'] = b''
        outputs['ranking']['native'] = b'0\n0\n'
        with self.assertRaises(RuntimeError):
            VERIFIER.verify_case_outputs(outputs, 'reentry')
        outputs = good('reentry')
        outputs['primitive']['arguments'], outputs['ranking']['arguments'] = ['ranking'], ['primitive']
        with self.assertRaises(RuntimeError):
            VERIFIER.verify_case_outputs(outputs, 'reentry')

    def test_unknown_selection_is_rejected(self):
        with self.assertRaises(RuntimeError):
            self.select(self.packet('matrix'), 'unknown')
        with self.assertRaises(RuntimeError):
            VERIFIER.verify_probe_output(b'0\n', b'0\n', 'unknown')


if __name__ == '__main__':
    unittest.main()
