#!/usr/bin/env python3
"""Pure preparation-protocol contracts; these do not run Java or a translator."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location('metadata_preparation', Path(__file__).with_name('prepare-native-class-metadata.py'))
M = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(M)
ROOT = Path(__file__).resolve().parents[1]
# Fixtures use the checked-in catalogue with the optional extension removed,
# so the protocol tests remain runnable after this batch is committed.
SOURCE = (ROOT / 'src/stdlib.rs').read_text()
OPTIONAL = {name for profile in M.EXTENSION_PROFILES.values() for name in profile['throwables']}
SOURCE = '\n'.join(line for line in SOURCE.splitlines() if not any('"'+name+'" =>' in line for name in OPTIONAL))
ADDITION = '        "java.nio.InvalidMarkException" => "java.lang.IllegalStateException",\n'


def candidate(source=SOURCE):
    return source.replace('    qualified {\n', '    qualified {\n' + ADDITION, 1)


class ProtocolContracts(unittest.TestCase):
    def test_builtin_coder_profile_retains_exact_observed_edges(self):
        packet = (ROOT / 'runtime/java-charset/data/original-classes.tsv').read_text()
        selected = M.EXTENSION_PROFILES['builtin-coders']
        extra = {('CLASS', name) for name in selected['classes']} | {('THROWABLE', name) for name in selected['throwables']}
        rows = M.metadata_rows(packet)
        self.assertEqual(len(extra), 18)
        self.assertTrue(extra <= rows.keys())
        base = '\n'.join(row for key, row in rows.items() if key not in extra) + '\n'
        M.validate_metadata_extension(base, packet, 'builtin-coders')
        nested = rows[('CLASS', 'sun.nio.cs.UTF_16LE$Encoder')]
        error = rows[('THROWABLE', 'java.nio.charset.CoderMalfunctionError')]
        for altered in (
            packet.replace(nested+'\n', ''),
            packet.replace(nested, nested.replace('sun.nio.cs.UnicodeEncoder', 'java.nio.charset.CharsetEncoder')),
            packet.replace(nested, nested.replace('java.base\tbootstrap', 'jdk.charsets\tplatform')),
            packet.replace(error, error.replace('java.lang.Error', 'java.lang.RuntimeException')),
            packet + nested + '\n',
        ):
            with self.assertRaises(AssertionError):
                M.validate_metadata_extension(base, altered, 'builtin-coders')

    def test_coder_profile_is_exact_and_qualified(self):
        # Restore the already delivered mark entry; only the three coding
        # exception identities may change in this later extension.
        source = candidate()
        base = M.extract_catalogue(source)
        added = ''.join('        "'+name+'" => "'+parent+'",\n'
                        for name, parent in M.EXTENSION_PROFILES['coder-values']['throwables'].items())
        selected = source.replace('    qualified {\n', '    qualified {\n'+added, 1)
        M.validate_catalogue_extension(base, M.extract_catalogue(selected), 'coder-values')
        for altered in (
            selected.replace('"java.nio.charset.CharacterCodingException" => "java.io.IOException"',
                             '"java.nio.charset.CharacterCodingException" => "java.lang.Exception"'),
            selected.replace('    qualified {\n', '    qualified {\n        "other.Extra" => "java.lang.Exception",'),
            selected.replace('        IOException => "java.io.IOException",', ''),
            source,
        ):
            with self.assertRaises(AssertionError):
                M.validate_catalogue_extension(base, M.extract_catalogue(altered), 'coder-values')
        with self.assertRaises(AssertionError):
            M.validate_catalogue_extension(base, M.extract_catalogue(selected), 'unknown')

    def test_exact_extension_and_closed_catalogue(self):
        base = M.extract_catalogue(SOURCE)
        self.assertEqual(len(base['aliases']), 79)
        M.validate_catalogue_extension(base, M.extract_catalogue(candidate()))
        for altered in [
            candidate().replace('java.lang.IllegalStateException",\n', 'java.lang.RuntimeException",\n'),
            candidate().replace('        Object => "java.lang.Object",', ''),
            candidate().replace('RuntimeException),', 'Exception),', 1),
            candidate().replace('    qualified {\n', '    qualified {\n' + ADDITION),
            candidate().replace('    qualified {', '    qualified {\n        "other.Extra" => "java.lang.Exception",'),
        ]:
            with self.assertRaises(AssertionError):
                M.validate_catalogue_extension(base, M.extract_catalogue(altered))

    def test_modern_roles_and_legacy_agreement(self):
        with tempfile.TemporaryDirectory(prefix='native-metadata-protocol-') as tmp:
            root = Path(tmp)
            roles = {key: {'path': str(root / key), 'sha256': 'a' * 64,
                          'cargo_artifact': {'reason': 'compiler-artifact', 'profile': {'test': False},
                                             'filenames': [str(root / key)], 'target': {'kind': [kind]}}}
                     for key, kind in [('cli', 'bin'), ('regular-rlib', 'lib')]}
            receipt = {'status': 'PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE',
                       'source': str(root / 'source'), 'roles': roles, 'final_guards_equal': True, 'all_started_children_reaped': True}
            result = root / 'RESULT.json'
            result.write_text(json.dumps(receipt))
            self.assertEqual(M.checkpoint_roles(root)[0], roles)
            (root / 'ROLES.json').write_text(json.dumps(roles))
            self.assertEqual(len(M.checkpoint_roles(root)[1]), 2)
            (root / 'ROLES.json').write_text('{}')
            with self.assertRaises(AssertionError): M.checkpoint_roles(root)
            (root / 'ROLES.json').unlink()
            for field in ('final_guards_equal', 'all_started_children_reaped'):
                broken = dict(receipt, **{field: False})
                result.write_text(json.dumps(broken))
                with self.assertRaises(AssertionError): M.checkpoint_roles(root)

    def test_candidate_content_guard_refuses_mutation(self):
        with tempfile.TemporaryDirectory(prefix='native-metadata-protocol-') as tmp:
            source = Path(tmp) / 'candidate.rs'
            source.write_text(candidate())
            before = {str(source): M.sha(source)}
            M.verify_hashes(before)
            source.write_text(candidate() + '\n')
            with self.assertRaises(AssertionError): M.verify_hashes(before)

    def test_old_rows_cannot_be_removed_changed_or_duplicated(self):
        base = (ROOT / 'runtime/java-charset/data/original-classes.tsv').read_text()
        rows = M.metadata_rows(base)
        self.assertTrue(rows)
        row = next(iter(rows.values()))
        with self.assertRaises(AssertionError): M.metadata_rows(base + row + '\n')
        # No successful extension is fabricated: it must come from the original
        # oracle. These altered packets must fail before any acceptance result.
        for altered in (base, base.replace(row, ''), base.replace(row, row + 'changed')):
            with self.assertRaises(AssertionError): M.validate_metadata_extension(base, altered)

    def test_observed_coder_packet_keeps_old_rows_edges_and_origins(self):
        # Positive bytes are the committed original oracle result, never
        # invented successful observations or executable capability.
        packet = (ROOT / 'runtime/java-charset/data/original-classes.tsv').read_text()
        selected = M.EXTENSION_PROFILES['coder-values']
        extra = {('CLASS', name) for name in selected['classes']} | {('THROWABLE', name) for name in selected['throwables']}
        rows = M.metadata_rows(packet)
        self.assertTrue(extra <= rows.keys())
        base = '\n'.join(row for key, row in rows.items() if key not in extra) + '\n'
        M.validate_metadata_extension(base, packet, 'coder-values')
        action = rows[('CLASS', 'java.nio.charset.CodingErrorAction')]
        coding = rows[('CLASS', 'java.nio.charset.CharacterCodingException')]
        old = rows[('CHARSET', 'UTF-8')]
        for altered in (
            packet.replace(action+'\n', ''),
            packet.replace(action, action.replace('java.base\tbootstrap', 'jdk.charsets\tplatform')),
            packet.replace(coding, coding.replace('java.io.IOException', 'java.lang.Exception')),
            packet.replace(old, old+'changed'),
            packet + action + '\n',
        ):
            with self.assertRaises(AssertionError):
                M.validate_metadata_extension(base, altered, 'coder-values')


if __name__ == '__main__':
    unittest.main()
