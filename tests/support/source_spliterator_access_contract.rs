// Probe-local helpers, never inserted into a generated Java method.
mod source_int_access_probe {
    use super::*;
    use std::{cell::{Cell,RefCell},rc::Rc};
    type View=JavaLocalSpliterator<i32,IntConsumer,Comparator<Box<dyn std::any::Any>>>;
    // Bind this one constructor line to the fresh emitted signature after
    // root freezes its producer. Current certified inherited constructor ABI
    // returns a raw child payload, with one outer canonical header allocation.
    fn make(start:i64,end:i64)->View {
        let owner=Rc::new(RefCell::new(SourceIntCursor::new(start,end)));
        let identity=JavaReferenceIdentity::java_reference_identity(&owner);
        let view=View::from_provider(owner.clone());
        assert_eq!(view.java_reference_identity(),identity);
        assert!(view.original_reference().is::<Rc<RefCell<SourceIntCursor>>>());
        view
    }
    pub fn run() {
        let view=make(0,8);let alias=view.clone();
        assert_eq!(view.estimate_size_result().unwrap(),8);
        assert_eq!(view.exact_size_if_known_result().unwrap(),8);
        assert!(view.has_characteristics_result(0x4040).unwrap());
        assert!(view.get_comparator_result().err().unwrap().is_instance(&["IllegalStateException"]));
        let first=Rc::new(Cell::new(true));let flag=first.clone();let sum=Rc::new(Cell::new(0));let output=sum.clone();let reenter=alias.clone();
        let callback=IntConsumer::from_shared_fallible_fn(move|value|{
            output.set(output.get()+value);
            if flag.replace(false) {
                assert_eq!(reenter.estimate_size_result()?,7,"committed field write before action");
                let target=output.clone();
                assert!(reenter.try_advance_result(Some(IntConsumer::from_shared_fallible_fn(move|v|{target.set(target.get()+v);Ok(())})))?);
            }
            Ok(())
        });
        assert!(view.try_advance_result(Some(callback)).unwrap());
        assert_eq!(sum.get(),14);assert_eq!(alias.estimate_size_result().unwrap(),6);
        let child=alias.try_split_result().unwrap().unwrap();
        assert_ne!(child.java_reference_identity(),view.java_reference_identity());
        assert_eq!(child.estimate_size_result().unwrap(),3);assert_eq!(view.estimate_size_result().unwrap(),3);
        let draws=Rc::new(Cell::new(0));let count=draws.clone();child.for_each_remaining_result(Some(IntConsumer::from_shared_fallible_fn(move|v|{assert_eq!(v,7);count.set(count.get()+1);Ok(())}))).unwrap();
        assert_eq!(draws.get(),3);assert_eq!(child.estimate_size_result().unwrap(),0);
        assert!(child.try_split_result().unwrap().is_none());
        assert!(child.try_advance_result(None).unwrap_err().is_instance(&["NullPointerException"]),"source checks null action even exhausted");
        let failed=make(0,3);
        assert!(failed.try_advance_result(Some(IntConsumer::from_shared_fallible_fn(|_|Err(JavaException::new("IllegalStateException","advance".to_string()))))).err().unwrap().is_instance(&["IllegalStateException"]));
        assert_eq!(failed.estimate_size_result().unwrap(),2);
        assert!(failed.for_each_remaining_result(Some(IntConsumer::from_shared_fallible_fn(|_|Err(JavaException::new("IllegalArgumentException","bulk".to_string()))))).err().unwrap().is_instance(&["IllegalArgumentException"]));
        assert_eq!(failed.estimate_size_result().unwrap(),0,"bulk source commits full range before action error");
        println!("source-int-access=ok");
    }
}
