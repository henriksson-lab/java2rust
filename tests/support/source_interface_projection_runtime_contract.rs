use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

// A deliberately non-Clone payload. Only its canonical Rc/Arc header is copied.
struct Payload {
    value: Cell<i32>,
    drops: Rc<Cell<usize>>,
}
impl Drop for Payload {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}
trait Provider: JavaReferenceIdentity {
    fn get(&self) -> i32;
    fn put(&self, value: i32);
}
struct LocalView(Rc<Payload>);
impl JavaReferenceIdentity for LocalView {
    fn java_reference_identity(&self) -> *const () {
        Rc::as_ptr(&self.0) as *const ()
    }
}
impl Provider for LocalView {
    fn get(&self) -> i32 {
        self.0.value.get()
    }
    fn put(&self, value: i32) {
        self.0.value.set(value);
    }
}
fn local_header(root: &Rc<Payload>) -> JavaErasedValue {
    let witness = root.clone();
    JavaErasedValue::from_native_reference(root.clone())
        .with_source_interface_projection::<Box<dyn Provider>, _>(move || {
            Box::new(LocalView(witness.clone()))
        })
}
fn root() -> (Rc<Payload>, Rc<Cell<usize>>) {
    let drops = Rc::new(Cell::new(0));
    (
        Rc::new(Payload {
            value: Cell::new(3),
            drops: drops.clone(),
        }),
        drops,
    )
}

fn a_original_java_source_body_still_runs_unchanged() {
    trait MainResult {
        fn require(self);
    }
    impl MainResult for () {
        fn require(self) {}
    }
    impl<E: std::fmt::Debug> MainResult for Result<(), E> {
        fn require(self) {
            self.unwrap();
        }
    }
    SourceWrapperAliasProbe::main(&[]).require();
}

fn b_non_clone_interface_view_preserves_original_payload_and_alias() {
    let (root, _) = root();
    let header = local_header(&root);
    assert!(header.as_any().is::<Rc<Payload>>());
    assert_eq!(
        header.java_reference_identity(),
        Rc::as_ptr(&root) as *const ()
    );
    let view = java_source_interface_projection::<Box<dyn Provider>, _>(&header).unwrap();
    assert_eq!(
        view.java_reference_identity(),
        header.java_reference_identity()
    );
    view.put(17);
    assert_eq!(root.value.get(), 17);
    assert_eq!(
        header
            .source_interface_projection::<Box<dyn Provider>>()
            .unwrap()
            .get(),
        17
    );
}

fn c_presence_is_lazy_and_absence_is_unknown() {
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    let header = JavaErasedValue::new(7_u8).with_source_interface_projection::<u32, _>(move || {
        observed.set(observed.get() + 1);
        19
    });
    assert_eq!(
        java_source_interface_projection_type_test::<u32, _>(&header),
        Some(true)
    );
    assert_eq!(
        java_source_interface_projection_type_test::<i64, _>(&header),
        None
    );
    assert_eq!(calls.get(), 0);
    assert_eq!(java_source_interface_projection::<i64, _>(&header), None);
    assert_eq!(
        java_source_interface_projection::<u32, _>(&header),
        Some(19)
    );
    assert_eq!(calls.get(), 1);
}

fn d_cow_snapshot_and_first_positive_are_immutable() {
    let original = JavaErasedValue::new(0_u8).with_source_interface_projection::<u32, _>(|| 1);
    let changed = original
        .clone()
        .with_source_interface_projection::<i64, _>(|| 2);
    assert!(!original.has_source_interface_projection::<i64>());
    assert_eq!(changed.source_interface_projection::<i64>(), Some(2));
    let unchanged = changed.with_source_interface_projection::<u32, _>(|| {
        panic!("existing positive cannot be replaced")
    });
    assert_eq!(unchanged.source_interface_projection::<u32>(), Some(1));
    assert_eq!(
        unchanged.java_reference_identity(),
        original.java_reference_identity()
    );
}

fn e_box_rc_arc_transports_keep_complete_header() {
    let (root, _) = root();
    let header = local_header(&root);
    let boxed: Box<dyn std::any::Any> =
        Box::new(Box::new(header.clone()) as Box<dyn std::any::Any>);
    let rc: Rc<Box<dyn std::any::Any>> = Rc::new(Box::new(header.clone()));
    let arc: Arc<Box<dyn std::any::Any>> = Arc::new(Box::new(header.clone()));
    for copied in [
        JavaErasedValue::from_boxed_object(boxed),
        JavaErasedValue::new(rc.clone()),
        JavaErasedValue::from_native_reference(arc.clone()),
        JavaErasedValue::new(header.clone()),
    ] {
        assert!(copied.as_any().is::<Rc<Payload>>());
        assert_eq!(
            copied.java_reference_identity(),
            header.java_reference_identity()
        );
        assert_eq!(
            java_source_interface_projection::<Box<dyn Provider>, _>(&copied)
                .unwrap()
                .java_reference_identity(),
            header.java_reference_identity()
        );
    }
    assert_eq!(
        java_source_interface_projection::<Box<dyn Provider>, _>(&rc)
            .unwrap()
            .get(),
        3
    );
    assert_eq!(
        java_source_interface_projection_type_test::<Box<dyn Provider>, _>(&arc),
        Some(true)
    );
}

struct SyncPayload {
    value: i32,
}
// Rc marker deliberately makes the output local; the captured original owner
// remains Arc<Mutex<non-Clone payload>>, so the factory itself is transferable.
struct SyncLocalView {
    root: Arc<Mutex<SyncPayload>>,
    _local: Rc<()>,
}
impl JavaReferenceIdentity for SyncLocalView {
    fn java_reference_identity(&self) -> *const () {
        Arc::as_ptr(&self.root) as *const ()
    }
}
impl Provider for SyncLocalView {
    fn get(&self) -> i32 {
        self.root.lock().unwrap().value
    }
    fn put(&self, value: i32) {
        self.root.lock().unwrap().value = value;
    }
}
fn sync_header(root: &Arc<Mutex<SyncPayload>>) -> JavaSyncErasedReference {
    let witness = root.clone();
    JavaSyncErasedReference::from_native_reference(root.clone())
        .with_source_interface_projection::<Box<dyn Provider>, _>(move || {
            Box::new(SyncLocalView {
                root: witness.clone(),
                _local: Rc::new(()),
            })
        })
}

fn f_sync_factory_can_return_non_send_ephemeral_view() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<JavaSyncErasedReference>();
    let root = Arc::new(Mutex::new(SyncPayload { value: 5 }));
    let header = sync_header(&root);
    let identity = header.java_reference_identity() as usize;
    let thread_header = header.clone();
    let observed = std::thread::spawn(move || {
        let local = thread_header
            .source_interface_projection::<Box<dyn Provider>>()
            .unwrap();
        local.put(23);
        local.java_reference_identity() as usize
    })
    .join()
    .unwrap();
    assert_eq!(observed, identity);
    assert_eq!(root.lock().unwrap().value, 23);
}

fn g_sync_local_roundtrip_and_no_local_upgrade() {
    let root = Arc::new(Mutex::new(SyncPayload { value: 5 }));
    let sync = sync_header(&root);
    let local = sync.local_view();
    let restored = local.synchronized_reference().unwrap();
    assert_eq!(
        restored.java_reference_identity(),
        sync.java_reference_identity()
    );
    assert_eq!(
        restored
            .source_interface_projection::<Box<dyn Provider>>()
            .unwrap()
            .get(),
        5
    );
    let already_proven = local
        .clone()
        .with_source_interface_projection::<Box<dyn Provider>, _>(|| {
            panic!("do not replace sync positive with local witness")
        });
    assert!(already_proven.synchronized_reference().is_some());
    let local_state = Rc::new(Cell::new(9));
    let changed =
        local.with_source_interface_projection::<Rc<Cell<i32>>, _>(move || local_state.clone());
    assert!(changed.synchronized_reference().is_none());
    assert!(
        JavaErasedValue::new(0_u8)
            .synchronized_reference()
            .is_none()
    );
}

fn h_no_cycle_non_clone_payload_drop_after_repeated_attachment() {
    let (root, drops) = root();
    let weak = Rc::downgrade(&root);
    let header = local_header(&root);
    let captured_old_header = header.clone();
    let duplicate = header
        .clone()
        .with_source_interface_projection::<Box<dyn Provider>, _>(move || {
            let _ = &captured_old_header;
            panic!("first positive wins; duplicate factory must be dropped without invocation")
        });
    drop(root);
    drop(header);
    assert!(weak.upgrade().is_some());
    drop(duplicate);
    assert!(weak.upgrade().is_none());
    assert_eq!(drops.get(), 1);
}

fn i_registry_reentry_has_no_borrow_or_lock_guard() {
    let original = JavaErasedValue::new(0_u8).with_source_interface_projection::<u32, _>(|| 17);
    let other = original.clone();
    let header = original.with_source_interface_projection::<i64, _>(move || {
        java_source_interface_projection::<u32, _>(&other).unwrap() as i64
    });
    assert_eq!(header.source_interface_projection::<i64>(), Some(17));
}

fn j_actual_source_class_and_object_string_unchanged() {
    let owner = SourceWrapperAliasProbe_Resource::new();
    let original = JavaErasedValue::from_native_reference(owner.clone());
    let class =
        java_erased_any_class_known(&original).expect("actual original source class metadata");
    let text = java_erased_any_object_string_result(&original).unwrap();
    let captured = owner.clone();
    let changed = original
        .clone()
        .with_source_interface_projection::<Arc<Mutex<SourceWrapperAliasProbe_Resource>>, _>(
            move || captured.clone(),
        );
    assert_eq!(java_erased_any_class_known(&changed).unwrap(), class);
    assert_eq!(
        java_erased_any_object_string_result(&changed).unwrap(),
        text
    );
    assert_eq!(
        changed.java_reference_identity(),
        original.java_reference_identity()
    );
    assert!(Arc::ptr_eq(
        &changed
            .source_interface_projection::<Arc<Mutex<SourceWrapperAliasProbe_Resource>>>()
            .unwrap(),
        &owner
    ));
}

fn k_nonarray_projection_and_source_witness_survive_transport() {
    let (root, _) = root();
    let original =
        local_header(&root).with_reference_array_projection(JavaReferenceArrayProjection::Absent);
    let wrapped: Rc<Box<dyn std::any::Any>> = Rc::new(Box::new(original.clone()));
    let copied = JavaErasedValue::new(wrapped);
    assert_eq!(copied.reference_array_projection().type_test(), Some(false));
    assert_eq!(
        copied
            .source_interface_projection::<Box<dyn Provider>>()
            .unwrap()
            .java_reference_identity(),
        original.java_reference_identity()
    );
}

fn l_actual_sequence_projection_survives_transport() {
    let owner = StringBuilder::new();
    owner.append(Some(JavaString::intern_literal("abc")));
    let original = JavaErasedValue::from_boxed_object(java_erase_local_native_sequence(owner));
    assert_eq!(original.sequence_projection().type_test(), Some(true));
    let wrapped: Box<dyn std::any::Any> = Box::new(original.clone());
    let copied = JavaErasedValue::from_boxed_object(wrapped);
    assert_eq!(copied.sequence_projection().type_test(), Some(true));
    assert!(
        copied
            .sequence_projection()
            .try_cast()
            .unwrap()
            .unwrap()
            .is::<JavaLocalCharSequence>()
    );
    assert_eq!(
        copied.java_reference_identity(),
        original.java_reference_identity()
    );
}

fn m_iterable_capability_and_source_projection_share_original_owner() {
    let (root, _) = root();
    let identity = Rc::as_ptr(&root) as *const ();
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    let iterable = JavaErasedIterableView::from_factory(identity, move || {
        observed.set(observed.get() + 1);
        Ok(JavaErasedIterator::from_operations(
            || Ok(false),
            || Ok(None),
            || Ok(()),
        ))
    });
    let header = local_header(&root)
        .with_iterable_projection(JavaErasedIterableProjection::Present(iterable));
    let copied = JavaErasedValue::new(header.clone());
    assert_eq!(copied.iterable_projection().type_test(), Some(true));
    assert_eq!(calls.get(), 0);
    copied
        .iterable_projection()
        .try_cast()
        .unwrap()
        .unwrap()
        .iterator_result()
        .unwrap();
    assert_eq!(calls.get(), 1);
    assert_eq!(
        copied
            .source_interface_projection::<Box<dyn Provider>>()
            .unwrap()
            .java_reference_identity(),
        identity
    );
}

fn n_explicit_sync_factory_never_upgrades_local_storage() {
    let root = Arc::new(Mutex::new(SyncPayload { value: 31 }));
    let witness = root.clone();
    let local =
        JavaErasedValue::from_synchronized_storage(JavaSyncErasedStorage::new(root.clone()))
            .with_synchronized_source_interface_projection::<Box<dyn Provider>, _>(move || {
                Box::new(SyncLocalView {
                    root: witness.clone(),
                    _local: Rc::new(()),
                })
            });
    assert_eq!(
        local
            .synchronized_reference()
            .unwrap()
            .source_interface_projection::<Box<dyn Provider>>()
            .unwrap()
            .get(),
        31
    );
    let witness = root.clone();
    let unproven_storage = JavaErasedValue::new(root)
        .with_synchronized_source_interface_projection::<Box<dyn Provider>, _>(move || {
            Box::new(SyncLocalView {
                root: witness.clone(),
                _local: Rc::new(()),
            })
        });
    assert!(unproven_storage.synchronized_reference().is_none());
}

fn o_sync_box_transports_retain_factory_without_payload_clone() {
    let root = Arc::new(Mutex::new(SyncPayload { value: 41 }));
    let weak = Arc::downgrade(&root);
    let header = sync_header(&root);
    let boxed: Box<dyn std::any::Any + Send + Sync> = Box::new(header.clone());
    let wrapped: Arc<Box<dyn std::any::Any + Send + Sync>> = Arc::new(boxed);
    assert_eq!(
        java_source_interface_projection_type_test::<Box<dyn Provider>, _>(&wrapped),
        Some(true)
    );
    let original_owner = java_erased_object_downcast_ref::<Arc<Mutex<SyncPayload>>, _>(&wrapped)
        .expect("ordinary loan follows synchronized Rust boxes");
    assert!(Arc::ptr_eq(original_owner, &root));
    let complete = java_erased_object_downcast_ref::<JavaSyncErasedReference, _>(&wrapped)
        .expect("header loan keeps positive capabilities");
    assert_eq!(
        complete.java_reference_identity(),
        header.java_reference_identity()
    );
    assert!(complete.has_source_interface_projection::<Box<dyn Provider>>());
    let restored = JavaSyncErasedReference::new(wrapped.clone());
    assert!(restored.as_any().is::<Arc<Mutex<SyncPayload>>>());
    assert_eq!(
        restored
            .source_interface_projection::<Box<dyn Provider>>()
            .unwrap()
            .get(),
        41
    );
    let again = JavaSyncErasedReference::from_storage(JavaSyncErasedStorage::new(restored.clone()));
    assert_eq!(
        again.java_reference_identity(),
        header.java_reference_identity()
    );
    drop(root);
    drop(header);
    drop(wrapped);
    drop(restored);
    drop(again);
    assert!(weak.upgrade().is_none());
}

fn p_sync_native_transport_preserves_actual_source_identity_and_class() {
    let owner = SourceWrapperAliasProbe_Resource::new();
    let captured = owner.clone();
    let header = JavaSyncErasedReference::from_native_reference(owner.clone())
        .with_source_interface_projection::<Arc<Mutex<SourceWrapperAliasProbe_Resource>>, _>(
            move || captured.clone(),
        );
    let class = java_erased_any_class_known(&header).unwrap();
    let wrapped: Arc<Box<dyn std::any::Any + Send + Sync>> = Arc::new(Box::new(header.clone()));
    let restored = JavaSyncErasedReference::from_native_reference(wrapped);
    assert_eq!(
        restored.java_reference_identity(),
        header.java_reference_identity()
    );
    assert_eq!(java_erased_any_class_known(&restored).unwrap(), class);
    assert!(Arc::ptr_eq(
        &restored
            .source_interface_projection::<Arc<Mutex<SourceWrapperAliasProbe_Resource>>>()
            .unwrap(),
        &owner
    ));
}

pub fn run_all() {
    a_original_java_source_body_still_runs_unchanged();
    b_non_clone_interface_view_preserves_original_payload_and_alias();
    c_presence_is_lazy_and_absence_is_unknown();
    d_cow_snapshot_and_first_positive_are_immutable();
    e_box_rc_arc_transports_keep_complete_header();
    f_sync_factory_can_return_non_send_ephemeral_view();
    g_sync_local_roundtrip_and_no_local_upgrade();
    h_no_cycle_non_clone_payload_drop_after_repeated_attachment();
    i_registry_reentry_has_no_borrow_or_lock_guard();
    j_actual_source_class_and_object_string_unchanged();
    k_nonarray_projection_and_source_witness_survive_transport();
    l_actual_sequence_projection_survives_transport();
    m_iterable_capability_and_source_projection_share_original_owner();
    n_explicit_sync_factory_never_upgrades_local_storage();
    o_sync_box_transports_retain_factory_without_payload_clone();
    p_sync_native_transport_preserves_actual_source_identity_and_class();
}
