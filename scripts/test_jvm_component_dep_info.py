import copy
import json
from pathlib import Path
import shutil
import tempfile
import unittest
import jvm_component_dep_info as h


def escaped(p):
    return str(p).replace('\\', '\\\\').replace('$', '$$').replace('#', '\\#').replace(':', '\\:').replace(' ', '\\ ')


class DepInfoContracts(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='dep-info contracts ')
        self.base = Path(self.tmp.name)
        self.source = self.base / 'source snapshot'
        (self.source / 'src').mkdir(parents=True)
        (self.source / 'Cargo.toml').write_text('[package]\nname="probe"\n')
        self.fixture = self.source / 'tests/fixtures/delivery'
        self.fixture.mkdir(parents=True)
        (self.fixture / 'caller.rs').write_text('// caller')
        self.target = self.base / 'target'
        (self.target / 'deps').mkdir(parents=True)
        self.copied = self.base / 'producer'
        self.copied.mkdir()
        self.roles, self.infos = {}, {}
        for name, output, kind, src in [
                ('cli', self.target / 'new-java2rust', 'bin', 'main.rs'),
                ('regular-rlib', self.target / 'deps/libnew_java2rust-abcd.rlib', 'lib', 'lib.rs')]:
            srcpath = self.source / 'src' / src
            srcpath.write_text('// actual crate source')
            output.write_text('artifact ' + name)
            saved = self.copied / name
            shutil.copy2(output, saved)
            rec = {'reason': 'compiler-artifact', 'manifest_path': str(self.source / 'Cargo.toml'),
                   'target': {'kind': [kind], 'src_path': str(srcpath)},
                   'profile': {'test': False}, 'filenames': [str(output)],
                   'executable': str(output) if name == 'cli' else None}
            self.roles[name] = {'path': str(saved), 'sha256': h.sha(saved), 'cargo_artifact': rec}
            _, info = h.artifact_output(name, rec)
            self.infos[name] = info
            self.write_info(name, [srcpath])
        self.log = self.base / 'cargo.json'
        self.log.write_text('\n'.join(json.dumps(r['cargo_artifact']) for r in self.roles.values()) + '\n' + json.dumps({'reason': 'build-finished', 'success': True}) + '\n')
        self.waivers = h.fixture_roots(self.source, 'tests/fixtures/delivery')
        self.retained = self.base / 'retained'

    def tearDown(self):
        self.tmp.cleanup()

    def write_info(self, role, deps):
        output, info = h.artifact_output(role, self.roles[role]['cargo_artifact'])
        info.write_text(escaped(output) + ': ' + ' '.join(escaped(p) for p in deps) + '\n\n' + ''.join(escaped(p) + ':\n' for p in deps))

    def capture(self):
        return h.capture_proof(self.roles, self.log, self.source, self.waivers, self.retained)

    def replay(self, proof):
        return h.recreate_proof(proof, self.roles, self.log, self.source, self.waivers)

    def test_retained_replay_after_target_retired_and_oracle_edited(self):
        proof = self.capture()
        shutil.rmtree(self.target)
        (self.fixture / 'caller.rs').write_text('// changed oracle caller only')
        self.assertTrue(self.replay(proof))

    def test_both_roles_must_exclude_actual_old_snapshot_fixture(self):
        for role in self.roles:
            with self.subTest(role=role):
                src = Path(self.roles[role]['cargo_artifact']['target']['src_path'])
                self.write_info(role, [src, self.fixture / 'caller.rs'])
                with self.assertRaisesRegex(ValueError, 'waived fixture'):
                    self.capture()
                self.write_info(role, [src])
        self.assertFalse(self.retained.exists())

    def test_exact_hashed_file_required_not_stale_neighbor(self):
        info = self.infos['regular-rlib']
        info.rename(info.with_name('new_java2rust-stale.d'))
        with self.assertRaisesRegex(ValueError, 'missing'):
            self.capture()

    def test_missing_or_ambiguous_output_rule_rejected(self):
        info = self.infos['cli']
        data = info.read_text()
        for bad in [data.replace('new-java2rust:', 'wrong-output:'), data + data]:
            info.write_text(bad)
            with self.assertRaisesRegex(ValueError, 'missing/ambiguous'):
                self.capture()

    def test_actual_dependency_and_retained_bytes_drift(self):
        proof = self.capture()
        Path(self.roles['cli']['cargo_artifact']['target']['src_path']).write_text('// drift')
        with self.assertRaisesRegex(ValueError, 'census/content'):
            self.replay(proof)
        Path(self.roles['cli']['cargo_artifact']['target']['src_path']).write_text('// actual crate source')
        Path(proof['roles']['cli']['retained_dep_info']).write_text('corrupted')
        with self.assertRaisesRegex(ValueError, 'dep-info changed'):
            self.replay(proof)

    def test_role_and_cargo_epoch_mismatch_rejected(self):
        r = self.roles['cli']['cargo_artifact']
        r['target']['src_path'] = str(self.source / 'src/foreign.rs')
        with self.assertRaisesRegex(ValueError, 'record missing/ambiguous'):
            self.capture()

    def test_spaces_hash_dollar_colon_backslash_and_continuation(self):
        special = self.source / 'src/s p#$:ec\\ial.rs'
        special.write_text('// special path')
        src = Path(self.roles['cli']['cargo_artifact']['target']['src_path'])
        self.write_info('cli', [src, special])
        p = self.infos['cli']
        text = p.read_text().replace(' ' + escaped(special), ' \\\n ' + escaped(special), 1)
        p.write_text(text + '# env-dep:MY_SELECTED_VALUE=some value\n')
        proof = self.capture()
        self.assertIn(str(special.resolve()), proof['roles']['cli']['dependencies'])
        self.assertTrue(self.replay(proof))

    def test_unparseable_make_is_never_guessed(self):
        for bad in [b'', b'no rule', b'a: b\\', b'a: $(wildcard x)', b'a: x # hidden', b'a: b: c', b'a: x\\q', b'a: \xff', b'a: x; echo']:
            with self.subTest(data=bad), self.assertRaises((ValueError, UnicodeDecodeError)):
                h.make_rules(bad)

    def test_waiver_root_role_and_log_cannot_change_on_replay(self):
        proof = self.capture()
        with self.assertRaisesRegex(ValueError, 'waiver roots changed'):
            h.recreate_proof(proof, self.roles, self.log, self.source, [])
        self.log.write_text(self.log.read_text() + '\n')
        with self.assertRaisesRegex(ValueError, 'epoch log changed'):
            self.replay(proof)

    def test_all_extra_nonempty_dependency_rules_must_agree(self):
        p = self.infos['cli']
        p.write_text(p.read_text() + 'unrelated-output: ' + escaped(self.fixture / 'caller.rs') + '\n')
        with self.assertRaisesRegex(ValueError, 'inconsistent'):
            self.capture()


class ReusePolicyContracts(unittest.TestCase):
    def test_only_exact_recipe_and_fixture_delta_is_admissible(self):
        before = {'src/lib.rs':'a', 'Cargo.toml':'b', 'scripts/verify-jvm-component-delivery.py':'c',
                  'tests/fixtures/delivery/caller.rs':'d', 'runtime/java-jvm/src/lib.rs':'e'}
        after = dict(before)
        after['scripts/verify-jvm-component-delivery.py'] = 'new recipe'
        after['scripts/jvm_component_dep_info.py'] = 'new helper'
        after['tests/fixtures/delivery/caller.rs'] = 'new caller'
        h.validate_source_delta(before, after, 'tests/fixtures/delivery')
        for path in ['src/lib.rs','Cargo.toml','runtime/java-jvm/src/lib.rs','scripts/checkpoint_support.py', 'tests/fixtures/other/source.java']:
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, 'source mismatch'):
                h.validate_source_delta(before, {**after, path:'forbidden'}, 'tests/fixtures/delivery')

    def test_old_recipe_is_guarded_from_exact_frozen_copy_not_live_tool_waiver(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root/'scripts').mkdir()
            old = root/'snapshot'
            (old/'scripts').mkdir(parents=True)
            recipe = 'scripts/verify-jvm-component-delivery.py'
            (root/recipe).write_text('current recipe')
            (old/recipe).write_text('old recipe')
            external = root/'rustc'
            external.write_text('same tool')
            old_tools = {str(root/recipe):h.sha(old/recipe), str(external):h.sha(external)}
            current = {str(root/recipe):h.sha(root/recipe), str(external):h.sha(external)}
            rows = {recipe:h.sha(old/recipe)}
            mapped = h.archived_tool_rows(old_tools,current,root,old,rows)
            self.assertNotIn(str(root/recipe),mapped)
            self.assertEqual(mapped[str(old/recipe)],rows[recipe])
            (old/recipe).write_text('corrupt old recipe')
            with self.assertRaisesRegex(ValueError,'archived recipe'):
                h.archived_tool_rows(old_tools,current,root,old,rows)

    def test_external_tool_drift_is_never_a_recipe_exception(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            with self.assertRaisesRegex(ValueError,'tool epoch differs'):
                h.archived_tool_rows({'/external/javac':'old'}, {'/external/javac':'new'}, root, root/'source', {})

    def test_recipe_waiver_also_requires_compiled_input_exclusion(self):
        fixture = DepInfoContracts('test_retained_replay_after_target_retired_and_oracle_edited')
        fixture.setUp()
        try:
            recipe=fixture.source/'scripts/verify-jvm-component-delivery.py'
            recipe.parent.mkdir()
            recipe.write_text('embedded recipe')
            src=Path(fixture.roles['cli']['cargo_artifact']['target']['src_path'])
            fixture.write_info('cli',[src,recipe])
            fixture.waivers.append(str(recipe))
            with self.assertRaisesRegex(ValueError,'normal compiled input'):
                fixture.capture()
        finally:
            fixture.tearDown()


if __name__ == '__main__':
    unittest.main()
