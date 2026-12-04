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

#[test]
fn native_unary_operator_traverses_function_declared_defaults_with_empty_initialization() {
    let facts = crate::facts::FactSet::default();
    let select = |name: &str| crate::class_initialization::native_external_interface_descriptor_with_facts(name, &facts);
    let unary = select("java.util.function.UnaryOperator").unwrap();
    assert_eq!(unary.superinterfaces, ["java.util.function.Function"]);
    assert!(!unary.declares_default_methods, "inherited defaults are not declared methods");
    let function = select("java.util.function.Function").unwrap();
    assert!(function.superinterfaces.is_empty() && function.declares_default_methods);
    assert!(crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts("java.util.function.Function", &facts));
    assert!(!crate::class_initialization::native_prerequisite_is_ready("java.util.function.Function"));
    assert!(!crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts("java.util.function.UnaryOperator", &facts));
    let program = parsed("interface RankingAlgorithm extends java.util.function.UnaryOperator<double[]> { double[] apply(double[] data); } class Ranking implements RankingAlgorithm { public double[] apply(double[] data){return data;} }");
    let plan = plan_for_with_external_interfaces(&program.types[1], &program, select).unwrap();
    assert_eq!(names(&plan), ["java.lang.Object", "java.util.function.Function"]);
    assert!(matches!(&plan.dependencies[1], InitializationDependency::ExternalDefaultMethodInterface(name) if name == "java.util.function.Function"));
    let graph = crate::usage::build_call_graph_with_facts(&program, &facts);
    assert!(graph.class_initialization_unresolved().is_empty());
    assert!(!graph.class_initialization_required("Ranking"));
}

#[test]
fn native_function_empty_prerequisite_preserves_source_default_marker_order_and_body() {
    let source = r#"
        class Counter { static int mark(){return 7;} }
        interface Own extends java.util.function.UnaryOperator<double[]> {
            int MARK = Counter.mark();
            default int marker(){return MARK;}
        }
        class Actor implements Own {
            static int MARK = Counter.mark();
            public double[] apply(double[] data){return data;}
            static int run(){return MARK;}
        }
    "#;
    let program = parsed(source);
    let facts = crate::facts::FactSet::default();
    let select = |name: &str| crate::class_initialization::native_external_interface_descriptor_with_facts(name, &facts);
    let plan = plan_for_with_external_interfaces(&program.types[2], &program, select).unwrap();
    assert_eq!(names(&plan), ["java.lang.Object", "java.util.function.Function", "Own"]);
    assert!(plan_for_with_external_interfaces(&program.types[1], &program, select).unwrap().dependencies.is_empty(), "initializing an interface itself does not initialize superinterfaces");
    let graph = crate::usage::build_call_graph_with_facts(&program, &facts);
    assert!(graph.class_initialization_unresolved().is_empty());
    assert!(graph.class_initialization_required("Own"));
    assert!(graph.class_initialization_required("Actor"));
    assert_eq!(graph.class_initialization_dependencies("Actor"), ["Own"]);
    // Actual owned-original analysis and whole owner lowering, rather than a
    // hand-written initializer or an assertion on just descriptor metadata.
    let text = crate::lower::publication_test_lower_owner(vec![("Actor.java", source)], "Actor", "run", "Actor");
    fn owner_method<'a>(text: &'a str, owner: &str, name: &str) -> &'a str {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&tree_sitter_rust::LANGUAGE.into()).unwrap();
        let tree = parser.parse(text, None).expect("emitted owner Rust");
        assert!(!tree.root_node().has_error(), "{text}");
        let mut matches = Vec::new();
        let mut cursor = tree.root_node().walk();
        for item in tree.root_node().named_children(&mut cursor) {
            if item.kind() != "impl_item" || item.child_by_field_name("trait").is_some()
                || !item.child_by_field_name("type").is_some_and(|ty|
                    ty.utf8_text(text.as_bytes()).ok() == Some(owner))
            { continue; }
            let body = item.child_by_field_name("body").expect("inherent impl body");
            let mut cursor = body.walk();
            for method in body.named_children(&mut cursor) {
                if method.kind() == "function_item"
                    && method.child_by_field_name("name").is_some_and(|method_name|
                        method_name.utf8_text(text.as_bytes()).ok() == Some(name))
                { matches.push(method.byte_range()); }
            }
        }
        assert_eq!(matches.len(), 1, "unique actual owner method {owner}::{name}: {text}");
        &text[matches.pop().unwrap()]
    }
    let body = owner_method(&text, "Actor", "__java_class_init_body");
    assert!(!body.contains("compile_error!"), "{body}");
    assert_eq!(body.matches("Counter::mark(").count(), 1,
        "SOURCE own effect remains in the original raw initializer body: {body}");
    let ensure = owner_method(&text, "Actor", "__java_class_init");
    assert!(!ensure.contains("compile_error!"), "{ensure}");
    assert_eq!(ensure.matches("ensure_initialized_result(").count(), 1, "{ensure}");
    let prerequisite = "__JavaInterfaceStaticsOwn::__java_class_init(";
    let own_body = "Self::__java_class_init_body(";
    assert_eq!(ensure.matches(prerequisite).count(), 1, "{ensure}");
    assert_eq!(ensure.matches(own_body).count(), 1, "{ensure}");
    assert!(ensure.find(prerequisite).unwrap() < ensure.find(own_body).unwrap(),
        "SOURCE default interface initializes before Actor's own effects: {ensure}");
}

#[test]
fn function_initialization_refuses_source_foreign_stale_and_replaced_backends() {
    use crate::facts::{ExternalCrateConstructorMappingFact, ExternalCrateTypeMappingFact, FactProvenance, FactSet};
    let source = "class Counter { static int mark(){return 1;} } interface Function<T,R> {int MARK=Counter.mark();default R apply(T value){return null;}} interface UnaryOperator<T> extends Function<T,T> {} class Actor implements UnaryOperator<double[]> {}";
    let program = parsed(source);
    let facts = FactSet::default();
    let select = |name: &str| crate::class_initialization::native_external_interface_descriptor_with_facts(name, &facts);
    let plan = plan_for_with_external_interfaces(&program.types[3], &program, select).unwrap();
    assert_eq!(names(&plan), ["java.lang.Object", "Function"]);
    assert!(matches!(&plan.dependencies[1], InitializationDependency::DefaultMethodInterface(owner) if owner.name == "Function"));
    let graph = crate::usage::build_call_graph_with_facts(&program, &facts);
    assert!(graph.class_initialization_required("Function") && graph.class_initialization_required("Actor"));
    for name in ["Function", "UnaryOperator", "foreign.Function", "foreign.UnaryOperator"] {
        assert!(select(name).is_none());
        assert!(!crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(name, &facts));
    }
    let foreign = parsed("class Actor implements foreign.UnaryOperator<double[]> {} ");
    assert!(!crate::usage::build_call_graph_with_facts(&foreign, &facts).class_initialization_unresolved().is_empty());
    let mut stale = parsed("interface Ranking extends java.util.function.UnaryOperator<double[]> {} class Actor implements Ranking {} ");
    stale.types[0].extends = Some("java.util.function.Function<double[],double[]>".into());
    assert!(plan_for_with_external_interfaces(&stale.types[1], &stale, select).is_err());
    let native = parsed("interface Ranking extends java.util.function.UnaryOperator<double[]> {} class Actor implements Ranking {} ");
    for owner in ["java.util.function.UnaryOperator", "java.util.function.Function"] {
        for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack] {
            for constructor_only in [false, true] {
                let mut replaced = facts.clone();
                if constructor_only {
                    replaced.external_crate_constructor_mapping_facts.push(ExternalCrateConstructorMappingFact {
                        pack_name: None, type_name: owner.into(), arg_count: 0,
                        rust_type_name: Some("__JavaFunction".into()), rust_name: "new".into(), provenance,
                    });
                } else {
                    replaced.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
                        type_name: owner.into(), rust_type_name: "__JavaFunction".into(), reference_identity_method: None, provenance,
                    });
                }
                assert!(crate::class_initialization::native_external_interface_descriptor_with_facts("java.util.function.UnaryOperator", &replaced).is_none());
                assert!(!crate::usage::build_call_graph_with_facts(&native, &replaced).class_initialization_unresolved().is_empty(), "graph must use actual selected facts: {owner} {provenance:?} ctor={constructor_only}");
            }
        }
    }
}

#[test]
fn spliterator_initialization_keeps_transitive_default_interfaces_and_source_effects() {
    let facts = crate::facts::FactSet::default();
    let select = |name: &str| crate::class_initialization::native_external_interface_descriptor_with_facts(name, &facts);
    let cases = [
        ("java.util.Spliterator", vec![]),
        ("java.util.Spliterator.OfPrimitive", vec!["java.util.Spliterator"]),
        ("java.util.Spliterator.OfInt", vec!["java.util.Spliterator.OfPrimitive"]),
        ("java.util.Spliterator.OfLong", vec!["java.util.Spliterator.OfPrimitive"]),
        ("java.util.Spliterator.OfDouble", vec!["java.util.Spliterator.OfPrimitive"]),
    ];
    for (name, parents) in cases {
        let descriptor = select(name).unwrap();
        assert_eq!(descriptor.superinterfaces, parents, "{name}");
        assert!(descriptor.declares_default_methods, "including the actual bridge defaults: {name}");
        assert!(crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(name, &facts));
        assert!(!crate::class_initialization::native_prerequisite_is_ready(name));
    }
    for name in ["OfInt", "OfLong", "OfDouble"] {
        let source = format!("class Counter {{static int mark(){{return 7;}}}} interface Own extends java.util.Spliterator.{name} {{int MARK=Counter.mark();default int marker(){{return MARK;}}}} class Actor implements Own {{static int MARK=Counter.mark();}}");
        let program = parsed(&source);
        let plan = plan_for_with_external_interfaces(&program.types[2], &program, select).unwrap();
        assert_eq!(names(&plan), ["java.lang.Object", "java.util.Spliterator", "java.util.Spliterator.OfPrimitive", &format!("java.util.Spliterator.{name}"), "Own"]);
        let graph = crate::usage::build_call_graph_with_facts(&program, &facts);
        assert!(graph.class_initialization_unresolved().is_empty(), "{name}");
        assert!(graph.class_initialization_required("Own") && graph.class_initialization_required("Actor"));
        assert_eq!(graph.class_initialization_dependencies("Actor"), ["Own"], "native empty prerequisites cannot erase SOURCE effects");
    }
    let source = parsed("class Counter {static int mark(){return 7;}} interface Spliterator<T> {int MARK=Counter.mark();default void own(){}} class Actor implements Spliterator<String> {}");
    let plan = plan_for_with_external_interfaces(&source.types[2], &source, select).unwrap();
    assert_eq!(names(&plan), ["java.lang.Object", "Spliterator"]);
    assert!(matches!(&plan.dependencies[1], InitializationDependency::DefaultMethodInterface(owner) if owner.name == "Spliterator"));
    let graph = crate::usage::build_call_graph_with_facts(&source, &facts);
    assert!(graph.class_initialization_required("Actor") && graph.class_initialization_required("Spliterator"));
}

#[test]
fn spliterator_initialization_refuses_foreign_stale_and_replaced_ancestors() {
    use crate::facts::{ExternalCrateConstructorMappingFact, ExternalCrateTypeMappingFact, FactProvenance, FactSet};
    let facts = FactSet::default();
    for owner in ["Spliterator", "Spliterator.OfInt", "foreign.Spliterator", "foreign.Spliterator.OfInt", "java.util.Spliterator.OfByte"] {
        assert!(crate::class_initialization::native_external_interface_descriptor_with_facts(owner, &facts).is_none());
        assert!(!crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(owner, &facts));
    }
    for leaf in ["OfInt", "OfLong", "OfDouble"] {
        let name = format!("java.util.Spliterator.{leaf}");
        let source = format!("class Actor implements {name} {{}}");
        let native = parsed(&source);
        for owner in ["java.util.Spliterator", "java.util.Spliterator.OfPrimitive", name.as_str()] {
            for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack] {
                for constructor_only in [false, true] {
                    let mut replaced = facts.clone();
                    if constructor_only {
                        replaced.external_crate_constructor_mapping_facts.push(ExternalCrateConstructorMappingFact {
                            pack_name: None, type_name: owner.into(), arg_count: 0,
                            rust_type_name: Some("JavaLocalSpliterator".into()), rust_name: "new".into(), provenance,
                        });
                    } else {
                        replaced.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
                            type_name: owner.into(), rust_type_name: "JavaLocalSpliterator".into(), reference_identity_method: None, provenance,
                        });
                    }
                    assert!(crate::class_initialization::native_external_interface_descriptor_with_facts(&name, &replaced).is_none());
                    assert!(!crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(&name, &replaced));
                    assert!(!crate::usage::build_call_graph_with_facts(&native, &replaced).class_initialization_unresolved().is_empty(), "{name}: {owner} {provenance:?} ctor={constructor_only}");
                }
            }
        }
        let mut stale = parsed(&source);
        stale.types[0].implements = vec!["java.util.Spliterator.OfDouble".into(), "foreign.Extra".into()];
        assert!(plan_for_with_external_interfaces(&stale.types[0], &stale, |owner|
            crate::class_initialization::native_external_interface_descriptor_with_facts(owner, &facts)).is_err());
    }
}

#[test]
fn selected_appendable_and_int_supplier_descriptors_preserve_char_sequence_defaults() {
    let facts = crate::facts::FactSet::default();
    let select = |owner: &str| crate::class_initialization::native_external_interface_descriptor_with_facts(owner, &facts);
    for owner in ["java.lang.Appendable", "java.util.function.IntSupplier"] {
        let descriptor = select(owner).unwrap();
        assert!(descriptor.superinterfaces.is_empty());
        assert!(!descriptor.declares_default_methods);
        assert!(!crate::class_initialization::native_prerequisite_is_ready(owner));
        assert!(!crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(owner, &facts));
    }
    let sequence = select("java.lang.CharSequence").unwrap();
    assert!(sequence.superinterfaces.is_empty());
    assert!(sequence.declares_default_methods);
    for source in [
        "abstract class Actor implements java.lang.Appendable, java.lang.CharSequence {}",
        "abstract class Actor implements java.util.function.IntSupplier, java.lang.Appendable, java.lang.CharSequence {}",
    ] {
        let program = parsed(source);
        let plan = plan_for_with_external_interfaces(&program.types[0], &program, select).unwrap();
        assert_eq!(names(&plan), ["java.lang.Object", "java.lang.CharSequence"]);
        let graph = crate::usage::build_call_graph_with_facts(&program, &facts);
        assert!(graph.class_initialization_unresolved().is_empty());
        assert!(!graph.class_initialization_required("Actor"));
    }
    let program = parsed("abstract class Actor implements java.util.function.IntSupplier {}");
    assert_eq!(names(&plan_for_with_external_interfaces(&program.types[0], &program, select).unwrap()), ["java.lang.Object"]);
}

#[test]
fn selected_no_default_descriptors_do_not_erase_source_shadow_initializers() {
    let facts = crate::facts::FactSet::default();
    let select = |owner: &str| crate::class_initialization::native_external_interface_descriptor_with_facts(owner, &facts);
    for shadow in ["Appendable", "IntSupplier", "CharSequence"] {
        let source = format!("class Counter {{static int mark(){{return 7;}}}} interface {shadow} {{int MARK=Counter.mark();default void own(){{}}}} class Actor implements {shadow} {{}}");
        let program = parsed(&source);
        let selected = &program.types[1];
        let plan = plan_for_with_external_interfaces(&program.types[2], &program, select).unwrap();
        assert_eq!(names(&plan), ["java.lang.Object", shadow]);
        assert!(matches!(&plan.dependencies[1], InitializationDependency::DefaultMethodInterface(owner) if std::ptr::eq(*owner, selected)));
        let graph = crate::usage::build_call_graph_with_facts(&program, &facts);
        assert!(graph.class_initialization_unresolved().is_empty());
        assert!(graph.class_initialization_required(shadow));
        assert!(graph.class_initialization_required("Actor"));
        assert_eq!(graph.class_initialization_dependencies("Actor"), [shadow]);
    }
}

#[test]
fn selected_text_and_supplier_descriptors_refuse_unproved_names_scopes_and_backends() {
    use crate::facts::{ExternalCrateConstructorMappingFact, ExternalCrateTypeMappingFact, FactProvenance, FactSet, HierarchyOverride, HierarchyStrategy, TypeCapabilityOverride};
    let facts = FactSet::default();
    for name in ["Appendable", "IntSupplier", "CharSequence", "foreign.Appendable", "foreign.IntSupplier", "java.lang.UnknownInterface", "java.util.function.FutureSupplier"] {
        assert!(crate::class_initialization::native_external_interface_descriptor_with_facts(name, &facts).is_none());
    }
    for source in [
        "class Actor<Appendable> implements Appendable {}",
        "class Actor<IntSupplier> implements IntSupplier {}",
        "class Actor<CharSequence> implements CharSequence {}",
        "class Actor implements foreign.Appendable {}",
        "class Actor implements foreign.IntSupplier {}",
        "class Actor implements java.lang.UnknownInterface {}",
    ] {
        let program = parsed(source);
        assert!(plan_for_with_external_interfaces(&program.types[0], &program, |owner|
            crate::class_initialization::native_external_interface_descriptor_with_facts(owner, &facts)).is_err(), "{source}");
    }
    for (owner, rust_name) in [
        ("java.lang.Appendable", "Appendable"),
        ("java.util.function.IntSupplier", "IntSupplier"),
        ("java.lang.CharSequence", "JavaLocalCharSequence"),
    ] {
        let program = parsed(&format!("abstract class Actor implements {owner} {{}}"));
        for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack] {
            for replacement in 0..4 {
                let mut replaced = facts.clone();
                match replacement {
                    0 => replaced.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
                        type_name: owner.into(), rust_type_name: rust_name.into(), reference_identity_method: None, provenance,
                    }),
                    1 => replaced.external_crate_constructor_mapping_facts.push(ExternalCrateConstructorMappingFact {
                        pack_name: None, type_name: owner.into(), arg_count: 0, rust_type_name: Some(rust_name.into()), rust_name: "new".into(), provenance,
                    }),
                    2 => replaced.hierarchy_overrides.push(HierarchyOverride {
                        type_name: owner.into(), strategy: HierarchyStrategy::ConcreteStruct, provenance,
                    }),
                    _ => replaced.type_capability_overrides.push(TypeCapabilityOverride {
                        type_name: owner.into(), copy: None, clone: None, string_like: None, sequence_like: None,
                        implements: Vec::new(), extends: None, final_type: None, object_safe_trait: None, provenance,
                    }),
                }
                assert!(crate::class_initialization::native_external_interface_descriptor_with_facts(owner, &replaced).is_none(), "{owner}: {provenance:?} replacement={replacement}");
                assert!(!crate::usage::build_call_graph_with_facts(&program, &replaced).class_initialization_unresolved().is_empty(), "actual graph must retain refusal: {owner}: {provenance:?} replacement={replacement}");
            }
        }
        let mut source = facts.clone();
        source.type_capability_overrides.push(TypeCapabilityOverride {
            type_name: owner.into(), copy: None, clone: None, string_like: None, sequence_like: None,
            implements: Vec::new(), extends: None, final_type: None, object_safe_trait: None,
            provenance: FactProvenance::ParsedSource,
        });
        assert!(crate::class_initialization::native_external_interface_descriptor_with_facts(owner, &source).is_none());
        let mut stale = program.clone();
        stale.types[0].implements = vec!["foreign.Changed".into()];
        assert!(plan_for_with_external_interfaces(&stale.types[0], &stale, |name|
            crate::class_initialization::native_external_interface_descriptor_with_facts(name, &facts)).is_err());
    }
}
