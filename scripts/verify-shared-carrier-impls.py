"""Verify shared carrier impl assembly with the real merger and standalone Rust.

Run directly, or select a frozen scripts directory and a fresh JSON receipt.
No Java translation or Cargo build is needed.
"""
from pathlib import Path
import argparse,json,os,subprocess,sys,tempfile,hashlib
P=Path(__file__).resolve().parent
ap=argparse.ArgumentParser();ap.add_argument('--scripts',type=Path,default=P);ap.add_argument('--expected-merger-sha256');ap.add_argument('--receipt',type=Path);options=ap.parse_args();SOURCE=options.scripts.resolve();assert options.receipt is None or not options.receipt.exists(),'fresh receipt required';actual_sha=hashlib.sha256((SOURCE/'merge-shared-support-facades.py').read_bytes()).hexdigest();expected_sha=options.expected_merger_sha256 or actual_sha;assert actual_sha==expected_sha
records=[]
def run(cmd,label):
 result=subprocess.run(cmd,capture_output=True,text=True,env={**os.environ,'PYTHONDONTWRITEBYTECODE':'1'});records.append({'label':label,'command':list(map(str,cmd)),'exit':result.returncode,'stdout':result.stdout,'stderr':result.stderr});assert result.returncode==0,result.stdout+result.stderr;return result
with tempfile.TemporaryDirectory(prefix='java2rust-carrier-merge-')as td:
 root=Path(td);raw=root/'raw';raw.mkdir();gen=root/'generated';gen.mkdir();shared=root/'shared.rs';types=root/'types.tsv';conflicts=root/'conflicts.tsv'
 seed='mod probe_support { pub trait Proof { fn amount(&self) -> i32; } pub trait Payload { fn number(&self) -> i32; } }\nuse probe_support::Proof as _;\n'
 shared.write_text(seed);types.write_text('SharedOwner\nRc\nProof\n')
 rc='''impl<T: probe_support::Payload> probe_support::Proof for std::rc::Rc<std::cell::RefCell<SharedOwner<T>>> {
    fn amount(&self) -> i32 { self.borrow().value.number() }
}
'''
 arc='''impl<T: probe_support::Payload> probe_support::Proof for std::sync::Arc<std::sync::Mutex<SharedOwner<T>>> {
    fn amount(&self) -> i32 { self.lock().unwrap().value.number()+1 }
}
'''
 for name in ['First','Second']:
  # Hoisted helper matches actual CLI: unmarked pre-primary source helper,
  # retained owning-header factory surface, duplicate definition acrossunits.
  body='pub struct SharedOwner<T> { pub value:T }\npub struct Rc<T> { pub value:T }\n'+rc+arc+'pub struct '+name+';\n'
  (raw/(name+'.rs')).write_text(body);(gen/(name+'.rs')).write_text('pub struct '+name+';\n')
 local='''pub struct Local<T> { pub value:T }
impl<T: probe_support::Payload> probe_support::Proof for std::rc::Rc<std::cell::RefCell<Local<T>>> {
    fn amount(&self) -> i32 { self.borrow().value.number()+2 }
}
impl<T: probe_support::Payload> probe_support::Proof for std::sync::Arc<std::sync::Mutex<Local<T>>> {
    fn amount(&self) -> i32 { self.lock().unwrap().value.number()+3 }
}
'''
 (raw/'Local.rs').write_text(local);(gen/'Local.rs').write_text('pub struct Local<T> { pub value:T }\n')
 # Same leaf in a different actual Rust namespace must remain a DISTINCT raw
 # impltarget/key. Association must not collapse it with SharedOwner<T>.
 opaque = """impl<T: probe_support::Payload> probe_support::Proof for Rc<SharedOwner<T>> {
    fn amount(&self) -> i32 { self.value.value.number()+20 }
}
impl<T: probe_support::Payload> probe_support::Proof for alien::Rc<SharedOwner<T>> {
    fn amount(&self) -> i32 { self.value.value.number()+30 }
}
"""
 (raw/'Second.rs').write_text((raw/'Second.rs').read_text()+opaque)
 cmd=[sys.executable,'-B',str(SOURCE/'merge-shared-support-facades.py'),'--generated-dir',str(gen),'--merge-input-dir',str(raw),'--shared-support',str(shared),'--shared-types',str(types),'--conflicts',str(conflicts)]
 run(cmd,'actual_merger_first')
 combined=shared.read_text()+''.join(p.read_text()for p in gen.glob('*.rs'))
 for target in ['std::rc::Rc<std::cell::RefCell<SharedOwner<T>>>','std::sync::Arc<std::sync::Mutex<SharedOwner<T>>>','std::rc::Rc<std::cell::RefCell<Local<T>>>','std::sync::Arc<std::sync::Mutex<Local<T>>>','Rc<SharedOwner<T>>','alien::Rc<SharedOwner<T>>']:
  assert combined.count('probe_support::Proof for '+target+' {')==1,(target,combined)
 probe=root/'probe.rs';probe.write_text(shared.read_text()+'''\nmod alien { pub struct Rc<T>{pub value:T} }
'''+''.join('mod '+p.stem.lower()+' { use super::*;\n'+p.read_text()+'\n}\n'for p in sorted(gen.glob('*.rs')))+'''
struct Token(i32); // Deliberately not Clone: only shared headers may be copied.
impl probe_support::Payload for Token { fn number(&self)->i32 {self.0} }
fn main(){
 let a=std::rc::Rc::new(std::cell::RefCell::new(SharedOwner{value:Token(7)}));
 let alias=std::rc::Rc::clone(&a);assert_eq!(a.amount(),7);alias.borrow_mut().value.0=17;assert_eq!(a.amount(),17);
 let b=std::sync::Arc::new(std::sync::Mutex::new(SharedOwner{value:Token(8)}));assert_eq!(b.amount(),9);
 let c=std::rc::Rc::new(std::cell::RefCell::new(local::Local{value:Token(10)}));assert_eq!(c.amount(),12);
 let d=std::sync::Arc::new(std::sync::Mutex::new(local::Local{value:Token(11)}));assert_eq!(d.amount(),14);
 let opaque=Rc{value:SharedOwner{value:Token(1)}};assert_eq!(opaque.amount(),21);
 let foreign=alien::Rc{value:SharedOwner{value:Token(2)}};assert_eq!(foreign.amount(),32);
}
''')
 for edition in ['2021','2024']:
  binary=root/('probe-'+edition);run(['rustc','--edition='+edition,str(probe),'-o',str(binary)],'rustc_'+edition);run([str(binary)],'execute_'+edition)
 # Repeated reconciliation of the SAME original raw input must not duplicate
 # any exact (trait,fulltarget) key, including source-local recovery.
 run(cmd,'actual_merger_second')
 combined2=shared.read_text()+''.join(p.read_text()for p in gen.glob('*.rs'))
 for target in ['std::rc::Rc<std::cell::RefCell<SharedOwner<T>>>','std::sync::Arc<std::sync::Mutex<SharedOwner<T>>>','std::rc::Rc<std::cell::RefCell<Local<T>>>','std::sync::Arc<std::sync::Mutex<Local<T>>>','Rc<SharedOwner<T>>','alien::Rc<SharedOwner<T>>']:
  assert combined2.count('probe_support::Proof for '+target+' {')==1,target
 # Independent primary SOURCE type Rc<T>: this is an opaque source owner,
 # not a native carrier. Its direct generic trait impl must survive locally.
 primary=root/'primary-rc';primary.mkdir();pg=primary/'generated';pr=primary/'raw';pg.mkdir();pr.mkdir();ps=primary/'shared.rs';pt=primary/'types.tsv';ps.write_text(seed);pt.write_text('Proof\n')
 primary_body="""pub struct Rc<T>{pub value:T}
impl<T: probe_support::Payload> probe_support::Proof for Rc<T>{ fn amount(&self)->i32{self.value.number()+40} }
pub struct Builder(pub i32);
impl probe_support::Proof for std::rc::Rc<Builder>{ fn amount(&self)->i32{self.0+7} }
"""
 (pr/'Rc.rs').write_text(primary_body);(pg/'Rc.rs').write_text('pub struct Rc<T>{pub value:T}\npub struct Builder(pub i32);\n')
 run([sys.executable,'-B',str(SOURCE/'merge-shared-support-facades.py'),'--generated-dir',str(pg),'--merge-input-dir',str(pr),'--shared-support',str(ps),'--shared-types',str(pt),'--conflicts',str(primary/'conflicts.tsv')],'actual_merger_primary_source_Rc')
 primary_probe=primary/'probe.rs';primary_probe.write_text(ps.read_text()+'\nmod opaque { use super::*;\n'+(pg/'Rc.rs').read_text()+'\n}\nstruct Token(i32); impl probe_support::Payload for Token{fn number(&self)->i32{self.0}}\nfn main(){let v=opaque::Rc{value:Token(2)};assert_eq!(v.amount(),42);let b=std::rc::Rc::new(opaque::Builder(3));assert_eq!(b.amount(),10); }\n')
 for edition in ['2021','2024']:
  binary=primary/('probe-'+edition);run(['rustc','--edition='+edition,str(primary_probe),'-o',str(binary)],'source_Rc_rustc_'+edition);run([str(binary)],'source_Rc_execute_'+edition)
 result={'status':'PASS_ACTUAL_MERGER_RUST_GENERIC_CARRIER_CONTROLS','actual_merger_path':str(SOURCE/'merge-shared-support-facades.py'),'merger_sha256':hashlib.sha256((SOURCE/'merge-shared-support-facades.py').read_bytes()).hexdigest(),'records':records,'scope':'Caller-selected actual merger with mandatory expectedSHA before/after; no privatebody substitution.  tiny synthetic rawsource/declaration surfaces, originalbodies preserved, genericRcRefCell/ArcMutex hoistedandlocal; source-definedRc/alienRc opaqueouter association; dualselectedRc+SharedOwner globalrawkeydedup/headeraliasmutations/nonClone payload. No actualcorpusRust bodyediting, Cargo,translatorbuild/emission/baseline.','main_edits':False}
 assert hashlib.sha256((SOURCE/'merge-shared-support-facades.py').read_bytes()).hexdigest()==expected_sha
 if options.receipt is not None:
  options.receipt.write_text(json.dumps(result,indent=2)+'\n')
 print(json.dumps({'status':result['status'],'records':len(records),'merger_sha256':result['merger_sha256']}))
