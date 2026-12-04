use super::*;

#[test]
fn prepared_inherited_text_call_uses_the_actual_owning_companion() {
    let batch = super::super::native_path_original_contracts::prepared_original_batch(vec![(
        "NativeObjectSuperTextProbe.java",
        include_str!("../tests/fixtures/native_object_super_text/NativeObjectSuperTextProbe.java"),
    )]);
    let (ctx, mut env, method) = super::super::native_path_original_contracts::prepared_batch_method(
        batch, "NativeObjectSuperTextProbe", "run",
    );
    let owner = find_context_type_by_key(ctx.program, ctx.current_type.unwrap()).unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    for stmt in &method.body.as_ref().unwrap().statements {
        let body = Block { statements: vec![stmt.clone()] };
        let mut selected = None;
        crate::semantic_analysis::walk_block_exprs(&body, &mut |expr| {
            if let Expr::Call { receiver: Some(receiver), name, .. } = expr
                && matches!(receiver.as_ref(), Expr::Var(name, _) if name == "child")
                && name == "toString"
            { selected = Some(expr.clone()); }
        });
        if let Some(expr) = selected {
            let Expr::Call { receiver: Some(receiver), resolved, args, .. } = &expr else { unreachable!() };
            let target = crate::call_plan::plan_call_target_with_external_index_and_args(
                Some(receiver), "toString", args, resolved.as_ref(), ctx.facts,
                ctx.external_index, env.type_env(),
            );
            let contract = shared_outer_handle_companion_receiver_contract(
                &target, Some(receiver), resolved.as_ref(), args, args.len(), &env, ctx,
            );
            assert!(contract.is_some(), "target={target:?}; resolved={resolved:?}; physical={:?}; declared={:?}; closed={}",
                physical_call_value_shape(receiver, &env, ctx),
                source_receiver_declared_java_type(receiver, &env, ctx),
                expr_receiver_uses_closed_enum_dispatch(receiver, &env, ctx));
            let rendered = crate::emit::emit_expr(&lower_expr(&expr, &env, ctx));
            assert!(rendered.contains("NativeObjectSuperTextProbe_Child::to_string_with_outer"), "{rendered}");
            assert!(!rendered.contains("child.to_string("), "{rendered}");
            return;
        }
        crate::expr_shape::learn_stmt_shapes_with_context(
            stmt, &mut env, signature.locals(), ctx.signatures, Some(ctx.expr_shape_context()),
        );
    }
    panic!("original child.toString production-shaped call missing");
}

#[test]
fn unresolved_inherited_call_retains_the_concrete_companion_owner() {
    with_context("package p; class Base { public String toString(){return super.toString();} } class Child extends Base { public int hashCode(){return -1;} }", |ctx| {
        let child = owner(ctx, "Child");
        let receiver = Expr::Var("child".into(), Default::default());
        let target = CallTargetPlan::InstanceReceiver { receiver: &receiver, rust_name: "to_string" };
        let selected = source_instance_method_for_outer_companion_receiver_call(
            &target, &JavaType::Named { name: child.name.clone(), args: vec![] },
            None, Some(&[]), None, 0, ctx,
        ).expect("inherited method selection must not require resolved metadata");
        assert_eq!(selected.emitted_owner.name, child.name);
        assert_eq!(selected.declaring_owner.name, owner(ctx, "Base").name);
        assert_eq!(selected.method.name, "toString");
        assert_eq!(selected.rust_name, "to_string");
    });
}
const SOURCE: &str = include_str!("../tests/fixtures/source_number_access/SourceNumberAccessProbe.java");
fn with_context<R>(source: &str, test: impl FnOnce(LowerCtx<'_>) -> R) -> R {
    with_context_binding(source, None, test)
}
fn with_context_binding<R>(source: &str,
    binding: Option<crate::original_string_type_binding::OriginalTypeContextBinding<'_>>,
    test: impl FnOnce(LowerCtx<'_>) -> R,
) -> R {
    let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
    let mut program=parsed.program;
    let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut program,source)],binding).unwrap();
    crate::prepare_program_after_parse(&mut program,source);
    {let mut units=[&mut program];crate::qualify_duplicate_program_type_names(&mut units);
     let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);binders.normalize(units[0]);crate::resolve::normalize_native_optional_units(&mut units);}
    let prepared=receipt.seal_prepared(&program,&[&program],crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&program);
    let build=crate::build_batch_translation_context(program,Program::default(),true,&crate::effective_external_facts_with_stdlib(&FactSet::default(),None),&emission,None,std::time::Instant::now(),Some(prepared));
    let c=&build.context;let facts=&c.semantic.facts;let index=facts.external_lookup_index();let callable=&c.callable_context;
    let analysis=CallableAnalysis::new(&c.semantic.usage,&callable.exceptions,&callable.fallibility);
    let ctx=LowerCtx{program:&c.support_program,facts,external_index:&index,source_symbols:&c.source_symbols,
        representations:&c.representations,signatures:&c.signatures,callable_analysis:&analysis,call_graph:&callable.call_graph,
        prepared_original_types:callable.prepared_original_types.as_ref(),exceptions:&callable.exceptions,
        support_local_type_program:&c.support_program,source_summary_type_program:&c.summary_program,
        source_emission:&callable.source_emission,context_sources_are_emitted:true,
        ..super::super::tests::lower_test_ctx_with_facts(facts.clone())};
    test(ctx)
}
fn owner<'a>(ctx:LowerCtx<'a>,name:&str)->&'a TypeDecl {ctx.support_local_type_program.types.iter().find(|ty|ty.source_names.as_ref().is_some_and(|n|n.canonical==format!("p.{name}"))).unwrap()}
fn actual_inventory(ty:&TypeDecl,ctx:LowerCtx<'_>,mut alter:impl FnMut(&MethodDecl,&mut Vec<RustFunction>))->SourceCallableEmissionInventory {
    let mut inventory=ctx.source_emission.callable_inventory_for_type(ty,shared_storage_handle_rust_type(ty,ctx)).unwrap();
    for member in &ty.members {if let Member::Method(method)=member {
        let mut emitted=Vec::new();push_method_with_outer_handle_companion(&mut emitted,ctx.program,ty,method,ctx);alter(method,&mut emitted);
        inventory.record(ty,method,&crate::java_signature::source_method_rust_name(method),&emitted);
    }}
    for inherited in crate::inherited_members::inherited_instance_method_refs_for_type(ty,ctx.support_local_type_program) {
        let mut emitted=Vec::new();let declaring=inherited.declaring_ty();let method=inherited.method();let name=inherited.rust_name().to_owned();
        push_inherited_method_with_outer_handle_companion(&mut emitted,ctx.program,ty,inherited.clone(),ctx,None);alter(method,&mut emitted);
        inventory.record(declaring,method,&name,&emitted);
    }
    inventory
}
#[test]
fn actual_inherited_number_companions_define_effect_and_generic_header_abi() {
    with_context(SOURCE,|ctx| {
        let ty=owner(ctx,"DefaultNum");
        let placement=source_shared_storage_placement(&ty.name,ctx);
        assert!(placement.shared()&&placement.interior_mutable()&&!placement.sync(),"actual fixture ABI for NonClone Rust control");
        let inventory=actual_inventory(ty,ctx,|_,_|{});
        let runtime=crate::runtime_support::FragmentBuilder::new(None);
        let completed=SourceNumberAccessEmissionPlan::complete(ty,ctx,&inventory,&runtime).expect("actual complete Number source provider");
        let inherited=crate::inherited_members::inherited_instance_method_refs_for_type(ty,ctx.support_local_type_program).into_iter().find(|entry|entry.method().name=="intValue").unwrap();
        let key=crate::java_signature::JavaCallableKey::source_method_for_type(inherited.declaring_ty(),inherited.method());
        let emitted=inventory.exact_companion(&key,&[]).unwrap();
        assert!(matches!(emitted.return_type.as_ref(),Some(RustType::Generic{base,args})if base=="Result"&&args[0]==RustType::I32));
        assert!(!ctx.exceptions.method_plan(ty,inherited.method()).wrap_returns_in_result(),"fixture retains inherited owner-summary mismatch");
        let checked=source_protocol_method_call_from_emission(ty,inherited.declaring_ty(),inherited.method(),vec![],&[],&inventory,ctx).unwrap();
        let expected=runtime.render_expr(&checked.checked_call);
        let method=completed.item.split("fn int_value_result").nth(1).unwrap().split("\nfn ").next().unwrap();
        assert!(method.contains(&expected),"{method}");assert!(!method.contains("Ok("),"actual Result must not become Result<Result<..>>: {method}");
        assert!(!completed.item.split('{').next().unwrap().contains("Clone"),"owning generic header needs no payload Clone");
        assert!(completed.receipt.is_none(),"raw-only preparation does not invent original JDK Class owner authority");
    });
}
#[test]
fn actual_byte_short_source_overrides_are_retained_and_native_defaults_are_explicit() {
    with_context(SOURCE,|ctx| {
        let runtime=crate::runtime_support::FragmentBuilder::new(None);
        for name in ["DefaultNum","OverrideNum"] {
            let ty=owner(ctx,name);let inventory=actual_inventory(ty,ctx,|_,_|{});
            let complete=SourceNumberAccessEmissionPlan::complete(ty,ctx,&inventory,&runtime).unwrap();
            // Both source overrides and resolver-made native defaults have
            // real forwarding methods. Inspect this owner's plan, not mere
            // absence of a method name shared with default runtime helpers.
            assert!(complete.item.contains("fn byte_value_result") && complete.item.contains("fn short_value_result"));
            let materialized=complete.operations.iter().filter(|operation|
                matches!(operation,NumberOperationEmission::MaterializedNativeDefault{..})).count();
            assert_eq!(materialized,if name=="DefaultNum"{2}else{0});
            assert_eq!(complete.operations.iter().filter(|operation|matches!(operation,NumberOperationEmission::Source{..})).count(),if name=="DefaultNum"{4}else{6});
            let mut file=RustFile::default();let appended=append(ty,ctx,&inventory,&mut file,&runtime);
            assert!(appended.emitted);assert_eq!(file.items.len(),1);assert!(appended.receipt.is_none());
        }
    });
}
#[test]
fn missing_wrong_header_and_wrong_primitive_companions_never_publish_number_provider() {
    with_context(SOURCE,|ctx| {
        let ty=owner(ctx,"DefaultNum");let runtime=crate::runtime_support::FragmentBuilder::new(None);
        for mode in 0..3 {
            let inventory=actual_inventory(ty,ctx,|method,functions| {if method.name=="intValue" {
                match mode {0=>functions.clear(),1=>for function in functions {if function.name.ends_with("with_outer"){function.params[0].ty=RustType::Unit;}},_=>for function in functions {if function.name.ends_with("with_outer"){function.return_type=Some(RustType::I64);}}}
            }});
            let mut file=RustFile::default();let result=append(ty,ctx,&inventory,&mut file,&runtime);
            assert!(!result.emitted&&result.receipt.is_none()&&file.items.is_empty(),"unproved actual companion mode{mode}");
        }
    });
}
#[test]
fn source_number_shadow_and_selected_native_overrides_do_not_acquire_certificate() {
    with_context("package p; class Number{} class Shadow extends Number {public int intValue(){return 1;}}",|ctx| {
        let ty=owner(ctx,"Shadow");assert!(typed_original_native_number(ty,ctx).is_none());
        assert!(!crate::java_number_plan::source_type_extends_native_number(ty,ctx.support_local_type_program,ctx.facts));
    });
    let mut facts=FactSet::default();assert!(native_backend_selected(&facts));
    facts.hierarchy_overrides.push(crate::facts::HierarchyOverride{type_name:"java.lang.Number".into(),strategy:crate::facts::HierarchyStrategy::ErasedObject,provenance:crate::facts::FactProvenance::UserOverride});
    assert!(!native_backend_selected(&facts));
}
#[test]
fn missing_source_narrow_override_cannot_be_replaced_with_native_default() {
    with_context(SOURCE,|ctx| {
        let ty=owner(ctx,"OverrideNum");let runtime=crate::runtime_support::FragmentBuilder::new(None);
        let inventory=actual_inventory(ty,ctx,|method,functions|{if method.name=="byteValue"{functions.clear();}});
        let mut file=RustFile::default();let result=append(ty,ctx,&inventory,&mut file,&runtime);
        assert!(!result.emitted&&result.receipt.is_none()&&file.items.is_empty());
    });
}
#[test]
fn selected_native_number_member_or_type_backend_cannot_mint_default_certificate() {
    use crate::facts::*;
    let mut member=FactSet::default();
    member.external_api_effect_facts.push(ExternalApiEffectFact{method_name:"intValue".into(),receiver_type:Some("java.lang.Number".into()),arg_count:Some(0),parameter_patterns:None,
        role:ExternalApiRole::Getter,receiver_mutability:ReceiverMutabilityFact::ReadOnly,return_type:Some(JavaType::Primitive(PrimitiveType::Int)),return_nullability:NullabilityState::DefinitelyNonNull,thrown:vec![],provenance:FactProvenance::UserOverride});
    assert!(!native_backend_selected(&member));
    let mut mapped=FactSet::default();
    mapped.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact{type_name:"java.lang.Number".into(),rust_type_name:"JavaLocalNumber".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
    assert!(!native_backend_selected(&mapped),"same Rust spelling is not selected backend ownership");
}
#[test]
fn owned_jdk_class_receipt_publishes_exact_native_number_certificate_despite_unrelated_source_shadow() {
    use crate::original_java_authority::{OwnedOriginalAnalysisRequest,OriginalEncoding,OriginalTypeUnitRole,VerifiedOriginalEnvironment,OriginalHierarchyRelation,OriginalHierarchySelectedOwner};
    use crate::original_string_type_binding::OriginalTypeContextBinding;
    const OWNED:&str=include_str!("../tests/fixtures/source_number_certificate/OwnedNumberCertificate.java");
    let root=std::env::temp_dir().join(format!("java2rust-owned-number-certificate-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();let path=root.join("OwnedNumberCertificate.java");std::fs::write(&path,OWNED).unwrap();
    let parsed=crate::parser::parse_java_source(OWNED);assert!(!parsed.diagnostics.has_errors());
    // The only minting path compiles/runs the bundled analyzer under actual
    // JDK19. No synthesized Class strings, metadata JSON or installed hints.
    let environment=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
        jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned"),
    }).expect("owned actual-JDK source/type analysis"));
    let context=environment.type_selection_context(&[(path.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
    let units=[(Some(path.as_path()),OriginalTypeUnitRole::Primary)];
    with_context_binding(OWNED,Some(OriginalTypeContextBinding{context:&context,units:&units}),|ctx| {
        let good=owner(ctx,"Good");let shadow=owner(ctx,"Shadow");
        let prepared=ctx.prepared_original_types.unwrap();let scope=prepared.hierarchy_owner_scope().expect("owned hierarchy transported by public census producer");
        let (unit,saved)=exact_saved_type(prepared,good.source_names.as_ref().unwrap()).unwrap();
        let written=crate::parser::parse_hierarchy_type(saved.extends.as_deref().unwrap());
        assert!(matches!(scope.selected_owner(unit,saved,OriginalHierarchyRelation::Extends,0,&written),
            Some(OriginalHierarchySelectedOwner::Class{canonical,binary,module})if canonical=="java.lang.Number"&&binary=="java.lang.Number"&&module=="java.base"));
        assert!(typed_original_native_number(good,ctx).is_some(),"p.Number leaf must not capture owned java.lang.Number");
        let (shadow_unit,saved_shadow)=exact_saved_type(prepared,shadow.source_names.as_ref().unwrap()).unwrap();
        let shadow_written=crate::parser::parse_hierarchy_type(saved_shadow.extends.as_deref().unwrap());
        assert!(matches!(scope.selected_owner(shadow_unit,saved_shadow,OriginalHierarchyRelation::Extends,0,&shadow_written),
            Some(OriginalHierarchySelectedOwner::Source{canonical,..})if canonical=="p.Number"));
        assert!(typed_original_native_number(shadow,ctx).is_none(),"simple SOURCE Number is not a native certificate");
        let inventory=actual_inventory(good,ctx,|_,_|{});let runtime=crate::runtime_support::FragmentBuilder::new(None);
        let shadow_inventory=actual_inventory(shadow,ctx,|_,_|{});let mut shadow_file=RustFile::default();
        let rejected=append(shadow,ctx,&shadow_inventory,&mut shadow_file,&runtime);
        assert!(!rejected.emitted&&rejected.receipt.is_none()&&shadow_file.items.is_empty());
        let mut file=RustFile::default();let published=append(good,ctx,&inventory,&mut file,&runtime);
        assert!(published.emitted&&file.items.len()==1,"missing provider for actual Good methods: {:?}",good.members);
        let certificate=published.receipt.expect("real positive emitted certificate (original native Class + marked defaults + actual ABI)");
        assert_eq!(certificate.original_owner(),good.source_names.as_ref().unwrap());
        assert_eq!(certificate.header(),&shared_storage_handle_rust_type(good,ctx));
        assert_eq!(certificate.operations.len(),6);
        assert_eq!(certificate.operations.iter().filter(|op|matches!(op,NumberOperationEmission::Source{..})).count(),4);
        assert_eq!(certificate.operations.iter().filter(|op|matches!(op,NumberOperationEmission::MaterializedNativeDefault{..})).count(),2);
        assert_eq!(certificate.operations.iter().filter(|op|matches!(op,NumberOperationEmission::NativeDefault{..})).count(),0);
        assert_eq!(certificate.descriptor_identity().len(),64);
        for mode in 0..5 {
            let mut changed=good.clone();
            if mode==4 {changed.source_names.as_mut().unwrap().binary.push_str("$Foreign");}
            let method=changed.members.iter_mut().find_map(|member|match member {
                Member::Method(method)if method.name=="byteValue"=>Some(method),_=>None,
            }).unwrap();
            match mode {
                0=>method.modifiers.retain(|modifier|!matches!(modifier,Modifier::MaterializedNumberDefault(_))),
                1=>{method.body.as_mut().unwrap().statements.push(Stmt::Return(None));},
                2=>{
                    let Stmt::Return(Some(Expr::Cast{expr,..}))=&mut method.body.as_mut().unwrap().statements[0]else{panic!()};
                    let Expr::Call{resolved:Some(call),..}=expr.as_mut()else{panic!()};
                    call.declaring_type="foreign.Good".into();
                    if let Some(invocation)=call.invocation.as_mut(){invocation.declaration.declaring_type="foreign.Good".into();}
                },
                3=>{
                    let fake=crate::java_number_plan::materialized_number_default_method(shadow,PrimitiveType::Byte).unwrap();
                    method.modifiers=fake.modifiers;
                },
                _=>{},
            }
            // Retain the real completed ABI record while attacking current
            // recipe provenance; do not lower malformed test bodies as Java.
            let changed_inventory=inventory.clone();let mut rejected_file=RustFile::default();
            let result=append(&changed,ctx,&changed_inventory,&mut rejected_file,&runtime);
            assert!(result.receipt.is_none(),"fake/mutated/stale native recipe mode{mode} must not publish");
        }
        // The real SOURCE override wins. Even a forged owner-correct default
        // recipe must not erase that written Java declaration from authority.
        let written=owner(ctx,"Written");let written_inventory=actual_inventory(written,ctx,|_,_|{});
        let mut written_file=RustFile::default();assert!(append(written,ctx,&written_inventory,&mut written_file,&runtime).receipt.is_some());
        let mut forged=written.clone();
        let original_byte=written.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="byteValue"=>Some(method),_=>None}).unwrap();
        let mut fake=written.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="shortValue"=>Some(method.clone()),_=>None}).unwrap();
        let own_recipe=crate::java_number_plan::materialized_number_default_method(written,PrimitiveType::Byte).unwrap();
        fake.name="byteValue".into();fake.rust_name=original_byte.rust_name.clone();fake.return_type=JavaType::Primitive(PrimitiveType::Byte);
        let Stmt::Return(Some(Expr::Cast{ty:cast_type,..}))=&mut fake.body.as_mut().unwrap().statements[0]else{panic!()};
        *cast_type=JavaType::Primitive(PrimitiveType::Byte);
        fake.modifiers=own_recipe.modifiers;fake.span=written.span;
        let target=forged.members.iter_mut().find(|member|matches!(member,Member::Method(method)if method.name=="byteValue")).unwrap();
        *target=Member::Method(fake);
        let forged_inventory=actual_inventory(&forged,ctx,|_,_|{});let mut forged_file=RustFile::default();
        assert!(append(&forged,ctx,&forged_inventory,&mut forged_file,&runtime).receipt.is_none(),"original written override cannot be reclassified by a current synthetic tag");
        let missing=actual_inventory(good,ctx,|method,functions|{if method.name=="byteValue"{functions.clear();}});
        let mut missing_file=RustFile::default();let refused=append(good,ctx,&missing,&mut missing_file,&runtime);
        assert!(!refused.emitted&&refused.receipt.is_none()&&missing_file.items.is_empty());
        let mut overridden=ctx.facts.clone();overridden.hierarchy_overrides.push(crate::facts::HierarchyOverride{
            type_name:"java.lang.Number".into(),strategy:crate::facts::HierarchyStrategy::ErasedObject,provenance:crate::facts::FactProvenance::UserOverride});
        let overridden_ctx=LowerCtx{facts:&overridden,..ctx};
        assert!(typed_original_native_number(good,overridden_ctx).is_none());
        let mut backend_file=RustFile::default();
        assert!(append(good,overridden_ctx,&inventory,&mut backend_file,&runtime).receipt.is_none());
    });
    environment.validate_unchanged().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
