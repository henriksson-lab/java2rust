#[path = "common/mod.rs"]
mod common;

#[test]
fn owned_primitive_stages_preserve_java_draws_headers_errors_and_array_aliases() {
    let source = include_str!("fixtures/OwnedPrimitiveStreamProbe.java");
    common::verify_java_sources_zero_contract(
        "OwnedPrimitiveStreamProbe",
        &[("tests/fixtures/OwnedPrimitiveStreamProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "owned_primitive_stream_production",
        &[new_java2rust::BatchSource::new("OwnedPrimitiveStreamProbe.java", source)],
        r#"
mod probe {
    pub trait Value { fn value(self) -> i32; }
    impl Value for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
}
use probe::Value;
fn main() { assert_eq!(translated::OwnedPrimitiveStreamProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn owned_runtime_stages_keep_global_distinct_and_drop_state_loans_before_callbacks() {
    common::cargo_run_translated_batch_sources(
        "owned_primitive_stream_runtime",
        &[new_java2rust::BatchSource::new("OwnedStreamInventory.java",
            "import java.util.stream.Stream; class OwnedStreamInventory { static Stream<Integer> value() { return null; } }")],
        r#"
use translated::*;
mod probe {
    use super::*;
    use std::{cell::{Cell, RefCell}, rc::Rc};
    trait Draw { fn next(&mut self) -> i64; }
    struct Counter(Rc<Cell<i64>>);
    impl Draw for Counter { fn next(&mut self) -> i64 { let n=self.0.get()+1; self.0.set(n); n } }
    pub fn run() {
        let count=Rc::new(Cell::new(0));
        let items:Vec<Box<dyn Draw>>=vec![Box::new(Counter(count.clone())),Box::new(Counter(count.clone()))];
        let source=JavaStream::from_iter(items);
        let linked=source.clone();
        let reentry=source.clone();
        let mapped=source.map_owned_result(move |mut value| {
            assert_eq!(reentry.count_result().unwrap_err().class_name(), "IllegalStateException");
            Ok(value.next())
        }).unwrap();
        assert_eq!(count.get(),0);
        count.set(1);
        assert_eq!(mapped.collect_result(()).unwrap(),vec![2,3]);
        assert_eq!(count.get(),3);
        assert_eq!(linked.count_result().unwrap_err().class_name(),"IllegalStateException");
        let closed=JavaStream::from_iter(vec![1_i64]);
        let child=closed.map_result(|value|Ok(value)).unwrap();
        closed.close();
        assert_eq!(child.count_result().unwrap_err().class_name(),"IllegalStateException");
        for spliterator in [false,true] {
            for closing in 0..3 {
                let draws=Rc::new(Cell::new(0));let source_draws=draws.clone();
                let source=if spliterator { JavaStream::from_spliterator_result(Some(JavaIteratorSpliterator::unknown_size(JavaIterator::new(vec![1_i64,2,3]),0)),false).unwrap() }else{
                    JavaStream::generate_result(Some(move||{let n=source_draws.get()+1;source_draws.set(n);Ok(n as i64)})).unwrap()
                };
                let handlers=Rc::new(Cell::new(0));let handled=handlers.clone();
                source.on_close_result(Some(move||{handled.set(handled.get()+1);Ok(())})).unwrap();
                let middle=source.limit_result(2).unwrap();let leaf=middle.map_owned_result(|value|Ok(value+10)).unwrap();
                let stage=match closing{0=>&source,1=>&middle,_=>&leaf};stage.close_result().unwrap();stage.close_result().unwrap();
                if closing==1{assert_eq!(leaf.sum_result().unwrap(),23);assert_eq!(draws.get(),if spliterator{0}else{2});}
                else{assert_eq!(leaf.sum_result().unwrap_err().class_name(),"IllegalStateException");assert_eq!(draws.get(),0);}
                assert_eq!(handlers.get(),1);
                assert_eq!(leaf.count_result().unwrap_err().class_name(),"IllegalStateException");
            }
        }
        let root=JavaStream::from_iter(vec![1_i64]);
        let middle=root.limit_result(1).unwrap();let handler_runs=Rc::new(Cell::new(0));let first=handler_runs.clone();
        middle.on_close_result(Some(move||{first.set(first.get()+1);Err(JavaException::new("IllegalArgumentException","first"))})).unwrap();
        let leaf=middle.map_owned_result(|value|Ok(value)).unwrap();let second=handler_runs.clone();
        leaf.on_close_result(Some(move||{second.set(second.get()+1);Err(JavaException::new("IllegalStateException","second"))})).unwrap();
        let error=middle.close_result().unwrap_err();assert_eq!(error.class_name(),"IllegalArgumentException");assert_eq!(error.get_suppressed().len(),1);assert_eq!(handler_runs.get(),2);
        middle.close_result().unwrap();assert_eq!(handler_runs.get(),2);assert_eq!(leaf.sum_result().unwrap(),1);
        assert_eq!(root.on_close_result(None::<fn()->Result<(),JavaException>>).unwrap_err().class_name(),"IllegalStateException");
        assert_eq!(JavaStream::from_iter(vec![1_i64]).on_close_result(None::<fn()->Result<(),JavaException>>).unwrap_err().class_name(),"NullPointerException");
        let reentrant=JavaStream::from_iter(vec![1_i64]);let alias=reentrant.clone();
        reentrant.on_close_result(Some(move||{alias.close_result()?;Ok(())})).unwrap();reentrant.close_result().unwrap();
        let draws=Rc::new(Cell::new(0));let source_draws=draws.clone();
        let source=JavaStream::generate_result(Some(move || {let n=source_draws.get()+1;source_draws.set(n);Ok(n)})).unwrap();
        let mapped=source.map_result(|value|if value==2{Err(JavaException::new("IllegalArgumentException","mapper"))}else{Ok(value as i64)}).unwrap();
        assert_eq!(mapped.limit_result(4).unwrap().collect_result(()).unwrap_err().class_name(),"IllegalArgumentException");
        assert_eq!(draws.get(),2);
        let maps=Rc::new(Cell::new(0)); let mapped_calls=maps.clone();
        let sized=JavaStream::from_iter(vec![1_i64,2,3]).map_owned_result(move|value|{mapped_calls.set(mapped_calls.get()+1);Ok(value)}).unwrap();
        assert_eq!(sized.count_result().unwrap(),3); assert_eq!(maps.get(),0);
        // Bulk publishes exhaustion before invoking the first mapper. The
        // native bulk channel must not silently become repeated tryAdvance.
        let position=Rc::new(Cell::new(0)); let bulk_calls=Rc::new(Cell::new(0)); let advances=Rc::new(Cell::new(0));
        let size=position.clone(); let advance_position=position.clone(); let advance_calls=advances.clone();
        let bulk_position=position.clone(); let bulk_count=bulk_calls.clone();
        let native=JavaLocalStreamTraversal::from_operations(0x4040,
            move||Ok(Some(3-size.get())),
            move|sink:JavaLocalStreamSink<i64>|{advance_calls.set(advance_calls.get()+1);let n=advance_position.get();if n==3{return Ok(false)}advance_position.set(n+1);sink.accept_result(n)?;Ok(true)},
            move|sink:JavaLocalStreamSink<i64>|{let start=bulk_position.get();bulk_position.set(3);bulk_count.set(bulk_count.get()+1);for n in start..3{sink.accept_result(n)?;}Ok(())});
        let native=JavaStream::from_owned_traversal(native).map_owned_result(|_value:i64|Err::<i64,_>(JavaException::new("IllegalArgumentException","bulk"))).unwrap();
        assert_eq!(native.to_array_result().unwrap_err().class_name(),"IllegalArgumentException");
        assert_eq!(position.get(),3);assert_eq!(bulk_calls.get(),1);assert_eq!(advances.get(),0);
        assert_eq!(JavaStream::from_iter(vec![i64::MAX,1]).sum_result().unwrap(),i64::MIN);
        let unique=JavaStream::from_iter(vec![3_i64,3,1,3,1,8]).distinct_result().unwrap();
        assert_eq!(unique.count_result().unwrap(),3);
        let unique=JavaStream::from_iter(vec![3_i32,3,1,3,1,8]).distinct_result().unwrap();
        assert_eq!(unique.collect_result(()).unwrap(),vec![3,1,8]);
        let array=Rc::new(RefCell::new(vec![1_i64,1,2]));
        let stream=JavaStream::from_array(array.clone()).distinct_result().unwrap();
        array.borrow_mut()[2]=1;
        assert_eq!(stream.count_result().unwrap(),1);
        // These exercise the exact native array cursor used by from_array,
        // against independently observed JDK19 flags and callback ordering.
        let array=Rc::new(RefCell::new(vec![1_i64,2,3]));
        let cursor=java_owned_traversal_from_array(array.clone());
        assert_eq!(cursor.characteristics(),0x4450);
        assert_eq!(cursor.exact_size_if_known_result().unwrap(),Some(3));
        let observed=cursor.clone();let changed=array.clone();
        assert_eq!(cursor.try_advance_owned_result(JavaLocalStreamSink::new(move |value|{
            assert_eq!(value,1);assert_eq!(observed.exact_size_if_known_result()?,Some(2));
            changed.borrow_mut()[2]=9;
            Err(JavaException::new("IllegalArgumentException","advance"))
        })).unwrap_err().class_name(),"IllegalArgumentException");
        assert_eq!(cursor.exact_size_if_known_result().unwrap(),Some(2));
        let rest=Rc::new(RefCell::new(Vec::new()));let output=rest.clone();let observed=cursor.clone();
        cursor.for_each_owned_result(JavaLocalStreamSink::new(move |value|{
            assert_eq!(observed.exact_size_if_known_result()?,Some(0));output.borrow_mut().push(value);Ok(())
        })).unwrap();
        assert_eq!(*rest.borrow(),vec![2,9]);
        let cursor=java_owned_traversal_from_array(Rc::new(RefCell::new(vec![1_i64,2,3])));
        let observed=cursor.clone();
        assert_eq!(cursor.for_each_owned_result(JavaLocalStreamSink::new(move |value|{
            assert_eq!(value,1);assert_eq!(observed.exact_size_if_known_result()?,Some(0));
            assert!(!observed.try_advance_owned_result(JavaLocalStreamSink::new(|_|Ok(())))?);
            Err(JavaException::new("IllegalArgumentException","bulk"))
        })).unwrap_err().class_name(),"IllegalArgumentException");
        assert_eq!(cursor.exact_size_if_known_result().unwrap(),Some(0));
        assert!(!cursor.try_advance_owned_result(JavaLocalStreamSink::new(|_|Ok(()))).unwrap());
        let cursor=java_owned_traversal_from_array(Rc::new(RefCell::new(vec![1_i64,2,3])));
        let order=Rc::new(RefCell::new(Vec::new()));let first=order.clone();let observed=cursor.clone();
        cursor.try_advance_owned_result(JavaLocalStreamSink::new(move |value|{
            first.borrow_mut().push(value);let nested=first.clone();
            assert!(observed.try_advance_owned_result(JavaLocalStreamSink::new(move |value|{
                nested.borrow_mut().push(value);Ok(())
            }))?);Ok(())
        })).unwrap();
        let rest=order.clone();cursor.for_each_owned_result(JavaLocalStreamSink::new(move |value|{
            rest.borrow_mut().push(value);Ok(())
        })).unwrap();assert_eq!(*order.borrow(),vec![1,2,3]);
        assert_eq!(java_owned_traversal_from_array(Rc::new(RefCell::new(vec![1_i32,2]))).characteristics(),0x4450);
        assert_eq!(java_owned_traversal_from_array(Rc::new(RefCell::new(vec![1.0_f64,2.0]))).exact_size_if_known_result().unwrap(),Some(2));
        let draws=Rc::new(Cell::new(0));let mapped=draws.clone();
        let sized_source=Rc::new(RefCell::new(vec![1_i64,2,3]));
        let sized=JavaStream::from_array(sized_source.clone())
            .map_owned_result(move|value|{mapped.set(mapped.get()+1);Ok(value+1)}).unwrap();
        sized_source.borrow_mut()[0]=9;
        assert_eq!(sized.count_result().unwrap(),3);assert_eq!(draws.get(),0);
        let throwing_source=Rc::new(RefCell::new(vec![1_i64,2,3]));
        let throwing_draws=Rc::new(Cell::new(0));let callbacks=throwing_draws.clone();
        let throwing=JavaStream::from_array(throwing_source.clone()).map_owned_result(move|value|{
            callbacks.set(callbacks.get()+1);
            if value==2{Err(JavaException::new("IllegalArgumentException","array mapper"))}else{Ok(value)}
        }).unwrap();
        assert_eq!(throwing_draws.get(),0);
        assert_eq!(throwing.sum_result().unwrap_err().class_name(),"IllegalArgumentException");
        assert_eq!(throwing_draws.get(),2);
        throwing_source.borrow_mut()[2]=9;assert_eq!(throwing_source.borrow()[2],9);
        assert_eq!(throwing.count_result().unwrap_err().class_name(),"IllegalStateException");
        let shared=std::sync::Arc::new(std::sync::Mutex::new(vec![1_i64,2,3]));let callback=shared.clone();
        let shared_stream=JavaStream::from_array(shared.clone()).map_owned_result(move|value|{
            if value==1{callback.lock().unwrap()[2]=9;}Ok(value)
        }).unwrap();
        assert_eq!(shared.lock().unwrap()[2],3);
        assert_eq!(shared_stream.sum_result().unwrap(),12);
        let array=Rc::new(RefCell::new(vec![1_i64,2]));let source=JavaStream::from_array(array.clone());
        let child=source.map_owned_result(|value|Ok(value)).unwrap();
        source.close_result().unwrap();array.borrow_mut()[0]=8;
        assert_eq!(child.sum_result().unwrap_err().class_name(),"IllegalStateException");
        assert_eq!(array.borrow()[0],8);
        let exact=JavaStream::from_iter(vec![-0.0_f64,f64::from_bits(0x7ff8000000000042)])
            .map_result(|value|Ok(value.to_bits() as i64)).unwrap().collect_result(()).unwrap();
        assert_eq!(exact,vec![i64::MIN,0x7ff8000000000042]);
    }
}
fn main() { probe::run(); }
"#,
    );
}
