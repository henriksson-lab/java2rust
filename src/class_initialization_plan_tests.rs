use super::*;
use crate::java_ir::{Expr, Stmt};
fn parsed(source: &str) -> Program {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    parsed.program
}
fn names(plan: &ClassInitializationPlan<'_>) -> Vec<String> {
    plan.dependencies.iter().map(|dependency| match dependency {
        InitializationDependency::SourceSuperclass(ty) | InitializationDependency::DefaultMethodInterface(ty) => ty.name.clone(),
        InitializationDependency::ExternalSuperclass(name) | InitializationDependency::ExternalDefaultMethodInterface(name) => name.clone(),
    }).collect()
}
#[test]
fn superclass_then_default_interface_dfs_left_to_right_deduplicates_diamonds() {
    let program = parsed("interface Root {default void root(){}} interface Plain extends Root {} interface Left extends Plain {default void left(){}} interface Right extends Root {default void right(){}} class Parent {} class Child extends Parent implements Left,Right {}");
    let child = program.types.last().unwrap();
    let plan = plan_for(child, &program).unwrap();
    assert!(std::ptr::eq(plan.owner, child));
    assert_eq!(names(&plan), ["Parent", "Root", "Left", "Right"]);
    assert!(matches!(&plan.dependencies[0], InitializationDependency::SourceSuperclass(parent) if parent.name=="Parent"));
}
#[test]
fn interface_own_initialization_excludes_supers_and_static_private_abstract_methods() {
    let program = parsed("interface Base {default void base(){}} interface Own extends Base {static void helper(){} private void privateHelper(){} void abstractMethod();} class C implements Own {}");
    assert!(plan_for(&program.types[1], &program).unwrap().dependencies.is_empty());
    assert_eq!(names(&plan_for(&program.types[2], &program).unwrap()), ["java.lang.Object", "Base"]);
}
#[test]
fn unknown_external_interfaces_require_complete_descriptor_receipts() {
    let program = parsed("class C implements foreign.Callback {}");
    assert!(matches!(plan_for(&program.types[0], &program), Err(PlanError::UnresolvedDependency(_)) | Err(PlanError::ChangedHierarchy(_))));
    // Explicit imports establish the external TYPE without proving defaults.
    let program = parsed("import foreign.Callback; class C implements Callback {}");
    let plan = plan_for_with_external_interfaces(&program.types[0], &program, |name| match name {
        "foreign.Callback" => Some(ExternalInterfaceDescriptor { superinterfaces: vec!["foreign.Parent".into()], declares_default_methods: false }),
        "foreign.Parent" => Some(ExternalInterfaceDescriptor { superinterfaces: vec![], declares_default_methods: true }),
        _ => None,
    }).unwrap();
    assert_eq!(names(&plan), ["java.lang.Object", "foreign.Parent"]);
    assert!(matches!(&plan.dependencies[1], InitializationDependency::ExternalDefaultMethodInterface(name) if name=="foreign.Parent"));
}
#[test]
fn stale_hierarchy_and_interface_cycle_do_not_publish_a_plan() {
    let mut program = parsed("class A {} class B {} class C extends A {}");
    program.types[2].extends = Some("B".into());
    assert!(matches!(plan_for(&program.types[2], &program), Err(PlanError::ChangedHierarchy(_))));
    let program = parsed("interface A extends B {default void a(){}} interface B extends A {} class C implements A {}");
    assert!(plan_for(&program.types[2], &program).is_err());
}
#[test]
fn exact_original_owner_selection_preserves_nested_same_leaf_interfaces() {
    let program = parsed("class A {interface I {default void a(){}} class Child implements I {}} class B {interface I {default void b(){}} class Child implements I {}}");
    for root in &program.types {
        let Member::Type(expected) = &root.members[0] else { panic!("I"); };
        let Member::Type(child) = &root.members[1] else { panic!("Child"); };
        let plan = plan_for(child, &program).unwrap();
        assert!(matches!(&plan.dependencies[1], InitializationDependency::DefaultMethodInterface(actual) if std::ptr::eq(*actual,expected)));
    }
}
#[test]
fn field_only_materialization_keeps_original_expression_and_callback_identity() {
    let mut program = parsed("interface F {int run();} class C {static final int CONSTANT=7;static int first=helper();static F callback=()->helper();static int helper(){return 1;}}");
    let before = program.types[1].clone();
    assert!(crate::class_initialization::requires_initialization(&before));
    crate::class_initialization::materialize(&mut program);
    let owner = &program.types[1];
    let initializer = crate::class_initialization::initializer(owner).unwrap();
    assert!(initializer.original_type_context.is_none(), "synthetic execution does not borrow a Java method source lease");
    assert_eq!(initializer.body.as_ref().unwrap().statements.len(), 2);
    for ordinal in 0..2 {
        let field = crate::class_initialization::initializer_statement_field(owner,ordinal).unwrap();
        let original = before.members.iter().find_map(|member| match member {Member::Field(original) if original.name==field.name => Some(original), _=>None}).unwrap();
        assert_eq!(field, original, "original field expression/provenance remains its own canonical producer");
    }
    let mut altered = owner.clone();
    let saved = program.clone();
    crate::class_initialization::materialize(&mut program);
    assert_eq!(program, saved);
    let Member::Method(method) = altered.members.last_mut().unwrap() else { panic!("clinit"); };
    method.body.as_mut().unwrap().statements[0]=crate::java_ir::Stmt::Return(None);
    assert!(crate::class_initialization::initializer_statement_field(&altered,0).is_none());
    let constant = parsed("class ConstantOnly {static final int VALUE=7;}");
    assert!(!crate::class_initialization::requires_initialization(&constant.types[0]));
}

#[test]
fn measured_native_number_and_char_sequence_prerequisites_are_exact() {
    for owner in ["java.lang.Number", "java.lang.CharSequence"] {
        assert!(crate::class_initialization::native_prerequisite_is_ready(owner));
        assert!(!crate::class_initialization::native_prerequisite_is_ready(owner.rsplit('.').next().unwrap()));
        assert!(!crate::class_initialization::native_prerequisite_is_ready(&owner.replace("java.lang", "foreign")));
    }
    let descriptor = crate::class_initialization::native_external_interface_descriptor("java.lang.CharSequence").unwrap();
    assert!(descriptor.declares_default_methods);
    assert!(descriptor.superinterfaces.is_empty());
    assert!(crate::class_initialization::native_external_interface_descriptor("CharSequence").is_none());
    assert!(crate::class_initialization::native_external_interface_descriptor("java.lang.Number").is_none());
    let program = parsed("abstract class C extends java.lang.Number implements java.lang.CharSequence {}");
    let plan = plan_for_with_external_interfaces(&program.types[0], &program,
        crate::class_initialization::native_external_interface_descriptor).unwrap();
    assert_eq!(names(&plan), ["java.lang.Number", "java.lang.CharSequence"]);
}

#[test]
fn binding_and_resolution_reuse_each_canonical_field_lambda() {
    let source = r#"
interface F<T> { T apply(String text); }
class Holder {
    static F<Object> first = text -> text;
    static { int local = helper(); }
    static F<Integer> second = text -> 7;
    static F<Object> third = text -> null;
    static int helper(){return 1;}
}
"#;
    let parsed = crate::parser::parse_java_source(source);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let owner = &resolved.program.types[1];
    let method = crate::class_initialization::initializer(owner).unwrap();
    let steps = crate::class_initialization::ordered_initializers(owner);
    assert_eq!(steps.len(), 4);
    let mut bindings = Vec::new();
    for (ordinal, step) in steps.iter().enumerate() {
        match step {
            crate::class_initialization::InitializationStep::Field(_) => {
                let field = crate::class_initialization::initializer_statement_field(owner, ordinal)
                    .unwrap_or_else(|| panic!("canonical field join {ordinal}"));
                let Expr::Lambda { params, .. } = field.initializer.as_ref().unwrap() else { panic!("lambda"); };
                bindings.push(params[0].binding.clone().expect("canonical field binding"));
            }
            crate::class_initialization::InitializationStep::Block(original) => {
                let Stmt::Block(block) = &method.body.as_ref().unwrap().statements[ordinal] else { panic!("block"); };
                assert_eq!(&original.block, block, "original static endpoint must borrow the canonical executed producer");
                let Stmt::VarDecl { initializer: Some(Expr::Call { resolved, .. }), binding, .. } = &block.statements[0] else { panic!("block call"); };
                assert!(binding.is_some());
                assert!(resolved.is_some(), "original static block resolves normally");
            }
        }
    }
    assert_eq!(bindings.len(), 3);
    assert!(bindings.windows(2).all(|pair| pair[0] == pair[1]), "each original field has its own occurrence domain: {bindings:?}");
}

#[test]
fn field_copy_refresh_rejects_mutated_or_stale_execution_steps() {
    let mut program = parsed("interface F {int call(int value);} class C {static F first=value->value;static F second=value->value+1;}");
    crate::class_initialization::materialize(&mut program);
    let original = program.types[1].clone();
    for mutation in 0..4 {
        let mut owner = original.clone();
        let copies = crate::class_initialization::FieldInitializerCopies::capture(&owner).unwrap();
        let Member::Method(method) = owner.members.last_mut().unwrap() else { panic!("clinit"); };
        match mutation {
            0 => { let Stmt::Assign { target, .. } = &mut method.body.as_mut().unwrap().statements[0] else { unreachable!() }; *target=Expr::Var("second".into(), Default::default()); }
            1 => { let Stmt::Assign { value, .. } = &mut method.body.as_mut().unwrap().statements[0] else { unreachable!() }; *value=Expr::Literal(crate::java_ir::Literal::Null); }
            2 => method.body.as_mut().unwrap().statements.swap(0,1),
            _ => {
                let Stmt::Assign { value: Expr::Lambda { params, .. }, .. } = &mut method.body.as_mut().unwrap().statements[0] else { unreachable!() };
                params[0].binding = Some(crate::binding_id::BindingId::new(crate::binding_id::BindingKind::Local, "value", 9));
            }
        }
        assert!(!copies.refresh(&mut owner));
        assert!(crate::class_initialization::FieldInitializerCopies::capture(&owner).is_none());
    }
    let mut owner = original.clone();
    let copies = crate::class_initialization::FieldInitializerCopies::capture(&owner).unwrap();
    owner.name = "Other".into();
    assert!(!copies.refresh(&mut owner));
}

#[test]
fn field_copy_refresh_requires_one_unchanged_owner_and_initializer_header() {
    let mut program = parsed("class C {static int field=1;}");
    crate::class_initialization::materialize(&mut program);
    let original = program.types[0].clone();
    let mut duplicate = original.clone();
    duplicate.members.push(Member::Method(crate::class_initialization::initializer(&original).unwrap().clone()));
    assert!(crate::class_initialization::FieldInitializerCopies::capture(&duplicate).is_none());
    for change in 0..3 {
        let mut owner = original.clone();
        let copies = crate::class_initialization::FieldInitializerCopies::capture(&owner).unwrap();
        match change {
            0 => owner.kind = TypeKind::Interface,
            1 => owner.original_declaration = None,
            _ => owner.members.push(Member::Method(crate::class_initialization::initializer(&original).unwrap().clone())),
        }
        assert!(!copies.refresh(&mut owner));
    }
}

#[test]
fn cli_builder_supplier_has_no_default_initialization_dependency() {
    let descriptor = crate::class_initialization::native_external_interface_descriptor("java.util.function.Supplier").unwrap();
    assert!(descriptor.superinterfaces.is_empty());
    assert!(!descriptor.declares_default_methods);
    assert!(!crate::class_initialization::native_prerequisite_is_ready("java.util.function.Supplier"), "a no-default interface descriptor is not a readiness assumption");
    for owner in ["Supplier", "foreign.Supplier"] {
        assert!(crate::class_initialization::native_external_interface_descriptor(owner).is_none());
    }
    let program = parsed("class Builder implements java.util.function.Supplier<String> {public String get(){return null;}}");
    let plan = plan_for_with_external_interfaces(&program.types[0], &program,
        crate::class_initialization::native_external_interface_descriptor).unwrap();
    assert_eq!(names(&plan), ["java.lang.Object"]);
}

#[test]
fn native_consumer_empty_initialization_retains_its_default_interface_dependency() {
    let owner = "java.util.function.Consumer";
    let descriptor = crate::class_initialization::native_external_interface_descriptor(owner).unwrap();
    assert!(descriptor.superinterfaces.is_empty());
    assert!(descriptor.declares_default_methods, "andThen is a real default method");
    assert!(crate::class_initialization::native_prerequisite_has_empty_initializer(owner));
    assert!(!crate::class_initialization::native_prerequisite_is_ready(owner),
        "empty initialization is not a startup-readiness observation");
    for unknown in ["Consumer", "foreign.Consumer", "java.util.function.Unknown", "java.util.function.Supplier"] {
        assert!(!crate::class_initialization::native_prerequisite_has_empty_initializer(unknown));
    }
    for unknown in ["Consumer", "foreign.Consumer", "java.util.function.Unknown"] {
        assert!(crate::class_initialization::native_external_interface_descriptor(unknown).is_none());
    }
    let program = parsed("class Actor implements java.util.function.Consumer<String> { public void accept(String value) {} }");
    let plan = plan_for_with_external_interfaces(&program.types[0], &program,
        crate::class_initialization::native_external_interface_descriptor).unwrap();
    assert_eq!(names(&plan), ["java.lang.Object", owner]);
    assert!(matches!(&plan.dependencies[1], InitializationDependency::ExternalDefaultMethodInterface(name) if name == owner));
    let graph = crate::usage::build_call_graph(&program);
    assert!(graph.class_initialization_unresolved().is_empty());
    assert!(!graph.class_initialization_required("Actor"),
        "a genuinely empty native prerequisite cannot invent an Actor initializer");
    let unknown = parsed("class Actor implements foreign.Consumer<String> { public void accept(String value) {} }");
    assert!(plan_for_with_external_interfaces(&unknown.types[0], &unknown,
        crate::class_initialization::native_external_interface_descriptor).is_err());
    assert!(!crate::usage::build_call_graph(&unknown).class_initialization_unresolved().is_empty());
}

#[test]
fn source_consumer_cannot_borrow_the_native_empty_initialization_proof() {
    let program = parsed("class Effects { static int mark(){return 1;} } interface Consumer<T> { int MARK = Effects.mark(); default void accept(T value) {} } class Actor implements Consumer<String> {} ");
    let consumer = &program.types[1];
    let actor = &program.types[2];
    let plan = plan_for_with_external_interfaces(actor, &program,
        crate::class_initialization::native_external_interface_descriptor).unwrap();
    assert!(matches!(&plan.dependencies[1], InitializationDependency::DefaultMethodInterface(actual)
        if std::ptr::eq(*actual, consumer)), "the current SOURCE declaration wins over a same-leaf native interface");
    let graph = crate::usage::build_call_graph(&program);
    assert!(graph.class_initialization_unresolved().is_empty());
    assert!(graph.class_initialization_required(&consumer.name));
    assert!(graph.class_initialization_required(&actor.name));
    assert_eq!(graph.class_initialization_dependencies(&actor.name), [consumer.name.as_str()]);
}

#[test]
fn source_default_interface_after_native_consumer_keeps_order_and_own_initialization() {
    let program = parsed("class Effects { static int mark(){return 1;} } interface Own extends java.util.function.Consumer<String> { int MARK = Effects.mark(); default void own() {} } class Actor implements Own { public void accept(String value) {} } ");
    let own = &program.types[1];
    let actor = &program.types[2];
    assert!(plan_for_with_external_interfaces(own, &program,
        crate::class_initialization::native_external_interface_descriptor).unwrap().dependencies.is_empty(),
        "initializing an interface does not initialize its superinterfaces");
    let plan = plan_for_with_external_interfaces(actor, &program,
        crate::class_initialization::native_external_interface_descriptor).unwrap();
    assert_eq!(names(&plan), ["java.lang.Object", "java.util.function.Consumer", "Own"]);
    assert!(matches!(&plan.dependencies[2], InitializationDependency::DefaultMethodInterface(actual)
        if std::ptr::eq(*actual, own)));
    let graph = crate::usage::build_call_graph(&program);
    assert!(graph.class_initialization_unresolved().is_empty());
    assert!(graph.class_initialization_required(&own.name));
    assert!(graph.class_initialization_required(&actor.name));
    assert_eq!(graph.class_initialization_dependencies(&actor.name), [own.name.as_str()]);
    assert!(graph.class_initialization_dependencies(&own.name).is_empty());
}

fn static_copy_owner() -> crate::java_ir::TypeDecl {
    let mut program =
        parsed("class C { static { Object first=null; } static { Object second=null; } }");
    crate::class_initialization::materialize(&mut program);
    program.types.remove(0)
}
fn synthetic_static_body(owner: &mut crate::java_ir::TypeDecl) -> &mut crate::java_ir::Block {
    owner
        .members
        .iter_mut()
        .find_map(|member| match member {
            crate::java_ir::Member::Method(method)
                if crate::class_initialization::is_initializer(method) =>
            {
                method.body.as_mut()
            }
            _ => None,
        })
        .unwrap()
}
#[test]
fn static_copy_capture_requires_exact_source_and_synthetic_endpoints() {
    let mut owner = static_copy_owner();
    let Stmt::Block(block) = &mut synthetic_static_body(&mut owner).statements[0] else {
        panic!()
    };
    let Stmt::VarDecl { initializer, .. } = &mut block.statements[0] else {
        panic!()
    };
    *initializer = Some(Expr::Literal(crate::java_ir::Literal::String(
        "forged".into(),
    )));
    assert!(crate::class_initialization::StaticInitializerCopies::capture(&owner).is_none());
}
#[test]
fn static_copy_refresh_preserves_binding_identity_and_source_positions() {
    let mut owner = static_copy_owner();
    let positions = owner
        .static_init_blocks
        .iter()
        .map(|block| block.member_index)
        .collect::<Vec<_>>();
    let copies = crate::class_initialization::StaticInitializerCopies::capture(&owner).unwrap();
    let Stmt::Block(block) = &mut synthetic_static_body(&mut owner).statements[0] else {
        panic!()
    };
    let Stmt::VarDecl { binding, .. } = &mut block.statements[0] else {
        panic!()
    };
    *binding = Some(crate::binding_id::BindingId::new(
        crate::binding_id::BindingKind::Local,
        "first",
        0,
    ));
    assert!(copies.refresh(&mut owner));
    assert_eq!(
        owner
            .static_init_blocks
            .iter()
            .map(|block| block.member_index)
            .collect::<Vec<_>>(),
        positions
    );
    for (original, statement) in owner.static_init_blocks.iter().zip(
        &crate::class_initialization::initializer(&owner)
            .unwrap()
            .body
            .as_ref()
            .unwrap()
            .statements,
    ) {
        let Stmt::Block(copy) = statement else {
            panic!()
        };
        assert_eq!(&original.block, copy);
    }
}
#[test]
fn static_copy_refresh_rejects_stale_original_reordering_and_duplicate_headers_atomically() {
    for mutation in 0..5 {
        let mut owner = static_copy_owner();
        let copies = crate::class_initialization::StaticInitializerCopies::capture(&owner).unwrap();
        match mutation {
            0 => owner.static_init_blocks[1].member_index += 1,
            1 => owner.static_init_blocks.swap(0, 1),
            2 => synthetic_static_body(&mut owner).statements.swap(0, 1),
            3 => {
                let extra = crate::class_initialization::initializer(&owner)
                    .unwrap()
                    .clone();
                owner.members.push(crate::java_ir::Member::Method(extra));
            }
            _ => {
                let Stmt::VarDecl { initializer, .. } =
                    &mut owner.static_init_blocks[1].block.statements[0]
                else {
                    panic!()
                };
                *initializer = Some(Expr::Literal(crate::java_ir::Literal::String(
                    "stale".into(),
                )));
            }
        }
        let before = owner.static_init_blocks.clone();
        assert!(!copies.refresh(&mut owner), "mutation {mutation}");
        assert_eq!(
            owner.static_init_blocks, before,
            "no earlier endpoint may be refreshed on failure"
        );
    }
}
