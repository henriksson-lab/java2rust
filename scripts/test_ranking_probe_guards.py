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
        for name, rust, _label in VERIFIER.PROBES.values():
            (self.callers / (name + '.java')).write_text('class ' + name + ' {}\n')
            (self.callers / rust).write_text('fn main() {}\n')

    def packet(self, probe):
        result = dict(sources={str(i): {} for i in range(5)}, resources={}, extensions={},
            original_declarations=dict(input_count=5, counts=dict(production=dict(
                type=6, field=26, constructor=9, method=19))), pipeline_summary=dict(files='5'))
        if probe != 'matrix':
            java = self.callers / (VERIFIER.PROBES[probe][0] + '.java')
            relative = 'acceptance/' + java.name
            (self.base / 'staged' / relative).write_bytes(java.read_bytes())
            result['extensions'][relative] = dict(path=str(java), sha256=VERIFIER.sha(java))
            result['original_declarations']['input_count'] = 6
            result['original_declarations']['counts']['observer'] = dict(type=1)
            result['pipeline_summary']['files'] = '6'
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
        for probe in ('functional', 'random'):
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
        with self.assertRaises(RuntimeError):
            self.select(self.packet('functional'), 'random')

    def test_matrix_remains_production_only(self):
        with self.assertRaises(RuntimeError):
            self.select(self.packet('functional'), 'matrix')

    def test_output_equality_does_not_admit_nonzero_or_additional_observer_rows(self):
        for probe in ('functional', 'random'):
            self.assertEqual(VERIFIER.verify_probe_output(b'0\n', b'0\n', probe), 1)
            for output in (b'1\n', b'0\n0\n', b'0', b''):
                with self.subTest(probe=probe, output=output):
                    with self.assertRaises(RuntimeError):
                        VERIFIER.verify_probe_output(output, output, probe)
        rows = b''.join(str(i).encode() + b'\n' for i in range(207))
        self.assertEqual(VERIFIER.verify_probe_output(rows, rows, 'matrix'), 207)
        with self.assertRaises(RuntimeError):
            VERIFIER.verify_probe_output(b'0\n', b'0\n', 'matrix')
        with self.assertRaises(RuntimeError):
            VERIFIER.verify_probe_output(rows, rows + b'wrong\n', 'matrix')

    def test_unknown_selection_is_rejected(self):
        with self.assertRaises(RuntimeError):
            self.select(self.packet('matrix'), 'unknown')
        with self.assertRaises(RuntimeError):
            VERIFIER.verify_probe_output(b'0\n', b'0\n', 'unknown')


if __name__ == '__main__':
    unittest.main()
