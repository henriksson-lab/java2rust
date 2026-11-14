use super::*;
const ROOT: &str = include_str!("../tests/fixtures/inherited_handle/Root.java");
const CLIENT: &str = include_str!("../tests/fixtures/inherited_handle/InheritedHandleProbe.java");

fn with_context(test: impl FnOnce(LowerCtx<'_>)) {
    let sources=[CLIENT,ROOT];
    let mut parsed=sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
    assert!(parsed.iter().all(|unit|!unit.diagnostics.has_errors()));
    let receipt={let mut units=parsed.iter_mut().zip(sources).map(|(unit,source)|(&mut unit.program,source)).collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt(&mut units).unwrap()};
    for(unit,source)in parsed.iter_mut().zip(sources){crate::prepare_program_after_parse(&mut unit.program,source);}
    {let mut units=parsed.iter_mut().map(|unit|&mut unit.program).collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut units);
        let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units{binders.normalize(unit);}crate::resolve::normalize_native_optional_units(&mut units);}
    let mut namespace=Program::default();for unit in &parsed{crate::merge_program_context(&mut namespace,unit.program.clone());}
    let inputs=parsed.iter().map(|unit|&unit.program).collect::<Vec<_>>();
    let prepared=receipt.seal_prepared(&namespace,&inputs,crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&namespace);
    let build=crate::build_batch_translation_context(namespace,Program::default(),true,
        &crate::effective_external_facts_with_stdlib(&FactSet::default(),None),&emission,None,std::time::Instant::now(),Some(prepared));
    let c=&build.context;let program=&c.support_program;
    // Match the real batch call site: the primary frame excludes the source
    // parent, but the support frame and prepared lease contain both units.
    let primary=Program{ initializer_type_context: None,package:None,imports:parsed[0].program.imports.clone(),types:program.types.iter().filter(|ty|
        ty.source_names.as_ref().is_some_and(|names|names.canonical=="InheritedHandleProbe")).cloned().collect()};
    assert_eq!(primary.types.len(),1);
    let facts=&c.semantic.facts;let index=facts.external_lookup_index();let callable=&c.callable_context;
    let analysis=CallableAnalysis::new(&c.semantic.usage,&callable.exceptions,&callable.fallibility);
    test(LowerCtx{program:&primary,support_local_type_program:program,source_summary_type_program:&c.summary_program,
        facts,external_index:&index,source_symbols:&c.source_symbols,representations:&c.representations,
        signatures:&c.signatures,callable_analysis:&analysis,call_graph:&callable.call_graph,
        prepared_original_types:callable.prepared_original_types.as_ref(),exceptions:&callable.exceptions,
        source_emission:&callable.source_emission,context_sources_are_emitted:true,
        ..super::tests::lower_test_ctx_with_facts(facts.clone())});
}
fn owners<'a>(ctx:LowerCtx<'a>)->(&'a TypeDecl,&'a TypeDecl){
    let root=ctx.support_local_type_program.types.iter().find(|ty|ty.source_names.as_ref()
        .is_some_and(|names|names.canonical=="inheritedapi.Root")).unwrap();
    let client=ctx.program.types.first().unwrap();
    let child=client.members.iter().find_map(|member|match member{Member::Type(ty)if ty.source_names.as_ref()
        .is_some_and(|names|names.canonical=="InheritedHandleProbe.Counter")=>Some(ty),_=>None}).unwrap();
    (root,child)
}
#[test]
fn qualified_inherited_source_owner_joins_in_the_global_prepared_frame() {
    with_context(|ctx|{
        let(root,child)=owners(ctx);
        assert_ne!(root.name,"inheritedapi.Root","exercise canonical/wire transport, not equal strings");
        assert!(find_context_type_by_key(ctx.program,&root.name).is_none());
        assert!(context_type_name_matches_target_in_lower_ctx(ctx,"inheritedapi.Root",&root.name));
        assert!(source_or_jdk_subtype_reaches_in_lower_ctx(&child.name,&root.name,ctx));
        assert!(!context_type_name_matches_target_in_lower_ctx(ctx,&child.name,&root.name),
            "same-original owner identity is not subtype or physical representation equality");
    });
}
#[test]
fn escaping_inherited_supplier_keeps_only_the_actual_canonical_child_companion() {
    with_context(|ctx|{
        let(root,child)=owners(ctx);
        let method=root.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="make"=>Some(method),_=>None}).unwrap();
        assert!(source_method_transitively_needs_outer_handle(child,root,method,ctx,&mut HashSet::new(),false),
            "actual selected declaration capture facts require canonical receiver identity");
        let inherited=crate::inherited_members::inherited_instance_method_refs_for_type(child,ctx.support_local_type_program)
            .into_iter().find(|entry|entry.method().name=="make").unwrap();
        let mut functions=Vec::new();push_inherited_method_with_outer_handle_companion(&mut functions,ctx.program,child,inherited,ctx,None);
        assert!(!functions.iter().any(|function|function.name=="make"),"a payload borrow cannot rebuild the owning captured Java receiver");
        let companion=functions.iter().find(|function|function.name=="make_with_outer").unwrap();
        assert_eq!(companion.receiver,None);
        assert_eq!(companion.params[0].ty,shared_storage_handle_rust_type(child,ctx));
        let rendered=emit::emit_file(&RustFile{items:vec![RustItem::Function(companion.clone())]});
        assert!(!rendered.contains("compile_error!")&&!rendered.contains("panic!(\"anonymous enclosing-instance"),"{rendered}");
        assert!(rendered.contains("__java_outer_capture_0: std::clone::Clone::clone(&__java_self)"),"{rendered}");
        assert!(rendered.contains("next_with_outer")&&!rendered.contains("Root::new"),"original child virtual dispatch, no copied base: {rendered}");
    });
}
#[test]
fn inherited_owner_join_rejects_missing_stale_or_overridden_current_authority() {
    with_context(|ctx|{
        let(root,_)=owners(ctx);
        let raw=crate::representation::plan_representations(ctx.support_local_type_program,ctx.facts);
        assert!(!context_type_name_matches_target_in_lower_ctx(LowerCtx{representations:&raw,..ctx},"inheritedapi.Root",&root.name));
        let mut changed=ctx.support_local_type_program.clone();
        changed.types.iter_mut().find(|ty|ty.name==root.name).unwrap().source_names.as_mut().unwrap().binary.push_str("$Foreign");
        assert!(!context_type_name_matches_target_in_lower_ctx(LowerCtx{support_local_type_program:&changed,..ctx},"inheritedapi.Root",&root.name));
        let mut facts=ctx.facts.clone();facts.hierarchy_overrides.push(crate::facts::HierarchyOverride{
            type_name:"inheritedapi.Root".into(),strategy:HierarchyStrategy::ErasedObject,provenance:crate::facts::FactProvenance::UserOverride});
        assert!(!context_type_name_matches_target_in_lower_ctx(LowerCtx{facts:&facts,..ctx},"inheritedapi.Root",&root.name));
    });
}
#[test]
fn primitive_inherited_body_retains_its_valid_borrowed_entry() {
    with_context(|ctx|{
        let(_,child)=owners(ctx);
        let inherited=crate::inherited_members::inherited_instance_method_refs_for_type(child,ctx.support_local_type_program)
            .into_iter().find(|entry|entry.method().name=="plain").unwrap();
        let mut functions=Vec::new();push_inherited_method_with_outer_handle_companion(&mut functions,ctx.program,child,inherited,ctx,None);
        assert!(functions.iter().any(|function|function.name=="plain"&&function.receiver.is_some()));
        assert!(functions.iter().any(|function|function.name=="plain_with_outer"&&function.receiver.is_none()));
    });
}
