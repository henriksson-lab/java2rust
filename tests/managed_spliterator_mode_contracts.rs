#[path="common/mod.rs"] mod common;
const INVENTORY:&str=r#"import java.util.*;import java.util.stream.Stream;import java.util.function.Consumer;
interface ModeBase{int read();void add(int value);} interface ModeProvider extends ModeBase{}
public class ManagedModeInventory{Stream<ModeProvider> stream;Spliterator<ModeProvider> cursor;Consumer<ModeProvider> action;Comparator<ModeProvider> comparator;List<ModeProvider> list;Iterable<ModeProvider> iterable;Object object;static Object erase(ModeProvider value){return value;}static ModeBase up(ModeProvider value){return value;}}"#;
const CONTRACT:&str=include_str!("support/managed_spliterator_mode.rs");
const EXPECTED:&str="public=1:3:true\nowned=3:13:true\nsplit=2:2:true\nfailure=4:1\nreplay=6:7:true:true\ncount=3:0:0:CE\ncomparator=null\n";
#[test]
fn managed_spliterator_a_original_java_reference(){
    use std::process::Command;
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR"));let scratch=std::env::temp_dir().join(format!("managed-mode-java-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&scratch).unwrap();
    let output=Command::new("javac").args(["-encoding","UTF-8","-d"]).arg(&scratch).arg(root.join("tests/fixtures/ManagedSpliteratorModeProbe.java")).output().unwrap();assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
    for _ in 0..2{let output=Command::new("java").arg("-cp").arg(&scratch).arg("ManagedSpliteratorModeProbe").output().unwrap();assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));assert_eq!(String::from_utf8(output.stdout).unwrap(),EXPECTED);}
}
#[test]
fn managed_spliterator_b_emitted_support_matches_original(){
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(||{
        let translated=new_java2rust::translate_source(INVENTORY);assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
        let tests=Box::leak(format!("{CONTRACT}\n#[test]fn managed_runtime(){{assert_eq!(managed_mode_probe::observe(),{EXPECTED:?});managed_mode_probe::edges();}}\n").into_boxed_str());
        common::cargo_verify_generated_modules_with_edition("managed_mode_standalone",vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests}],"test","2021");
    }).unwrap().join().unwrap();
}
#[test]
fn managed_spliterator_c_production_library_matches_original(){
    let harness=format!("use translated::*;\n{CONTRACT}\nfn main(){{assert_eq!(managed_mode_probe::observe(),{EXPECTED:?});managed_mode_probe::edges();println!(\"managed-mode=ok\");}}\n");
    let(observed,_)=common::cargo_observe_translated_batch_sources("managed_mode_production",&[new_java2rust::BatchSource::new("ManagedModeInventory.java",INVENTORY)],&harness);
    assert_eq!(observed.stdout,"managed-mode=ok\n");
}
#[test]
fn managed_spliterator_z_local_cannot_become_sync_or_borrow_factory(){
    let translated=new_java2rust::translate_source(INVENTORY);assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let root=std::env::temp_dir().join(format!("managed-mode-negative-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&root).unwrap();
    for(name,body,expected)in[
        ("local_sync","fn transfer<T:Send+Sync>(_:T){} fn negative(value:JavaLocalManagedSpliterator<i32,Consumer<i32>,Comparator<i32>>){transfer(value);}","cannot be sent"),
        ("borrow","fn negative(value:JavaLocalSpliterator<i32,Consumer<i32>,Comparator<i32>>){let flag=std::cell::Cell::new(0);let _=JavaLocalManagedSpliterator::from_write_source(value,|sink|{flag.set(1);Consumer::<i32>::from_shared_fallible_fn(move|value|sink.accept_result(value))});}","may outlive"),
        ("item_schema","fn negative(value:JavaLocalManagedSpliterator<Option<i32>,Consumer<i32>,Comparator<i32>>)->JavaLocalManagedSpliterator<i32,Consumer<i32>,Comparator<i32>>{value}","mismatched types")]{
        let source=root.join(format!("{name}.rs"));std::fs::write(&source,format!("{}\n{body}\n",translated.rust)).unwrap();
        let output=std::process::Command::new("rustc").args(["--edition=2021","--crate-type=lib"]).arg(&source).arg("--out-dir").arg(&root).output().unwrap();assert!(!output.status.success(),"{name} incorrectly compiled");assert!(String::from_utf8_lossy(&output.stderr).contains(expected),"{name}: {}",String::from_utf8_lossy(&output.stderr));
    }
}
