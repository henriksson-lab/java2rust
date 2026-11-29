"""Cheap verifier contracts only: never launch Cargo, javac or a translator."""
import sys
sys.dont_write_bytecode=True
import json,os,signal,tempfile,unittest
from unittest.mock import patch
from pathlib import Path
import checkpoint_support as s
from checkpoint_process import run_child
import importlib.util
_spec = importlib.util.spec_from_file_location("verify_checkpoint", Path(__file__).with_name("verify-jvm-callback-checkpoint.py"))
runner = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(runner)

class VerifierContracts(unittest.TestCase):
    def test_focused_contract_order_keeps_preparation_then_requested_fail_fast_order(self):
        requested=['type-operation-authority','batch-world-context','type-operation-authority','owned-parser-preparation']
        self.assertEqual([label for label,_ in runner.ordered_contracts(requested)],
            ['owned-parser-preparation','type-operation-authority','batch-world-context'])
        self.assertEqual(set(label for label,_ in runner.ordered_contracts(requested)),runner.contract_labels(requested))
    def test_complete_contract_order_preserves_all_original_gates(self):
        self.assertEqual(runner.ordered_contracts(None),runner.CORE)
        self.assertEqual(runner.ordered_contracts([]),runner.CORE)
    def test_finite_reuse_requires_fresh_actual_and_skip_runtime(self):
        base=['--root','/repo','--workspace','/evidence','--jdk-home','/jdk','--reuse-checkpoint','/prior/RESULT.json']
        for suffix in [[],['--actual-cli','--commons-cli-source','/pin'],['--skip-runtime']]:
            with self.assertRaises(SystemExit):runner.arguments(base+suffix)
        args=runner.arguments(base+['--actual-cli','--commons-cli-source','/pin','--skip-runtime'])
        self.assertEqual(args.reuse_checkpoint,Path('/prior/RESULT.json'))
    def test_show_output_keeps_exact_verdict_and_rejects_extra_summaries(self):
        text='running 1 test\ntest case ... ok\n\nsuccesses:\n\n---- case stdout ----\nprofile stage=planning\n\nsuccesses:\n    case\n\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.00s\n'
        self.assertTrue(s.verdict(text,['case'])['exact_nonzero_pass'])
        self.assertFalse(s.verdict(text+'test result: ok. 1 passed; 0 failed; 0 ignored;\n',['case'])['exact_nonzero_pass'])
    def test_focused_contracts_keep_preparation_and_cannot_claim_actual_cli(self):
        self.assertEqual(runner.contract_labels(['assignment']),{'owned-parser-preparation','assignment'})
        self.assertEqual(runner.contract_labels(None),{label for label,_ in runner.CORE})
        args=['--root','/repo','--workspace','/evidence','--jdk-home','/jdk','--actual-cli','--commons-cli-source','/pin','--contract-cohort','assignment']
        with self.assertRaises(SystemExit):runner.arguments(args)
    def test_exact_execution_and_summary(self):
        text='running 1 test\ntest case ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n'
        self.assertTrue(s.verdict(text,['case'])['exact_nonzero_pass'])
        for changed in [text.replace('case','other'),text.replace('1 passed','0 passed'),text.replace('... ok','... ignored'),text+text]:
            self.assertFalse(s.verdict(changed,['case'])['exact_nonzero_pass'])
        self.assertFalse(s.verdict('test result: ok. 0 passed; 0 failed; 0 ignored;',[])['exact_nonzero_pass'])
    def test_should_panic_name(self):
        text='test case - should panic ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;'
        self.assertTrue(s.verdict(text,['case'])['exact_nonzero_pass'])
    def test_ignored_and_count_gates(self):
        self.assertEqual(s.select_tests(['a','ab'],{'ab'},'a'),['a'])
        self.assertEqual(s.select_tests(['a','ab'],{'ab'},'a',True,1),['ab'])
        with self.assertRaises(RuntimeError):s.select_tests(['a'],set(),'z')
        with self.assertRaises(RuntimeError):s.select_tests(['a'],set(),'a',False,2)
    def test_lifecycle_error_never_passes(self):
        good={'started':True,'exit_code':0,'direct_child_reaped':True,'error':None,'pending_signal':None,'cleanup':[{'terminal_reaped':True}]}
        command={'outcome':good,'guards_equal':True}
        self.assertEqual(s.terminal_status([command],True),'PASS_BOUNDED_CHECKPOINT')
        for key,value in [('error','cleanup failed'),('pending_signal',15),('direct_child_reaped',False),('started',False)]:
            bad={**good,key:value}
            self.assertEqual(s.terminal_status([{**command,'outcome':bad}],True),'FAIL_PRESERVED')
        self.assertEqual(s.terminal_status([command],False),'FAIL_PRESERVED')
        self.assertEqual(s.terminal_status([command],True,'parse failure'),'FAIL_PRESERVED')
    def test_manifest_paths(self):
        for row in [{},{'/abs':'a'*64},{'../escape':'a'*64},{'valid':'bad'}]:
            with self.assertRaises(RuntimeError):s.validate_manifest(row)
        self.assertEqual(s.validate_manifest({'src/a.rs':'a'*64}),{'src/a.rs':'a'*64})
    def test_cargo_role_is_exact(self):
        row={'manifest_path':'/a/Cargo.toml','target':{'name':'probe','kind':['lib']},'profile':{'test':True,'opt_level':'0','debuginfo':0},'executable':'/host'}
        self.assertEqual(s.cargo_role([row],'/a/Cargo.toml','probe',['lib'],True),row)
        for records in [[row,row],[{**row,'manifest_path':'/wrong/Cargo.toml'}],[{**row,'profile':{**row['profile'],'test':False}}]]:
            with self.assertRaises(RuntimeError):s.cargo_role(records,'/a/Cargo.toml','probe',['lib'],True)
    def test_cargo_role_opt_level_requires_explicit_match_and_keeps_old_default(self):
        row={'manifest_path':'/a/Cargo.toml','target':{'name':'probe','kind':['lib']},'profile':{'test':True,'opt_level':'0','debuginfo':0},'executable':'/host'}
        self.assertEqual(s.cargo_role([row],'/a/Cargo.toml','probe',['lib'],True),row)
        optimized={**row,'profile':{**row['profile'],'opt_level':'1'}}
        self.assertEqual(s.cargo_role([optimized],'/a/Cargo.toml','probe',['lib'],True,expected_opt_level='1'),optimized)
        for record,expected in [(optimized,'0'),(row,'1'),(row,'2')]:
            with self.subTest(expected=expected),self.assertRaises(RuntimeError):
                s.cargo_role([record],'/a/Cargo.toml','probe',['lib'],True,expected_opt_level=expected)
        with self.assertRaises(RuntimeError):s.cargo_role([optimized],'/a/Cargo.toml','probe',['lib'],True)

    def test_bookend_detects_mutation(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp)/'input';p.write_text('before');rows=s.file_rows([p]);s.check_rows(rows,'input');p.write_text('after')
            with self.assertRaises(RuntimeError):s.check_rows(rows,'input')
    def test_owned_process_reaped(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp);out=run_child([sys.executable,'-c','print("fixture")'],p,dict(os.environ),p/'stdout',p/'stderr',5)
            self.assertTrue(s.lifecycle_ok(out),out)
            self.assertEqual((p/'stdout').read_text(),'fixture\n')
    def test_timeout_is_failure_and_reaped(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp);out=run_child([sys.executable,'-c','import time; time.sleep(10)'],p,dict(os.environ),p/'stdout',p/'stderr',0.03)
            self.assertFalse(s.lifecycle_ok(out));self.assertTrue(out['direct_child_reaped']);self.assertTrue(out['error'])
    def test_frozen_exact_census_initial_and_later_extra(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp);(p/'Cargo.toml').write_text('original');rows={'Cargo.toml':s.sha(p/'Cargo.toml')}
            s.check_frozen_tree(p,rows)
            (p/'.cargo').mkdir();(p/'.cargo/config.toml').write_text('[build]')
            with self.assertRaises(RuntimeError):s.check_frozen_tree(p,rows)
            # Reusing an already contaminated snapshot fails identically.
            with self.assertRaises(RuntimeError):s.check_frozen_tree(p,dict(rows))
    def test_real_toolchain_selection_cwd_and_underlying_guard(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp);source=p/'source';source.mkdir();binary=p/'selected-rustc';binary.write_text('original');binary.chmod(0o755)
            (source/'rust-toolchain').write_text(str(binary))
            rustup=p/'rustup';rustup.write_text('#!'+sys.executable+'\nfrom pathlib import Path\nprint(Path("rust-toolchain").read_text())\n');rustup.chmod(0o755)
            proxy=p/'rustc';proxy.symlink_to(rustup)
            query=s.rust_tool_resolution('rustc',proxy);self.assertEqual(query[1:],['which','rustc'])
            outcome=run_child(query,source,dict(os.environ),p/'out',p/'err',5);self.assertTrue(s.lifecycle_ok(outcome),outcome)
            selected=s.selected_rust_tool(proxy,(p/'out').read_text());self.assertEqual(selected,str(binary))
            guarded=s.file_rows([proxy,selected]);binary.write_text('changed real compiler')
            with self.assertRaises(RuntimeError):s.check_rows(guarded,'selected toolchain')
            with self.assertRaises(RuntimeError):s.selected_rust_tool(proxy,str(proxy))
    def test_core_shrink_rejected_additions_allowed(self):
        self.assertEqual(s.select_tests(['a1','a2','a3'],set(),'a',minimum_count=2),['a1','a2','a3'])
        with self.assertRaises(RuntimeError):s.select_tests(['a1'],set(),'a',minimum_count=2)
    def test_global_sigterm_preserves_receipt_and_restores_handler(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp);old=signal.getsignal(signal.SIGTERM)
            def terminate(name):os.kill(os.getpid(),signal.SIGTERM)
            with patch.object(runner,'tool',side_effect=terminate):
                code=runner.main(['--root',str(p),'--workspace',str(p/'evidence'),'--jdk-home',str(p/'jdk')])
            self.assertEqual(code,1);self.assertEqual(signal.getsignal(signal.SIGTERM),old)
            result=json.loads((p/'evidence/RESULT.json').read_text());self.assertEqual(result['status'],'FAIL_PRESERVED');self.assertIn('signal',result['error'])
    def test_global_finally_preserves_setup_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp);work=p/'evidence'
            code=runner.main(['--root',str(p),'--workspace',str(work),'--jdk-home',str(p/'missing-jdk')])
            result=json.loads((work/'RESULT.json').read_text())
            self.assertEqual(code,1);self.assertEqual(result['status'],'FAIL_PRESERVED');self.assertIn('error',result)

class ReuseContracts(unittest.TestCase):
    """Synthetic receipt files only; no Cargo, translator or JVM processes."""
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup)
        self.base=Path(self.tmp.name);self.root=self.base/'repo';self.source=self.base/'current'
        self.work=self.base/'prior';self.old=self.work/'source';self.work.mkdir()
        self.env={'RUST_MIN_STACK':'8388608','JAVA_HOME':'/jdk','CARGO_TARGET_DIR':'/prior-target','TMPDIR':'/prior-tmp'}
        old_files={'Cargo.toml':'[package]\nname="fixture"\n','src/production.rs':'unchanged production',s.RETRY_TEST:'fn actual(){\n'+s.RETRY_OLD_ASSERT+'}\n',
                   **{p:'archived '+p for p in s.RETRY_RECIPES}}
        for name,value in old_files.items():
            for folder in [self.old,self.source]:
                p=folder/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(value)
        for name in s.RETRY_RECIPES:
            p=self.root/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text('current '+name)
            (self.source/name).write_text(p.read_text())
        p=self.source/s.RETRY_TEST;p.write_text(p.read_text().replace(s.RETRY_OLD_ASSERT,s.RETRY_NEW_ASSERT))
        self.old_rows=s.frozen_tree_rows(self.old);self.rows=s.frozen_tree_rows(self.source)
        self.tools={str(self.root/p):s.sha(self.root/p)for p in s.RETRY_RECIPES}
        old_tools={str(self.root/p):s.sha(self.old/p)for p in s.RETRY_RECIPES}
        external=self.base/'actual-tool';external.write_text('same executable');self.tools[str(external)]=s.sha(external);old_tools[str(external)]=s.sha(external)
        self.roles={};artifacts={};records=[]
        for role,name,kind in [('root-libtest','new_java2rust',['lib']),('cli-libtest','new-java2rust',['bin'])]:
            host=self.work/role;host.write_text(role);digest=s.sha(host);artifacts[str(host)]=digest
            record={'reason':'compiler-artifact','manifest_path':str(self.old/'Cargo.toml'),'target':{'name':name,'kind':kind},'profile':{'test':True,'opt_level':'0','debuginfo':0},'executable':'/build/'+role}
            records.append(record);self.roles[role]={'path':str(host),'sha256':digest,'cargo_artifact':record}
        self.roles['selected-toolchain']={}
        root_host=self.roles['root-libtest']['path'];cli_host=self.roles['cli-libtest']['path']
        self.names=['core::one','jvm_cli_callback_tests::actual'];self.ignored={'jvm_cli_callback_tests::actual'}
        self.specs=[('core','root-libtest','core::',1,None)]
        good={'started':True,'exit_code':0,'direct_child_reaped':True,'error':None,'pending_signal':None,'cleanup':[{'terminal_reaped':True}]}
        self.commands=[]
        def command(label,args,stdout='',outcome=None,verdict=None):
            c={'label':label,'command':args,'cwd':str(self.old),'environment':dict(self.env),'outcome':dict(outcome or good),'guards_equal':True}
            if verdict is not None:c['verdict']=json.loads(json.dumps(verdict))
            self.commands.append(c);(self.work/(label+'.stdout')).write_text(stdout);(self.work/(label+'.stderr')).write_text('')
        command('root-build',['cargo','test'],'\n'.join(map(json.dumps,records))+'\n')
        command('root-list',[root_host,'--list'],'\n'.join(n+': test'for n in self.names)+'\n')
        command('root-ignored-list',[root_host,'--list','--ignored'],'jvm_cli_callback_tests::actual: test\n')
        command('cli-list',[cli_host,'--list'],'cli::one: test\n')
        command('cli-ignored-list',[cli_host,'--list','--ignored'])
        text='test core::one ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;\n'
        command('core',[root_host,'--exact','core::one','--test-threads=1','--format','pretty','--color','never'],text,verdict=s.verdict(text,['core::one']))
        text='test jvm_cli_callback_tests::actual ... FAILED\ntest result: FAILED. 0 passed; 1 failed; 0 ignored;\n'
        command('actual-cli-callbacks',[root_host,'--exact','jvm_cli_callback_tests::actual','--test-threads=1','--format','pretty','--color','never','--ignored'],text,{**good,'exit_code':101},s.verdict(text,['jvm_cli_callback_tests::actual']))
        self.prior={'status':'FAIL_PRESERVED','final_guards_equal':True,'all_started_children_reaped':True,'scope':{'complete_contract_suite':True,'actual_cli_requested':True},'skipped':[{'gate':'runtime','reason':'explicitly skipped','accepted':False}],
            'source':{'snapshot':str(self.old),'rows':len(self.old_rows)},'guards':{'tools':old_tools},'environment':self.env,'roles':self.roles,'artifacts':artifacts,'commands':self.commands,
            'bookends_after':{'source_rows':self.old_rows,'tools':old_tools,'artifacts':artifacts,'pin_rows':{'source.java':'a'*64}}}
        s.atomic_json(self.work/'SOURCE-ROWS.json',self.old_rows);s.atomic_json(self.work/'PIN-ROWS.json',self.prior['bookends_after']['pin_rows']);self.save()
    def save(self):s.atomic_json(self.work/'RESULT.json',self.prior)
    def load(self):
        self.save()
        return s.CheckpointReuse(self.work/'RESULT.json',self.source,self.rows,self.root,self.tools,self.env,self.specs)
    def group(self):return next(c for c in self.commands if c['label']=='core')
    def test_actual_only_failure_reuses_independently_passed_old_host(self):
        reuse=self.load();group=reuse.cohort('core',self.names,self.ignored)
        self.assertEqual(group['host'],self.roles['root-libtest']['path']);self.assertEqual(group['source_snapshot'],str(self.old))
        self.assertEqual(set(reuse.delta),s.RETRY_RECIPES|{s.RETRY_TEST})
        self.assertNotIn('actual-cli-callbacks',reuse.validated)
    def test_current_delta_is_exact_not_a_test_filename_waiver(self):
        p=self.source/s.RETRY_TEST;p.write_text(p.read_text()+'fn unrelated(){}\n');self.rows=s.frozen_tree_rows(self.source)
        with self.assertRaisesRegex(RuntimeError,'reviewed assertion'):self.load()
    def test_production_or_unknown_recipe_delta_refused(self):
        p=self.source/'src/production.rs';p.write_text('changed');self.rows=s.frozen_tree_rows(self.source)
        with self.assertRaisesRegex(RuntimeError,'test-only delta'):self.load()
    def test_changed_census_refused(self):
        (self.source/'extra.rs').write_text('new');self.rows=s.frozen_tree_rows(self.source)
        with self.assertRaisesRegex(RuntimeError,'census'):self.load()
    def test_archived_recipe_is_verified_not_blanket_waived(self):
        p=self.old/next(iter(s.RETRY_RECIPES));p.write_text('mutated archive')
        with self.assertRaisesRegex(RuntimeError,'frozen source'):self.load()
    def test_external_tool_change_refused(self):
        external=self.base/'actual-tool';external.write_text('changed');self.tools[str(external)]=s.sha(external)
        with self.assertRaisesRegex(RuntimeError,'external tool'):self.load()
    def test_old_host_change_refused(self):
        Path(self.roles['root-libtest']['path']).write_text('changed')
        with self.assertRaisesRegex(RuntimeError,'producer/host'):self.load()
    def test_old_log_pass_boolean_is_not_authority(self):
        p=self.work/'core.stdout';p.write_text(p.read_text().replace('... ok','... ignored'))
        with self.assertRaisesRegex(RuntimeError,'verdict/log'):self.load()
    def test_zero_or_foreign_names_refused(self):
        for text in ['test result: ok. 0 passed; 0 failed; 0 ignored;\n','test other ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;\n']:
            (self.work/'core.stdout').write_text(text)
            with self.assertRaisesRegex(RuntimeError,'verdict/log'):self.load()
    def test_stale_group_environment_and_cwd_refused(self):
        original=dict(self.group()['environment']);self.group()['environment']['RUST_MIN_STACK']='1'
        with self.assertRaisesRegex(RuntimeError,'environment'):self.load()
        self.group()['environment']=original;self.group()['cwd']='/foreign'
        with self.assertRaisesRegex(RuntimeError,'environment'):self.load()
    def test_top_level_environment_change_refused(self):
        env={**self.env,'JAVA_HOME':'/other-jdk'};self.save()
        with self.assertRaisesRegex(RuntimeError,'environment'):s.CheckpointReuse(self.work/'RESULT.json',self.source,self.rows,self.root,self.tools,env,self.specs)
    def test_failed_incomplete_or_unreaped_prior_refused(self):
        self.prior['status']='RUNNING'
        with self.assertRaisesRegex(RuntimeError,'terminal'):self.load()
        self.prior['status']='FAIL_PRESERVED';self.group()['outcome']['direct_child_reaped']=False
        with self.assertRaisesRegex(RuntimeError,'lifecycle'):self.load()
    def test_global_guard_and_failed_prerequisite_refused(self):
        self.prior['final_guards_equal']=False
        with self.assertRaisesRegex(RuntimeError,'guards'):self.load()
        self.prior['final_guards_equal']=True;self.group()['outcome']['exit_code']=101
        with self.assertRaisesRegex(RuntimeError,'lifecycle'):self.load()
    def test_missing_group_and_duplicate_commands_refused(self):
        group=self.group();self.commands.remove(group)
        with self.assertRaisesRegex(RuntimeError,'coverage'):self.load()
        self.commands.extend([group,group])
        with self.assertRaisesRegex(RuntimeError,'duplicate'):self.load()
    def test_fresh_catalogue_cannot_drift(self):
        reuse=self.load()
        with self.assertRaisesRegex(RuntimeError,'catalogues'):reuse.cohort('core',self.names+['new::test'],self.ignored)
    def test_imported_log_remains_guarded_during_fresh_run(self):
        reuse=self.load();(self.work/'core.stdout').write_text('after import mutation')
        with self.assertRaisesRegex(RuntimeError,'reused evidence'):reuse.guard()

class UnchangedCodeReuseContracts(unittest.TestCase):
    """Same-code, explicitly attributed opt0->opt1 retry, never new algorithms."""
    setUp=ReuseContracts.setUp
    save=ReuseContracts.save
    def prepare_unchanged(self):
        (self.source/s.RETRY_TEST).write_bytes((self.old/s.RETRY_TEST).read_bytes())
        self.rows=s.frozen_tree_rows(self.source)
        for prefix in ('DEV','TEST'):self.env['CARGO_PROFILE_'+prefix+'_OPT_LEVEL']='0'
        for command in self.commands:command['environment']=dict(self.env)
        records=[]
        for role in ('root-libtest','cli-libtest'):
            record=self.roles[role]['cargo_artifact']
            record['profile'].update(debug_assertions=True,overflow_checks=True)
            records.append(record)
        (self.work/'root-build.stdout').write_text('\n'.join(map(json.dumps,records))+'\n')
        actual=next(c for c in self.commands if c['label']=='actual-cli-callbacks')
        actual['command'].append('--show-output')
        self.current_env={**self.env,'CARGO_PROFILE_DEV_OPT_LEVEL':'1','CARGO_PROFILE_TEST_OPT_LEVEL':'1'}
        return actual
    def load_unchanged(self,**kwargs):
        self.save()
        return s.CheckpointReuse(self.work/'RESULT.json',self.source,self.rows,self.root,self.tools,self.current_env,self.specs,unchanged_code=True,producer_opt_level='1',**kwargs)
    def test_unchanged_recipe_only_with_explicit_profile_attribution(self):
        self.make_timeout();reuse=self.load_unchanged()
        self.assertEqual(set(reuse.delta),s.RETRY_RECIPES)
        self.assertEqual(reuse.receipt()['prior_producer_opt_level'],'0')
        self.assertEqual(reuse.receipt()['current_producer_opt_level'],'1')
        self.assertTrue(reuse.receipt()['prior_actual_timeout'])
        self.assertEqual(reuse.cohort('core',self.names,self.ignored)['host'],self.roles['root-libtest']['path'])
        self.assertNotIn('actual-cli-callbacks',reuse.validated)
    def test_unchanged_accepts_no_recipe_changes(self):
        self.make_timeout()
        for name in s.RETRY_RECIPES:
            (self.source/name).write_bytes((self.old/name).read_bytes())
            (self.root/name).write_bytes((self.old/name).read_bytes())
            self.tools[str(self.root/name)]=s.sha(self.root/name)
        self.rows=s.frozen_tree_rows(self.source)
        self.assertEqual(self.load_unchanged().delta,{})
    def test_unchanged_refuses_rust_cargo_and_fixture_changes(self):
        self.prepare_unchanged()
        for name in ['src/production.rs','Cargo.toml',s.RETRY_TEST]:
            original=(self.source/name).read_bytes();(self.source/name).write_bytes(original+b'changed')
            self.rows=s.frozen_tree_rows(self.source)
            with self.assertRaisesRegex(RuntimeError,'non-recipe'):self.load_unchanged()
            (self.source/name).write_bytes(original)
    def test_unchanged_refuses_other_environment_and_partial_profile_changes(self):
        self.prepare_unchanged()
        for key,value in [('RUST_MIN_STACK','1'),('JAVA_HOME','/foreign'),('CARGO_PROFILE_DEV_DEBUG','1'),('CARGO_PROFILE_TEST_OPT_LEVEL','0'),('CARGO_PROFILE_DEV_OPT_LEVEL','2')]:
            original=dict(self.current_env);self.current_env[key]=value
            with self.assertRaisesRegex(RuntimeError,'environment'):self.load_unchanged()
            self.current_env=original
    def test_unchanged_refuses_unasserted_old_artifacts(self):
        self.prepare_unchanged()
        for flag in ['debug_assertions','overflow_checks']:
            record=self.roles['root-libtest']['cargo_artifact'];record['profile'][flag]=False
            (self.work/'root-build.stdout').write_text('\n'.join(json.dumps(self.roles[r]['cargo_artifact'])for r in ('root-libtest','cli-libtest'))+'\n')
            with self.assertRaisesRegex(RuntimeError,'assertions/overflow'):self.load_unchanged()
            record['profile'][flag]=True
    def make_timeout(self):
        actual=self.prepare_unchanged()
        actual['outcome'].update(exit_code=-15,error=repr(s.subprocess.TimeoutExpired(actual['command'],1200)),seconds=1200.1)
        text='running 1 test\ntest '+self.names[1]+' has been running for over 60 seconds\n'
        (self.work/'actual-cli-callbacks.stdout').write_text(text)
        actual['verdict']=s.verdict(text,[self.names[1]])
        return actual
    def test_exact_preparation_timeout_is_not_imported_as_pass(self):
        self.make_timeout();reuse=self.load_unchanged()
        self.assertTrue(reuse.receipt()['prior_actual_timeout'])
        self.assertNotIn('actual-cli-callbacks',reuse.validated)
    def test_timeout_refuses_other_deadline_unreaped_or_signal(self):
        actual=self.make_timeout();original=dict(actual['outcome'])
        for delta in [{'seconds':1199},{'exit_code':-9},{'error':'TimeoutExpired(other, 1200)'},{'direct_child_reaped':False},{'pending_signal':2},{'cleanup':[]}]:
            actual['outcome']={**original,**delta}
            with self.assertRaises(RuntimeError):self.load_unchanged()
        actual['outcome']=original
    def test_timeout_refuses_panic_or_completed_failure_in_either_stream(self):
        actual=self.make_timeout()
        for suffix,text in [('stderr',"thread 'main' panicked at fixture"),('stdout','test result: FAILED. 0 passed; 1 failed; 0 ignored;\n')]:
            p=self.work/('actual-cli-callbacks.'+suffix);original=p.read_text();p.write_text(original+text)
            actual['verdict']=s.verdict((self.work/'actual-cli-callbacks.stdout').read_text(),[self.names[1]])
            with self.assertRaisesRegex(RuntimeError,'behavioral verdict'):self.load_unchanged()
            p.write_text(original)
    def test_unchanged_refuses_completed_behavior_failure_and_pass(self):
        actual=self.prepare_unchanged()
        with self.assertRaisesRegex(RuntimeError,'exact preparation timeout'):self.load_unchanged()
        actual['outcome'].update(exit_code=0,error=None)
        text='test '+self.names[1]+' ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;\n'
        (self.work/'actual-cli-callbacks.stdout').write_text(text)
        actual['verdict']=s.verdict(text,[self.names[1]])
        self.prior['status']='PASS_BOUNDED_CHECKPOINT'
        with self.assertRaisesRegex(RuntimeError,'exact preparation timeout'):self.load_unchanged()
    def test_unchanged_requires_exact_show_output_command(self):
        actual=self.make_timeout();actual['command'].remove('--show-output');actual['outcome']['error']=repr(s.subprocess.TimeoutExpired(actual['command'],1200))
        with self.assertRaisesRegex(RuntimeError,'actual host/recipe'):self.load_unchanged()

class ProducerProfileContracts(unittest.TestCase):
    def test_producer_role_keeps_assertions_and_overflow_at_both_opt_levels(self):
        for opt in ('0','1'):
            row={'reason':'compiler-artifact','manifest_path':'/a/Cargo.toml','target':{'name':'probe','kind':['lib']},'profile':{'test':True,'opt_level':opt,'debuginfo':0,'debug_assertions':True,'overflow_checks':True},'executable':'/host'}
            self.assertEqual(runner.producer_role([row],'/a/Cargo.toml','probe',['lib'],opt),row)
            for flag in ('debug_assertions','overflow_checks'):
                for bad in (False,None):
                    changed={**row,'profile':{**row['profile'],flag:bad}}
                    with self.assertRaisesRegex(RuntimeError,'assertions and overflow'):runner.producer_role([changed],'/a/Cargo.toml','probe',['lib'],opt)
    def test_profile_recovery_flags_are_explicit(self):
        base=['--root','/repo','--workspace','/evidence','--jdk-home','/jdk']
        with self.assertRaises(SystemExit):runner.arguments(base+['--reuse-unchanged-code'])
        args=runner.arguments(base+['--reuse-checkpoint','/prior/RESULT.json','--reuse-unchanged-code','--producer-opt-level','1','--actual-cli','--commons-cli-source','/pin','--skip-runtime'])
        self.assertTrue(args.reuse_unchanged_code);self.assertEqual(args.producer_opt_level,'1')

class NormalSyntaxDependencyContracts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location('native_contract_runner', Path(__file__).with_name('verify-native-translator-contracts.py'))
        cls.native = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.native)

    def fixture(self, directory):
        dep = directory / 'deps'
        dep.mkdir()
        normal = dep / 'libtree_sitter-normal.rlib'
        normal.write_bytes(b'normal artifact')
        (dep / 'libtree_sitter-unit.rlib').write_bytes(b'unit artifact')
        row = dict(reason='compiler-artifact', target=dict(name='tree_sitter', kind=['lib']),
            profile=dict(test=False, opt_level='1'), filenames=[str(normal)])
        log = directory / 'normal-build.jsonl'
        log.write_text(json.dumps(row) + '\n')
        return dep, normal, row, log

    def test_normal_cargo_record_selects_dependency_despite_unit_cache(self):
        with tempfile.TemporaryDirectory() as tmp:
            dep, normal, _, log = self.fixture(Path(tmp))
            self.assertEqual(self.native.normal_syntax_dependency(log, dep, 'tree_sitter'), normal)

    def test_missing_or_ambiguous_normal_record_cannot_choose_a_cached_library(self):
        with tempfile.TemporaryDirectory() as tmp:
            dep, _, row, log = self.fixture(Path(tmp))
            for rows in [[], [row, row], [{**row, 'profile': dict(test=False, opt_level='0')}]]:
                log.write_text(''.join(json.dumps(r) + '\n' for r in rows))
                with self.assertRaisesRegex(RuntimeError, 'missing/ambiguous'):
                    self.native.normal_syntax_dependency(log, dep, 'tree_sitter')

    def test_recorded_artifact_must_exist_in_the_normal_dependency_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            dep, normal, row, log = self.fixture(directory)
            outside = directory / 'outside.rlib'
            outside.write_bytes(b'other artifact')
            for path in [outside, dep / 'missing.rlib']:
                log.write_text(json.dumps({**row, 'filenames': [str(path)]}) + '\n')
                with self.assertRaisesRegex(RuntimeError, 'invalid artifact path'):
                    self.native.normal_syntax_dependency(log, dep, 'tree_sitter')

    def test_units_only_rejects_nonunit_reuse_and_check_modes_before_work(self):
        import contextlib
        import io
        base = ['verify', '--out', '/unused/evidence', '--build-root', '/unused/build']
        for cohort, extra in (
            ('native-source-producer-owning-runtime', []),
            ('native-source-producer-result-domain', ['--reuse-producer', '/unused/prior']),
            ('native-source-producer-result-domain', ['--check-only']),
        ):
            with self.subTest(cohort=cohort, extra=extra):
                with patch.object(sys, 'argv', base + ['--cohort', cohort, '--units-only', *extra]):
                    with contextlib.redirect_stderr(io.StringIO()):
                        with self.assertRaises(SystemExit) as error:
                            self.native.main()
                self.assertEqual(error.exception.code, 2)

    def test_diagnostic_unit_cohort_cannot_claim_normal_producer_acceptance(self):
        import contextlib
        import io
        args = ['verify', '--out', '/unused/evidence', '--build-root', '/unused/build',
                '--cohort', 'native-source-producer-stateful-diagnostic']
        with patch.object(sys, 'argv', args), contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit) as error:
                self.native.main()
        self.assertEqual(error.exception.code, 2)



class CorpusDiagnosticOutputScopeContracts(unittest.TestCase):
    """UNIT negative fixtures only; these are not production Cargo measurements."""
    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location(
            'commons_corpus_output_scope', Path(__file__).with_name('run-apache-commons-corpus.py'))
        cls.corpus = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.corpus)

    def test_any_root_or_nested_marker_refuses_despite_complete_unit_census(self):
        import hashlib
        for relative in ['diagnostic-output-selection.json',
                         'generated-crate/src/generated/diagnostic-output-selection.json']:
            for content in [b'', b'not JSON', b'{"acceptance_eligible":true}']:
                with self.subTest(relative=relative, content=content), tempfile.TemporaryDirectory() as temporary:
                    root = Path(temporary)
                    # Actual temporary status rows cover every UNIT fixture input.
                    # cargo_check is deliberately successful-looking unit data,
                    # never a statement that Cargo was run.
                    paths = [str(root / 'A.java'), str(root / 'B.java')]
                    status = root / 'status.tsv'
                    status.write_text('source\ttranslate_status\n' + ''.join(path + '\tok\n' for path in paths))
                    self.assertEqual({line.split('\t')[0] for line in status.read_text().splitlines()[1:]}, set(paths))
                    summary = {'cargo_check':'ok', 'source_files':'2'}
                    marker = root / relative
                    marker.parent.mkdir(parents=True, exist_ok=True)
                    marker.write_bytes(content)
                    retained = []
                    observed = self.corpus.observe_diagnostic_output_markers(root, retained.append)
                    self.assertEqual(retained, [marker])
                    self.assertEqual(observed, [{'path':str(marker), 'sha256':hashlib.sha256(content).hexdigest()}])
                    with self.assertRaisesRegex(self.corpus.DiagnosticFailure, 'Diagnostic-only output'):
                        self.corpus.require_complete_output_scope(root, summary, observed)

    def test_retained_observation_survives_marker_removal_before_recheck(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            marker = root / 'diagnostic-output-selection.json'
            marker.write_text('original diagnostic evidence')
            retained = []
            observed = self.corpus.observe_diagnostic_output_markers(root, retained.append)
            evidence = [dict(row) for row in observed]
            marker.unlink()
            self.assertFalse(list(root.rglob('diagnostic-output-selection.json')))
            with self.assertRaises(self.corpus.DiagnosticFailure):
                self.corpus.require_complete_output_scope(root, {'cargo_check':'ok'}, observed)
            self.assertEqual(observed, evidence)
            self.assertEqual(retained, [marker])

    def test_summary_flag_and_later_marker_each_refuse_without_prior_observation(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            observed = self.corpus.observe_diagnostic_output_markers(root, lambda path: self.fail(str(path)))
            self.assertEqual(observed, [])
            with self.assertRaises(self.corpus.DiagnosticFailure):
                self.corpus.require_complete_output_scope(root, {'diagnostic_output_only':'true', 'cargo_check':'ok'}, observed)
            marker = root / 'later' / 'diagnostic-output-selection.json'
            marker.parent.mkdir()
            marker.write_bytes(b'')
            with self.assertRaises(self.corpus.DiagnosticFailure):
                self.corpus.require_complete_output_scope(root, {'cargo_check':'ok'}, observed)

    def test_markerless_packet_only_passes_scope_guard_not_native_acceptance(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'diagnostic-output-selection.json.bak').write_text('ordinary unrelated file')
            self.assertIsNone(self.corpus.require_complete_output_scope(root, {'cargo_check':'failed'}, []))
            # This helper intentionally does not decide Cargo/census/body gates.

if __name__=='__main__':unittest.main()
