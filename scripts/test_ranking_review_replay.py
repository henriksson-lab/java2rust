"""Small adversarial fixtures for replay gates, not a fabricated delivery review."""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(REPO / 'scripts'))

def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value

CHECK = module('review_candidate', HERE / 'verify_ranking_delivery.py')
BEHAVIOR = module('ranking_behavior', REPO / 'scripts/verify-commons-statistics-ranking.py')
from checkpoint_support import lifecycle_ok


class ReplayGuards(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='ranking-review-guards-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.original = dict(id_sha256='a' * 64, kind='method', name='run',
            owner_binary='p.A', has_source_body_or_initializer=True, source_sha256='b' * 64,
            span=dict(start_utf16=3, end_utf16=9, sha256_utf8='c' * 64))
        self.row = dict(original_id=self.original['id_sha256'], original=copy.deepcopy(self.original),
            world_reviews={'matrix':dict(approved=True,rationale='Reviewed matrix item',items_changed_from_matrix=False)})
        self.text = ('// UTF8 é before all byte offsets\npub struct A { value: i32 }\n'
            'impl A {\n    pub fn run() -> i32 { let quoted = "}"; 1 }\n'
            '    pub const DATA: [u8; 2] = [1, 2];\n}\n'
            'impl B {\n    pub fn run() -> i32 { let quoted = "}"; 1 }\n}\n'
            'pub trait C { fn run(&self) -> i32; }\n'
            'pub static ARRAY: [u8; 2] = [1, 2];\n')
        (self.root / 'source.rs').write_text(self.text)

    def ref(self, selected='pub fn run() -> i32 { let quoted = "}"; 1 }', owner='A', kind='method', symbol='run'):
        raw = self.text.encode()
        start = raw.index(selected.encode())
        from rust_item_utils import attached_outer_item_start
        char_start = len(raw[:start].decode())
        lines = self.text.splitlines(keepends=True)
        line = self.text.count('\n', 0, char_start)
        outer = sum(map(len, lines[:attached_outer_item_start(lines, line)]))
        attributes = CHECK.digest(self.text[outer:char_start].encode())
        return dict(packet='matrix', path='source.rs', source_owner='p.A', rust_owner=owner,
            file_sha256=CHECK.digest(raw), start_utf8_byte=start, end_utf8_byte=start+len(selected.encode()),
            item_sha256=CHECK.digest(selected.encode()), outer_attributes_sha256=attributes, kind=kind, symbol=symbol, role='body')

    def test_explicit_review_sha_and_approval_are_required(self):
        review = dict(schema='ranking-reviewed-delivery-v1', decision=dict(approved=True, reviewer='Human', rationale='Exact body review'))
        raw = json.dumps(review).encode()
        CHECK.review_identity(review, raw, CHECK.digest(raw))
        with self.assertRaises(RuntimeError):
            CHECK.review_identity(review, raw, '0' * 64)
        review['decision']['approved'] = False
        raw = json.dumps(review).encode()
        with self.assertRaises(RuntimeError):
            CHECK.review_identity(review, raw, CHECK.digest(raw))

    def test_exact_original_rows_reject_missing_extra_duplicate_and_stale(self):
        CHECK.exact_rows([self.row], [self.original])
        for changed in ([], [self.row, self.row], [dict(self.row, original_id='d' * 64)]):
            with self.subTest(changed=changed), self.assertRaises(RuntimeError):
                CHECK.exact_rows(changed, [self.original])
        for key in ('owner_binary', 'source_sha256', 'span'):
            row = copy.deepcopy(self.row)
            row['original'][key] = 'changed'
            with self.subTest(key=key), self.assertRaises(RuntimeError):
                CHECK.exact_rows([row], [self.original])

    def test_full_body_storage_type_and_trait_spans_replay_with_literal_safe_boundaries(self):
        CHECK.artifact(self.ref(), {'matrix': self.root}, 'p.A')
        CHECK.artifact(self.ref('pub const DATA: [u8; 2] = [1, 2];', kind='const', symbol='DATA'), {'matrix': self.root}, 'p.A')
        CHECK.artifact(self.ref('pub static ARRAY: [u8; 2] = [1, 2];', owner=None, kind='storage', symbol='ARRAY'), {'matrix': self.root}, 'p.A')
        CHECK.artifact(self.ref('pub struct A { value: i32 }', owner=None, kind='type', symbol='A'), {'matrix': self.root}, 'p.A')
        CHECK.artifact(self.ref('fn run(&self) -> i32;', owner='C', kind='trait_method'), {'matrix': self.root}, 'p.A')

    def test_field_locator_is_inside_complete_owning_type(self):
        ref = dict(self.ref('pub struct A { value: i32 }', owner=None, kind='type', symbol='A'), member='value')
        CHECK.artifact(ref, {'matrix': self.root}, 'p.A')
        with self.assertRaises(RuntimeError):
            CHECK.artifact(dict(ref, member='missing'), {'matrix': self.root}, 'p.A')

    def test_wrong_owner_same_named_body_cannot_replace_selected_method(self):
        ref = self.ref()
        with self.assertRaises(RuntimeError):
            CHECK.artifact(ref, {'matrix': self.root}, 'p.B')
        ref['rust_owner'] = 'B'
        with self.assertRaises(RuntimeError):
            CHECK.artifact(ref, {'matrix': self.root}, 'p.A')
        ref = self.ref()
        ref['start_utf8_byte'] = self.text.encode().rindex(b'pub fn run()')
        ref['end_utf8_byte'] = ref['start_utf8_byte'] + len('pub fn run() -> i32 { let quoted = "}"; 1 }')
        with self.assertRaises(RuntimeError):
            CHECK.artifact(ref, {'matrix': self.root}, 'p.A')

    def test_retained_carrier_arguments_and_trait_owner_are_part_of_identity(self):
        self.text += 'impl Identity for Rc<A> {\n    pub fn identity(&self) -> i32 { 1 }\n}\n'
        self.text += 'impl Identity for Rc<B> {\n    pub fn identity(&self) -> i32 { 1 }\n}\n'
        (self.root / 'source.rs').write_text(self.text)
        ref = self.ref('pub fn identity(&self) -> i32 { 1 }', owner='Rc<A>', symbol='identity')
        ref['rust_trait'] = 'Identity'
        CHECK.artifact(ref, {'matrix': self.root}, 'p.A')
        for wrong in ('Rc<B>', 'Rc'):
            with self.subTest(owner=wrong), self.assertRaises(RuntimeError):
                CHECK.artifact(dict(ref, rust_owner=wrong), {'matrix': self.root}, 'p.A')
        with self.assertRaises(RuntimeError):
            CHECK.artifact(dict(ref, rust_trait=None), {'matrix': self.root}, 'p.A')

    def test_body_edits_partial_spans_and_foreign_paths_are_refused(self):
        for change in ('body', 'partial', 'parent', 'absolute', 'packet', 'symlink'):
            ref = self.ref()
            if change == 'body':
                ref['item_sha256'] = '0' * 64
            elif change == 'partial':
                ref['end_utf8_byte'] -= 2
                ref['item_sha256'] = CHECK.digest(self.text.encode()[ref['start_utf8_byte']:ref['end_utf8_byte']])
            elif change == 'parent':
                ref['path'] = '../source.rs'
            elif change == 'absolute':
                ref['path'] = str(self.root / 'source.rs')
            elif change == 'packet':
                ref['packet'] = 'unreviewed'
            else:
                (self.root / 'alias.rs').symlink_to(self.root / 'source.rs')
                ref['path'] = 'alias.rs'
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                CHECK.artifact(ref, {'matrix': self.root}, 'p.A')

    def test_declared_body_cannot_be_replaced_by_trait_signature_or_missing_initializer(self):
        row = dict(self.row, disposition='method_body', semantic_review='Reviewed exact method', artifacts=[self.ref()])
        CHECK.declaration_rows([row], {'matrix': self.root})
        changed = copy.deepcopy(row)
        changed['artifacts'][0] = self.ref('fn run(&self) -> i32;', owner='C', kind='trait_method')
        with self.assertRaises(RuntimeError):
            CHECK.declaration_rows([changed], {'matrix': self.root})
        field = dict(self.row, original=dict(self.original, kind='field'), disposition='field_storage',
            semantic_review='Reviewed field', artifacts=[dict(self.ref('pub static ARRAY: [u8; 2] = [1, 2];', owner=None, kind='storage', symbol='ARRAY'), role='storage')])
        with self.assertRaises(RuntimeError):
            CHECK.declaration_rows([field], {'matrix': self.root})

    def test_derived_rows_have_their_own_exact_inventory(self):
        original = dict(owner_binary='p.Enum', kind='METHOD', name='values', erased_descriptor='()[Lp/Enum;')
        row = dict(original=original, disposition='enum_helper', rationale='Reviewed native enum values', artifacts=[self.ref()])
        CHECK.exact_derived([row], [original])
        for rows in ([], [row, row], [dict(row, original=dict(original, name='valueOf'))]):
            with self.assertRaises(RuntimeError):
                CHECK.exact_derived(rows, [original])

    def packet(self):
        hashes = {'cli': 'a' * 64, 'regular-rlib': 'b' * 64}
        sources = {str(i): str(i) * 64 for i in range(5)}
        review = dict(corpus=dict(id='commons-statistics-ranking-1.3', commit=CHECK.PIN, sources=sources, production_dependencies=[]), producer=dict(sha256=hashes))
        result = dict(status='COMPLETE_NATIVE_FULL_CLOSURE_COMPILE_DIAGNOSTIC_NOT_EXECUTION_ACCEPTANCE', final_guards_equal=True,
            all_started_children_reaped=True, corpus=review['corpus'], sources={p: dict(sha256=sha) for p, sha in sources.items()}, resources={},
            producer_roles={name: dict(sha256=sha) for name, sha in hashes.items()})
        parity = dict(baseline=str(self.root), probe='reentry', roles=result['producer_roles'])
        return result, parity, review

    def test_cross_packet_production_roles_mode_path_and_guard_drift_are_rejected(self):
        result, parity, review = self.packet()
        CHECK.packet_identity(result, parity, review, 'reentry', self.root)
        for change in ('production', 'role', 'mode', 'path', 'guard', 'pin', 'dependency'):
            result, parity, review = copy.deepcopy(self.packet())
            if change == 'production': result['sources']['0']['sha256'] = 'changed'
            elif change == 'role': parity['roles']['cli']['sha256'] = 'changed'
            elif change == 'mode': parity['probe'] = 'random'
            elif change == 'path': parity['baseline'] = str(self.root / 'other')
            elif change == 'guard': result['final_guards_equal'] = False
            elif change == 'dependency': result['corpus'] = dict(result['corpus'], production_dependencies=['unreviewed'])
            else: result['corpus'] = dict(result['corpus'], commit='changed')
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                CHECK.packet_identity(result, parity, review, 'reentry', self.root)

    def case_packet(self, probe='reentry'):
        parity = dict(status='PASS_' + BEHAVIOR.PROBES[probe][2] + '_DIAGNOSTIC_NOT_BODY_ADMISSION', final_guards_equal=True,
            all_started_children_reaped=True, probe=probe, native_translation_accepted=False,
            environment={'JAVA_HOME': '/jdk19'}, commands=[], verified_cases=[])
        for stage in ('javac', 'native-lock', 'native-build', 'native-linkage'):
            parity['commands'].append(dict(label=stage, command=[], environment={},
                outcome=dict(started=True, exit_code=0, direct_child_reaped=True, error=None, pending_signal=None, cleanup=[])))
        output = b''.join(str(i).encode() + b'\n' for i in range(207)) if probe == 'matrix' else b'0\n'
        for case, args in BEHAVIOR.probe_launches(probe):
            for backend in ('original', 'native'):
                label = backend if case == 'default' else backend + '-' + case
                (self.root / (label + '.stdout')).write_bytes(output)
                (self.root / (label + '.stderr')).write_bytes(b'')
                argv = ['/jdk19/bin/java', '-Xss8m', '-cp', str(self.root / 'classes'), BEHAVIOR.PROBES[probe][0], *args] if backend == 'original' else [str(self.root / 'target/debug/statistics-ranking-core-probe'), *args]
                parity['commands'].append(dict(label=label, command=argv,
                    environment={'PATH': '', 'JAVA_HOME': '/__native_ranking_no_jvm__', 'RUST_MIN_STACK': '8388608'},
                    outcome=dict(started=True, exit_code=0, direct_child_reaped=True, error=None, pending_signal=None, cleanup=[])))
            parity['verified_cases'].append(dict(name=case, arguments=list(args), exact_rows=len(output.splitlines()),
                stdout_sha256=CHECK.digest(output), stderr_sha256=CHECK.digest(b'')))
        return parity

    def test_both_actual_cases_and_exact_native_environment_are_required(self):
        CHECK.case_proof(self.case_packet(), self.root, 'reentry', BEHAVIOR, lifecycle_ok)
        for change in ('case', 'duplicate', 'argv', 'main', 'native_path', 'jvm', 'stack', 'reap', 'stderr', 'output'):
            parity = self.case_packet()
            if change == 'case': parity['commands'].pop()
            elif change == 'duplicate': parity['commands'].append(parity['commands'][0])
            elif change == 'argv': parity['commands'][-1]['command'][-1] = 'primitive'
            elif change == 'main': parity['commands'][4]['command'][-2] = 'WrongOracle'
            elif change == 'native_path': parity['commands'][-1]['command'][0] = '/other/native'
            elif change == 'jvm': parity['commands'][-1]['environment']['PATH'] = '/usr/bin'
            elif change == 'stack': parity['commands'][-1]['environment']['RUST_MIN_STACK'] = '16777216'
            elif change == 'reap': parity['commands'][-1]['outcome']['direct_child_reaped'] = False
            elif change == 'stderr': (self.root / 'native-ranking.stderr').write_bytes(b'warning')
            else: (self.root / 'native-ranking.stdout').write_bytes(b'1\n')
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                CHECK.case_proof(parity, self.root, 'reentry', BEHAVIOR, lifecycle_ok)

    def test_recorded_case_digests_refuse_matching_replaced_matrix_streams(self):
        parity = self.case_packet('matrix')
        CHECK.case_proof(parity, self.root, 'matrix', BEHAVIOR, lifecycle_ok)
        approved_result = json.dumps(parity, sort_keys=True)
        for backend in ('original', 'native'):
            (self.root / (backend + '.stdout')).write_bytes(b'0\n' * 207)
        # Equal207 rows is insufficient: approved RESULT still binds old bytes.
        self.assertEqual(json.dumps(parity, sort_keys=True), approved_result)
        with self.assertRaises(RuntimeError):
            CHECK.case_proof(parity, self.root, 'matrix', BEHAVIOR, lifecycle_ok)
        for change in ('both_stderr', 'missing', 'duplicate', 'extra', 'name', 'args', 'rows', 'stdout', 'stderr', 'field'):
            parity = self.case_packet('matrix')
            if change == 'both_stderr':
                for backend in ('original', 'native'):
                    (self.root / (backend + '.stderr')).write_bytes(b'same warning')
            elif change == 'missing': parity['verified_cases'].clear()
            elif change == 'duplicate': parity['verified_cases'].append(parity['verified_cases'][0])
            elif change == 'extra': parity['verified_cases'].append(dict(parity['verified_cases'][0], name='unchecked'))
            elif change == 'name': parity['verified_cases'][0]['name'] = 'other'
            elif change == 'args': parity['verified_cases'][0]['arguments'] = ['unchecked']
            elif change == 'rows': parity['verified_cases'][0]['exact_rows'] = 1
            elif change == 'stdout': parity['verified_cases'][0]['stdout_sha256'] = '0' * 64
            elif change == 'stderr': parity['verified_cases'][0]['stderr_sha256'] = '0' * 64
            else: parity['verified_cases'][0]['unreviewed'] = True
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                CHECK.case_proof(parity, self.root, 'matrix', BEHAVIOR, lifecycle_ok)

    def test_case_and_reviewed_readelf_depinfo_files_are_bookended(self):
        parity = self.case_packet('matrix')
        _, guards = CHECK.case_proof(parity, self.root, 'matrix', BEHAVIOR, lifecycle_ok)
        CHECK.check_file_guards(guards)
        (self.root / 'native.stdout').write_bytes(b'0\n' * 207)
        with self.assertRaises(RuntimeError): CHECK.check_file_guards(guards)
        parity = self.case_packet('matrix')
        (self.root / 'native-linkage.stdout').write_text('(NEEDED) [libc.so.6]\n')
        dep = self.root / 'target/debug/probe.d'
        dep.parent.mkdir(parents=True)
        dep.write_text('probe: main.rs\n')
        parity['native_dep_info'] = dict(files={str(dep): CHECK.file_sha(dep)})
        paths = ['original.stdout', 'original.stderr', 'native.stdout', 'native.stderr', 'native-linkage.stdout', 'target/debug/probe.d']
        packet = dict(run_artifacts_sha256={p: CHECK.file_sha(self.root / p) for p in paths})
        guards = CHECK.run_artifacts(packet, parity, self.root, 'matrix', BEHAVIOR)
        CHECK.check_file_guards(guards)
        (self.root / 'native-linkage.stdout').write_text('(NEEDED) [libjvm.so]\n')
        with self.assertRaises(RuntimeError): CHECK.check_file_guards(guards)
        with self.assertRaises(RuntimeError): CHECK.run_artifacts(packet, parity, self.root, 'matrix', BEHAVIOR)
        (self.root / 'native-linkage.stdout').write_text('(NEEDED) [libc.so.6]\n')
        for key in ('native-linkage.stdout', 'target/debug/probe.d', 'native.stdout'):
            changed = copy.deepcopy(packet)
            changed['run_artifacts_sha256'].pop(key)
            with self.subTest(missing=key), self.assertRaises(RuntimeError):
                CHECK.run_artifacts(changed, parity, self.root, 'matrix', BEHAVIOR)
        changed = copy.deepcopy(packet)
        changed['run_artifacts_sha256']['extra'] = '0' * 64
        with self.assertRaises(RuntimeError): CHECK.run_artifacts(changed, parity, self.root, 'matrix', BEHAVIOR)
        dep.write_text('probe: changed.rs\n')
        changed = copy.deepcopy(packet)
        changed['run_artifacts_sha256']['target/debug/probe.d'] = CHECK.file_sha(dep)
        with self.assertRaises(RuntimeError): CHECK.run_artifacts(changed, parity, self.root, 'matrix', BEHAVIOR)

    def test_every_world_requires_complete_mapping_roles_and_explicit_change_review(self):
        row = dict(self.row, disposition='method_body', semantic_review='Reviewed exact source method', artifacts=[self.ref()])
        roots = {mode: self.root for mode in CHECK.MODES}
        with self.assertRaises(RuntimeError): CHECK.declaration_rows([row], roots)
        row['artifacts'] = [dict(self.ref(), packet=mode) for mode in CHECK.MODES]
        row['world_reviews'] = {mode:dict(approved=True, rationale='Reviewed this exact world', items_changed_from_matrix=False) for mode in CHECK.MODES}
        CHECK.declaration_rows([row], roots)
        for change in ('missing', 'role', 'review', 'approval', 'changed'):
            changed = copy.deepcopy(row)
            if change == 'missing': changed['artifacts'] = [r for r in changed['artifacts'] if r['packet'] != 'reentry']
            elif change == 'role': changed['artifacts'][-1]['role'] = 'signature_only'
            elif change == 'review': changed['world_reviews'].pop('reentry')
            elif change == 'approval': changed['world_reviews']['reentry']['approved'] = False
            else: changed['artifacts'][-1]['item_sha256'] = '0' * 64
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                CHECK.declaration_rows([changed], roots)
        changed = copy.deepcopy(row)
        changed['artifacts'][-1]['item_sha256'] = '0' * 64
        changed['world_reviews']['reentry'].update(items_changed_from_matrix=True, rationale='Explicit changed-item review fixture')
        CHECK.world_mappings(changed, roots, {'body'})
        derived = dict(row, artifacts=[dict(ref, role='derived') for ref in row['artifacts']])
        CHECK.world_mappings(derived, roots, {'derived'})
        derived['artifacts'] = [ref for ref in derived['artifacts'] if ref['packet']=='matrix']
        with self.assertRaises(RuntimeError): CHECK.world_mappings(derived, roots, {'derived'})

    def test_static_lifetime_cannot_be_sliced_into_fake_storage_item(self):
        self.text += "impl A { pub const LABEL: &'static str = \"a\"; }\n"
        (self.root/'source.rs').write_text(self.text)
        ref=self.ref('static str = "a";',owner='A',kind='storage',symbol='str')
        with self.assertRaises(RuntimeError):CHECK.artifact(ref,{'matrix':self.root},'p.A')

    def test_nested_storage_types_and_middle_of_const_are_not_complete_root_items(self):
        self.text += 'pub fn wrapper() {\n static HIDDEN: i32 = 1;\n struct Hidden { value: i32 }\n}\n'
        self.text += "impl A { pub const LABEL: &'static str = \"a\"; }\n"
        (self.root/'source.rs').write_text(self.text)
        for selected,kind,symbol,owner in [
            ('static HIDDEN: i32 = 1;','storage','HIDDEN',None),
            ('struct Hidden { value: i32 }','type','Hidden',None),
            ('const LABEL: &\'static str = "a";','const','LABEL','A'),
        ]:
            with self.subTest(selected=selected), self.assertRaises(RuntimeError):
                CHECK.artifact(self.ref(selected,owner=owner,kind=kind,symbol=symbol),{'matrix':self.root},'p.A')
        # Selecting the real complete declaration remains valid.
        CHECK.artifact(self.ref('pub const LABEL: &\'static str = "a";',owner='A',kind='const',symbol='LABEL'),{'matrix':self.root},'p.A')

    def test_nested_local_function_is_not_an_associated_source_method(self):
        self.text += 'impl A {\n    pub fn wrapper() {\n        fn run() -> i32 { 1 }\n    }\n}\n'
        (self.root / 'source.rs').write_text(self.text)
        ref = self.ref('fn run() -> i32 { 1 }', owner='A', symbol='run')
        with self.assertRaises(RuntimeError): CHECK.artifact(ref, {'matrix':self.root}, 'p.A')

    def test_jvm_markers_and_linkage_cannot_hide_in_an_unused_source(self):
        CHECK.no_jvm_source('src/lib.rs', 'std::process::id()')
        for source in ('Command::new("java")', 'let x: JavaVM;', 'java2rust_jvm::run()'):
            with self.assertRaises(RuntimeError):
                CHECK.no_jvm_source('src/lib.rs', source)
        CHECK.no_jvm_source(next(iter(CHECK.ORACLE_TESTS)), 'Command::new("javac")')
        with self.assertRaises(RuntimeError):
            CHECK.no_jvm_source('other/tests/oracle.rs', 'Command::new("java")')
        CHECK.no_jvm_linkage(['libc.so.6'])
        for library in ('libjvm.so', 'libjava.so.1', 'libjni-test.so'):
            with self.assertRaises(RuntimeError):
                CHECK.no_jvm_linkage([library])


if __name__ == '__main__':
    unittest.main()
