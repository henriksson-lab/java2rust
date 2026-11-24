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

if __name__=='__main__':unittest.main()
