use super::*;

fn prepared(source: &str) -> crate::BatchTranslationContextBuild {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
        &mut parsed.program,
        source,
    )])
    .unwrap();
    crate::prepare_program_after_parse(&mut parsed.program, source);
    {
        let mut units = vec![&mut parsed.program];
        crate::qualify_duplicate_program_type_names(&mut units);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units {
            binders.normalize(unit);
        }
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let program = parsed.program;
    let prepared = receipt
        .seal_prepared(
            &program,
            &[&program],
            crate::original_string_type_binding::PreparedNamespaceMerge::Empty,
        )
        .unwrap();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&program);
    let external = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    crate::build_batch_translation_context(
        program,
        Program::default(),
        true,
        &external,
        &emission,
        None,
        std::time::Instant::now(),
        Some(prepared),
    )
}
fn owner<'a>(p: &'a Program, canonical: &str) -> &'a TypeDecl {
    types(p)
        .into_iter()
        .find(|t| {
            t.source_names
                .as_ref()
                .is_some_and(|n| n.canonical == canonical)
        })
        .unwrap()
}

#[test]
fn selected_parent_publication_demands_original_child_header_before_signatures_and_rejects_stale_body()
 {
    let build = prepared(
        "class Host {static Parent saved;static int observed;static class Parent {int initial=read();Parent(){saved=this;observed=read();}int read(){return -1;}}static class Child extends Parent {int value=7;{value=9;}Child(){super();}int read(){return value;}}static class Other {}}",
    );
    let c = &build.context;
    let p = &c.support_program;
    let child = owner(p, "Host.Child");
    let parent = owner(p, "Host.Parent");
    assert!(
        !c.semantic.facts.constructor_self_escapes_for(&child.name),
        "derived birth must not forge a direct escape fact"
    );
    assert!(
        c.representations
            .construction_header_birth(child, &c.semantic.facts, p)
    );
    assert!(
        c.representations
            .construction_replay_parents(child, &c.semantic.facts, p)
            .unwrap()
            .contains(&parent.name)
    );
    let placement = c.representations.storage_placement_for(&child.name);
    assert!(
        placement.shared() && placement.interior_mutable() && placement.sync(),
        "static Parent view requires the same synchronized Child header"
    );
    assert!(
        c.representations
            .source_hierarchy_carrier_parts_for_target(&parent.name, &child.name)
            .is_some()
    );
    let actual = crate::shape_projection::project_java_value_shape(
        Some(&c.representations),
        JavaType::Named {
            name: child.name.clone(),
            args: vec![],
        },
    );
    let target = crate::shape_projection::project_java_value_shape(
        Some(&c.representations),
        JavaType::Named {
            name: parent.name.clone(),
            args: vec![],
        },
    );
    assert!(
        c.representations
            .source_existing_parent_payload_constructor(&actual, &target, &c.semantic.facts, p)
            .is_some()
    );
    let mut stale = p.clone();
    fn change(types: &mut [TypeDecl], name: &str) {
        for t in types {
            if t.name == name {
                for m in &mut t.members {
                    if let Member::Constructor(c) = m {
                        c.body.as_mut().unwrap().statements.clear();
                    }
                }
            }
            for m in &mut t.members {
                if let Member::Type(n) = m {
                    change(std::slice::from_mut(n), name);
                }
            }
        }
    }
    change(&mut stale.types, &parent.name);
    assert!(
        !c.representations
            .construction_header_birth(child, &c.semantic.facts, &stale),
        "same owner identities cannot renew a changed construction-body lease"
    );
    let mut changed_family = p.clone();
    fn new_edge(types: &mut [TypeDecl], parent: &str) {
        for t in types {
            if t.source_names
                .as_ref()
                .is_some_and(|n| n.canonical == "Host.Other")
            {
                t.extends = Some(parent.into());
            }
            for m in &mut t.members {
                if let Member::Type(n) = m {
                    new_edge(std::slice::from_mut(n), parent);
                }
            }
        }
    }
    new_edge(&mut changed_family.types, &parent.name);
    assert!(
        !c.representations
            .construction_header_birth(child, &c.semantic.facts, &changed_family),
        "unchanged existing family snapshots cannot renew a changed global superclass inventory"
    );
    let mut overridden = c.semantic.facts.clone();
    overridden
        .hierarchy_overrides
        .push(crate::facts::HierarchyOverride {
            type_name: parent.name.clone(),
            strategy: crate::facts::HierarchyStrategy::ConcreteStruct,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(
        !c.representations
            .construction_header_birth(child, &overridden, p)
    );
}

#[test]
fn selected_implicit_super_replay_keeps_payload_mode_and_real_parent_effect_without_header_demand()
{
    let build = prepared(
        "class Parent {static int calls;Parent(){calls++;throw new IllegalStateException();}}class Child extends Parent {}class Grandchild extends Child {}",
    );
    let c = &build.context;
    let p = &c.support_program;
    for name in ["Child", "Grandchild"] {
        let child = owner(p, name);
        assert!(
            c.representations
                .construction_replay_parents(child, &c.semantic.facts, p)
                .is_some(),
            "implicit super must execute real ancestor phases"
        );
        assert!(
            !c.representations
                .construction_header_birth(child, &c.semantic.facts, p),
            "fallibility alone does not require early header publication"
        );
    }
}

#[test]
fn unsupported_field_deferred_execution_declines_replay() {
    // These are genuine source operation boundaries, not missing-name guesses.
    let deferred = crate::parser::parse_java_source(
        "class P {int x=call(()->1);static int call(java.util.function.IntSupplier f){return f.getAsInt();}}",
    );
    assert!(!deferred.diagnostics.has_errors());
    let field = deferred.program.types[0]
        .members
        .iter()
        .find_map(|m| {
            if let Member::Field(f) = m {
                Some(f)
            } else {
                None
            }
        })
        .unwrap();
    assert!(
        !expression_supported(field.initializer.as_ref().unwrap()),
        "field initializers need the same deferred-operation gate as blocks"
    );
    for expression in ["1/zero()", "values[0]", "(Integer)null", "other.value"] {
        let parsed = crate::parser::parse_java_source(&format!(
            "class Boundary {{int value={expression};}}"
        ));
        let Member::Field(field) = &parsed.program.types[0].members[0] else {
            panic!("field")
        };
        assert!(
            !expression_supported(field.initializer.as_ref().unwrap()),
            "unproved intrinsic field effect: {expression}"
        );
    }
    let native =
        prepared("class Parent {int value=Math.floorDiv(1,0);}class Child extends Parent{}");
    let native_context = &native.context;
    assert!(
        native_context
            .representations
            .construction_replay_parents(
                owner(&native_context.support_program, "Child"),
                &native_context.semantic.facts,
                &native_context.support_program
            )
            .is_none(),
        "native primitive signature is not a source effect body"
    );
}

#[test]
fn private_ancestor_calls_keep_their_lexical_owner_in_implicit_child_construction() {
    let source = "
        class Host {
            static class Parent {
                int state = 3;
                Parent() { updateHidden(); this.updateHidden(); }
                private void updateHidden() { state = state * 10 + 4; }
            }
            static final class Child extends Parent {
                int observed;
                { observed = state + 1; }
                void updateHidden() { state = 99; }
            }
        }";
    let build = prepared(source);
    let context = &build.context;
    let program = &context.support_program;
    let child = owner(program, "Host.Child");
    let parent = owner(program, "Host.Parent");
    assert!(sole_zeroarg_constructor(child).is_some_and(|constructor| constructor.is_none()));
    assert!(context.representations.construction_header_birth(
        child, &context.semantic.facts, program
    ));
    assert_eq!(
        context.representations
            .construction_replay_parents(child, &context.semantic.facts, program)
            .expect("exact lexical ancestor replay"),
        [parent.name.clone()]
    );
}

#[test]
fn ordinary_native_buffer_call_in_final_sibling_preserves_constructor_replay() {
    let build = prepared(r#"
        import java.nio.ByteBuffer;
        class Host {
            static class Parent {
                int state;
                Parent() { write(); }
                private void write() { state = 3; }
            }
            static final class Noisy extends Parent {
                int after(ByteBuffer buffer) { return buffer.position(); }
            }
            static final class Quiet extends Parent {}
        }
    "#);
    let context = &build.context;
    let program = &context.support_program;
    let parent = owner(program, "Host.Parent");
    let noisy = owner(program, "Host.Noisy");
    let method = noisy.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == "after" => Some(method),
        _ => None,
    }).expect("actual ordinary method");
    assert!(matches!(
        method.body.as_ref().unwrap().statements.as_slice(),
        [Stmt::Return(Some(Expr::Call { name, resolved: None, .. }))] if name == "position"
    ));

    for name in ["Host.Noisy", "Host.Quiet"] {
        let child = owner(program, name);
        assert!(context.representations.construction_header_birth(
            child, &context.semantic.facts, program,
        ), "{name}");
        assert_eq!(
            context.representations.construction_replay_parents(
                child, &context.semantic.facts, program,
            ).expect("actual lexical ancestor replay"),
            [parent.name.clone()],
        );
    }
}

#[test]
fn static_only_parent_initialization_is_real_replay_demand() {
    let build = prepared(
        "class H{static int hits;}class Parent{static{H.hits++;}}class Child extends Parent{}",
    );
    let c = &build.context;
    let child = owner(&c.support_program, "Child");
    assert!(
        c.representations
            .construction_replay_parents(child, &c.semantic.facts, &c.support_program)
            .is_some()
    );
    assert!(!c.representations.construction_header_birth(
        child,
        &c.semantic.facts,
        &c.support_program
    ));
}

#[test]
fn owned_initializer_native_collection_calls_keep_real_unresolved_metadata_and_exact_scope() {
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    use std::{path::PathBuf, sync::Arc};
    let source = "import java.util.HashSet; class Host { static class Parent { static Parent saved; int base; { HashSet<String> values=new HashSet<>(); values.add(\"same\"); base=values.size(); } Parent(){saved=this;} } static class Child extends Parent {int value=7;} }";
    let root = std::env::temp_dir().join(format!("construction-native-scope-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("Host.java");
    std::fs::write(&path, source).unwrap();
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("owned"),
    }).unwrap());
    let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut parsed.program, source)],
        Some(crate::original_string_type_binding::OriginalTypeContextBinding { context: &context, units: &identities }),
    ).unwrap();
    crate::prepare_program_after_parse(&mut parsed.program, source);
    {
        let mut units=vec![&mut parsed.program];
        crate::qualify_duplicate_program_type_names(&mut units);
        let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units {binders.normalize(unit);}
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let program=parsed.program;
    let prepared=receipt.seal_prepared(&program,&[&program],crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&program);
    let external=crate::effective_external_facts_with_stdlib(&FactSet::default(),None);
    let build=crate::build_batch_translation_context(program,Program::default(),true,&external,&emission,None,std::time::Instant::now(),Some(prepared));
    let current=&build.context.support_program;
    let parent=owner(current,"Host.Parent");
    let init=parent.members.iter().find_map(|member|match member{Member::InstanceInitializer(init)=>Some(init),_=>None}).unwrap();
    let symbols=&build.context.source_symbols;
    let mut env=symbols.construction_initializer_type_env(parent,init,current).expect("actual current initializer environment");
    let mut targets=Vec::new();
    for statement in &init.body().statements {
        let expressions=match statement {
            Stmt::VarDecl{initializer:Some(expr),..}|Stmt::Expr(expr)=>vec![expr],
            Stmt::Assign{target,value}=>vec![target,value],
            _=>panic!("unexpected diagnostic fixture statement"),
        };
        for expression in expressions {crate::semantic_analysis::walk_expr(expression,&mut |expr| {
            if let Expr::Call {receiver,name,args,resolved,..}=expr {
                assert!(resolved.is_none(),"native collection operations must not forge SOURCE invocation receipts");
                let target=crate::call_plan::plan_call_target_with_external_index_and_args(receiver.as_deref(),name,args,resolved.as_ref(),&build.context.semantic.facts,&build.context.semantic.facts.external_lookup_index(),&env);
                assert!(matches!(target,crate::call_plan::CallTargetPlan::NativeCollectionMethod{..}),"{name}: {target:?}");
                targets.push(name.clone());
            }
        });}
        env.learn_stmt(statement);
    }
    assert_eq!(targets,vec!["add","size"]);
    let child=owner(current,"Host.Child");
    let lease=symbols.current_prepared_source_aliases(current).expect("actual full prepared owner lease");
    let aliases=lease.aliases_for(current).unwrap().iter().map(|(a,b)|(a.clone(),b.clone())).collect();
    let mut candidate=plan(current,&build.context.semantic.facts,&aliases);
    assert!(candidate.pending_native.contains_key(&child.name),"native operations create only provisional demand");
    assert!(!candidate.receipts.contains_key(&child.name),"layout demand is never constructor permission");
    let mut provisional=crate::representation::plan_representations_with_prepared_source_aliases(current,&build.context.semantic.facts,Some(&lease));
    assert!(!provisional.construction_header_birth(child,&build.context.semantic.facts,current));
    provisional.complete_construction_headers(current,&build.context.semantic.facts,&crate::signature::SignaturePlan::default());
    assert!(!provisional.construction_header_birth(child,&build.context.semantic.facts,current));
    assert!(provisional.diagnostics_for_program(current).iter().any(|d|d.code()=="unsupported_construction_initializer_operation"),"missing actual locals must emit explicit Unsupported despite provisional hierarchy layout");
    let refused=candidate.complete_native_operations(current,&build.context.semantic.facts,&build.context.representations,&build.context.signatures,symbols.prepared_original_type_replay());
    assert!(refused.is_empty(),"{refused:?}");
    assert!(candidate.receipts.contains_key(&child.name));
    assert!(build.context.representations.construction_header_birth(child,&build.context.semantic.facts,current));
    let mut changed=current.clone();
    fn mutate(types:&mut[TypeDecl]) { for ty in types { for member in &mut ty.members { match member {Member::InstanceInitializer(init)=>init.body_mut().statements.clear(),Member::Type(child)=>mutate(std::slice::from_mut(child)),_=>{}} } } }
    mutate(&mut changed.types);
    let mut stale=plan(current,&build.context.semantic.facts,&aliases);
    assert!(!stale.complete_native_operations(&changed,&build.context.semantic.facts,&build.context.representations,&build.context.signatures,symbols.prepared_original_type_replay()).is_empty());
    assert!(!stale.receipts.contains_key(&child.name));
    let copied=init.clone();
    assert!(symbols.construction_initializer_type_env(parent,&copied,current).is_none(),"detached initializer cannot borrow its copied origin");
    environment.validate_unchanged().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
