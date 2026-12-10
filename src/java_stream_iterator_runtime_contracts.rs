use super::*;

#[test]
fn actual_stream_iterator_preserves_lazy_nonclone_headers_retry_quota_and_aliases() {
    let translation = crate::translate_source(
        "import java.util.*; import java.util.stream.*; class StreamIteratorRuntimeAnchor { static Stream<Integer> stream(){ return Arrays.asList(1,2).stream(); } }",
    );
    assert!(
        !translation.diagnostics.has_errors(),
        "{:?}",
        translation.diagnostics
    );
    assert!(
        translation
            .rust
            .contains("pub fn iterator_result(&self) -> Result<JavaIterator<T>, JavaException>")
    );
    let body = r#"
mod stream_iterator_probe {
use super::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
struct Item { value: i32, header: Rc<Cell<i32>> }
fn error<T>(result: Result<T, JavaException>, class: &str) {
    assert_eq!(result.err().unwrap().class_name(), class);
}
pub fn run() {
    let pulls = Rc::new(Cell::new(0));
    let observed = pulls.clone();
    let header = Rc::new(Cell::new(7));
    let producer_header = header.clone();
    let stream = JavaStream::generate_result(Some(move || {
        observed.set(observed.get()+1);
        Ok(Item { value: observed.get(), header: producer_header.clone() })
    })).unwrap().limit_result(2).unwrap();
    let stream_alias = stream.clone();
    let mut iterator = stream.iterator_result().unwrap();
    let mut alias = iterator.clone();
    assert_eq!(pulls.get(), 0);
    error(stream_alias.iterator_result(), "IllegalStateException");
    error(stream_alias.limit_result(1), "IllegalStateException");
    assert!(iterator.has_next_result().unwrap());
    assert!(alias.has_next_result().unwrap());
    assert_eq!(pulls.get(), 1);
    let first = alias.next_result().unwrap();
    assert_eq!(first.value, 1);
    assert!(Rc::ptr_eq(&first.header, &header));
    first.header.set(19);
    let second = iterator.next_result().unwrap();
    assert_eq!(second.value, 2);
    assert_eq!(second.header.get(), 19);
    assert_eq!(pulls.get(), 2);
    assert!(!alias.has_next_result().unwrap());
    error(iterator.next_result(), "NoSuchElementException");
    error(alias.remove_result(), "UnsupportedOperationException");
    assert_eq!(pulls.get(), 2);

    // Exact JDK19 probe: a failed supplier is retryable on this same cursor,
    // and does not spend the finite limit's delivered-element quota.
    for maximum in [-1_i64, 1, 2] {
        for fail_on_next in [false, true] {
            let pulls = Rc::new(Cell::new(0));
            let observed = pulls.clone();
            let failure = JavaException::new("IllegalStateException", "supplier");
            let expected = failure.clone();
            let source = JavaStream::generate_result(Some(move || {
                observed.set(observed.get()+1);
                if observed.get()==1 { return Err(failure.clone()); }
                Ok(Item { value: observed.get(), header: Rc::new(Cell::new(0)) })
            })).unwrap();
            let stream = if maximum < 0 { source } else { source.limit_result(maximum).unwrap() };
            let mut iterator = stream.iterator_result().unwrap();
            let failure = if fail_on_next {
                iterator.next_result().err().unwrap()
            } else {
                iterator.has_next_result().err().unwrap()
            };
            assert_eq!(failure.reference_identity(), expected.reference_identity());
            assert_eq!(pulls.get(), 1);
            assert!(iterator.has_next_result().unwrap());
            assert!(iterator.has_next_result().unwrap());
            assert_eq!(pulls.get(), 2);
            assert_eq!(iterator.next_result().unwrap().value, 2);
            if maximum!=1 { assert_eq!(iterator.next_result().unwrap().value, 3); }
            if maximum < 0 {
                assert!(iterator.has_next_result().unwrap());
                assert_eq!(pulls.get(),4);
            } else {
                assert!(!iterator.has_next_result().unwrap());
                assert_eq!(pulls.get(), maximum as i32+1);
            }
        }
    }
    let zero_pulls=Rc::new(Cell::new(0));let observed=zero_pulls.clone();
    let zero=JavaStream::generate_result(Some(move || { observed.set(observed.get()+1); Ok(1) })).unwrap().limit_result(0).unwrap();
    let mut iterator=zero.iterator_result().unwrap();
    assert!(!iterator.has_next_result().unwrap());
    error(iterator.next_result(), "NoSuchElementException");
    assert_eq!(zero_pulls.get(), 0);

    // A nullable element is still a delivered value, independent of the
    // adapter's outer pending-value slot. A failure after a successful pull
    // remains retryable and consumes no finite-stream permit.
    let draws=Rc::new(Cell::new(0));let observed=draws.clone();
    let source=JavaStream::generate_result(Some(move || {
        let n=observed.get()+1;observed.set(n);
        if n==2 {Err(JavaException::new("IllegalArgumentException","later"))}
        else if n==1 {Ok(None::<i32>)} else {Ok(Some(n))}
    })).unwrap().limit_result(2).unwrap();
    let mut cursor=source.iterator_result().unwrap();
    assert!(cursor.has_next_result().unwrap());
    assert_eq!(cursor.next_result().unwrap(),None);
    error(cursor.has_next_result(),"IllegalArgumentException");
    assert_eq!(cursor.next_result().unwrap(),Some(3));
    assert!(!cursor.has_next_result().unwrap());assert_eq!(draws.get(),3);

    // Stream.close does not own/drop an already transferred iterator. An
    // iterator is not an implicit close-handler invocation boundary either.
    let closes=Rc::new(Cell::new(0));let observed=closes.clone();
    let stream=JavaStream::from_iter(vec![Item{value:4,header:header.clone()}]);
    let stream=stream.on_close_result(Some(move || {observed.set(observed.get()+1);Ok(())})).unwrap();
    let mut iterator=stream.iterator_result().unwrap();
    assert_eq!(closes.get(),0);stream.close_result().unwrap();
    assert_eq!(iterator.next_result().unwrap().value,4);
    assert_eq!(closes.get(),1);drop(iterator);assert_eq!(closes.get(),1);
    let closed=JavaStream::from_iter(vec![1]);closed.close_result().unwrap();
    error(closed.iterator_result(),"IllegalStateException");
    let closes=Rc::new(Cell::new(0));let observed=closes.clone();
    let stream=JavaStream::from_iter(vec![1]).on_close_result(Some(move || {
        observed.set(observed.get()+1);Ok(())
    })).unwrap();
    let mut iterator=stream.iterator_result().unwrap();
    assert_eq!(iterator.next_result().unwrap(),1);
    assert!(!iterator.has_next_result().unwrap());
    drop(iterator);assert_eq!(closes.get(),0);
    stream.close_result().unwrap();assert_eq!(closes.get(),1);

    let stream = JavaStream::from_iter([1]);
    let absent = stream.on_close_result(None::<fn() -> Result<(), JavaException>>)
        .err().unwrap();
    assert_eq!(absent.class_name(), "NullPointerException");
    assert!(absent.get_message().is_none());
    let first = JavaException::new("IllegalStateException", "first");
    let last = JavaException::new("IllegalArgumentException", "last");
    for failure in [first.clone(), first.clone(), last.clone()] {
        stream.on_close_result(Some(move || Err(failure.clone()))).unwrap();
    }
    let failure = stream.close_result().unwrap_err();
    assert_eq!(failure.reference_identity(), first.reference_identity());
    let suppressed = failure.get_suppressed();
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].as_ref().unwrap().reference_identity(), last.reference_identity());
    stream.close_result().unwrap();

    // The Rust convenience cursor keeps its existing explicit error fuse.
    let draws=Rc::new(Cell::new(0));let observed=draws.clone();
    let source=JavaStream::<i32>::generate_result(Some(move || {
        observed.set(observed.get()+1);Err(JavaException::new("IllegalStateException","internal"))
    })).unwrap();
    let mut convenience=source.into_iter_once_result().unwrap();
    assert!(convenience.next().unwrap().is_err());
    assert!(convenience.next().is_none());assert_eq!(draws.get(),1);

    // User source execution reenters the SAME iterator while the outer pull
    // is active. Neither dispatch state nor pending storage may stay borrowed.
    let slot=Rc::new(RefCell::new(None::<JavaIterator<i32>>));
    let entered=Rc::new(Cell::new(false));let step=Rc::new(Cell::new(0));
    let in_slot=slot.clone();let in_entered=entered.clone();let in_step=step.clone();
    let traversal=JavaLocalStreamTraversal::from_operations(0,||Ok(None),move|sink|{
        if !in_entered.replace(true) {
            let alias=in_slot.borrow().as_ref().unwrap().clone();
            assert!(alias.has_next_result()?);
        }
        let value=in_step.get()+1;in_step.set(value);
        sink.accept_result(value)?;Ok(true)
    },|_|Ok(()));
    let stream=JavaStream::from_owned_traversal(traversal);
    let mut iterator=stream.iterator_result().unwrap();*slot.borrow_mut()=Some(iterator.clone());
    assert!(iterator.has_next_result().unwrap());
    assert_eq!(iterator.next_result().unwrap(),2);assert_eq!(step.get(),2);
    slot.borrow_mut().take();
}
}
fn main(){stream_iterator_probe::run();}
"#;
    let source = format!("{}\n{body}", translation.rust);
    let stem = format!(
        "java_stream_iterator_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let directory = std::env::temp_dir().join(stem);
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("probe.rs");
    let binary = directory.join("probe");
    std::fs::write(&path, source).unwrap();
    let mut runtime_libraries = Vec::new();
    for bundle in translation.runtime_bundles() {
        let export = directory.join(format!("runtime-bundle-{}", bundle.name()));
        bundle.write_to(&export).unwrap();
        let name = bundle.cargo_package_name().replace('-', "_");
        let library = directory.join(format!("lib{name}.rlib"));
        let compiled = std::process::Command::new("rustc")
            .args(["--edition=2024", "--crate-type=rlib", "--crate-name"])
            .arg(&name)
            .args([
                "-C",
                "debuginfo=0",
                "-C",
                "debug-assertions=on",
                "-C",
                "overflow-checks=on",
            ])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs"))
            .arg("-o")
            .arg(&library)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}; retained {}",
            String::from_utf8_lossy(&compiled.stderr),
            directory.display()
        );
        runtime_libraries.push((name, library));
    }
    let mut command = std::process::Command::new("rustc");
    command
        .args(["--edition=2024", "--crate-name", "stream_iterator_runtime"])
        .args([
            "-C",
            "debuginfo=0",
            "-C",
            "debug-assertions=on",
            "-C",
            "overflow-checks=on",
        ])
        .arg(&path)
        .arg("-o")
        .arg(&binary);
    for (name, library) in runtime_libraries {
        command
            .arg("--extern")
            .arg(format!("{name}={}", library.display()));
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = std::process::Command::new(&binary).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::remove_dir_all(directory).unwrap();
}
