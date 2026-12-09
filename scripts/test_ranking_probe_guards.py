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
            java = simple + '.java'
            if probe in VERIFIER.CODEC_HEX_PROBES or probe in VERIFIER.COMMONS_TEXT_PROBES:
                (callers / java).write_bytes((SCRIPT.parent / 'corpus-observers' / java).read_bytes())
            else:
                (callers / java).write_text('class ' + simple + ' {}\n')
            if probe in VERIFIER.COMMONS_TEXT_PROBES:
                (callers / rust).write_bytes((SCRIPT.parent / 'corpus-observers' / rust).read_bytes())
            else:
                (callers / rust).write_text('fn main() {}\n')

    def directory(self, probe):
        if (probe in VERIFIER.CODEC_HEX_PROBES or probe in VERIFIER.COMMONS_TEXT_PROBES
                or probe == 'codec-binary'):
            return self.repo / 'scripts/corpus-observers'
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
        if probe == 'codec-binary':
            result['sources'] = {name: {} for name in VERIFIER.CODEC_BINARY_SOURCES}
            result['original_declarations']['input_count'] = 10
            result['original_declarations']['counts']['production'] = dict(type=7, field=13, constructor=8, method=15)
            result['pipeline_summary']['files'] = '10'
        if probe in VERIFIER.CODEC_HEX_PROBES:
            result['sources'] = {name: {} for name in VERIFIER.CODEC_HEX_SOURCES}
            result['original_declarations']['input_count'] = 11
            result['original_declarations']['counts']['production'] = dict(type=8, field=13, constructor=12, method=32)
            result['original_declarations']['counts']['observer'] = dict(VERIFIER.CODEC_HEX_OBSERVER_COUNTS[java.name])
            result['pipeline_summary']['files'] = '11'
        if probe == 'text-levenshtein':
            result['sources'] = {name: {} for name in VERIFIER.TEXT_LEVENSHTEIN_SOURCES}
            result['original_declarations']['input_count'] = 7
            result['original_declarations']['counts']['production'] = dict(type=5, field=8, constructor=5, method=20)
            result['original_declarations']['counts']['observer'] = dict(type=2, field=5, constructor=1, method=10)
            result['pipeline_summary']['files'] = '7'
        if probe == 'text-diff':
            result['sources'] = {name: {} for name in VERIFIER.TEXT_DIFF_SOURCES}
            result['original_declarations']['input_count'] = 11
            result['original_declarations']['counts']['production'] = dict(type=10, field=15, constructor=8, method=25)
            result['original_declarations']['counts']['observer'] = dict(type=6, field=14, constructor=3, method=17)
            result['pipeline_summary']['files'] = '11'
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
                        packet['sources'].pop(next(iter(packet['sources'])))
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

    def test_levenshtein_requires_fixed_java_observer_and_rust_bootstrap(self):
        probe = 'text-levenshtein'
        directory = self.directory(probe)
        packet = self.packet(probe)
        java = directory / 'CommonsTextLevenshteinOracle.java'
        rust = directory / 'commons_text_levenshtein.rs'
        self.assertEqual(self.select(packet, probe),
                         ('CommonsTextLevenshteinOracle', java, rust, 'TEXT_LEVENSHTEIN2293'))
        for source in (java, rust):
            with self.subTest(source=source):
                original = source.read_bytes()
                changed = original + b'\n'
                source.write_bytes(changed)
                if source == java:
                    relative = 'acceptance/' + java.name
                    (self.base / 'staged' / relative).write_bytes(changed)
                    packet['extensions'][relative]['sha256'] = VERIFIER.sha(java)
                with self.assertRaisesRegex(RuntimeError, 'Fixed Levenshtein caller bytes differ'):
                    self.select(packet, probe)
                source.write_bytes(original)
                packet = self.packet(probe)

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

    def test_codec_selection_is_fixed_to_separate_slice_and_script_observer(self):
        self.assertEqual(VERIFIER.probe_corpus('codec-binary'),
                         ('commons-codec-binary-1.17.1', '965109705c5236b05011e1c45f47d991abfa521e'))
        self.assertEqual(self.select(self.packet('codec-binary'), 'codec-binary'),
                         ('org.apache.commons.codec.binary.CodecBinaryOracle',
                          self.repo / 'scripts/corpus-observers/CodecBinaryOracle.java',
                          self.repo / 'scripts/corpus-observers/codec_binary.rs', 'CODEC_BINARY6633'))
        self.assertEqual(VERIFIER.probe_launches('codec-binary'), (('default', ()),))
        for change in ('wrong_directory', 'missing', 'extra', 'hash', 'staged', 'count', 'wrong_source', 'census'):
            packet = self.packet('codec-binary')
            key = next(iter(packet['extensions']))
            if change == 'wrong_directory':
                packet['extensions'][key]['path'] = str(self.callers / 'CodecBinaryOracle.java')
            elif change == 'missing':
                packet['extensions'].clear()
            elif change == 'extra':
                packet['extensions']['acceptance/Other.java'] = packet['extensions'][key]
            elif change == 'hash':
                packet['extensions'][key]['sha256'] = '0' * 64
            elif change == 'staged':
                (self.base / 'staged' / key).write_text('changed')
            elif change == 'count':
                packet['sources'].pop(next(iter(packet['sources'])))
            elif change == 'wrong_source':
                packet['sources'].pop(next(iter(packet['sources'])))
                packet['sources']['src/main/java/org/apache/commons/codec/binary/Hex.java'] = {}
            else:
                packet['original_declarations']['counts']['production']['constructor'] = 9
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                self.select(packet, 'codec-binary')

    def test_hex_fixed_observer_requires_exact_ten_file_scope_and_declarations(self):
        self.assertEqual(VERIFIER.probe_corpus('codec-hex'),
                         ('commons-codec-hex-1.17.1', '965109705c5236b05011e1c45f47d991abfa521e'))
        self.assertEqual(self.select(self.packet('codec-hex'), 'codec-hex'),
                         ('org.apache.commons.codec.binary.CodecHexOracle',
                          self.repo / 'scripts/corpus-observers/CodecHexOracle.java',
                          self.repo / 'scripts/corpus-observers/codec_hex.rs', 'CODEC_HEX15935'))
        self.assertEqual(VERIFIER.probe_launches('codec-hex'), (('default', ()),))
        self.assertEqual(len(VERIFIER.CODEC_HEX_SOURCES), 10)
        for change in ('wrong_directory', 'missing', 'extra', 'hash', 'staged', 'count',
                       'wrong_source', 'type', 'field', 'constructor', 'method', 'observer_census'):
            packet = self.packet('codec-hex')
            key = next(iter(packet['extensions']))
            if change == 'wrong_directory':
                packet['extensions'][key]['path'] = str(self.callers / 'CodecHexOracle.java')
            elif change == 'missing':
                packet['extensions'].clear()
            elif change == 'extra':
                packet['extensions']['acceptance/Other.java'] = packet['extensions'][key]
            elif change == 'hash':
                packet['extensions'][key]['sha256'] = '0' * 64
            elif change == 'staged':
                (self.base / 'staged' / key).write_text('changed')
            elif change == 'count':
                packet['sources'].pop(next(iter(packet['sources'])))
            elif change == 'wrong_source':
                packet['sources'].pop('src/main/java/org/apache/commons/codec/binary/Hex.java')
                packet['sources']['src/main/java/org/apache/commons/codec/binary/BinaryCodec.java'] = {}
            elif change == 'observer_census':
                packet['original_declarations']['counts'].pop('observer')
            else:
                packet['original_declarations']['counts']['production'][change] += 1
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                self.select(packet, 'codec-hex')
        for other in ('codec-binary', 'functional', 'rng-provider'):
            with self.subTest(other=other), self.assertRaises(RuntimeError):
                self.select(self.packet(other), 'codec-hex')
            with self.subTest(other=other), self.assertRaises(RuntimeError):
                self.select(self.packet('codec-hex'), other)
        # A self-consistent new hash cannot silently replace the fixed version.
        packet = self.packet('codec-hex')
        key, row = next(iter(packet['extensions'].items()))
        original = Path(row['path'])
        original.write_bytes(original.read_bytes() + b'// changed observer\n')
        row['sha256'] = VERIFIER.sha(original)
        (self.base / 'staged' / key).write_bytes(original.read_bytes())
        with self.assertRaisesRegex(RuntimeError, 'Fixed Hex observer bytes differ'):
            self.select(packet, 'codec-hex')

    def test_hex_requires_complete_nonempty_rows_exact_parity_and_fixed_launch(self):
        valid = b''.join(('row/%d=value\n' % i).encode() for i in range(15935))
        self.assertEqual(VERIFIER.verify_probe_output(valid, valid, 'codec-hex'), 15935)
        good = dict(arguments=[], original=valid, native=valid, original_stderr=b'', native_stderr=b'')
        self.assertEqual(VERIFIER.verify_case_outputs({'default': good}, 'codec-hex'), (valid, valid))
        for output in (b'', b'0\n', valid[:-1], valid + b'extra=value\n',
                       b'\n'.join(valid.splitlines()[:-1]) + b'\n', b'\n' * 15935,
                       valid.replace(b'row/0=value\n', b'=value\n', 1),
                       valid.replace(b'row/0=value\n', b'row/0=\n', 1),
                       valid.replace(b'row/0=value\n', b'row/0\n', 1)):
            with self.subTest(output_length=len(output)), self.assertRaises(RuntimeError):
                VERIFIER.verify_probe_output(output, output, 'codec-hex')
        for change in ('native', 'stderr', 'equal_stderr', 'arguments', 'missing', 'extra', 'short_equal'):
            outputs = {'default': good.copy()}
            if change == 'native':
                outputs['default']['native'] = valid.replace(b'value', b'wrong', 1)
            elif change == 'stderr':
                outputs['default']['native_stderr'] = b'warning'
            elif change == 'equal_stderr':
                outputs['default'].update(original_stderr=b'warning', native_stderr=b'warning')
            elif change == 'arguments':
                outputs['default']['arguments'] = ['extra']
            elif change == 'missing':
                outputs.clear()
            elif change == 'extra':
                outputs['unchecked'] = good.copy()
            else:
                outputs['default'].update(original=b'0\n', native=b'0\n')
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                VERIFIER.verify_case_outputs(outputs, 'codec-hex')

    def test_codec_exact_rows_parity_stderr_and_fixed_arguments(self):
        valid = b''.join(('row/%d=value\n' % i).encode() for i in range(6633))
        self.assertEqual(VERIFIER.verify_probe_output(valid, valid, 'codec-binary'), 6633)
        good = dict(arguments=[], original=valid, native=valid, original_stderr=b'', native_stderr=b'')
        self.assertEqual(VERIFIER.verify_case_outputs({'default': good}, 'codec-binary'), (valid, valid))
        for output in (b'0\n', valid[:-1], valid + b'extra\n', b'\n'.join(valid.splitlines()[:-1]) + b'\n', b''):
            with self.subTest(output_length=len(output)), self.assertRaises(RuntimeError):
                VERIFIER.verify_probe_output(output, output, 'codec-binary')
        for change in ('native', 'stderr', 'equal_stderr', 'arguments', 'missing', 'extra'):
            outputs = {'default': good.copy()}
            if change == 'native':
                outputs['default']['native'] = valid.replace(b'value', b'wrong', 1)
            elif change == 'stderr':
                outputs['default']['native_stderr'] = b'warning'
            elif change == 'equal_stderr':
                outputs['default'].update(original_stderr=b'warning', native_stderr=b'warning')
            elif change == 'arguments':
                outputs['default']['arguments'] = ['extra']
            elif change == 'missing':
                outputs.clear()
            else:
                outputs['unchecked'] = good.copy()
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                VERIFIER.verify_case_outputs(outputs, 'codec-binary')


if __name__ == '__main__':
    unittest.main()
