//! Opt-in unit-only observations. This module grants no lowering authority.
use super::*;
use std::cell::RefCell;

#[derive(Default)]
struct Capture {
    field: String,
    first_dispatch: HashSet<String>,
    events: Vec<String>,
}
thread_local! {
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}
struct Enabled;
impl Enabled {
    fn new(field: &str) -> Self {
        CAPTURE.with(|slot| {
            assert!(slot.borrow().is_none(), "nested diagnostic capture");
            *slot.borrow_mut() = Some(Capture {
                field: field.into(),
                ..Capture::default()
            });
        });
        Self
    }
    fn events(&self) -> Vec<String> {
        CAPTURE.with(|slot| slot.borrow().as_ref().unwrap().events.clone())
    }
}
impl Drop for Enabled {
    fn drop(&mut self) {
        CAPTURE.with(|slot| *slot.borrow_mut() = None);
    }
}

pub(super) fn record_initial(
    owner: &str,
    field: &str,
    ty: &JavaType,
    constraints: &[SignatureConstraint],
) {
    CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(capture) = slot.as_mut().filter(|capture| capture.field == field) else {
            return;
        };
        let message = format!(
            "RNG_FIELD_INITIAL owner={owner} field={field} java={ty:?} constraints={constraints:?}"
        );
        eprintln!("{message}");
        capture.events.push(message);
    });
}

pub(super) fn record_insertion(
    owner: &str,
    field: &str,
    requirement: &SignatureConstraint,
    prior: &[SignatureConstraint],
) {
    if !matches!(requirement, SignatureConstraint::RequiredDispatch(_)) {
        return;
    }
    CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(capture) = slot.as_mut().filter(|capture| capture.field == field) else { return; };
        let first = capture.first_dispatch.insert(owner.to_string());
        let stack = if first {
            std::backtrace::Backtrace::force_capture().to_string()
        } else { String::new() };
        let message = format!("RNG_FIELD_INSERT first={first} owner={owner} field={field} requirement={requirement:?} prior={prior:?}\n{stack}");
        eprintln!("{message}");
        capture.events.push(message);
    });
}

#[test]
fn prepared_concrete_child_interface_return_reports_first_dispatch_and_final_storage() {
    const SOURCE: &str = r#"
interface I { long next(); }
class P implements I {
    P child;
    long value;
    P(long value) { this.value = value; }
    public long next() { return value++; }
    I make() { child = new P(1); return child; }
    static void run() {
        P p = new P(0);
        I alias = p.make();
        if (p.child.value != 1 || alias.next() != 1 || p.child.value != 2) throw new AssertionError();
    }
}
"#;
    let enabled = Enabled::new("child");
    let (program, _, facts, reps, signatures, _) =
        crate::lower::publication_test_context(vec![("P.java", SOURCE)], "P", "run");
    let owner = program
        .types
        .iter()
        .find(|ty| ty.name == "P")
        .expect("current P declaration");
    let field = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "child" => Some(field),
            _ => None,
        })
        .expect("current concrete child field");
    let shape = signatures
        .field_shape_for_declared_field(owner, field)
        .expect("solved physical child slot");
    eprintln!("RNG_FIELD_FINAL owner={} field={} declared={:?} representation={:?} slot={shape:?} rust={:?}",
        owner.name, field.name, field.ty, reps.representation_for(&field.ty),
        crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, facts, reps));
    assert!(enabled.events().iter().any(|event| event.starts_with("RNG_FIELD_INITIAL")),
        "diagnostic must observe initial field constraints, regardless of whether minimal case reproduces");
    assert_eq!(shape.nominal_java_type(), &field.ty);
    assert!(
        matches!(shape.dispatch, DispatchShape::Concrete),
        "{shape:?}"
    );
    assert!(matches!(shape.view, ViewShape::Native), "{shape:?}");
    assert!(
        shape.optional_element_type().is_some(),
        "child remains initially null: {shape:?}"
    );
    let rust = crate::emit::emit_type(
        &crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, facts, reps),
    );
    assert!(
        rust.contains("Option<") && rust.contains("Rc<") && rust.contains("RefCell<P>"),
        "{rust}"
    );
    assert!(
        !rust.contains("dyn I"),
        "concrete declaration is not an interface owner: {rust}"
    );
}

#[test]
fn concrete_source_dispatch_normalization_preserves_domains_and_refuses_nonparsed_or_binder() {
    let (program, _, facts, reps, _, _) = crate::lower::publication_test_context(
        vec![("P.java", "interface I { long next(); } class P implements I { public long next(){ return 1; } static void run(){} } class Box<T>{ T item; }")],
        "P", "run");
    let _ = program;
    let interface = DispatchShape::BoxedDynTrait {
        trait_name: "I".into(),
    };
    let placement = crate::storage_strategy::StoragePlacement::new(true, true, false);
    let demands = vec![
        SignatureConstraint::RequiredDispatch(interface.clone()),
        SignatureConstraint::RequiredView(ViewShape::DynTraitView),
        SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull),
        SignatureConstraint::RequiredNativeAllocation(placement),
    ];
    for role in [
        SignatureSlotRole::Storage,
        SignatureSlotRole::Return,
        SignatureSlotRole::Param { is_varargs: false },
    ] {
        for spelling in ["P", "Box<String>"] {
            let mut actual = demands.clone();
            normalize_source_hierarchy_dispatch_constraints(
                &crate::parser::parse_type(spelling),
                role,
                reps,
                facts,
                &mut actual,
                &[],
            );
            assert!(
                actual.contains(&SignatureConstraint::RequiredDispatch(
                    DispatchShape::Concrete
                )),
                "{spelling}:{actual:?}"
            );
            assert!(!actual.contains(&SignatureConstraint::RequiredDispatch(interface.clone())));
            assert!(actual.contains(&SignatureConstraint::RequiredView(ViewShape::Native)));
            assert!(actual.contains(&SignatureConstraint::RequiredNativeAllocation(placement)));
            assert!(
                actual.contains(&SignatureConstraint::RequiredStorageNullability(
                    NullabilityState::MaybeNull
                ))
            );
        }
    }
    // The same spelling as a current SOURCE declaration can be a lexical
    // callable binder. It does not inherit that declaration's physical ABI.
    let mut binder = demands.clone();
    normalize_source_hierarchy_dispatch_constraints(
        &crate::parser::parse_type("P"),
        SignatureSlotRole::Storage,
        reps,
        facts,
        &mut binder,
        &["P".into()],
    );
    assert_eq!(binder, demands);
    let mut missing = demands.clone();
    normalize_source_hierarchy_dispatch_constraints(
        &crate::parser::parse_type("foreign.P"),
        SignatureSlotRole::Storage,
        &RepresentationPlan::default(),
        facts,
        &mut missing,
        &[],
    );
    assert_eq!(missing, demands);
    for provenance in [
        crate::representation::RepresentationProvenance::UserOverride,
        crate::representation::RepresentationProvenance::BuiltinExternalModel,
    ] {
        let mut replaced = reps.clone();
        replaced.insert_test_type_representation(crate::representation::TypeRepresentation::new(
            "P",
            crate::object_model::ObjectRepresentation::ConcreteStruct,
            provenance,
            vec![],
        ));
        let mut actual = demands.clone();
        normalize_source_hierarchy_dispatch_constraints(
            &crate::parser::parse_type("P"),
            SignatureSlotRole::Storage,
            &replaced,
            facts,
            &mut actual,
            &[],
        );
        assert_eq!(
            actual, demands,
            "unselected concrete backend cannot acquire SOURCE declaration authority"
        );
    }
    // A polymorphic parent representation keeps the established hierarchy
    // carrier, rather than being forced back to its concrete payload.
    let mut hierarchy = reps.clone();
    hierarchy.insert_test_type_representation(crate::representation::TypeRepresentation::new(
        "P",
        crate::object_model::ObjectRepresentation::ClosedEnum {
            enum_name: "PValue".into(),
            variants: vec!["Child".into()],
        },
        crate::representation::RepresentationProvenance::ParsedSource,
        vec!["Child".into()],
    ));
    let mut actual = demands.clone();
    normalize_source_hierarchy_dispatch_constraints(
        &crate::parser::parse_type("P"),
        SignatureSlotRole::Storage,
        &hierarchy,
        facts,
        &mut actual,
        &[],
    );
    assert!(actual.iter().any(|constraint| matches!(
        constraint,
        SignatureConstraint::RequiredDispatch(DispatchShape::ClosedEnum { .. })
    )));
    assert!(!actual.contains(&SignatureConstraint::RequiredDispatch(
        DispatchShape::Concrete
    )));
}
