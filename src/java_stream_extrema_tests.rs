use super::*;
#[test]
fn actual_stream_runtime_extrema_moves_headers_preserves_null_and_stops_errors() {
    let body=r#"
mod extrema_probe {
use super::*;
use std::cell::{Cell,RefCell};use std::rc::Rc;
// No Clone implementation: reduction must move values and borrow comparisons.
struct Item {rank:i32,header:Rc<Cell<i32>>}
fn nonnull<T>(_:&T)->bool{false}
fn null_item(value:&Option<Item>)->bool{value.is_none()}
fn compare(left:&Item,right:&Item)->Result<i32,JavaException>{Ok(left.rank.cmp(&right.rank) as i32)}
pub fn run(){
 let first=Rc::new(Cell::new(1));let tied=Rc::new(Cell::new(2));
 let stream=JavaStream::from_iter(vec![Item{rank:5,header:first.clone()},Item{rank:5,header:tied}]);let alias=stream.clone();
 let mut calls=0;let mut order=Vec::new();
 let best=stream.extremum_by_result(true,|left,right|{calls+=1;order.push((left.header.get(),right.header.get()));compare(left,right)},nonnull).unwrap().unwrap();
 assert_eq!(calls,1);assert_eq!(order,vec![(1,2)]);assert!(Rc::ptr_eq(&best.header,&first));best.header.set(9);assert_eq!(first.get(),9);
 assert_eq!(alias.extremum_by_result(true,compare,nonnull).err().unwrap().class_name(),"IllegalStateException");
 let min=JavaStream::from_iter(vec![Item{rank:9,header:first.clone()},Item{rank:-2,header:first.clone()}]).extremum_by_result(false,compare,nonnull).unwrap().unwrap();assert_eq!(min.rank,-2);
 let mut touched=0;let empty=java_stream_extremum_by_result(Vec::<Result<Item,JavaException>>::new(),true,|_,_|{touched+=1;Ok(0)},nonnull).unwrap();assert!(empty.is_none());assert_eq!(touched,0);
 // Null loses according to the comparator; it must not throw prematurely.
 let values=vec![Ok(None),Ok(Some(Item{rank:7,header:first.clone()}))];
 let rank=|item:&Option<Item>|item.as_ref().map(|v|v.rank).unwrap_or(i32::MIN);
 let winner=java_stream_extremum_by_result(values,true,|a,b|Ok(rank(a).cmp(&rank(b)) as i32),null_item).unwrap().unwrap();assert!(winner.is_some());
 let selected_null=java_stream_extremum_by_result(vec![Ok(None),Ok(Some(Item{rank:1,header:first.clone()}))],false,|a,b|Ok(rank(a).cmp(&rank(b)) as i32),null_item);
 assert_eq!(selected_null.err().unwrap().class_name(),"NullPointerException");
 let draws=Rc::new(Cell::new(0));let count=draws.clone();
 let items=(0..4).map(move|rank|{count.set(count.get()+1);Ok(Item{rank,header:Rc::new(Cell::new(rank))})});
 let failed=java_stream_extremum_by_result(items,true,|_,_|Err(JavaException::new("IllegalArgumentException","sentinel".to_string())),nonnull);
 assert_eq!(failed.err().unwrap().class_name(),"IllegalArgumentException");assert_eq!(draws.get(),2,"no next source draw after comparator exception");
 let draws=Rc::new(Cell::new(0));let count=draws.clone();
 let items=(0..4).map(move|rank|{count.set(count.get()+1);if rank==1{Err(JavaException::new("IllegalStateException","source".to_string()))}else{Ok(Item{rank,header:first.clone()})}});
 let mut comparisons=0;let failed=java_stream_extremum_by_result(items,true,|a,b|{comparisons+=1;compare(a,b)},nonnull);assert_eq!(failed.err().unwrap().class_name(),"IllegalStateException");assert_eq!(draws.get(),2);assert_eq!(comparisons,0);
 let starts=Rc::new(Cell::new(0));let observed=starts.clone();let lazy=JavaStream::from_factory_result(move||{observed.set(observed.get()+1);Ok(vec![Ok(3),Ok(1)].into_iter())});assert_eq!(starts.get(),0);
 assert_eq!(lazy.extremum_by_result(false,|a,b|Ok(a.cmp(b) as i32),nonnull).unwrap(),Some(1));assert_eq!(starts.get(),1);
 // Owned traversal and free/fused borrowed iterators share the same reduction.
 let next=Rc::new(Cell::new(0));let cursor=next.clone();let unused=next.clone();
 let traversal=JavaLocalStreamTraversal::from_operations(0,||Ok(None),move|sink|{let n=cursor.get();if n==3{return Ok(false)}cursor.set(n+1);sink.accept_result(n)?;Ok(true)},move|_|{unused.set(99);Ok(())});
 assert_eq!(JavaStream::from_owned_traversal(traversal).extremum_by_result(true,|a,b|Ok(a.cmp(b)as i32),nonnull).unwrap(),Some(2));assert_eq!(next.get(),3);
 let local=String::from("borrowed");let result=java_stream_extremum_by_result([Ok(local.as_str()),Ok("z")],true,|a,b|Ok(a.cmp(b)as i32),nonnull).unwrap();assert_eq!(result,Some("z"));
 // Traversal/stream guards must end before invoking a reentrant comparator.
 let stream=JavaStream::from_iter(vec![1,2]);let reentrant=stream.clone();
 assert_eq!(stream.extremum_by_result(true,move|a,b|{assert_eq!(reentrant.count_result().err().unwrap().class_name(),"IllegalStateException");Ok(a.cmp(b)as i32)},nonnull).unwrap(),Some(2));
}
}
fn main(){extrema_probe::run();}
"#;
    // Use the actual emitted dependency closure, including reference arrays,
    // spliterators and identity. Partial fragments cannot certify this runtime.
    let translation = crate::translate_source("import java.util.*; import java.util.stream.*; class StreamExtremaRuntimeAnchor { static Stream<Integer> stream(){ return Arrays.asList(1,2).stream(); } }");
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    assert!(translation.rust.contains("pub fn java_stream_extremum_by_result"));
    let source = format!("{}\n{body}", translation.rust);
    let stem=format!("java_stream_extrema_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let directory=std::env::temp_dir().join(stem);std::fs::create_dir(&directory).unwrap();let path=directory.join("probe.rs");let binary=directory.join("probe");std::fs::write(&path,source).unwrap();
    let mut runtime_libraries = Vec::new();
    for bundle in translation.runtime_bundles() {
        let export = directory.join(format!("runtime-bundle-{}", bundle.name()));
        bundle.write_to(&export).unwrap();
        let name = bundle.cargo_package_name().replace('-', "_");
        let library = directory.join(format!("lib{name}.rlib"));
        let compiled = std::process::Command::new("rustc")
            .args(["--edition=2024", "--crate-type=rlib", "--crate-name"]).arg(&name)
            .args(["-C", "debuginfo=0", "-C", "debug-assertions=on", "-C", "overflow-checks=on"])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(), "{}; retained {}", String::from_utf8_lossy(&compiled.stderr), directory.display());
        runtime_libraries.push((name, library));
    }
    let mut command = std::process::Command::new("rustc");
    command.args(["--edition=2024", "--crate-name", "stream_extrema_probe"])
        .args(["-C", "debuginfo=0", "-C", "debug-assertions=on", "-C", "overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for (name, library) in runtime_libraries { command.arg("--extern").arg(format!("{name}={}", library.display())); }
    let compile = command.output().unwrap();
    assert!(compile.status.success(), "{}; retained {}", String::from_utf8_lossy(&compile.stderr), directory.display());
    let run=std::process::Command::new(&binary).output().unwrap();assert!(run.status.success(),"{}",String::from_utf8_lossy(&run.stderr));std::fs::remove_dir_all(directory).unwrap();
}
