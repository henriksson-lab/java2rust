mod typed_array_clone_probe {
    use super::*;
    use std::{cell::{Cell,RefCell},rc::Rc,sync::{Arc,Mutex,atomic::{AtomicI32,Ordering}}};
    struct Header(Rc<Cell<i32>>); // Deliberately NOT Clone.
    fn copy_local(value:&Option<Header>)->Option<Header>{value.as_ref().map(|h|Header(h.0.clone()))}
    fn encode_local(value:Option<Header>)->Option<Box<dyn std::any::Any>>{value.map(|h|Box::new(h) as Box<dyn std::any::Any>)}
    fn decode_local(value:Option<Box<dyn std::any::Any>>)->Result<Option<Header>,JavaException>{value.map(|h|h.downcast::<Header>().map(|h|*h).map_err(|_|JavaException::new("ClassCastException","Header"))).transpose()}
    struct SyncHeader(Arc<AtomicI32>); // Also NOT Clone.
    fn copy_sync(value:&Option<SyncHeader>)->Option<SyncHeader>{value.as_ref().map(|h|SyncHeader(h.0.clone()))}
    fn encode_sync(value:Option<SyncHeader>)->Option<Box<dyn std::any::Any>>{value.map(|h|Box::new(h) as Box<dyn std::any::Any>)}
    fn decode_sync(value:Option<Box<dyn std::any::Any>>)->Result<Option<SyncHeader>,JavaException>{value.map(|h|h.downcast::<SyncHeader>().map(|h|*h).map_err(|_|JavaException::new("ClassCastException","SyncHeader"))).transpose()}
    type SyncOwner=Arc<Mutex<Vec<Option<SyncHeader>>>>;
    fn sync_original(owner:SyncOwner)->JavaSyncErasedReference{
        let retained=owner.clone();
        JavaSyncErasedReference::from_native_reference(owner).with_reference_array_projection(
            JavaSyncErasedProjection::from_factory(move||{
                JavaReferenceArrayView::from_sync_array(retained.clone(),copy_sync,encode_sync,decode_sync,sync_original)?
                    .ok_or_else(||JavaException::new("IllegalStateException","test class was not registered"))
            }))
    }
    #[test]
    fn local_typed_fresh_clone_preserves_header_null_class_and_original_without_payload_clone(){
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().expect("explicit JDK19 classpath origin profile");
        let item=Rc::new(Cell::new(7));
        let root=java_register_local_array_class(Rc::new(RefCell::new(vec![Some(Header(item.clone())),None])),"[Ljava.lang.Object;");
        let weak=Rc::downgrade(&root);
        let encode_root=weak.clone();let decode_root=weak.clone();
        let view=JavaReferenceArrayView::from_local_array(root.clone(),copy_local,
            move|value|{if let Some(root)=encode_root.upgrade(){assert!(root.try_borrow_mut().is_ok(),"encode outside original backing loan");}encode_local(value)},
            move|value|{if let Some(root)=decode_root.upgrade(){assert!(root.try_borrow_mut().is_ok(),"decode outside original backing loan");}decode_local(value)}).unwrap().unwrap();
        let alias=view.clone();assert_eq!(alias.java_reference_identity(),view.java_reference_identity());
        let copied=view.shallow_clone();assert_ne!(copied.java_reference_identity(),view.java_reference_identity());
        assert_eq!(copied.runtime_class(),"[Ljava.lang.Object;");assert!(copied.get_result(1).unwrap().is_none());
        let erased=JavaReferenceArrayAccess::erase_original(copied.clone());
        let recovered=java_erased_array_cast_clone_result::<Rc<RefCell<Vec<Option<Header>>>>>(Some(erased.as_ref()),"[Ljava.lang.Object;").unwrap().unwrap();
        assert!(!Rc::ptr_eq(&root,&recovered));
        assert!(Rc::ptr_eq(&item,&recovered.borrow()[0].as_ref().unwrap().0));
        item.set(13);assert_eq!(copied.get_result(0).unwrap().unwrap().downcast_ref::<Header>().unwrap().0.get(),13);
        copied.set_result(0,None).unwrap();assert!(root.borrow()[0].is_some());assert!(recovered.borrow()[0].is_none());
        assert!(java_erased_array_cast_clone_result::<Rc<RefCell<Vec<Option<JavaString>>>>>(Some(erased.as_ref()),"[Ljava.lang.String;").is_err());
        drop(root);drop(view);drop(alias);assert!(weak.upgrade().is_none(),"fresh clone must not retain old array owner through its factories");
        assert!(copied.get_result(1).unwrap().is_none());
    }
    #[test]
    fn synchronized_clone_factory_owns_new_typed_arc_and_keeps_no_old_owner(){
        let item=Arc::new(AtomicI32::new(5));
        let root=java_register_sync_array_class(Arc::new(Mutex::new(vec![Some(SyncHeader(item.clone())),None])),"[Ljava.lang.Object;");
        let weak=Arc::downgrade(&root);let original=sync_original(root.clone());
        let view=JavaSyncReferenceArrayView::from_original(original.clone()).unwrap();
        let alias=view.clone();assert_eq!(alias.java_reference_identity(),view.java_reference_identity());
        let copied=view.shallow_clone_result().unwrap();assert_ne!(copied.java_reference_identity(),view.java_reference_identity());
        assert_eq!(copied.runtime_class(),"[Ljava.lang.Object;");assert!(copied.get_result(1).unwrap().is_none());
        let erased=JavaReferenceArrayAccess::erase_original(copied.clone());
        let recovered=java_erased_array_cast_clone_result::<SyncOwner>(Some(erased.as_ref()),"[Ljava.lang.Object;").unwrap().unwrap();
        assert!(!Arc::ptr_eq(&root,&recovered));assert!(Arc::ptr_eq(&item,&recovered.lock().unwrap()[0].as_ref().unwrap().0));
        item.store(17,Ordering::SeqCst);assert_eq!(copied.get_result(0).unwrap().unwrap().downcast_ref::<SyncHeader>().unwrap().0.load(Ordering::SeqCst),17);
        copied.set_result(0,None).unwrap();assert!(root.lock().unwrap()[0].is_some());assert!(recovered.lock().unwrap()[0].is_none());
        drop(root);drop(view);drop(alias);drop(original);assert!(weak.upgrade().is_none(),"Sync cloned original factory must capture new Arc only");
        assert!(copied.get_result(1).unwrap().is_none());
        let remote=copied.clone();
        assert!(std::thread::spawn(move||{
            assert_eq!(remote.runtime_class(),"[Ljava.lang.Object;");
            remote.get_result(1).unwrap().is_none()
        }).join().unwrap(),"real Sync original reconstructs local codecs on another thread");
        fn require_send_sync<T:Send+Sync>(){}require_send_sync::<JavaSyncReferenceArrayView>();
    }
    #[test]
    fn shared_local_clone_retains_arc_domain_without_claiming_sync_elements(){
        let item=Rc::new(Cell::new(3));
        let root=java_register_local_arc_array_class(Arc::new(Mutex::new(vec![Some(Header(item.clone()))])),"[Ljava.lang.Object;");
        let weak=Arc::downgrade(&root);let old_identity=Arc::as_ptr(&root) as usize;
        assert_eq!(java_array_runtime_class(old_identity),Some("[Ljava.lang.Object;"));
        assert!(std::thread::spawn(move||java_array_runtime_class(old_identity)).join().unwrap().is_none(),"nonSend payload class metadata is thread-local only");
        let view=JavaReferenceArrayView::from_shared_array(root.clone(),copy_local,encode_local,decode_local).unwrap().unwrap();
        assert!(view.synchronized_original().is_none());
        let copied=view.shallow_clone();assert!(copied.synchronized_original().is_none());
        let erased=JavaReferenceArrayAccess::erase_original(copied.clone());
        let recovered=java_erased_array_cast_clone_result::<Arc<Mutex<Vec<Option<Header>>>>>(Some(erased.as_ref()),"[Ljava.lang.Object;").unwrap().unwrap();
        assert!(!Arc::ptr_eq(&root,&recovered));assert!(Rc::ptr_eq(&item,&recovered.lock().unwrap()[0].as_ref().unwrap().0));
        drop(root);drop(view);assert!(weak.upgrade().is_none());
        assert_eq!(java_array_runtime_class(old_identity),None,"dead local Arc class evidence must be removed");
        assert_eq!(copied.runtime_class(),"[Ljava.lang.Object;");
    }
}
