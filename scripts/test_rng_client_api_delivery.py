import copy
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('rng_delivery', HERE / 'verify_rng_client_api_delivery.py')
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
behavior_spec = importlib.util.spec_from_file_location('rng_behavior', m.REPO / 'scripts/verify-commons-statistics-ranking.py')
behavior = importlib.util.module_from_spec(behavior_spec)
behavior_spec.loader.exec_module(behavior)
from checkpoint_support import lifecycle_ok


class DeliveryControls(unittest.TestCase):
    def test_review_hash_and_missing_world_rejected(self):
        review = dict(schema='rng-client-api-reviewed-delivery-v1', decision=dict(approved=True, reviewer='test', rationale='negative test'), packets={})
        raw = json.dumps(review).encode()
        with self.assertRaisesRegex(RuntimeError, 'review SHA'):
            m.review_identity(review, raw, '0' * 64)
        with self.assertRaisesRegex(RuntimeError, 'three exact'):
            m.review_identity(review, raw, m.digest(raw))

    def test_unapproved_review_refuses_even_with_correct_digest(self):
        raw = json.dumps(dict(schema='rng-client-api-reviewed-delivery-v1', decision=dict(approved=False), packets={name:{} for name in m.MODES})).encode()
        with self.assertRaisesRegex(RuntimeError, 'approval missing'):
            m.review_identity(json.loads(raw), raw, m.digest(raw))

    def test_same_count_wrong_original_id_and_missing_derived_rejected(self):
        originals = [{'id_sha256':'a', 'kind':'method', 'name':'left'}, {'id_sha256':'b', 'kind':'method', 'name':'right'}]
        claimed = [{'original_id':row['id_sha256'], 'original':row} for row in originals]
        m.exact_rows(claimed, originals)
        wrong = copy.deepcopy(claimed)
        wrong[0]['original_id'] = 'same_count_foreign_id'
        with self.assertRaises(RuntimeError): m.exact_rows(wrong, originals)
        derived = [{'owner_binary':'P', 'kind':'CONSTRUCTOR', 'name':'<init>', 'erased_descriptor':'()V'}]
        with self.assertRaises(RuntimeError): m.exact_derived([], derived)

    def test_partial_full_member_refused(self):
        with tempfile.TemporaryDirectory(prefix='rng-review-item-') as temp:
            root = Path(temp)
            text = 'impl P {\n    pub fn run() {}\n}\n'
            (root / 'body.rs').write_text(text)
            start = text.index('pub fn')
            end = text.index('}', start) + 1
            ref = dict(packet='case', path='body.rs', file_sha256=m.digest(text.encode()),
                       source_owner='P', rust_owner='P', rust_trait=None, kind='method', symbol='run',
                       start_utf8_byte=start, end_utf8_byte=end, item_sha256=m.digest(text[start:end].encode()),
                       outer_attributes_sha256=m.digest(b'    '))
            m.artifact(ref, {'case':root}, 'P')
            ref['end_utf8_byte'] -= 1
            with self.assertRaises(RuntimeError): m.artifact(ref, {'case':root}, 'P')

    def test_package_info_is_explicit_and_exact(self):
        package = next(path for path in m.SOURCE_PATHS if path.endswith('package-info.java'))
        good = dict(package_info=dict(path=package, sha256='known', no_runtime_declarations=True), corpus=dict(sources={package:'known'}), declarations=[])
        m.validate_package_info(good)
        for change in ('missing_disposition', 'wrong_hash', 'fake_runtime_member'):
            bad = copy.deepcopy(good)
            if change == 'missing_disposition': bad['package_info']['no_runtime_declarations'] = False
            elif change == 'wrong_hash': bad['package_info']['sha256'] = 'changed'
            else: bad['declarations'] = [{'original':{'relative_path':package}}]
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                m.validate_package_info(bad)

    def test_runtime_init_approval_not_inferred_from_parity(self):
        with self.assertRaisesRegex(RuntimeError, 'initialization review'):
            m.validate_completion_extras({'closure_review':{'items':[{'approved':True}], 'initialization_review_complete':False}}, {}, {}, lifecycle_ok)

    def test_unapproved_runtime_item_and_stale_counter_report_refused(self):
        with self.assertRaisesRegex(RuntimeError, 'runtime item review unapproved'):
            m.validate_completion_extras({'closure_review':{'items':[{'approved':False}]}}, {}, {}, lifecycle_ok)
        with tempfile.TemporaryDirectory(prefix='rng-review-counter-') as temp:
            root = Path(temp);(root / 'translation').mkdir()
            (root / 'translation/idiom-sweep.tsv').write_text('signal\toccurrences\n')
            packet = {'baseline':str(root), 'counter_review':{'report_sha256':'0' * 64}}
            with self.assertRaisesRegex(RuntimeError, 'counter report differs'):
                m.validate_counter_review(packet, {}, root, {})

    def test_behavior_ledger_binds_all_ids_worlds_and_exact_observer_method_rows(self):
        method = dict(id_sha256='method-id', kind='method', name='run', relative_path='acceptance/Oracle.java', source_sha256='source-sha',
                      has_source_body_or_initializer=True, span={'valid':True}, body_or_initializer_span={'valid':True})
        observers = {world:[method] for world in m.MODES}
        extensions = {world:{'acceptance/Oracle.java':{'sha256':'source-sha'}} for world in m.MODES}
        ledger = {key:dict(approved=True, rationale='isolated schema guard fixture', references=[dict(packet=world, original_id='method-id', original=method, case_description='specific assertion', generated_artifacts=[{'packet':world, 'symbol':'run', 'item_sha256':'body'}]) for world in sorted(worlds)]) for key,worlds in m.BEHAVIOR_REQUIREMENTS.items()}
        reviews = {world:[dict(original_id='method-id', original=method, artifacts=[{'packet':world, 'symbol':'run', 'item_sha256':'body'}])] for world in m.MODES}
        m.validate_behavior_requirements(ledger, observers, extensions, reviews)
        for change in ('missing_requirement','unapproved','wrong_world','wrong_method','changed_source','signature_only','missing_generated_body'):
            bad = copy.deepcopy(ledger)
            row = bad['abstract_provider_ports_only']
            if change == 'missing_requirement': bad.pop('jump')
            elif change == 'unapproved': row['approved'] = False
            elif change == 'wrong_world': row['references'].pop()
            elif change == 'wrong_method': row['references'][0]['original_id'] = 'foreign-id'
            elif change == 'changed_source': row['references'][0]['original']['source_sha256'] = 'changed'
            elif change == 'signature_only': row['references'][0]['original']['has_source_body_or_initializer'] = False
            else: row['references'][0]['generated_artifacts'] = []
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                m.validate_behavior_requirements(bad, observers, extensions, reviews)

    def test_all_three_world_roles_required_separately(self):
        refs = [dict(packet=world, role='body', kind='method', symbol='run', item_sha256='body', outer_attributes_sha256='attributes') for world in m.MODES]
        notes = {world:dict(approved=True, rationale='isolated role guard', items_changed_from_matrix=False) for world in m.MODES}
        row = dict(artifacts=refs, world_reviews=notes)
        m.world_mappings(row, dict.fromkeys(m.MODES), {'body'})
        row['artifacts'] = [refs[0]]
        with self.assertRaises(RuntimeError): m.world_mappings(row, dict.fromkeys(m.MODES), {'body'})

    def test_counter_occurrences_cannot_be_omitted_duplicated_or_grouped_under_missing_item(self):
        with tempfile.TemporaryDirectory(prefix='rng-counter-inventory-') as temp:
            root = Path(temp)
            generated = root / 'translation/generated-crate/src/generated'
            generated.mkdir(parents=True)
            (generated / 'one.rs').write_text('type A = Box<dyn std::any::Any>; type B = Box<dyn std::any::Any>;')
            (root / 'translation/generated-shared-support.rs').write_text('')
            guards = {}
            actual = m.counter_occurrences(root, 'unmodelled_types', guards)
            self.assertEqual(len(actual), 2)
            groups = [dict(item_index=0, rationale='one full reviewed item contains both matches', occurrences=actual)]
            m.validate_occurrence_groups(groups, actual, [{}])
            for mode in ('missing','duplicate','wrong_offset','no_item'):
                bad = copy.deepcopy(groups)
                if mode == 'missing': bad[0]['occurrences'].pop()
                elif mode == 'duplicate': bad[0]['occurrences'].append(actual[0])
                elif mode == 'wrong_offset': bad[0]['occurrences'][0]['start_utf8_byte'] += 1
                else: bad[0]['item_index'] = 1
                with self.subTest(mode=mode), self.assertRaises(RuntimeError):
                    m.validate_occurrence_groups(bad, actual, [{}])

    def test_counter_group_links_complete_source_item_to_same_final_owner(self):
        with tempfile.TemporaryDirectory(prefix='rng-counter-links-') as temp:
            root = Path(temp)
            generated = root / 'translation/generated-crate/src/generated'; generated.mkdir(parents=True)
            final = root / 'final'; final.mkdir()
            text = 'pub fn opaque(_a: Box<dyn std::any::Any>) {}'
            raw_path = generated / 'one.rs';raw_path.write_text(text)
            (root / 'translation/generated-shared-support.rs').write_text('')
            (final / 'body.rs').write_text(text)
            raw_ref = dict(packet='rng-stream', path=raw_path.relative_to(root).as_posix(), file_sha256=m.digest(text.encode()),
                           rust_owner=None, rust_trait=None, kind='method', symbol='opaque', start_utf8_byte=0,
                           end_utf8_byte=len(text), item_sha256=m.digest(text.encode()), outer_attributes_sha256=m.digest(b''))
            final_ref = {**raw_ref, 'path':'body.rs'}
            actual = m.counter_occurrences(root, 'unmodelled_types', {})
            group = dict(item_index=0, rationale='same complete helper', raw_item=raw_ref, occurrences=actual)
            m.validate_group_item_links([group], [{'artifact':final_ref}], root, final, 'rng-stream')
            bad = copy.deepcopy(group); bad['occurrences'][0]['path'] = 'another.rs'
            with self.assertRaisesRegex(RuntimeError, 'counter input/item file differs'):
                m.validate_group_item_links([bad], [{'artifact':final_ref}], root, final, 'rng-stream')

    def test_each_rng_mode_java_classfiles_and_reported_oracles_cannot_enter_native_dep_info(self):
        for mode in m.MODES:
            with self.subTest(mode=mode), tempfile.TemporaryDirectory(prefix='rng-java-dep-') as temp:
                root = Path(temp); base=root/'baseline'; parity_root=root/'parity'; generated=root/'generated'
                base.mkdir();parity_root.mkdir();generated.mkdir()
                java_main = behavior.PROBES[mode][0]
                simple = java_main.rsplit('.',1)[-1]
                original = root/(simple+'.java');original.write_text('class '+simple+' {}')
                production = root/'UniformRandomProvider.java';production.write_text('interface UniformRandomProvider {}')
                extension = 'acceptance/'+simple+'.java'
                class_name = java_main.replace('.','/')+'.class'
                declared = generated/'tests/independent_oracle.rs'
                result = dict(sources={'production/UniformRandomProvider.java':{'path':str(production)}}, extensions={extension:{'path':str(original)}})
                parity = dict(java_classes={class_name:'hash'}, native_dep_info={'declared_oracle_tests':[str(declared)]},
                    declared_oracle_test_inputs={'tests/independent_oracle.rs':'hash'},
                    process_marker_inventory=[{'path':'tests/reported_classpath_oracle.rs'}],
                    commands=[dict(label='original',command=['java','-cp',str(parity_root/'classes'),java_main])])
                rust = generated/'ordinary_helper.rs';rust.write_text('pub fn native_helper() {}')
                def dependencies(path):
                    return m.native_dependency_paths(('native: '+str(path)+'\n').encode(), [root])
                m.reject_original_java_dependencies(dependencies(rust), result, parity, base, parity_root, generated)
                bad = [production, original, base/'staged'/extension, parity_root/'callers'/original.name,
                       parity_root/'classes'/class_name, root/'foreign.java', root/'foreign.class',
                       declared, generated/'tests/reported_classpath_oracle.rs', parity_root/'classes/catalog.bin']
                for path in bad:
                    with self.subTest(mode=mode,path=str(path)), self.assertRaises(RuntimeError):
                        m.reject_original_java_dependencies(dependencies(path), result, parity, base, parity_root, generated)

    def make_parity(self):
        temp = tempfile.TemporaryDirectory(prefix='rng-delivery-outputs-')
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        # Minimal case-proof fixture, NOT a fabricated final delivery review.
        outcome = dict(started=True, exit_code=0, direct_child_reaped=True, error=None, pending_signal=None, cleanup=[])
        environment = {'JAVA_HOME':'/test-jdk19'}
        commands = [dict(label=label, command=[], environment={}, outcome=outcome.copy())
                    for label in ('javac','native-lock','native-build','native-linkage','original','native')]
        for row in commands:
            if row['label'] == 'original':
                row.update(command=['/test-jdk19/bin/java','-Xss8m','-cp',str(root / 'classes'),'ClientApiScalarOracle'], environment=environment.copy())
            elif row['label'] == 'native':
                row.update(command=[str(root / 'target/debug/statistics-ranking-core-probe')], environment=dict(PATH='', JAVA_HOME='/__native_ranking_no_jvm__', RUST_MIN_STACK='8388608'))
        parity = dict(status='PASS_RNG_CLIENT_API_SCALAR_DIAGNOSTIC_NOT_BODY_ADMISSION', probe='rng-scalar', native_translation_accepted=False,
                      final_guards_equal=True, all_started_children_reaped=True, environment=environment, commands=commands,
                      verified_cases=[dict(name='default', arguments=[], exact_rows=1, stdout_sha256=m.digest(b'0\n'), stderr_sha256=m.digest(b''))])
        for name in ('original.stdout','native.stdout'): (root / name).write_bytes(b'0\n')
        for name in ('original.stderr','native.stderr'): (root / name).write_bytes(b'')
        return parity, root

    def test_case_proof_replays_without_granting_delivery_admission(self):
        parity, root = self.make_parity()
        _, guards = m.case_proof(parity, root, 'rng-scalar', behavior, lifecycle_ok)
        self.assertEqual(len(guards), 4)
        self.assertFalse(parity['native_translation_accepted'])
        (root / 'native.stdout').write_bytes(b'changed')
        with self.assertRaises(RuntimeError): m.check_file_guards(guards)

    def test_native_environment_is_checked_per_command(self):
        parity, root = self.make_parity()
        parity['environment']['PATH'] = ''
        next(row for row in parity['commands'] if row['label'] == 'native')['environment']['PATH'] = '/usr/bin'
        with self.assertRaisesRegex(RuntimeError, 'native JVM/stack'):
            m.case_proof(parity, root, 'rng-scalar', behavior, lifecycle_ok)

    def test_both_zero_streams_swapped_still_fail_recorded_hash(self):
        parity, root = self.make_parity()
        (root / 'original.stdout').write_bytes(b'0\r\n')
        (root / 'native.stdout').write_bytes(b'0\r\n')
        with self.assertRaisesRegex(RuntimeError, 'output digest'):
            m.case_proof(parity, root, 'rng-scalar', behavior, lifecycle_ok)


if __name__ == '__main__': unittest.main()
