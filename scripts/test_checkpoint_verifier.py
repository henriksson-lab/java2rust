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

if __name__=='__main__':unittest.main()
