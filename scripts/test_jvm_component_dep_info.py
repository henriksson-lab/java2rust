import copy
import hashlib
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
        after['scripts/verify-commons-cli-component.py'] = 'reviewed usage-exit recipe fix'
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
            recipe = 'scripts/verify-commons-cli-component.py'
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

    def test_new_recipe_exclusion_replays_old_roots_without_rewriting_them(self):
        fixture = DepInfoContracts('test_retained_replay_after_target_retired_and_oracle_edited')
        fixture.setUp()
        try:
            proof = fixture.capture()
            original_roots = list(proof['waived_roots'])
            extra = [fixture.source / p for p in h.RETRY_RECIPES]
            fixture.replay(proof)
            self.assertEqual(h.validate_additional_exclusions(proof, extra),
                             sorted(str(p.resolve()) for p in extra))
            self.assertEqual(proof['waived_roots'], original_roots)
            fixture.replay(proof)
        finally:
            fixture.tearDown()

    def test_new_recipe_embedded_in_either_old_role_is_not_waivable(self):
        for role in ('cli', 'regular-rlib'):
            with self.subTest(role=role):
                fixture = DepInfoContracts('test_retained_replay_after_target_retired_and_oracle_edited')
                fixture.setUp()
                try:
                    recipe = fixture.source / 'scripts/verify-commons-cli-component.py'
                    recipe.parent.mkdir()
                    recipe.write_text('embedded before new retry policy')
                    source = Path(fixture.roles[role]['cargo_artifact']['target']['src_path'])
                    fixture.write_info(role, [source, recipe])
                    proof = fixture.capture()  # Original roots did not waive this recipe.
                    fixture.replay(proof)
                    with self.assertRaisesRegex(ValueError, 'normal compiled input'):
                        h.validate_additional_exclusions(proof, [recipe])
                finally:
                    fixture.tearDown()



def bytes_sha(data):
    return hashlib.sha256(data).hexdigest()


class CommonsComponentContracts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import importlib.util
        path=Path(__file__).with_name('verify-commons-cli-component.py')
        spec=importlib.util.spec_from_file_location('commons_component_contract_runner',path)
        cls.runner=importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.runner)

    def row(self,index):
        return {'source':'/pin/Probe.java','raw_sha256':'a'*64,'encoding':'UTF-8','kind':'MethodBody',
                'original_owner_identity':'owner','original_declaration_identity':'method-'+str(index),
                'original_range':{'start':index,'end':index+1},'action_index':None,
                'argument_index':None,'chain_kind':None,'constructor_descriptor':None,'id':index}

    def contract(self,selected=132,stdout=b'one\ntwo\n'):
        return {'schema':1,'scope':'selected_diagnostic_demand_spec_not_execution_authority',
                'source_base':'primary','corpus':{},'callbacks':[self.row(i) for i in range(selected)],
                'expected':{'callbacks':420,'selected':selected,'unbound':420-selected,
                            'original_rows':len(stdout.splitlines()),'original_stdout_sha256':bytes_sha(stdout),
                            'oracle_class':'probe.Oracle'}}

    def test_external_profile_flag_is_explicit_and_defaults_fixed93(self):
        required=[]
        for name in ('root','workspace','cargo-home','jdk-home','commons-cli-source','fixture','producer-checkpoint'):
            required.extend(['--'+name,'unused'])
        self.assertEqual(self.runner.arguments(required).contract_profile,'fixed93')
        self.assertEqual(self.runner.arguments(required+['--contract-profile','external']).contract_profile,'external')

    def test_fixed93_defaults_remain_exact_and_external_is_opt_in(self):
        r=self.runner
        c=self.contract(93);c['expected']=dict(r.FIXED_EXPECTED)
        expected=r.validate_contract(c)
        self.assertEqual(expected['selected'],93)
        self.assertEqual(expected['original_rows'],131)
        self.assertEqual(expected['preserved_prefix'],{'rows':120,'sha256':r.PREFIX120})
        with self.assertRaises(RuntimeError):r.validate_contract(self.contract())
        for key,value in [('selected',94),('original_stdout_sha256','0'*64),('prior120_stdout_sha256','1'*64)]:
            bad=copy.deepcopy(c);bad['expected'][key]=value
            with self.assertRaises(RuntimeError):r.validate_contract(bad)

    def test_external_requires_independent_hash_counts_and_exact_oracle_class(self):
        r=self.runner;c=self.contract();expected=r.validate_contract(c,'external')
        self.assertEqual((expected['selected'],expected['unbound']),(132,288))
        self.assertEqual(expected['oracle_class'],'probe.Oracle')
        mutations=[('selected',True),('selected',0),('selected',421),('unbound',0),('original_rows',0),
                   ('original_stdout_sha256','bad'),('oracle_class','-foreign'),('preserved_prefix',None),('unknown',1)]
        for key,value in mutations:
            bad=copy.deepcopy(c);bad['expected'][key]=value
            with self.subTest(key=key,value=value),self.assertRaises(RuntimeError):r.validate_contract(bad,'external')
        for key in ['original_stdout_sha256','oracle_class']:
            bad=copy.deepcopy(c);del bad['expected'][key]
            with self.assertRaises(RuntimeError):r.validate_contract(bad,'external')
        with self.assertRaises(RuntimeError):r.validate_contract(c,'external','other.Oracle')
        bad=copy.deepcopy(c);bad['unexpected']=1
        with self.assertRaises(RuntimeError):r.validate_contract(bad,'external')

    def test_fresh420_full_identity_join_and_duplicates_fail_closed(self):
        r=self.runner;discovery={'schema':1,'callbacks':[self.row(i) for i in range(420)]}
        demands={'schema':1,'callbacks':[self.row(i) for i in range(132)]}
        selected=r.select_callbacks(discovery,demands,132)
        self.assertEqual(len(selected['callbacks']),132)
        with self.assertRaises(RuntimeError):r.select_callbacks(discovery,demands)
        for key,value in [('raw_sha256','b'*64),('original_declaration_identity','foreign'),('source','/foreign')]:
            bad=copy.deepcopy(demands);bad['callbacks'][0][key]=value
            with self.subTest(key=key),self.assertRaises(RuntimeError):r.select_callbacks(discovery,bad,132)
        bad=copy.deepcopy(demands);bad['callbacks'][1]=bad['callbacks'][0]
        with self.assertRaises(RuntimeError):r.select_callbacks(discovery,bad,132)
        bad=copy.deepcopy(discovery);bad['callbacks'].pop()
        with self.assertRaises(RuntimeError):r.select_callbacks(bad,demands,132)
        bad=self.contract();bad['callbacks'][0]['id']=True
        with self.assertRaises(RuntimeError):r.validate_contract(bad,'external')

    def test_corpus_contract_requires_all26_exact_pin_sources(self):
        r=self.runner;pin=Path('/pin');sources=[{'source':f'p/C{i}.java','encoding':'UTF-8','raw_sha256':bytes_sha(str(i).encode())} for i in range(26)]
        c=self.contract();c['corpus']={'git_commit':r.audit.PIN_COMMIT,'pin116_sha256':r.audit.PIN_SHA,'sources':sources}
        census={'java_rows':{str((pin/'src/main/java'/row['source']).resolve()):row['raw_sha256'] for row in sources}}
        self.assertEqual(r.validate_corpus_sources(c,census,pin),census['java_rows'])
        for mutate in [lambda v:v['corpus']['sources'].pop(),lambda v:v['corpus']['sources'][0].update(raw_sha256='f'*64),
                       lambda v:v['corpus']['sources'][0].update(encoding='UTF-16'),lambda v:v['corpus'].update(git_commit='foreign'),
                       lambda v:v['corpus']['sources'][0].update(source='../foreign.java')]:
            bad=copy.deepcopy(c);mutate(bad)
            with self.assertRaises(RuntimeError):r.validate_corpus_sources(bad,census,pin)

    def test_original_preflight_and_generated_parity_check_bytes_not_tautology(self):
        r=self.runner;stdout=b'one\ntwo\n';c=self.contract(stdout=stdout)
        expected=r.validate_contract(c,'external')
        r.validate_original_output(stdout,expected);r.validate_parity(stdout,stdout,expected)
        for changed in [b'one\nwrong\n',b'one\n',b'one\ntwo']:
            with self.assertRaises(RuntimeError):r.validate_original_output(changed,expected)
        with self.assertRaises(RuntimeError):r.validate_parity(stdout,b'changed\n',expected)
        expected['preserved_prefix']={'rows':1,'sha256':bytes_sha(b'one\n')}
        r.validate_original_output(stdout,expected)
        expected['preserved_prefix']['sha256']='0'*64
        with self.assertRaises(RuntimeError):r.validate_original_output(stdout,expected)
        c['expected']['preserved_prefix']={'rows':3,'sha256':'a'*64}
        with self.assertRaises(RuntimeError):r.validate_contract(c,'external')

    def test_component_manifest_exact_selection_complement_scope_and_assets(self):
        r=self.runner;discovery={'schema':1,'callbacks':[self.row(i) for i in range(420)]}
        selection={'schema':1,'callbacks':discovery['callbacks'][:132]}
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);(root/'component.rs').write_text('// generated');(root/'asset.class').write_bytes(b'class')
            value={'schema':1,'scope':'selected_diagnostic','status':'generated_selected_diagnostic',
                   'whole_cli_accepted':False,'final_inputs_unchanged':True,'callbacks':discovery['callbacks'],
                   'selected_callbacks':selection['callbacks'],'unbound_callbacks':discovery['callbacks'][132:],
                   'component_sha256':h.sha(root/'component.rs'),'assets':{'asset.class':h.sha(root/'asset.class')}}
            path=root/'component-manifest.json'
            def publish(v):path.write_text(json.dumps(v))
            publish(value);r.validate_component(path,discovery,selection,132)
            for mutate in [lambda v:v.update(whole_cli_accepted=True),lambda v:v['unbound_callbacks'].pop(),
                           lambda v:v['selected_callbacks'].pop(),lambda v:v['callbacks'].pop(),
                           lambda v:v.update(status='ready'),lambda v:v['assets'].update({'../asset.class':'a'*64})]:
                bad=copy.deepcopy(value);mutate(bad);publish(bad)
                with self.assertRaises(RuntimeError):r.validate_component(path,discovery,selection,132)
            publish(value);(root/'asset.class').write_bytes(b'changed')
            with self.assertRaises(RuntimeError):r.validate_component(path,discovery,selection,132)


class BuiltCheckpointRecoveryTests(unittest.TestCase):
    def test_disk_recovery_never_accepts_compile_guard_or_execution_failures(self):
        import copy
        import importlib.util
        spec=importlib.util.spec_from_file_location('recovery_delivery',Path(__file__).with_name('verify-jvm-component-delivery.py'))
        runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
        good={'status':'FAIL_PRESERVED','final_guards_equal':True,'all_started_children_reaped':True,
              'producer_epoch':{'kind':'fresh_normal_pair'},'roles':{'cli':{},'regular-rlib':{}},
              'dep_info_proof':{'path':'proof'},'error':"RuntimeError('less than 2GiB free workspace space')",
              'commands':[{'label':'normal-build','outcome':{'started':True,'exit_code':0,'direct_child_reaped':True,'timed_out':False,'cleanup':[]}}]}
        self.assertTrue(runner.eligible_normal_checkpoint(good,True))
        self.assertFalse(runner.eligible_normal_checkpoint(good,False))
        for mutate in [lambda d:d.update(final_guards_equal=False),lambda d:d.update(all_started_children_reaped=False),
                       lambda d:d.update(error='compile failed'),lambda d:d.update(dep_info_proof=None),
                       lambda d:d['commands'][0].update(label='component'),
                       lambda d:d['commands'][0]['outcome'].update(exit_code=1),
                       lambda d:d['commands'][0]['outcome'].update(timed_out=True),
                       lambda d:d['roles'].update({'delivery-host':{}})]:
            bad=copy.deepcopy(good);mutate(bad);self.assertFalse(runner.eligible_normal_checkpoint(bad,True))
        passed=copy.deepcopy(good);passed['status']='VERIFIED_FIXTURE_DELIVERY'
        self.assertTrue(runner.eligible_normal_checkpoint(passed,False))
        self.assertFalse(runner.eligible_normal_checkpoint(passed,True))

if __name__ == '__main__':
    unittest.main()
