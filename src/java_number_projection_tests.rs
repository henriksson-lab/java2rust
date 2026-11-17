// Execute the exact runtime fragment in a probe-local module. Minimal outer
// erased headers stand in for the larger runtime; projection maps and all
// Number foundation code below are the production includes, not test copies.
#[allow(dead_code)]
mod probe {
    use std::{any::Any, cell::Cell, rc::Rc, sync::Arc};
    trait JavaErasedObjectBorrow {
        fn java_erased_object_borrow(&self) -> &dyn Any;
    }
    #[derive(Clone)]
    enum Payload {
        Local(Rc<dyn Any>),
        Sync(Arc<dyn Any + Send + Sync>),
    }
    #[derive(Clone)]
    struct JavaErasedValue {
        value: Payload,
        source_interfaces: JavaSourceInterfaceProjections,
    }
    #[derive(Clone)]
    struct JavaSyncErasedReference {
        value: Arc<dyn Any + Send + Sync>,
        source_interfaces: JavaSyncSourceInterfaceProjections,
    }
    impl JavaErasedValue {
        fn new<T: Any>(value: T) -> Self {
            Self {
                value: Payload::Local(Rc::new(value)),
                source_interfaces: Default::default(),
            }
        }
        fn as_any(&self) -> &dyn Any {
            match &self.value {
                Payload::Local(v) => v.as_ref(),
                Payload::Sync(v) => v.as_ref(),
            }
        }
        fn synchronized_reference(&self) -> Option<JavaSyncErasedReference> {
            let Payload::Sync(value) = &self.value else {
                return None;
            };
            Some(JavaSyncErasedReference {
                value: value.clone(),
                source_interfaces: self.source_interfaces.synchronized()?,
            })
        }
    }
    impl JavaSyncErasedReference {
        fn as_any(&self) -> &dyn Any {
            self.value.as_ref()
        }
        fn local_view(&self) -> JavaErasedValue {
            JavaErasedValue {
                value: Payload::Sync(self.value.clone()),
                source_interfaces: JavaSourceInterfaceProjections::from_synchronized(
                    self.source_interfaces.clone(),
                ),
            }
        }
    }
    impl JavaErasedObjectBorrow for JavaErasedValue {
        fn java_erased_object_borrow(&self) -> &dyn Any {
            self
        }
    }
    impl JavaErasedObjectBorrow for JavaSyncErasedReference {
        fn java_erased_object_borrow(&self) -> &dyn Any {
            self
        }
    }
    include!("java_source_interface_projection.rs");
    include!("java_number_projection.rs");

    trait ReadNumber {
        fn read(&self) -> i32;
        fn identity(&self) -> usize;
    }
    struct NumberView(Rc<dyn ReadNumber>);
    struct SourceNumber<U> {
        state: Cell<i32>,
        _payload: U,
    }
    impl<U> ReadNumber for SourceNumber<U> {
        fn read(&self) -> i32 {
            self.state.get()
        }
        fn identity(&self) -> usize {
            self as *const Self as usize
        }
    }
    fn source_factory<U: 'static>(
        header: &Rc<SourceNumber<U>>,
    ) -> JavaNumberProjection<NumberView> {
        JavaNumberProjection::Number(NumberView(header.clone()))
    }
    fn number<N>(result: JavaNumberProjection<N>) -> N {
        match result {
            JavaNumberProjection::Number(value) => value,
            _ => panic!("expected projected Number"),
        }
    }
    fn unknown<N>(result: JavaNumberProjection<N>, reason: JavaNumberProjectionUnknown) {
        assert!(matches!(result, JavaNumberProjection::Unknown(actual) if actual == reason));
    }

    #[test]
    fn generic_owning_header_needs_no_payload_clone_or_numeric_bound() {
        struct NotClone {
            drops: Rc<Cell<i32>>,
        }
        impl Drop for NotClone {
            fn drop(&mut self) {
                self.drops.set(self.drops.get() + 1);
            }
        }
        let drops = Rc::new(Cell::new(0));
        let header = Rc::new(SourceNumber {
            state: Cell::new(17),
            _payload: NotClone {
                drops: drops.clone(),
            },
        });
        let weak = Rc::downgrade(&header);
        java_register_number_header_descriptor::<Rc<SourceNumber<NotClone>>, NumberView>(
            "p.SourceNumber<U>/Rc/native",
            source_factory::<NotClone>,
        )
        .unwrap();
        assert_eq!(
            Rc::strong_count(&header),
            1,
            "registration retains no instances and invokes no factory"
        );
        // The generic consumer has only Any, exactly as an unbounded Java T.
        fn consume<T: Any>(value: &T) -> NumberView {
            number(java_number_header_projection(value))
        }
        let view = consume(&header);
        assert_eq!(view.0.identity(), Rc::as_ptr(&header) as usize);
        header.state.set(41);
        assert_eq!(view.0.read(), 41);
        drop(header);
        assert!(weak.upgrade().is_some());
        drop(view);
        assert!(weak.upgrade().is_none());
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn missing_wrong_header_wrong_view_and_null_stay_unproved() {
        struct Missing;
        unknown(
            java_number_header_projection::<NumberView>(&Missing),
            JavaNumberProjectionUnknown::Unregistered,
        );
        assert!(java_nullable_managed_number_projection::<NumberView>(None).is_none());
        let value = JavaLocalNumberProjection::<NumberView>::default();
        assert_eq!(value.project().type_test(), None);
        struct Known;
        fn factory(_: &Known) -> JavaNumberProjection<i32> {
            JavaNumberProjection::Number(7)
        }
        java_register_number_header_descriptor("Known/int", factory).unwrap();
        let recipe = java_number_header_registry()
            .lock()
            .unwrap()
            .get(&(
                std::any::TypeId::of::<Known>(),
                std::any::TypeId::of::<i32>(),
            ))
            .cloned()
            .unwrap();
        if let JavaNumberHeaderRegistration::Ready { project, .. } = recipe {
            unknown(project(&Missing), JavaNumberProjectionUnknown::WrongHeader);
        } else {
            panic!("expected registered descriptor");
        }
        unknown(
            java_number_header_projection::<i64>(&Known),
            JavaNumberProjectionUnknown::Unregistered,
        );
        unknown(
            java_number_header_projection::<i32>(&Missing),
            JavaNumberProjectionUnknown::Unregistered,
        );
    }

    #[test]
    fn certified_negative_is_explicit_and_conflicts_are_sticky() {
        struct NativeString;
        fn negative(_: &NativeString) -> JavaNumberProjection<i32> {
            JavaNumberProjection::CertifiedNonNumber
        }
        fn positive(_: &NativeString) -> JavaNumberProjection<i32> {
            JavaNumberProjection::Number(9)
        }
        java_register_number_header_descriptor("java.lang.String/native/exact", negative).unwrap();
        assert_eq!(
            java_number_header_projection::<i32>(&NativeString).type_test(),
            Some(false)
        );
        java_register_number_header_descriptor("java.lang.String/native/exact", negative).unwrap();
        assert!(java_register_number_header_descriptor("other.owner", positive).is_err());
        assert!(
            java_register_number_header_descriptor("java.lang.String/native/exact", negative)
                .is_err()
        );
        unknown(
            java_number_header_projection::<i32>(&NativeString),
            JavaNumberProjectionUnknown::ConflictingDescriptor,
        );
    }

    #[test]
    fn per_value_hierarchy_factory_preserves_dynamic_membership_and_state() {
        enum Header {
            Numeric(Rc<SourceNumber<()>>),
            Text,
        }
        fn factory(value: &Header) -> JavaNumberProjection<NumberView> {
            match value {
                Header::Numeric(header) => source_factory(header),
                Header::Text => JavaNumberProjection::CertifiedNonNumber,
            }
        }
        java_register_number_header_descriptor("Hierarchy/per-value-dispatch", factory).unwrap();
        let header = Rc::new(SourceNumber {
            state: Cell::new(12),
            _payload: (),
        });
        let view = number(java_number_header_projection::<NumberView>(
            &Header::Numeric(header.clone()),
        ));
        assert_eq!(view.0.identity(), Rc::as_ptr(&header) as usize);
        header.state.set(28);
        assert_eq!(view.0.read(), 28);
        assert_eq!(
            java_number_header_projection::<NumberView>(&Header::Text).type_test(),
            Some(false)
        );
    }

    #[test]
    fn canonical_erased_facets_override_registry_without_replacing_owner() {
        let header = Rc::new(SourceNumber {
            state: Cell::new(3),
            _payload: (),
        });
        let original = header.clone();
        let facet = JavaLocalNumberProjection::from_factory("source facet", move || {
            source_factory(&original)
        });
        let erased = JavaErasedValue::new(header.clone()).with_number_projection(facet.clone());
        let boxed: Box<dyn Any> = Box::new(erased.clone());
        let view = number(java_managed_number_projection::<NumberView>(&boxed));
        assert_eq!(view.0.identity(), Rc::as_ptr(&header) as usize);
        header.state.set(19);
        assert_eq!(view.0.read(), 19);
        assert!(
            erased.source_interfaces.synchronized().is_none(),
            "local witness cannot be silently upgraded"
        );
        let same = erased.clone().with_number_projection(facet);
        assert_eq!(
            java_managed_number_projection::<NumberView>(&same).type_test(),
            Some(true)
        );
        let conflict = same.with_number_projection(
            JavaLocalNumberProjection::<NumberView>::certified_non_number("wrong ancestry"),
        );
        unknown(
            java_managed_number_projection::<NumberView>(&conflict),
            JavaNumberProjectionUnknown::ConflictingFacet,
        );
        let conflict = conflict.with_number_projection(
            JavaLocalNumberProjection::<NumberView>::certified_non_number("wrong ancestry"),
        );
        unknown(
            java_managed_number_projection::<NumberView>(&conflict),
            JavaNumberProjectionUnknown::ConflictingFacet,
        );
        let unresolved =
            erased.with_number_projection(JavaLocalNumberProjection::<NumberView>::Unknown(
                JavaNumberProjectionUnknown::ConflictingFacet,
            ));
        unknown(
            java_managed_number_projection::<NumberView>(&unresolved),
            JavaNumberProjectionUnknown::ConflictingFacet,
        );
        let negative =
            JavaErasedValue::new("text").with_number_projection(JavaLocalNumberProjection::<
                NumberView,
            >::certified_non_number(
                "String/exact"
            ));
        assert_eq!(
            java_managed_number_projection::<NumberView>(&negative).type_test(),
            Some(false)
        );
    }

    #[test]
    fn projection_factories_can_reenter_registry_and_install_other_types() {
        struct Reentrant;
        struct Other;
        fn other(_: &Other) -> JavaNumberProjection<i32> {
            JavaNumberProjection::Number(4)
        }
        fn enter(_: &Reentrant) -> JavaNumberProjection<i32> {
            java_register_number_header_descriptor("Other/int", other).unwrap();
            let value = number(java_number_header_projection::<i32>(&Other));
            JavaNumberProjection::Number(value + 1)
        }
        java_register_number_header_descriptor("Reentrant/int", enter).unwrap();
        assert_eq!(number(java_number_header_projection::<i32>(&Reentrant)), 5);
    }

    #[test]
    fn sync_facets_transfer_captures_but_construct_local_views_on_query_thread() {
        use std::sync::atomic::{AtomicI32, Ordering};
        struct SyncReader(Arc<AtomicI32>);
        impl ReadNumber for SyncReader {
            fn read(&self) -> i32 {
                self.0.load(Ordering::SeqCst)
            }
            fn identity(&self) -> usize {
                Arc::as_ptr(&self.0) as usize
            }
        }
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<JavaSyncNumberProjection<NumberView>>();
        let original = Arc::new(AtomicI32::new(7));
        let captured = original.clone();
        let facet = JavaSyncNumberProjection::from_factory("sync original header", move || {
            JavaNumberProjection::Number(NumberView(Rc::new(SyncReader(captured.clone()))))
        });
        let erased = JavaSyncErasedReference {
            value: original.clone(),
            source_interfaces: Default::default(),
        }
        .with_number_projection(facet.clone());
        let local = erased.local_view();
        assert!(local.synchronized_reference().is_some());
        assert_eq!(
            number(java_managed_number_projection::<NumberView>(&local))
                .0
                .identity(),
            Arc::as_ptr(&original) as usize
        );
        original.store(23, Ordering::SeqCst);
        let observed = std::thread::spawn(move || {
            number(java_managed_number_projection::<NumberView>(&erased))
                .0
                .read()
        })
        .join()
        .unwrap();
        assert_eq!(observed, 23);
        let maps = JavaSyncSourceInterfaceProjections::default()
            .with_number_projection(facet.clone())
            .with_number_projection(facet);
        assert_eq!(
            maps.number_projection::<NumberView>().project().type_test(),
            Some(true)
        );
        let maps = maps.with_number_projection(
            JavaSyncNumberProjection::<NumberView>::certified_non_number("wrong sync owner"),
        );
        unknown(
            maps.number_projection::<NumberView>().project(),
            JavaNumberProjectionUnknown::ConflictingFacet,
        );
    }

    #[test]
    fn sync_registration_is_type_only_and_domain_conflict_fails_closed() {
        struct SyncHeader(Arc<i32>);
        fn project(header: &SyncHeader) -> JavaNumberProjection<i32> {
            JavaNumberProjection::Number(*header.0)
        }
        let value = SyncHeader(Arc::new(13));
        java_register_sync_number_header_descriptor("SyncHeader/int", project).unwrap();
        assert_eq!(Arc::strong_count(&value.0), 1);
        assert_eq!(number(java_number_header_projection::<i32>(&value)), 13);
        assert!(java_register_number_header_descriptor("SyncHeader/int", project).is_err());
        unknown(
            java_number_header_projection::<i32>(&value),
            JavaNumberProjectionUnknown::ConflictingDescriptor,
        );
    }
    #[test]
    fn explicit_unavailable_per_value_factory_does_not_fall_back_to_type_recipe() {
        struct Registered;
        fn factory(_: &Registered) -> JavaNumberProjection<i32> {
            JavaNumberProjection::Number(8)
        }
        java_register_number_header_descriptor("Registered/int/canonical-v1", factory).unwrap();
        let erased = JavaErasedValue::new(Registered).with_number_projection(
            JavaLocalNumberProjection::<i32>::from_factory("per-value unavailable", || {
                JavaNumberProjection::Unknown(JavaNumberProjectionUnknown::Unregistered)
            }),
        );
        unknown(
            java_managed_number_projection::<i32>(&erased),
            JavaNumberProjectionUnknown::Unregistered,
        );
        assert_eq!(
            number(java_number_header_projection::<i32>(erased.as_any())),
            8
        );
    }
}


#[test]
fn native_and_generated_source_number_views_borrow_original_headers_without_conversions() {
    let body = r#"
mod original_number_borrow_probe {
use super::*;
macro_rules! check_native {
    ($ty:ty, $value:expr) => {{
        let original=<$ty>::new($value);
        let identity=original.java_reference_identity();
        let view=JavaLocalNumber::from_source(original.clone());
        let nested=JavaLocalNumber::from_source(view.clone());
        let twice=JavaLocalNumber::from_source(nested);
        let owned=twice.number_original_reference();
        assert_eq!(owned.downcast_ref::<$ty>().unwrap().java_reference_identity(),identity);
        assert_eq!(twice.number_original_reference_borrow().downcast_ref::<$ty>().unwrap().java_reference_identity(),identity);
        let erased:Box<dyn std::any::Any>=Box::new(twice.clone());
        assert_eq!(erased.java_erased_object_downcast_ref::<$ty>().unwrap().java_reference_identity(),identity);
        let canonical=JavaErasedValue::from_native_reference(twice);
        assert_eq!(canonical.java_erased_object_downcast_ref::<$ty>().unwrap().java_reference_identity(),identity);
        assert!(std::ptr::eq(canonical.java_erased_object_downcast_ref::<JavaErasedValue>().unwrap(),&canonical),
            "whole-carrier requests retain the original capability map before peeling Number");
        if std::any::TypeId::of::<$ty>()==std::any::TypeId::of::<JavaBoxedLong>() {
            assert!(erased.java_erased_object_downcast_ref::<JavaBoxedDouble>().is_none());
        } else { assert!(erased.java_erased_object_downcast_ref::<JavaBoxedLong>().is_none()); }
        let synchronized=JavaSyncNumber::from_source(original.clone());
        let local=JavaLocalNumber::from_source(synchronized.clone());
        assert_eq!(local.number_original_reference_borrow().downcast_ref::<$ty>().unwrap().java_reference_identity(),identity);
        let header=JavaSyncErasedReference::from_native_reference(synchronized);
        assert_eq!(header.java_erased_object_downcast_ref::<$ty>().unwrap().java_reference_identity(),identity);
        assert_eq!(header.local_view().java_erased_object_downcast_ref::<$ty>().unwrap().java_reference_identity(),identity);
        let absent:Option<Box<dyn std::any::Any>>=None;
        let checked=absent.as_ref().map(|v|v.java_erased_object_downcast_ref::<$ty>());
        assert!(checked.is_none(),"a null carrier never asks for an original header");
    }};
}
pub fn run() {
    check_native!(JavaBoxedByte,7);
    check_native!(JavaBoxedShort,1000);
    check_native!(JavaBoxedInteger,1000);
    check_native!(JavaBoxedLong,1000);
    check_native!(JavaBoxedFloat,2.5);
    check_native!(JavaBoxedDouble,2.5);
    let generic=JavaBoxedNumber::new(JavaNumericPayload::Long(1000));
    let identity=generic.java_reference_identity();
    let view=JavaLocalNumber::from_source(generic);
    assert_eq!(view.number_original_reference_borrow().downcast_ref::<JavaBoxedNumber>().unwrap().java_reference_identity(),identity);
    // The actual generated SOURCE provider owns mutable state and genuine
    // conversion overrides. Header casts must not call any of those methods.
    type SourceHeader=std::rc::Rc<std::cell::RefCell<SourceNumberProviderProbe_Mutable>>;
    let owner=SourceNumberProviderProbe::make(7);
    assert_eq!(SourceNumberProviderProbe::reads(owner.clone()),0);
    let view=JavaLocalNumber::from_source(owner.clone());
    let nested=JavaLocalNumber::from_source(view.clone());
    let original=nested.number_original_reference_borrow().downcast_ref::<SourceHeader>().unwrap();
    assert!(std::rc::Rc::ptr_eq(original,&owner));
    let erased:Box<dyn std::any::Any>=Box::new(nested.clone());
    let recovered=erased.java_erased_object_downcast_ref::<SourceHeader>().unwrap();
    assert!(std::rc::Rc::ptr_eq(recovered,&owner));
    assert!(erased.java_erased_object_downcast_ref::<JavaBoxedLong>().is_none());
    let canonical=JavaErasedValue::from_native_reference(nested);
    assert!(std::rc::Rc::ptr_eq(canonical.java_erased_object_downcast_ref::<SourceHeader>().unwrap(),&owner));
    assert_eq!(SourceNumberProviderProbe::reads(owner.clone()),0,"casts must invoke no Java conversion");
    SourceNumberProviderProbe::assign(recovered.clone(),19);
    assert_eq!(view.int_value_result().unwrap(),19);
    assert_eq!(SourceNumberProviderProbe::reads(owner.clone()),1,"only explicit intValue observes the mutation");
}
}
fn main(){original_number_borrow_probe::run();}
"#;
    let java = concat!(include_str!("../tests/corpus/commons-sweep/SourceNumberProviderProbe.java"),
        "\nclass NumberBorrowRuntimeAnchor { static Object keep(SourceNumberProviderProbe.Mutable original) { Number view=original; return view; } }\n");
    let translation = crate::translate_source(java);
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    assert!(translation.rust.contains("fn number_original_reference_borrow(&self) -> &dyn std::any::Any"),
        "actual SOURCE owning-header provider must publish the borrowed original: {}", translation.rust);
    let source = format!("{}\n{body}", translation.rust);
    let stem = format!("number_original_borrow_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let directory = std::env::temp_dir().join(stem);
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("probe.rs");let binary=directory.join("probe");std::fs::write(&path,source).unwrap();
    let mut libraries=Vec::new();
    for bundle in translation.runtime_bundles() {
        let export=directory.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();
        let name=bundle.cargo_package_name().replace('-',"_");let library=directory.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name)
            .args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");
    command.args(["--edition=2024","--crate-name","number_original_borrow_probe"]).args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries{command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());
    let run=std::process::Command::new(&binary).output().unwrap();assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),directory.display());
    std::fs::remove_dir_all(directory).unwrap();
}
