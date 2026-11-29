use super::*;
use crate::source_native_sam_view::contracts::{SOURCE, prepared};

fn source_output(slot: &NativeCollectionStorageSlot) -> bool {
    matches!(&slot.root,NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call))
        if call.declaring_type=="Rank"&&call.rust_name=="apply")
        && slot.path.is_empty()
}
fn source_input(slot: &NativeCollectionStorageSlot) -> bool {
    matches!(&slot.root,NativeCollectionStorageRoot::MethodArgument{call,index:0}
        if call.declaring_type=="Rank"&&call.rust_name=="apply")
        && slot.path.is_empty()
}
#[test]
fn owned_source_composition_routes_direct_and_nested_result_domains_to_real_slots() {
    let (program, symbols, facts) = prepared(SOURCE);
    let semantic = crate::semantic_analysis::analyze_program_with_config_and_source_symbols(
        &program,
        &facts,
        &FactSet::default(),
        crate::semantic_analysis::SemanticAnalysisConfig::default(),
        &symbols,
    );
    let owner = program
        .types
        .iter()
        .find(|owner| owner.name == "Probe")
        .unwrap();
    for name in ["before", "after", "nested", "concrete"] {
        let method = owner
            .members
            .iter()
            .find_map(|member| {
                if let Member::Method(method) = member {
                    (method.name == name).then_some(method)
                } else {
                    None
                }
            })
            .unwrap();
        let usage = semantic.usage.source_method_usage(owner, method).unwrap();
        let flows = usage.native_collection_storage_flows();
        if matches!(name, "before" | "concrete") {
            assert!(
                flows.iter().any(|(source, target)| source_output(source)
                    && matches!(target.root, NativeCollectionStorageRoot::Return)
                    && target.path == [1]),
                "SOURCE output lost for {name}: {flows:?}"
            );
            assert!(flows.iter().any(|(source,target)|matches!(&source.root,NativeCollectionStorageRoot::Binding(binding)if binding.name()=="first")&&source.path==[1]&&source_input(target)),"hidden argument-output -> SOURCE-input lost: {flows:?}");
        } else {
            assert!(flows.iter().any(|(source,target)|source_output(source)&&matches!(&target.root,NativeCollectionStorageRoot::Binding(binding)if binding.name()=="last")&&target.path==[0]),"hidden SOURCE-output -> argument-input lost for {name}: {flows:?}");
        }
    }
    let legacy = crate::semantic_analysis::analyze_program(&program, &facts, &FactSet::default());
    assert!(
        legacy.usage.source_sam_views.is_empty(),
        "raw symbol rebuilding cannot create owned selection"
    );
}
#[test]
fn literal_lambda_composition_uses_original_bindings_and_body_result_targets() {
    let different_input = SOURCE.replace(
        "static Function<double[],double[]> literal(Rank ranking){return ranking.compose((double[] x)->{return x;}).andThen((double[] y)->y);}",
        "static Function<int[],double[]> literal(Rank ranking){return ranking.compose((int[] x)->{double[] made=new double[x.length];return made;}).andThen((double[] y)->y);}",
    );
    assert_ne!(
        different_input, SOURCE,
        "actual distinct V/T/R Java control"
    );
    for source in [SOURCE, different_input.as_str()] {
        let (program, symbols, facts) = prepared(source);
        let usage = analyze_usage_with_facts_and_source_symbols(&program, &facts, &symbols);
        let owner = program
            .types
            .iter()
            .find(|owner| owner.name == "Probe")
            .unwrap();
        let method = owner
            .members
            .iter()
            .find_map(|member| {
                if let Member::Method(method) = member {
                    (method.name == "literal").then_some(method)
                } else {
                    None
                }
            })
            .unwrap();
        let body = usage.source_method_usage(owner, method).unwrap();
        let Stmt::Return(Some(expression)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("original literal composition return")
        };
        let mut types = TypeEnv::default();
        for parameter in &method.params {
            types.insert_local(parameter.name.clone(), parameter.ty.clone());
        }
        let mut context = UsageAnalysisContext::new(&facts);
        context.program = Some(&program);
        context.source_symbols = Some(symbols);
        context.source_sam_views = usage.source_sam_views.clone();
        let storage_types = native_storage_type_env(&[expression], body, "Probe", &types, &context);
        assert_eq!(
            functional_expr_native_type(
                expression,
                Some(&method.return_type),
                body,
                "Probe",
                &storage_types,
                &context
            ),
            Some(method.return_type.clone()),
            "typed compose V must survive the nested andThen result, independently of R",
        );
        let Expr::Call {
            receiver: Some(inner),
            ..
        } = expression
        else {
            panic!("outer andThen");
        };
        assert_eq!(
            functional_expr_native_type(inner, None, body, "Probe", &storage_types, &context),
            Some(method.return_type.clone()),
            "inner compose must derive V from the written lambda input and T/R from the receiver",
        );
        for missing_type in [true, false] {
            let mut unproved = inner.as_ref().clone();
            let Expr::Call { args, .. } = &mut unproved else {
                panic!("inner compose");
            };
            let Expr::Lambda { params, .. } = &mut args[0] else {
                panic!("written before lambda");
            };
            if missing_type {
                params[0].ty = None;
            } else {
                params[0].binding = None;
            }
            assert!(
                functional_expr_native_type(
                    &unproved,
                    None,
                    body,
                    "Probe",
                    &storage_types,
                    &context
                )
                .is_none(),
                "missing written input type or original binding must not invent V"
            );
        }
        assert!(body.native_collection_storage_flows().iter().any(|(source,target)|source_output(source)
        &&matches!(&target.root,NativeCollectionStorageRoot::Binding(binding)if binding.name()=="y")),"SOURCE result must enter actual after lambda parameter: {:?}",body.native_collection_storage_flows());
        let Expr::Call { args, .. } = inner.as_ref() else {
            panic!("actual before call");
        };
        let Expr::Lambda {
            body: before_body, ..
        } = &args[0]
        else {
            panic!("actual before lambda");
        };
        // analyze_lambda_body consumes this temporary annotation; method
        // finalization clears any remaining entries. Delivery evidence is the
        // stable body-result edge emitted while that annotation was active.
        assert!(body.callback_value_domains.is_empty());
        let LambdaBody::Block(before_block) = before_body else {
            panic!("written before body");
        };
        let Stmt::Return(Some(Expr::Var(returned_name, _))) =
            before_block.statements.last().unwrap()
        else {
            panic!("actual before result binding");
        };
        let Expr::Lambda {
            params: before_parameters,
            ..
        } = &args[0]
        else {
            unreachable!()
        };
        let returned_binding = before_parameters
            .iter()
            .find(|parameter| &parameter.name == returned_name)
            .and_then(|parameter| parameter.binding.as_ref())
            .or_else(|| {
                before_block
                    .statements
                    .iter()
                    .find_map(|statement| match statement {
                        Stmt::VarDecl {
                            name,
                            binding,
                            initializer: Some(Expr::ArrayCreation { .. }),
                            ..
                        } if name == returned_name => binding.as_ref(),
                        _ => None,
                    })
            })
            .expect("actual parameter or fresh array local result identity");
        let double_array = JavaType::Array(Box::new(JavaType::Primitive(
            crate::java_ir::PrimitiveType::Double,
        )));
        assert!(
            body.native_collection_storage_flows()
                .iter()
                .any(|(produced, target)| produced.root
                    == NativeCollectionStorageRoot::Binding(returned_binding.clone())
                    && produced.path.is_empty()
                    && produced.ty == double_array
                    && source_input(target)),
            "actual before-body result must enter exact SOURCE apply input: {:?}",
            body.native_collection_storage_flows()
        );
        let input = before_parameters[0].binding.as_ref().unwrap();
        assert!(
            body.native_collection_storage_flows()
                .iter()
                .any(
                    |(source, target)| matches!(source.root, NativeCollectionStorageRoot::Return)
                        && source.path == [0]
                        && target.root == NativeCollectionStorageRoot::Binding(input.clone())
                        && source.ty == before_parameters[0].ty.clone().unwrap()
                ),
            "fresh callback input must retain V, independently of SOURCE input T"
        );
        assert!(body.native_collection_storage_flows().iter().any(|(source, target)|
            matches!(&source.root, NativeCollectionStorageRoot::Binding(binding) if binding.name() == "y")
                && matches!(target.root, NativeCollectionStorageRoot::Return) && target.path == [1]
                && target.ty == double_array), "after-body result must enter actual outer output");

        let aliases = context
            .source_symbols
            .as_ref()
            .unwrap()
            .current_prepared_source_aliases(&program)
            .unwrap();
        let mut solved_facts = facts.clone();
        solved_facts.storage_strategies =
            crate::storage_strategy::plan_storage_strategies_from_facts(
                &program,
                &usage,
                &solved_facts,
            );
        let representations =
            crate::representation::plan_representations_with_prepared_source_aliases(
                &program,
                &solved_facts,
                Some(&aliases),
            );
        let solved = crate::signature::solve_signatures_with_facts(
            &program,
            &representations,
            &usage,
            &solved_facts,
        );
        let consumer = solved
            .method_arg_shape_by_rust_name("Rank", "apply", 0)
            .unwrap();
        assert!(
            consumer.native_allocation.shared(),
            "body result, including fresh double[] birth, needs actual retained SOURCE consumer ABI: {consumer:?}"
        );
    }
}

#[test]
fn recursive_composition_keeps_terminal_environments_and_rolls_back_late_refusal() {
    let (program, symbols, facts) = prepared(SOURCE);
    let usage = analyze_usage_with_facts_and_source_symbols(&program, &facts, &symbols);
    let owner = program
        .types
        .iter()
        .find(|owner| owner.name == "Probe")
        .unwrap();
    let nested = owner
        .members
        .iter()
        .find_map(|member| {
            if let Member::Method(method) = member {
                (method.name == "nested").then_some(method)
            } else {
                None
            }
        })
        .unwrap();
    let body = usage.source_method_usage(owner, nested).unwrap();
    for name in ["ranking", "first", "last"] {
        assert!(body.native_callback_environment_domains.iter().any(|(source,target)|
            matches!(&source.root,NativeCollectionStorageRoot::Binding(binding)if binding.name()==name)
                &&matches!(target.root,NativeCollectionStorageRoot::Return)&&target.path.is_empty()),
            "terminal capture {name} must reach outer stored callback: {:?}",body.native_callback_environment_domains);
    }
    let fresh = owner
        .members
        .iter()
        .find_map(|member| {
            if let Member::Method(method) = member {
                (method.name == "fresh").then_some(method)
            } else {
                None
            }
        })
        .unwrap();
    assert!(
        usage
            .source_method_usage(owner, fresh)
            .unwrap()
            .native_collection_storage_flows
            .iter()
            .any(|(source, target)| source_output(source)
                && matches!(target.root, NativeCollectionStorageRoot::Return)
                && target.path == [1]),
        "fresh SOURCE provider still has real invocation endpoints without fake environment storage"
    );
    let method = owner
        .members
        .iter()
        .find_map(|member| {
            if let Member::Method(method) = member {
                (method.name == "choice").then_some(method)
            } else {
                None
            }
        })
        .unwrap();
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("original return")
    };
    let before = usage.source_method_usage(owner, method).unwrap().clone();
    let mut after = before.clone();
    let mut types = TypeEnv::default();
    for param in &method.params {
        types.insert_local(param.name.clone(), param.ty.clone());
    }
    let mut context = UsageAnalysisContext::new(&facts);
    context.program = Some(&program);
    context.source_symbols = Some(symbols);
    context.source_sam_views = usage.source_sam_views.clone();
    let destination = NativeCollectionStorageSlot {
        root: NativeCollectionStorageRoot::Return,
        path: vec![],
        ty: method.return_type.clone(),
        root_ty: method.return_type.clone(),
    };
    assert!(
        !record_recursive_composition_storage(
            expr,
            Some(&destination),
            &mut after,
            "Probe",
            &types,
            &context
        ),
        "unproved ternary argument endpoint must decline instead of inventing a storage root"
    );
    assert_eq!(
        after, before,
        "late refusal must preserve ALL incoming usage products"
    );
}

fn ephemeral_source() -> String {
    SOURCE.replace("class Probe {", r#"class Probe {
 static Function<double[],double[]> ROOT;
 static Rank sourceValue;
 static Function<double[],double[]> receiver(){return ROOT;}
 static Rank sourceReceiver(){return sourceValue;}
 static Function<double[],double[]> argument(){return null;}
 static void ephemeral(Rank ranking,Function<double[],double[]> after,double[] data){
  ROOT=ranking;sourceValue=ranking;
  Function<double[],double[]> beforeAbsent=(double[] values)->{return null;};
  ROOT.compose(beforeAbsent).andThen(after).apply(data);
  receiver().andThen(argument());
  sourceReceiver().andThen(argument());
 }
 static double[] terminal(Rank ranking,Function<double[],double[]> before,Function<double[],double[]> after,double[] data){
  return ranking.compose(before).andThen(after).apply(data);
 }
"#)
}

#[test]
fn ephemeral_composition_links_nested_and_discarded_real_invocation_domains() {
    let source = ephemeral_source();
    let (program, symbols, facts) = prepared(&source);
    let usage = analyze_usage_with_facts_and_source_symbols(&program, &facts, &symbols);
    let owner = program
        .types
        .iter()
        .find(|owner| owner.name == "Probe")
        .unwrap();
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "ephemeral" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = usage.source_method_usage(owner, method).unwrap();
    // The prepared body can nest declarations in blocks and normalize their
    // spelling. This fixture has one callback local; retain its declaration ID.
    let mut callback_bindings = Vec::new();
    crate::semantic_analysis::walk_block_stmts(method.body.as_ref().unwrap(), &mut |statement| {
        if let Stmt::VarDecl { binding: Some(binding), .. } = statement {
            callback_bindings.push(binding.clone());
        }
    });
    assert_eq!(callback_bindings.len(), 1, "one original callback declaration");
    let before_binding = &callback_bindings[0];
    let data_binding = method
        .params
        .iter()
        .find(|parameter| parameter.source_name == "data")
        .and_then(|parameter| parameter.binding.as_ref())
        .expect("original data parameter binding");
    let flows = body.native_collection_storage_flows();
    let result_of = |slot: &NativeCollectionStorageSlot, name: &str, path: &[usize]| {
        matches!(&slot.root,
        NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call))if call.declaring_type=="Probe"&&call.rust_name==name)
            && slot.path == path
    };
    assert!(
        flows
            .iter()
            .any(|(source, target)| result_of(source, "receiver", &[1])
                && result_of(target, "argument", &[0])),
        "discarded native getter composition must preserve hidden output/input: {flows:?}"
    );
    assert!(
        flows
            .iter()
            .any(|(source, target)| source_output(source) && result_of(target, "argument", &[0])),
        "discarded SOURCE getter composition must preserve real apply result/input: {flows:?}"
    );
    assert!(
        flows.iter().any(|(source, target)| source.root
            == NativeCollectionStorageRoot::Binding(data_binding.clone())
            && target.root == NativeCollectionStorageRoot::Binding(before_binding.clone())
            && target.path == [0]),
        "terminal invocation must deliver actual array into underlying before input: {flows:?}"
    );
    assert!(
        flows.iter().any(|(source, target)| source.root
            == NativeCollectionStorageRoot::Binding(before_binding.clone())
            && source.path == [1]
            && matches!(
                &target.root,
                NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::Field { .. })
            )
            && target.path == [0]),
        "nullable before-body output must reach real receiver input: {flows:?}"
    );
    assert!(
        body.callback_value_domains.is_empty(),
        "body annotations are consumed, not persistent result roots"
    );
    assert!(
        !body
            .native_callback_environment_domains
            .iter()
            .any(|(_, target)| matches!(target.root, NativeCollectionStorageRoot::Return)),
        "discarded expressions must not invent stored callback environments"
    );
    let mut solved_facts = facts.clone();
    solved_facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
        &program,
        &usage,
        &solved_facts,
    );
    let aliases = symbols.current_prepared_source_aliases(&program).unwrap();
    let representations = crate::representation::plan_representations_with_prepared_source_aliases(
        &program,
        &solved_facts,
        Some(&aliases),
    );
    let plan = crate::signature::solve_signatures_with_facts(
        &program,
        &representations,
        &usage,
        &solved_facts,
    );
    let argument = plan
        .method_return_shape_by_rust_name("Probe", "argument")
        .unwrap();
    assert!(
        argument
            .nested_native_allocations
            .iter()
            .any(|(path, placement)| path == &[0] && placement.shared() && placement.sync()),
        "discarded getter's actual input ABI must join the synchronized receiver output: {argument:?}"
    );
}

#[test]
fn ephemeral_terminal_invocation_projects_real_input_and_return_without_callback_root_alias() {
    let source = ephemeral_source();
    let (program, symbols, facts) = prepared(&source);
    let usage = analyze_usage_with_facts_and_source_symbols(&program, &facts, &symbols);
    let owner = program
        .types
        .iter()
        .find(|owner| owner.name == "Probe")
        .unwrap();
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "terminal" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = usage.source_method_usage(owner, method).unwrap();
    let flows = body.native_collection_storage_flows();
    assert!(flows.iter().any(|(source,target)|
        matches!(&source.root,NativeCollectionStorageRoot::Binding(binding)if binding.name()=="data")
            &&matches!(&target.root,NativeCollectionStorageRoot::Binding(binding)if binding.name()=="before")&&target.path==[0]),"{flows:?}");
    assert!(flows.iter().any(|(source,target)|
        matches!(&source.root,NativeCollectionStorageRoot::Binding(binding)if binding.name()=="after")&&source.path==[1]
            &&matches!(target.root,NativeCollectionStorageRoot::Return)&&target.path.is_empty()),"{flows:?}");
    assert!(
        body.native_callback_environment_domains.is_empty(),
        "returning an invocation result does not retain a fresh callback in that array"
    );
    let Stmt::Return(Some(Expr::Call {
        receiver: Some(composition),
        ..
    })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual terminal invocation");
    };
    let mut replaced = facts.clone();
    replaced
        .external_rust_result_facts
        .push(crate::facts::ExternalRustResultFact {
            receiver_type: Some("java.util.function.Function".into()),
            method_name: "compose".into(),
            arg_count: Some(1),
            returns_result: true,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let mut types = TypeEnv::default();
    for parameter in &method.params {
        types.insert_local(parameter.name.clone(), parameter.ty.clone());
    }
    let mut context = UsageAnalysisContext::new(&replaced);
    context.program = Some(&program);
    context.source_symbols = Some(symbols);
    context.source_sam_views = usage.source_sam_views.clone();
    let mut after = body.clone();
    assert!(!record_recursive_composition_storage(
        composition,
        None,
        &mut after,
        "Probe",
        &types,
        &context
    ));
    assert_eq!(
        after, *body,
        "selected replacement refusal must preserve all existing facts"
    );
    // Adversarial declaration metadata remains internally consistent after
    // changing its owner. Consistency/backend vetoes alone cannot authorize
    // a String method as Function's native operation. This negative metadata
    // is never used to manufacture a successful Java invocation.
    let rank = JavaType::Named {
        name: "Rank".into(),
        args: vec![],
    };
    let selected = usage.source_sam_view(&rank, &[], &program, &facts).unwrap();
    let native = selected.declaring_parent_type("compose").unwrap();
    for operation in ["compose", "apply"] {
        let mut wrong = selected.contract_call().clone();
        wrong.declaring_type = "java.lang.String".into();
        wrong.rust_name = operation.into();
        assert!(wrong.invocation_is_consistent());
        assert!(
            functional_actual_default_call(Some(&wrong), operation, 1, &context),
            "the old veto-only boundary accepts this unrelated owner"
        );
        assert!(
            !functional_actual_owner_matches(Some(&wrong), &[&native]),
            "only the selected native owner/declaring ancestor can publish domains"
        );
    }
}
