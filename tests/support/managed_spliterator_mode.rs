// Diagnostic provider implementation for the original managed-mode Java oracle.
// The actual runtime and public interface traits come from untouched emission.
mod managed_mode_probe {
    use super::*;
    use std::cell::{Cell,RefCell};
    use std::rc::Rc;
    type Item = Option<Box<dyn ModeProvider>>;
    type Write = Consumer<Item>;
    type Read = Consumer<Option<Box<dyn std::any::Any>>>;
    type Cmp = Comparator<Box<dyn std::any::Any>>;
    type Plain = JavaLocalSpliterator<Item,Write,Cmp>;
    type Managed = JavaLocalManagedSpliterator<Item,Write,Cmp>;
    #[derive(Clone)] struct External(Rc<Cell<i32>>);
    impl ModeBase for External {
        fn read(&self)->i32{self.0.get()}
        fn add(&self,value:i32){self.0.set(self.0.get()+value)}
        fn as_any(&self)->&dyn std::any::Any{self}
        fn __java_reference_identity(&self)->*const(){Rc::as_ptr(&self.0).cast()}
        fn clone_any(&self)->Box<dyn std::any::Any>{Box::new(JavaErasedValue::from_native_reference(self.0.clone()))}
        fn clone_box(&self)->Box<dyn ModeBase>{Box::new(self.clone())}
    }
    impl ModeProvider for External {
        fn read(&self)->i32{self.0.get()}
        fn add(&self,value:i32){self.0.set(self.0.get()+value)}
        fn as_any(&self)->&dyn std::any::Any{self}
        fn __java_reference_identity(&self)->*const(){Rc::as_ptr(&self.0).cast()}
        fn clone_any(&self)->Box<dyn std::any::Any>{Box::new(JavaErasedValue::from_native_reference(self.0.clone()))}
        fn clone_box(&self)->Box<dyn ModeProvider>{Box::new(self.clone())}
    }
    fn erase(value:Item)->Option<Box<dyn std::any::Any>>{
        value.map(|value|{
            let header=JavaErasedValue::from_boxed_object(value.clone_any());
            let parent:Box<dyn ModeBase>=value.clone_box().into();
            let header=header.with_source_interface_projection::<Box<dyn ModeBase>,_>(move||parent.clone_box());
            Box::new(header.with_source_interface_projection::<Box<dyn ModeProvider>,_>(move||value.clone_box())) as Box<dyn std::any::Any>
        })
    }
    fn write_from_read(action:Read)->Write{
        let identity=JavaReferenceIdentity::java_reference_identity(&action);
        let root=action.clone();
        Consumer::from_shared_fallible_fn(move|value|action.accept_result(erase(value)))
            .with_java_reference_identity(identity)
            .with_java_original_reference(move||root.java_original_reference())
    }
    fn write_from_sink(sink:JavaLocalStreamSink<Item>)->Write{
        let head=sink.java_head_action();
        let identity=head.as_ref().map(|head|head.java_reference_identity()).unwrap_or_else(||sink.java_reference_identity());
        let action=Consumer::from_shared_fallible_fn(move|value|sink.accept_result(value)).with_java_reference_identity(identity);
        if let Some(head)=head{action.with_java_original_reference(move||head.original_reference())}else{action}
    }
    fn sink_from_write(action:Write)->JavaLocalStreamSink<Item>{
        let identity=JavaReferenceIdentity::java_reference_identity(&action);let root=action.clone();
        JavaLocalStreamSink::new(move|value|action.accept_result(value)).with_java_head_action(identity,move||root.java_original_reference())
    }
    fn head(action:Read)->JavaLocalStreamSink<Item>{
        let identity=JavaReferenceIdentity::java_reference_identity(&action);
        let root=action.clone();
        JavaLocalStreamSink::new(move|value|action.accept_result(erase(value)))
            .with_java_head_action(identity,move||root.java_original_reference())
    }
    struct State{
        position:Cell<i64>,end:i64,
        values:Rc<RefCell<Vec<Option<Rc<Cell<i32>>>>>>,
        saved:RefCell<Option<Write>>,trace:RefCell<String>,retain:bool,flags:Cell<i32>,
    }
    #[derive(Clone)] struct Source(Rc<State>);
    impl Source{
        fn new(start:i64,end:i64,values:Rc<RefCell<Vec<Option<Rc<Cell<i32>>>>>>,retain:bool)->Self{
            Self(Rc::new(State{position:Cell::new(start),end,values,saved:RefCell::new(None),trace:RefCell::new(String::new()),retain,flags:Cell::new(0x10|0x40|0x4000)}))
        }
        fn value(&self,index:i64)->Item{
            let header=self.0.values.borrow()[index as usize].clone();
            header.map(|header|Box::new(External(header)) as Box<dyn ModeProvider>)
        }
        fn event(&self,value:char){self.0.trace.borrow_mut().push(value);}
        fn managed(&self)->Managed{Managed::from_write_source(Plain::from_provider(self.clone()),write_from_sink)}
        fn save(&self,action:&Write){if self.0.retain{*self.0.saved.borrow_mut()=Some(action.clone());}}
        fn saved(&self)->Write{self.0.saved.borrow().as_ref().unwrap().clone()}
    }
    impl JavaReferenceIdentity for Source{fn java_reference_identity(&self)->*const(){Rc::as_ptr(&self.0).cast()}}
    impl JavaSpliteratorAccess<Item,Plain,Write,Cmp> for Source{
        fn try_advance_result(&self,action:Option<Write>)->Result<bool,JavaException>{
            let action=action.ok_or_else(||JavaException::from_constructor("NullPointerException",None::<JavaExceptionText>,None))?;
            self.event('A');self.save(&action);
            let position=self.0.position.get();if position==self.0.end{return Ok(false);}
            self.0.position.set(position+1);let value=self.value(position);action.accept_result(value)?;Ok(true)
        }
        fn for_each_remaining_result(&self,action:Option<Write>)->Result<(),JavaException>{
            let action=action.ok_or_else(||JavaException::from_constructor("NullPointerException",None::<JavaExceptionText>,None))?;
            self.event('B');self.save(&action);let mut position=self.0.position.get();self.0.position.set(self.0.end);
            while position<self.0.end{let value=self.value(position);position+=1;action.accept_result(value)?;}Ok(())
        }
        fn try_split_result(&self)->Result<Option<Plain>,JavaException>{
            let position=self.0.position.get();let middle=((position.wrapping_add(self.0.end))as u64>>1)as i64;
            if middle==position{return Ok(None);}let child=Self::new(position,middle,self.0.values.clone(),self.0.retain);self.0.position.set(middle);Ok(Some(Plain::from_provider(child)))
        }
        fn estimate_size_result(&self)->Result<i64,JavaException>{Ok(self.0.end-self.0.position.get())}
        fn characteristics_result(&self)->Result<i32,JavaException>{self.event('C');Ok(self.0.flags.get())}
        fn exact_size_if_known_result(&self)->Result<i64,JavaException>{self.event('E');self.estimate_size_result()}
        fn get_comparator_result(&self)->Result<Option<Cmp>,JavaException>{Err(JavaException::from_constructor("IllegalStateException",None::<JavaExceptionText>,None))}
        fn original_reference(&self)->Box<dyn std::any::Any>{Box::new(self.clone())}
    }
    fn values()->Rc<RefCell<Vec<Option<Rc<Cell<i32>>>>>>{let first=Rc::new(Cell::new(3));Rc::new(RefCell::new(vec![Some(first.clone()),None,Some(first),Some(Rc::new(Cell::new(9)))]))}
    fn reader(total:Rc<Cell<i32>>)->Read{Consumer::from_shared_fallible_fn(move|value:Option<Box<dyn std::any::Any>>|{
        let amount=if let Some(value)=value{
            let provider=java_source_interface_projection::<Box<dyn ModeProvider>,_>(value.as_ref()).expect("fixture positive capability, not runtime bridge fallback");
            let parent=java_source_interface_projection::<Box<dyn ModeBase>,_>(value.as_ref()).expect("canonical source superinterface retained");
            assert_eq!(provider.__java_reference_identity(),parent.__java_reference_identity());provider.read()
        }else{7};total.set(total.get()+amount);Ok(())
    })}
    type PublicRead=JavaLocalSpliterator<Item,Read,Cmp>;
    struct OrdinaryRead(Source);
    impl JavaReferenceIdentity for OrdinaryRead{fn java_reference_identity(&self)->*const(){self.0.java_reference_identity()}}
    impl JavaSpliteratorAccess<Item,PublicRead,Read,Cmp> for OrdinaryRead{
        fn try_advance_result(&self,action:Option<Read>)->Result<bool,JavaException>{self.0.try_advance_result(action.map(write_from_read))}
        fn for_each_remaining_result(&self,action:Option<Read>)->Result<(),JavaException>{self.0.for_each_remaining_result(action.map(write_from_read))}
        fn try_split_result(&self)->Result<Option<PublicRead>,JavaException>{
            self.0.try_split_result().map(|child|child.map(|child|{
                // This independently supplied diagnostic provider owns its
                // child implementation; it does not copy any parent's cap.
                let original=child.original_reference();let source=original.downcast_ref::<Source>().unwrap().clone();
                PublicRead::from_provider(OrdinaryRead(source))
            }))
        }
        fn estimate_size_result(&self)->Result<i64,JavaException>{self.0.estimate_size_result()}
        fn characteristics_result(&self)->Result<i32,JavaException>{self.0.characteristics_result()}
        fn exact_size_if_known_result(&self)->Result<i64,JavaException>{self.0.exact_size_if_known_result()}
        fn get_comparator_result(&self)->Result<Option<Cmp>,JavaException>{self.0.get_comparator_result()}
        fn original_reference(&self)->Box<dyn std::any::Any>{self.0.original_reference()}
    }
    fn public_roundtrip(){
        let key=JavaLocalManagedSpliteratorSchema::from_exact_contract("original ModeProvider declaration; nullable Item; Local; READ Consumer; Comparator","Option<Box<dyn ModeProvider>>;Consumer<Option<BoxAny>>;Comparator<BoxAny>");
        let source=Source::new(0,4,values(),true);
        let managed=source.managed().project_action(write_from_read);
        let public=managed.as_public_read_view(&key);
        assert_eq!(public.java_reference_identity(),source.java_reference_identity());
        assert_eq!(public.original_reference().downcast_ref::<Source>().unwrap().java_reference_identity(),source.java_reference_identity());
        let held=public.clone();let mut field=Some(public);
        let recovered=field.as_ref().unwrap().managed_projection(&key).unwrap();
        assert_eq!(recovered.java_reference_identity(),source.java_reference_identity());
        let wrong_semantic=JavaLocalManagedSpliteratorSchema::from_exact_contract("other original declaration","Option<Box<dyn ModeProvider>>;Consumer<Option<BoxAny>>;Comparator<BoxAny>");
        let wrong_physical=JavaLocalManagedSpliteratorSchema::from_exact_contract("original ModeProvider declaration; nullable Item; Local; READ Consumer; Comparator","required Item; Sync");
        assert!(held.managed_projection(&wrong_semantic).is_none());assert!(held.managed_projection(&wrong_physical).is_none());
        assert_eq!(held.try_advance_result(None).unwrap_err().class_name(),"NullPointerException");assert_eq!(source.0.position.get(),0);
        let first=Rc::new(Cell::new(0));let one=reader(first.clone());held.try_advance_result(Some(one.clone())).unwrap();
        let saved=source.saved();assert_eq!(JavaReferenceIdentity::java_reference_identity(&saved),JavaReferenceIdentity::java_reference_identity(&one));
        let root=saved.java_original_reference();assert!(root.downcast_ref::<Read>().is_some(),"original READ callback header survives ordinary facade");
        let second=Rc::new(Cell::new(0));let two=reader(second.clone());recovered.try_advance_result(Some(two)).unwrap();saved.accept_result(source.value(0)).unwrap();
        assert_eq!(first.get(),6);assert_eq!(second.get(),7);
        let prefix=held.try_split_result().unwrap().unwrap();let child=prefix.managed_projection(&key).unwrap();
        assert_ne!(child.java_reference_identity(),source.java_reference_identity());assert_eq!(child.java_reference_identity(),prefix.java_reference_identity());
        assert_eq!(held.estimate_size_result().unwrap(),1);assert_eq!(prefix.exact_size_if_known_result().unwrap(),1);
        assert_eq!(prefix.get_comparator_result().err().unwrap().class_name(),"IllegalStateException");
        let external=Source::new(0,4,values(),false);let ordinary=PublicRead::from_provider(OrdinaryRead(external.clone()));
        field=Some(ordinary.clone());assert!(field.as_ref().unwrap().managed_projection(&key).is_none());
        let plain_child=ordinary.try_split_result().unwrap().unwrap();assert!(plain_child.managed_projection(&key).is_none());
        let total=Rc::new(Cell::new(0));plain_child.for_each_remaining_result(Some(reader(total.clone()))).unwrap();assert_eq!(total.get(),10);
        field=None;assert!(field.is_none());assert!(held.managed_projection(&key).is_some(),"old field alias keeps its own actual positive receipt");
        let failing=Source::new(0,4,values(),true);let view=failing.managed().project_action(write_from_read).as_public_read_view(&key);
        let reentry=failing.clone();let action=Consumer::from_shared_fallible_fn(move|_:Option<Box<dyn std::any::Any>>|{assert_eq!(reentry.0.position.get(),4);Err(JavaException::new("IllegalStateException","bulk"))});
        assert_eq!(view.for_each_remaining_result(Some(action)).unwrap_err().class_name(),"IllegalStateException");assert_eq!(failing.0.position.get(),4);
        let dropping=Source::new(0,1,values(),false);let weak=Rc::downgrade(&dropping.0);let view=dropping.managed().project_action(write_from_read).as_public_read_view(&key);drop(dropping);drop(view);assert!(weak.upgrade().is_none(),"receipt does not capture its owning public facade");
        // Required owned entrypoints also consume the existing Items/Factory
        // variants. Sized map/count skips callback work; factory evaluation
        // remains lazy, and the original checked error stops later elements.
        let calls=Rc::new(Cell::new(0));let mapped=calls.clone();
        let count=JavaStream::from_iter(vec![1,2]).map_owned_result(move|value|{mapped.set(mapped.get()+1);Ok(value+1)}).unwrap().count_owned_result().unwrap();
        assert_eq!(count,2);assert_eq!(calls.get(),0);
        let started=Rc::new(Cell::new(0));let starting=started.clone();
        let factory=JavaStream::from_factory_result(move||{starting.set(starting.get()+1);Ok(vec![Ok(1),Err(JavaException::new("IllegalStateException","factory item")),Ok(9)].into_iter())});
        let mapped=factory.map_owned_result(Ok).unwrap();assert_eq!(started.get(),0);
        let total=Rc::new(Cell::new(0));let adding=total.clone();
        let failure=mapped.for_each_owned_result(JavaLocalStreamSink::new(move|value|{adding.set(adding.get()+value);Ok(())})).unwrap_err();
        assert_eq!(failure.class_name(),"IllegalStateException");assert_eq!(started.get(),1);assert_eq!(total.get(),1);
        // Legacy borrowed Rust convenience remains an iterator consumer; it
        // can drain the owned variant without changing its item/error ABI.
        let source=Source::new(0,1,values(),false);
        let items=JavaStream::from_local_managed_spliterator_result(Some(source.managed())).unwrap().collect_result(()).unwrap();
        assert_eq!(items.len(),1);assert_eq!(items[0].as_ref().unwrap().read(),3);
    }
    pub fn observe()->String{
        let values=values();let source=Source::new(0,3,values.clone(),true);let read=source.managed().project_action(write_from_read);
        assert_eq!(read.java_reference_identity(),source.java_reference_identity());
        assert_eq!(read.original_reference().downcast_ref::<Source>().unwrap().java_reference_identity(),source.java_reference_identity());
        let total=Rc::new(Cell::new(0));let ordinary=reader(total.clone());read.try_advance_result(Some(ordinary.clone())).unwrap();
        assert_eq!(JavaReferenceIdentity::java_reference_identity(&source.saved()),JavaReferenceIdentity::java_reference_identity(&ordinary));
        let mut out=format!("public={}:{}:true\n",source.0.position.get(),total.get());
        let typed_total=total.clone();let typed=Consumer::from_shared_fallible_fn(move|value:Item|{typed_total.set(typed_total.get()+value.map_or(7,|value|value.read()));Ok(())});read.for_each_remaining_owned_result(Some(sink_from_write(typed.clone()))).unwrap();
        let saved=source.saved();assert_eq!(JavaReferenceIdentity::java_reference_identity(&saved),JavaReferenceIdentity::java_reference_identity(&typed));
        let original=saved.java_original_reference();let original=original.downcast_ref::<Write>().expect("complete original typed head header, not only identity token");assert_eq!(JavaReferenceIdentity::java_reference_identity(original),JavaReferenceIdentity::java_reference_identity(&typed));
        assert_eq!(read.try_advance_result(None).unwrap_err().class_name(),"NullPointerException");
        out+=&format!("owned={}:{}:true\n",source.0.position.get(),total.get());
        let splitting=Source::new(0,4,values.clone(),true);let view=splitting.managed().project_action(write_from_read);let prefix=view.try_split_result().unwrap().unwrap();
        assert_ne!(prefix.java_reference_identity(),view.java_reference_identity());
        out+=&format!("split={}:{}:true\n",view.estimate_size_result().unwrap(),prefix.estimate_size_result().unwrap());
        let failing=||Consumer::from_shared_fallible_fn(|_:Option<Box<dyn std::any::Any>>|Err(JavaException::new("IllegalArgumentException","boom")));
        let bulk=Source::new(0,4,values.clone(),true);bulk.managed().project_action(write_from_read).for_each_remaining_result(Some(failing())).unwrap_err();
        let advance=Source::new(0,4,values.clone(),true);advance.managed().project_action(write_from_read).try_advance_result(Some(failing())).unwrap_err();
        out+=&format!("failure={}:{}\n",bulk.0.position.get(),advance.0.position.get());
        let retained=Source::new(0,3,values.clone(),true);let view=retained.managed().project_action(write_from_read);let a=Rc::new(Cell::new(0));let b=Rc::new(Cell::new(0));let one=reader(a.clone());let two=reader(b.clone());
        view.try_advance_result(Some(one.clone())).unwrap();let old=retained.saved();view.try_advance_result(Some(two.clone())).unwrap();old.accept_result(retained.value(0)).unwrap();
        assert_eq!(JavaReferenceIdentity::java_reference_identity(&old),JavaReferenceIdentity::java_reference_identity(&one));assert_eq!(JavaReferenceIdentity::java_reference_identity(&retained.saved()),JavaReferenceIdentity::java_reference_identity(&two));
        out+=&format!("replay={}:{}:true:true\n",a.get(),b.get());
        let sized=Source::new(0,3,values,true);let maps=Rc::new(Cell::new(0));let mapped=maps.clone();let count=JavaStream::from_local_managed_spliterator_result(Some(sized.managed().project_action(write_from_read))).unwrap().map_owned_result(move|value|{mapped.set(mapped.get()+1);Ok(value)}).unwrap().count_owned_result().unwrap();
        out+=&format!("count={}:{}:{}:{}\n",count,maps.get(),sized.0.position.get(),sized.0.trace.borrow());
        let error=source.managed().get_comparator_result().err().unwrap();assert_eq!(error.class_name(),"IllegalStateException");assert!(error.get_message().is_none());out+="comparator=null\n";out
    }
    pub fn edges(){
        public_roundtrip();
        let error=JavaStream::<Item>::from_local_managed_spliterator_result::<Write,Cmp>(None).err().unwrap();assert_eq!(error.class_name(),"NullPointerException");assert!(error.get_message().is_none());
        let sorted=Source::new(0,1,values(),true);sorted.0.flags.set(0x4|0x40);
        let error=JavaStream::from_local_managed_spliterator_result(Some(sorted.managed())).err().unwrap();assert_eq!(error.class_name(),"IllegalStateException");assert!(error.get_message().is_none());assert_eq!(sorted.0.position.get(),0);
        let source=Source::new(0,1,values(),true);let view=source.managed().project_action(write_from_read).project_write_action(sink_from_write);
        let calls=Rc::new(Cell::new(0));let called=calls.clone();let action=Consumer::from_shared_fallible_fn(move|value:Item|{called.set(called.get()+value.unwrap().read());Ok(())});
        view.try_advance_result(Some(action.clone())).unwrap();assert_eq!(calls.get(),3);assert_eq!(JavaReferenceIdentity::java_reference_identity(&source.saved()),JavaReferenceIdentity::java_reference_identity(&action));
        // No cache keeps callbacks alive when the source itself does not retain.
        let source=Source::new(0,1,values(),false);let weak=Rc::downgrade(&source.0);let view=source.managed().project_action(write_from_read);let capture=view.clone();
        let action=Consumer::from_shared_fallible_fn(move|_:Option<Box<dyn std::any::Any>>|{let _=capture.estimate_size_result()?;Ok(())});view.try_advance_result(Some(action.clone())).unwrap();drop(action);drop(view);drop(source);assert!(weak.upgrade().is_none());
        // Stored typed action/sink survives terminal return and keeps the SAME
        // canonical accumulator allocation; mutation is visible through alias.
        let source=Source::new(0,1,values(),true);let list=Rc::new(RefCell::new(Vec::<Item>::new()));let alias=list.clone();
        let returned=JavaStream::from_local_managed_spliterator_result(Some(source.managed())).unwrap().collect_owned_result(list,|list|{let list=list.clone();JavaLocalStreamSink::new(move|value|{list.borrow_mut().push(value);Ok(())})}).unwrap();
        source.saved().accept_result(None).unwrap();assert!(Rc::ptr_eq(&returned,&alias));assert_eq!(alias.borrow().len(),2);assert!(alias.borrow()[1].is_none());
        // Source reentry observes committed position with no held state guard.
        let source=Source::new(0,3,values(),true);let reentry=source.clone();let action=Consumer::from_shared_fallible_fn(move|_:Option<Box<dyn std::any::Any>>|{assert_eq!(reentry.0.position.get(),3);Ok(())});source.managed().project_action(write_from_read).for_each_remaining_result(Some(action)).unwrap();
        // New stage wrapper clears head metadata while retaining its own stable
        // callback, not the caller's original Action masquerading as a stage.
        let source=Source::new(0,1,values(),true);let original=reader(Rc::new(Cell::new(0)));let identity=JavaReferenceIdentity::java_reference_identity(&original);let sink=head(original);
        let source_view=JavaStream::from_local_managed_spliterator_result(Some(source.managed())).unwrap();source_view.map_owned_result(Ok).unwrap().for_each_owned_result(sink).unwrap();assert_ne!(JavaReferenceIdentity::java_reference_identity(&source.saved()),identity);
    }
}
