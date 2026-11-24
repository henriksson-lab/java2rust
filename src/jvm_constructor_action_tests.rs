use super::*;
use crate::java_ir::Program;

fn bound(source: &str) -> Program {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
        &mut parsed.program,
        source,
    )])
    .unwrap();
    parsed.program
}
fn ctors(owner: &TypeDecl) -> Vec<&ConstructorDecl> {
    owner
        .members
        .iter()
        .filter_map(|member| {
            if let Member::Constructor(ctor) = member {
                Some(ctor)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn terminal_actions_keep_initializers_and_immediate_final_stores_in_original_order() {
    let source = "class P { int first=1; { first=2; } final String key; final Object tail; int after; P(String s) { after=3; this.key=s; after=4; tail=null; after=5; } }";
    let program = bound(source);
    let owner = &program.types[0];
    let ctor = ctors(owner)[0];
    let planned = plan(owner, ctor).unwrap();
    assert!(std::ptr::eq(planned.owner(), owner));
    assert!(std::ptr::eq(planned.declaration(), ctor));
    assert!(matches!(
        planned.chain(),
        ConstructorChainEntry::ImplicitSuper
    ));
    assert!(matches!(planned.actions(), [
        Action::FieldInitializer { .. },
        Action::Statements { phase: Phase::Initializers, .. },
        Action::Statements { phase: Phase::Body, .. },
        Action::FinalStore { phase: Phase::Body, field, .. },
        Action::Statements { phase: Phase::Body, .. },
        Action::FinalStore { phase: Phase::Body, .. },
        Action::Statements { phase: Phase::Body, .. },
    ] if field.name == "key"));
    let Action::FinalStore { value, .. } = &planned.actions()[3] else {
        unreachable!()
    };
    let Stmt::Assign {
        value: original_value,
        ..
    } = &ctor.body.as_ref().unwrap().statements[1]
    else {
        unreachable!()
    };
    assert!(
        std::ptr::eq(*value, original_value),
        "RHS must remain the exact source expression"
    );
}

#[test]
fn this_delegation_has_no_repeated_initializer_phase_and_preserves_trailing_store() {
    let program = bound(
        "class P { int x=7; final String key; P(String s) { key=s; } P() { this(null); x=8; } }",
    );
    let owner = &program.types[0];
    let ctor = ctors(owner)[1];
    let planned = plan(owner, ctor).unwrap();
    assert!(matches!(
        planned.chain(),
        ConstructorChainEntry::Explicit {
            kind: crate::java_ir::ConstructorInvocationKind::This,
            ..
        }
    ));
    assert!(matches!(
        planned.actions(),
        [Action::Statements {
            phase: Phase::Body,
            ..
        }]
    ));
}

#[test]
fn rejects_nested_final_stores_and_locals_that_would_cross_callback_boundaries() {
    for source in [
        "class P { final int x; P(boolean b) { if(b){x=1;}else{x=2;} } }",
        "class P { final int x; P() { int n=1; x=n; } }",
    ] {
        let program = bound(source);
        let owner = &program.types[0];
        assert!(matches!(
            plan(owner, ctors(owner)[0]),
            Err(Error::NestedFinalStore(_) | Error::LocalAcrossFinalStore)
        ));
    }
}

#[test]
fn parameter_shadowing_does_not_hide_an_explicit_this_final_store() {
    let program = bound("class P { final int x; P(int x) { this.x=x; } }");
    let owner = &program.types[0];
    let planned = plan(owner, ctors(owner)[0]).unwrap();
    assert!(matches!(planned.actions(), [Action::FinalStore { field, .. }] if field.name=="x"));
}

#[test]
fn explicit_java_field_spelling_keeps_camel_case_final_stores_out_of_callbacks() {
    let program = bound(
        "class P {final boolean forRemoval; P(boolean forRemoval){this.forRemoval=forRemoval;} }",
    );
    let owner = &program.types[0];
    let planned = plan(owner, ctors(owner)[0]).unwrap();
    assert!(
        matches!(planned.actions(), [Action::FinalStore { field, .. }]
        if field.original_type_use.as_ref().unwrap().declaration().original_name()=="forRemoval")
    );
}

#[test]
fn copied_sibling_constructor_cannot_gain_another_original_owner() {
    let mut program =
        bound("class A { final int n; A(){n=1;} } class B { final int n; B(){n=2;} }");
    let foreign = ctors(&program.types[0])[0].clone();
    program.types[1]
        .members
        .retain(|member| !matches!(member, Member::Constructor(_)));
    program.types[1].members.push(Member::Constructor(foreign));
    let owner = &program.types[1];
    assert_eq!(
        plan(owner, ctors(owner)[0]).unwrap_err(),
        Error::MissingOriginalConstructor
    );
}

#[test]
fn embedded_writes_cannot_hide_inside_mutable_statements_or_final_rhs() {
    for source in [
        "class P { final int x; int y; P(){y=(x=1);} }",
        "class P { final int x,y; P(){x=(y=1);} }",
        "class P { final int x; int y=(x=1); P(){} }",
    ] {
        let program = bound(source);
        let owner = &program.types[0];
        assert_eq!(
            plan(owner, ctors(owner)[0]).unwrap_err(),
            Error::UnsupportedSyntax,
            "{source}"
        );
    }
}

#[test]
fn modified_parameters_require_a_shared_frame_across_a_final_store_cut() {
    let program = bound("class P { final int x; P(int x){x=2;this.x=x;} }");
    let owner = &program.types[0];
    assert_eq!(
        plan(owner, ctors(owner)[0]).unwrap_err(),
        Error::ParameterAcrossFinalStore
    );
}

#[test]
fn initializer_blocks_require_the_exact_original_owner() {
    let mut program = bound("class A {int n; {n=1;} A(){}} class B {int n; {n=2;} B(){}}");
    let block = program.types[0]
        .members
        .iter()
        .find(|member| matches!(member, Member::InstanceInitializer(_)))
        .unwrap()
        .clone();
    program.types[1]
        .members
        .retain(|member| !matches!(member, Member::InstanceInitializer(_)));
    program.types[1].members.push(block);
    let owner = &program.types[1];
    assert_eq!(
        plan(owner, ctors(owner)[0]).unwrap_err(),
        Error::MissingOriginalInitializer
    );
}

#[test]
fn implicit_default_owner_uses_the_same_initializer_action_inventory() {
    let program = bound("class P {final int x; {x=7;} }");
    let owner = &program.types[0];
    assert!(ctors(owner).is_empty());
    let initializer = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::InstanceInitializer(initializer) => Some(initializer),
            _ => None,
        })
        .unwrap();
    let actions = initializer_actions(owner, initializer).unwrap();
    assert!(
        matches!(actions.as_slice(), [Action::FinalStore { phase: Phase::Initializers, field, .. }] if field.name=="x")
    );
    let copy = initializer.clone();
    assert_eq!(
        initializer_actions(owner, &copy).unwrap_err(),
        Error::MissingOriginalInitializer
    );
}

#[test]
fn deferred_callable_writes_are_not_executed_constructor_actions() {
    let program = bound("class P { final int x; int n; Runnable task; P(){task=()->{n++;};x=1;} }");
    let owner = &program.types[0];
    let planned = plan(owner, ctors(owner)[0]).unwrap();
    assert!(matches!(
        planned.actions(),
        [Action::Statements { .. }, Action::FinalStore { .. }]
    ));
}

#[test]
#[ignore = "requires explicit untouched Commons CLI 1.9.0 source checkout"]
fn actual_option_constructor_actions_keep_both_final_stores_and_delegation() {
    let root = std::path::PathBuf::from(
        std::env::var_os("JAVA2RUST_COMMONS_CLI_SOURCE")
            .expect("explicit separately guarded CLI pin"),
    );
    let source =
        std::fs::read_to_string(root.join("src/main/java/org/apache/commons/cli/Option.java"))
            .unwrap();
    let program = bound(&source);
    let owner = program
        .types
        .iter()
        .find(|owner| owner.name == "Option")
        .unwrap();
    let constructors = ctors(owner);
    assert_eq!(constructors.len(), 4);
    let mut terminals = 0;
    let mut delegates = 0;
    for declaration in constructors {
        let planned = plan(owner, declaration).unwrap();
        if matches!(
            planned.chain(),
            ConstructorChainEntry::Explicit {
                kind: crate::java_ir::ConstructorInvocationKind::This,
                ..
            }
        ) {
            delegates += 1;
            assert!(planned.actions().is_empty());
        } else {
            terminals += 1;
            let initializers = planned
                .actions()
                .iter()
                .filter_map(|action| match action {
                    Action::FieldInitializer { field, .. } => Some(field.name.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                initializers,
                ["argCount", "type", "values"].map(crate::parser::expression_identifier_name)
            );
            let stores = planned
                .actions()
                .iter()
                .filter_map(|action| match action {
                    Action::FinalStore { field, .. } => Some(
                        field
                            .original_type_use
                            .as_ref()
                            .unwrap()
                            .declaration()
                            .original_name(),
                    ),
                    _ => None,
                })
                .collect::<Vec<_>>();
            if declaration.params.len() == 1 {
                assert_eq!(stores, ["option", "deprecated"]);
            } else {
                assert_eq!(stores, ["deprecated", "option"]);
            }
        }
    }
    assert_eq!((terminals, delegates), (2, 2));
}

#[test]
fn parameter_unary_update_stays_in_one_original_constructor_action() {
    let program = bound("class P {int value;P(int value){value++;this.value=value;}}");
    let owner = &program.types[0];
    let ctor = ctors(owner)[0];
    let planned = plan(owner, ctor).unwrap();
    let [
        Action::Statements {
            phase: Phase::Body,
            statements,
        },
    ] = planned.actions()
    else {
        panic!("one complete parameter frame: {:?}", planned.actions())
    };
    assert_eq!(statements.len(), 2);
    assert!(std::ptr::eq(
        statements.as_ptr(),
        ctor.body.as_ref().unwrap().statements.as_ptr()
    ));
}
#[test]
fn unary_modified_constructor_parameter_cannot_cross_any_final_store_cut() {
    for source in [
        "class P {final int key;P(int value){value++;key=value;}}",
        "class P {final int key;P(int value){key=value++;}}",
        "class P {final int key;final int tail;P(int value){key=value;value++;tail=value;}}",
        "class P {final int key;P(int value){if(value>0){++value;}key=value;}}",
    ] {
        let program = bound(source);
        let owner = &program.types[0];
        assert_eq!(
            plan(owner, ctors(owner)[0]).unwrap_err(),
            Error::ParameterAcrossFinalStore,
            "{source}"
        );
    }
}
#[test]
fn own_mutable_field_updates_surround_initializer_final_store_without_moving_nodes() {
    let program =
        bound("class P {int value;final int initFinal;{value++;initFinal=3;value++;}P(){}}");
    let owner = &program.types[0];
    let initializer = owner
        .members
        .iter()
        .find_map(|member| {
            if let Member::InstanceInitializer(block) = member {
                Some(block)
            } else {
                None
            }
        })
        .unwrap();
    let actions = initializer_actions(owner, initializer).unwrap();
    assert!(
        matches!(&actions[..],[Action::Statements{phase:Phase::Initializers,..},Action::FinalStore{phase:Phase::Initializers,field,..},Action::Statements{phase:Phase::Initializers,..}]if field.original_type_use.as_ref().unwrap().declaration().original_name()=="initFinal")
    );
    let planned = plan(owner, ctors(owner)[0]).unwrap();
    assert_eq!(planned.actions().len(), 3);
    let Action::Statements { statements, .. } = &actions[0] else {
        panic!()
    };
    assert!(std::ptr::eq(
        statements.as_ptr(),
        initializer.frame.body.as_ref().unwrap().statements.as_ptr()
    ));
}
#[test]
fn final_unknown_and_hidden_nested_update_locations_remain_unsupported() {
    for source in [
        "class P {final int key=1;P(){key++;}}",
        "class P {final int key=1;P(){++this.key;}}",
        "class P {final int key;final int other=1;P(){key=other++;}}",
        "class P {final int key=1;int copy=key++;P(){}}",
        "class P {final int[] data={1};final int key=0;P(){data[key++]++;}}",
        "class P {int value;P(P other){other.value++;}}",
        "class P {P(){unknown++;}}",
        "class P {P(){final int local=1;local++;}}",
        "class P {final int value=0;P(){{int value=1;this.value++;}}}",
    ] {
        let program = bound(source);
        let owner = &program.types[0];
        assert_eq!(
            plan(owner, ctors(owner)[0]).unwrap_err(),
            Error::UnsupportedSyntax,
            "{source}"
        );
    }
}
#[test]
fn scoped_mutable_locals_and_array_contents_do_not_rebind_final_fields() {
    for source in [
        "class P {final int value=0;P(){{int value=1;value++;}}}",
        "class P {final int[] data={1};P(){data[0]++;}}",
        "class P {P(){for(int i=0;i<1;i++) {int local=0;local++;}}}",
        "class P {int value;int copy=value++;P(int value){}}",
    ] {
        let program = bound(source);
        let owner = &program.types[0];
        assert!(plan(owner, ctors(owner)[0]).is_ok(), "{source}");
    }
}

#[test]
fn parameter_writes_after_last_final_store_keep_one_terminal_callback_frame() {
    for (source, suffix_length) in [
        ("class P {final Object kept;int value;P(int value){this.kept=this;value++;this.value=value;}}", 2),
        ("class P {final int key;final int tail;int value;P(int value){key=value;tail=value;value++;this.value=value;}}", 2),
        ("class P {final int key;int value;P(int value){key=value;value=3;this.value=value;}}", 2),
        // Former blanket-rejection case: its only parameter write is terminal.
        ("class P {final int key;P(int value){key=value;value++;}}", 1),
    ] {
        let program=bound(source);
        let owner=&program.types[0];
        let constructor=ctors(owner)[0];
        let planned=plan(owner,constructor).unwrap();
        let Some(Action::Statements{phase:Phase::Body,statements})=planned.actions().last() else{panic!("terminal original statements: {:?}",planned.actions())};
        let body=&constructor.body.as_ref().unwrap().statements;
        assert_eq!(statements.len(),suffix_length,"{source}");
        assert!(std::ptr::eq(statements.as_ptr(),body[body.len()-suffix_length..].as_ptr()),"terminal mutation and read must remain one borrowed original slice: {source}");
        assert!(planned.actions()[..planned.actions().len()-1].iter().all(|action|matches!(action,Action::FinalStore{..})),"{source}");
    }
}
