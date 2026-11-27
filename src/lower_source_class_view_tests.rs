use super::*;
const SOURCE:&str=r#"
package view;
class Host { Cell<?> sink; Cell<Token> run(){Cell<Token> x=new Cell<Token>();Cell<Token> y=x;y.touch();return x;} }
class Token {}
class Cell<A> {int count;Cell(){} void touch(){count++;} public int get(){return count;} }
"#;
fn planned()->LowerCtx<'static>{planned_source(SOURCE)}
fn planned_source(source:&str)->LowerCtx<'static>{
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program,source)]).unwrap();
    crate::prepare_program_after_parse(&mut parsed.program,source);
    {let mut units=[&mut parsed.program];crate::qualify_duplicate_program_type_names(&mut units);
      let catalog=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);catalog.normalize(units[0]);
      crate::resolve::normalize_native_optional_units(&mut units);}
    let prepared=receipt.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&parsed.program);
    let build=crate::build_batch_translation_context(parsed.program,Program::default(),true,&crate::effective_external_facts_with_stdlib(&FactSet::default(),None),&emission,None,std::time::Instant::now(),Some(prepared));
    assert!(build.context.semantic.diagnostics.is_empty(),"{:?}",build.context.semantic.diagnostics);
    let context=Box::leak(Box::new(build.context));let program=&context.support_program;
    let (owner,method)=program.types.iter().find_map(|owner|owner.members.iter().find_map(|m|match m{Member::Method(m)if m.name=="run"=>Some((owner,m)),_=>None})).unwrap();
    let callable=&context.callable_context;let facts=&context.semantic.facts;
    LowerCtx{program,support_local_type_program:program,source_summary_type_program:&context.summary_program,
      facts,external_index:Box::leak(Box::new(facts.external_lookup_index())),source_symbols:&context.source_symbols,
      representations:&context.representations,signatures:&context.signatures,source_emission:&callable.source_emission,
      exceptions:&callable.exceptions,call_graph:&callable.call_graph,
      prepared_original_types:callable.prepared_original_types.as_ref(),
      callable_analysis:Box::leak(Box::new(CallableAnalysis::new(&context.semantic.usage,&callable.exceptions,&callable.fallibility))),
      current_type:Some(&owner.name),current_method:Some(&method.name),current_method_decl:Some(method),
      result_propagation_mode:ResultPropagationMode::Propagate,..tests::lower_test_ctx_with_facts(facts.clone())}
}
fn view_java(ctx:LowerCtx<'_>)->JavaType{ctx.program.types[0].members.iter().find_map(|m|match m{Member::Field(f)if f.name=="sink"=>Some(f.ty.clone()),_=>None}).unwrap()}

#[test]
fn resolved_return_reprojects_one_physical_view_and_preserves_typed_owner(){
    let ctx=planned();let java=view_java(ctx);
    let mut raw=RustSlotShape::for_storage(java.clone());raw.dispatch=DispatchShape::Concrete;
    let result=crate::shape_projection::specialize_resolved_return_shape(ctx.representations,&raw,&java);
    assert!(matches!(result.dispatch,DispatchShape::SourceClassView{..}),"{result:?}");
    let rendered=emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&result,ctx.facts,ctx.representations));
    assert!(rendered.starts_with("__JavaWildcardClassView"),"{rendered}");
    assert!(!rendered.contains("Rc<")&&!rendered.contains("RefCell<"),"view already owns original header: {rendered}");
    let twice=crate::shape_projection::specialize_resolved_return_shape(ctx.representations,&result,&java);
    assert_eq!(result,twice,"resolver specialization cannot double-wrap or desynchronize tag/name");
    let mut bounded=java.clone();if let JavaType::Named{args,..}=&mut bounded {args[0]=JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(Box::new(JavaType::Named{name:"view.Token".into(),args:vec![]}))));}
    let refused=crate::shape_projection::storage_shape_for_java_type(ctx.representations,bounded);
    assert!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&refused,ctx.facts,ctx.representations)).contains("compile_error!"));
    let typed=ctx.current_method_decl.unwrap().return_type.clone();
    let typed_shape=crate::shape_projection::storage_shape_for_java_type(ctx.representations,typed);
    assert_eq!(typed_shape.dispatch,DispatchShape::Concrete,"existential flow must not erase typed construction");
    let nullable=crate::types::nullable_java_type(java.clone());
    let shell=crate::shape_projection::specialize_resolved_return_shape(ctx.representations,&RustSlotShape::for_storage(nullable.clone()),&nullable);
    assert!(matches!(shell.dispatch,DispatchShape::SourceClassView{..}));
    assert_eq!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&shell,ctx.facts,ctx.representations)),format!("Option<{rendered}>"));
}
#[test]
fn final_operation_receipt_rejects_changed_fields_methods_bounds_and_interfaces(){
    let ctx=planned();let java=view_java(ctx);let shape=crate::shape_projection::storage_shape_for_java_type(ctx.representations,java.clone());
    assert!(source_class_views::identity_capability(&shape,ctx),"actual solved current declaration");
    let layout=ctx.representations.source_class_view_layout(&java).unwrap();
    for mutation in 0..5 {
      let mut program=ctx.program.clone();let owner=program.types.iter_mut().find(|t|t.name==layout.owner).unwrap();
      match mutation {
        0=>{let field=owner.members.iter_mut().find_map(|m|match m{Member::Field(f)=>Some(f),_=>None}).unwrap();field.ty=JavaType::Primitive(PrimitiveType::Long);},
        1=>{let method=owner.members.iter().find_map(|m|match m{Member::Method(m)=>Some(m.clone()),_=>None}).unwrap();owner.members.push(Member::Method(method));},
        2=>owner.implements.push("Unproved".into()),
        3=>owner.type_param_bounds[0]=Some(JavaType::Named{name:"Unproved".into(),args:vec![]}),
        _=>{let method=owner.members.iter_mut().find_map(|m|match m{Member::Method(m)=>Some(m),_=>None}).unwrap();method.body=Some(Block{statements:vec![]});},
      }
      let stale=LowerCtx{program:&program,support_local_type_program:&program,..ctx};
      assert!(!source_class_views::identity_capability(&shape,stale),"mutation {mutation} cannot reuse layout-only subset equality");
    }
    let mut facts=ctx.facts.clone();facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:layout.owner.clone(),rust_type_name:"ForeignCell".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
    assert!(!source_class_views::identity_capability(&shape,LowerCtx{facts:&facts,..ctx}));
}
#[test]
fn constructor_transport_anchors_typed_header_once_and_preserves_completion(){
    let ctx=planned();let target=crate::shape_projection::storage_shape_for_java_type(ctx.representations,view_java(ctx));
    let actual=crate::shape_projection::storage_shape_for_java_type(ctx.representations,ctx.current_method_decl.unwrap().return_type.clone());
    let env=ShapeEnv::new();let expression=RustExpr::shaped(RustExprShape::ResultPropagated,function_call_projection(RustExpr::path(["birth"]),vec![]));
    let view=source_class_views::lower_conversion(&expression,&actual,&target,ctx,&env).expect("same SOURCE owner + actual owning header");
    let text=emit::emit_expr(&view);assert_eq!(text.matches("birth()").count(),1,"{text}");
    assert!(text.contains("from_header")&&text.contains("Cell<"),"actual typed H is anchored before erasure: {text}");
    assert!(crate::coercion::expr_is_result_propagated(&view));assert_eq!(view.recorded_slot_shape(),Some(&target));
    let mut borrowed=actual.clone();borrowed.ownership=OwnershipShape::SharedBorrow;
    assert!(source_class_views::lower_conversion(&expression,&borrowed,&target,ctx,&env).is_none());
    let nullable=crate::shape_projection::storage_shape_for_java_type(ctx.representations,crate::types::nullable_java_type(target.java_ty.clone()));
    let lifted=source_class_views::lower_conversion(&expression,&actual,&nullable,ctx,&env).expect("required header into nullable view");
    assert!(emit::emit_expr(&lifted).contains("Some("));assert_eq!(lifted.recorded_slot_shape(),Some(&nullable));
    let nullable_actual=crate::shape_projection::storage_shape_for_java_type(ctx.representations,crate::types::nullable_java_type(actual.java_ty.clone()));
    let mapped=source_class_views::lower_conversion(&RustExpr::Var("original".into()),&nullable_actual,&nullable,ctx,&env).expect("map nullable headers without unwrap");
    let text=emit::emit_expr(&mapped);assert!(text.contains(".map(")&&!text.contains("expect("),"{text}");
    let mut locals=env.clone();locals.insert_local_shape("typed",actual.clone());locals.insert_local_shape("hidden",target.clone());
    let identity=lower_generic_reference_identity(BinaryOp::Eq,&Expr::Var("typed".into(), Default::default()),&actual,&Expr::Var("hidden".into(), Default::default()),&target,&locals,ctx,&ExprRefinements::default()).expect("typed and wildcard views compare original header");
    let text=emit::emit_expr(&identity);assert!(text.contains("java_reference_equals")&&!text.contains("Rc::ptr_eq"),"{text}");
    let erased=crate::shape_projection::storage_shape_for_java_type(ctx.representations,crate::parser::parse_hierarchy_type("Object"));
    let refused=source_class_views::refuse_slot(&Expr::Var("hidden".into(), Default::default()),&locals,&Slot::Return(erased),ctx).expect("Object transport explicitly unimplemented, never box proxy");
    assert!(emit::emit_expr(&refused).contains("compile_error!"));
    let same=source_class_views::lower_conversion(&view,&target,&target,ctx,&env).unwrap();assert_eq!(same,view);
}

#[test]
fn local_only_array_demand_projects_one_view_through_store_read_and_null() {
    let ctx=planned_source(include_str!("../tests/corpus/callback/DirectClassArrayProbe.java"));
    let owner=ctx.program.types.iter().find(|t|t.source_names.as_ref().is_some_and(|n|n.canonical=="directarray.Cell")).unwrap();
    let java=JavaType::Named{name:owner.name.clone(),args:vec![JavaType::Wildcard(None)]};
    let layout=ctx.representations.source_class_view_layout(&java).expect("real body/local type demand, no wildcard field or return anchor");
    let method=ctx.current_method_decl.unwrap();let owner=ctx.program.types.iter().find(|t|Some(t.name.as_str())==ctx.current_type).unwrap();
    let signature=ctx.signatures.method_signature(owner,method).unwrap();
    let mut env=shape_env_for_method(owner,method,signature,ctx.signatures);
    for stmt in method.body.as_ref().unwrap().statements.iter().take(3){learn_stmt_shapes(stmt,&mut env,&[],ctx.signatures);}
    let array=infer_expr_shape_with_context(&Expr::Var("a".into(), Default::default()),&env,ctx.expr_shape_context());
    let stored=crate::shape_projection::indexed_assignment_shape_with_representations(&array,ctx.facts,ctx.representations).unwrap();
    let read_expr=Expr::ArrayAccess(Box::new(Expr::Var("a".into(), Default::default())),Box::new(Expr::Literal(Literal::Int(0))));
    let read=infer_expr_shape_with_context(&read_expr,&env,ctx.expr_shape_context());
    for shape in [&stored,&read]{
        assert!(matches!(&shape.dispatch,DispatchShape::SourceClassView{view_name,..}if view_name==&layout.view_name),"{shape:?}");
        assert_eq!(shape.borrow_target,crate::slot_shape::BorrowTarget::Carrier);
        let physical=emit::emit_type(&rust_type_for_slot_with_facts_and_representations(shape,ctx.facts,ctx.representations));
        assert!(physical.contains(&layout.view_name)&&!physical.contains("RefCell<"),"{physical}");
    }
    let null=lower_expr_for_slot(&Expr::Literal(Literal::Null),&env,Slot::Assignment(stored.clone()),ctx);
    let text=emit::emit_expr(&null);assert!(text.contains("None")&&!text.contains("Rc<")&&!text.contains("RefCell<"),"{text}");
    let value=lower_expr_for_slot(&Expr::Var("c".into(), Default::default()),&env,Slot::Assignment(stored),ctx);
    assert!(emit::emit_expr(&value).contains(&layout.factory_name),"typed H must enter selected existential element slot");
}

#[test]
fn array_of_class_views_cannot_enter_erased_covariant_or_sync_codecs() {
    let ctx=planned_source(include_str!("../tests/corpus/callback/DirectClassArrayProbe.java"));
    let method=ctx.current_method_decl.unwrap();let owner=ctx.program.types.iter().find(|t|Some(t.name.as_str())==ctx.current_type).unwrap();
    let mut env=shape_env_for_method(owner,method,ctx.signatures.method_signature(owner,method).unwrap(),ctx.signatures);
    for stmt in method.body.as_ref().unwrap().statements.iter().take(3){learn_stmt_shapes(stmt,&mut env,&[],ctx.signatures);}
    let original=Expr::Var("a".into(), Default::default());let actual=infer_expr_shape_with_context(&original,&env,ctx.expr_shape_context());
    assert!(crate::source_class_views::array_contains_view(&actual.java_ty,ctx.representations));
    assert!(source_class_views::refuse_slot(&original,&env,&Slot::Assignment(actual.clone()),ctx).is_none());
    for target in [crate::parser::parse_hierarchy_type("Object"),crate::parser::parse_hierarchy_type("Object[]")]{
        let target=crate::shape_projection::storage_shape_for_java_type(ctx.representations,target);
        let refused=source_class_views::refuse_slot(&original,&env,&Slot::Assignment(target),ctx).expect("no proxy-as-Cell element codec");
        assert!(emit::emit_expr(&refused).contains("compile_error!"));
    }
    let cast=Expr::Cast{ origin: Default::default(),ty:crate::parser::parse_hierarchy_type("Object[]"),expr:Box::new(original)};
    assert!(source_class_views::dependent_access(&cast,&env,ctx).is_some());
    let mut sync=actual.clone();sync.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,true);
    assert!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&sync,ctx.facts,ctx.representations)).contains("compile_error!"));
}

#[test]
fn support_member_and_type_names_are_minted_against_actual_source_operations() {
    let ctx=planned_source(include_str!("../tests/corpus/callback/SourceClassViewHygieneProbe.java"));
    let owner=ctx.program.types.iter().find(|t|t.source_names.as_ref().is_some_and(|n|n.canonical=="classhygiene.Cell")).unwrap();
    let java=JavaType::Named{name:owner.name.clone(),args:vec![JavaType::Wildcard(None)]};
    let layout=ctx.representations.source_class_view_layout(&java).unwrap();
    let names=owner.members.iter().filter_map(|m|match m{Member::Method(m)=>Some(crate::java_signature::source_method_rust_name(m)),_=>None}).collect::<HashSet<_>>();
    assert!(!names.contains(&layout.factory_name)&&!names.contains(&layout.identity_name));
    assert_ne!(layout.factory_name,"__java_class_view_from_header");
    assert_ne!(layout.identity_name,"__java_class_view_identity");
    let occupied=ctx.program.types.iter().map(|t|crate::java_naming::rust_name_for_java_named_type(&t.name)).collect::<HashSet<_>>();
    assert!(!occupied.contains(&layout.view_name));assert!(!occupied.contains(&format!("{}Ops",layout.view_name)));assert!(!occupied.contains(&format!("{}Header",layout.view_name)));
}

#[test]
fn nullable_indexed_identity_snapshots_the_view_but_reborrows_actual_pointer_loans(){
    let ctx=planned_source(include_str!("../tests/corpus/callback/DirectClassArrayProbe.java"));
    let owner=ctx.program.types.iter().find(|t|Some(t.name.as_str())==ctx.current_type).unwrap();let method=ctx.current_method_decl.unwrap();
    let mut env=shape_env_for_method(owner,method,ctx.signatures.method_signature(owner,method).unwrap(),ctx.signatures);
    for stmt in method.body.as_ref().unwrap().statements.iter().take(3){learn_stmt_shapes(stmt,&mut env,&[],ctx.signatures);}
    let indexed=Expr::ArrayAccess(Box::new(Expr::Var("a".into(), Default::default())),Box::new(Expr::Literal(Literal::Int(0))));
    let actual=infer_expr_shape_with_context(&indexed,&env,ctx.expr_shape_context());
    assert!(matches!(actual.dispatch,DispatchShape::SourceClassView{..}));assert!(actual.optional_element_type().is_some());
    let physical=emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&actual,ctx.facts,ctx.representations));
    assert!(physical.starts_with("Option<&"),"actual checked read models its carrier loan: {physical}");
    let borrowed=canonical_reference_identity_operand(&indexed,&actual,&env,ctx,&ExprRefinements::default());
    let text=emit::emit_expr(&borrowed);
    assert!(text.contains(".as_ref().cloned()")&&text.contains("__java_generic_carrier"),"snapshot original owning view once: {text}");
    assert!(!text.contains(".as_deref()"),"View is not Deref: {text}");
    assert_eq!(text.matches("__java_arrays_source.get(").count(),1,"evaluate indexed receiver once: {text}");
    // Actual nullable pointer LOANS are Option<&Rc/Arc<...>>, not the
    // &Option<View> checked-place above. Their existing reborrow must remain.
    for sync in [false,true]{
        let mut loan=RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte)))));
        loan.ownership=OwnershipShape::SharedBorrow;loan.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
        loan.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,sync);
        let mut local=ShapeEnv::new();local.insert_param_shape_with_java_type("pointer_loan",loan.clone(),loan.java_ty.clone());
        let physical=emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&loan,ctx.facts,ctx.representations));
        assert!(physical.starts_with("Option<&")&&physical.contains(if sync{"Arc<"}else{"Rc<"}),"{physical}");
        let value=lower_generic_carrier_borrow(&Expr::Var("pointer_loan".into(), Default::default()),&local,&argument_slot(loan),ctx,&ExprRefinements::default()).unwrap();
        assert!(emit::emit_expr(&value).ends_with(".as_deref()"),"a real Option<&pointer> only reborrows its reference: {}",emit::emit_expr(&value));
    }
}
