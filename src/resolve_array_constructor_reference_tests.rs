use super::*;
fn symbols(source: &str) -> ProgramSymbols {
    let mut p = crate::parser::parse_java_source(source);
    assert!(!p.diagnostics.has_errors());
    crate::prepare_program_after_parse(&mut p.program, source);
    (*source_symbols_from_program(&p.program).symbols).clone()
}
fn check(
    source: &str,
    array: &str,
    sam_name: &str,
) -> Result<Option<ArrayConstructorReferenceSelection>, String> {
    let symbols = symbols(source);
    let functional = crate::parser::parse_hierarchy_type(sam_name);
    let (inputs, _) = sam(&functional, &symbols, &FactSet::default()).ok_or("no SAM")?;
    array_constructor_reference_selection(
        array,
        &functional,
        &inputs,
        "Host",
        &symbols,
        &TypeEnv::new(),
        &FactSet::default(),
    )
}
#[test]
fn array_constructor_reference_selects_custom_sam_and_source_component() {
    let source =
        "class Value {private Value(){}} interface Make {Value[] apply(int n);} class Host{}";
    let selection = check(source, "Value[]", "Make").unwrap().unwrap();
    assert!(
        matches!(selection.array_type,JavaType::Array(component) if matches!(*component,JavaType::Named{ref name,..} if name=="Value"))
    );
}
#[test]
fn array_constructor_reference_preserves_primitive_and_outer_rank() {
    let source = "interface Primitive {int[] apply(int n);} interface Rows {String[][] apply(int n);} class Host{}";
    assert!(check(source, "int[]", "Primitive").unwrap().is_some());
    assert!(
        matches!(check(source,"String[][]","Rows").unwrap().unwrap().array_type,JavaType::Array(component) if matches!(*component,JavaType::Array(_)))
    );
}
#[test]
fn array_constructor_reference_refutes_invalid_descriptor_and_nonreifiable_type() {
    let source = "interface Wrong {int[] apply(long n);} interface Arity {int[] apply(int a,int b);} interface Fine {int[] apply(int n);} class Host{}";
    assert!(check(source, "int[]", "Wrong").is_err());
    assert!(check(source, "int[]", "Arity").is_err());
    assert!(check(source, "java.util.List<String>[]", "Fine").is_err());
    assert!(check(source, "Missing[]", "Fine").is_err());
}
#[test]
fn array_constructor_reference_native_selection_retains_exact_component() {
    let symbols = symbols("class Host{}");
    let facts = FactSet::default();
    let target =
        crate::parser::parse_hierarchy_type("java.util.function.IntFunction<java.lang.String[]>");
    let inputs = [JavaType::Primitive(PrimitiveType::Int)];
    assert!(
        array_constructor_reference_selection(
            "java.lang.String[]",
            &target,
            &inputs,
            "Host",
            &symbols,
            &TypeEnv::new(),
            &facts
        )
        .unwrap()
        .is_some()
    );
}

#[test]
fn array_constructor_reference_unknown_native_and_custom_backend_are_not_permission() {
    let symbols = symbols("class Host{}");
    let env = TypeEnv::new();
    let inputs = [JavaType::Primitive(PrimitiveType::Int)];
    let functional =
        crate::parser::parse_hierarchy_type("java.util.function.IntFunction<java.lang.Object>");
    assert!(
        array_constructor_reference_selection(
            "java.util.function.q.Function[]",
            &functional,
            &inputs,
            "Host",
            &symbols,
            &env,
            &FactSet::default()
        )
        .is_err()
    );
    let mut facts = FactSet::default();
    assert!(
        array_constructor_reference_selection(
            "q.Missing[]",
            &functional,
            &inputs,
            "Host",
            &symbols,
            &env,
            &facts
        )
        .is_err()
    );
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(),
            rust_type_name: "MappedText".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(
        array_constructor_reference_selection(
            "java.lang.String[]",
            &functional,
            &inputs,
            "Host",
            &symbols,
            &env,
            &facts
        )
        .is_err()
    );
}
#[test]
fn array_constructor_reference_raw_factory_adapts_only_same_erased_component() {
    let symbols = symbols("class Host{}");
    let env = TypeEnv::new();
    let facts = FactSet::default();
    let inputs = [JavaType::Primitive(PrimitiveType::Int)];
    let target = crate::parser::parse_hierarchy_type(
        "java.util.function.IntFunction<java.util.Comparator<java.io.File>[]>",
    );
    assert!(
        array_constructor_reference_selection(
            "java.util.Comparator[]",
            &target,
            &inputs,
            "Host",
            &symbols,
            &env,
            &facts
        )
        .unwrap()
        .is_some()
    );
    assert!(
        array_constructor_reference_selection(
            "java.lang.Runnable[]",
            &target,
            &inputs,
            "Host",
            &symbols,
            &env,
            &facts
        )
        .is_err()
    );
}

#[test]
fn array_constructor_reference_source_shadow_and_type_access_are_separate_from_construction() {
    let source = "class String{} interface Make {Object[] apply(int n);} abstract class Abstract {} class Host{}";
    let selection = check(source, "String[]", "Make").unwrap().unwrap();
    assert!(
        matches!(selection.array_type,JavaType::Array(component) if matches!(*component,JavaType::Named{ref name,..} if name=="String"))
    );
    assert!(check(source, "Abstract[]", "Make").unwrap().is_some());
    let hidden = "class Owner {private static class Hidden{}} interface Make {Object[] apply(int n);} class Host{}";
    assert!(check(hidden, "Owner.Hidden[]", "Make").is_err());
}

#[test]
fn array_constructor_reference_does_not_confuse_raw_types_with_illegal_generic_owners() {
    let symbols = symbols("class Host{}");
    let env = TypeEnv::new();
    let facts = FactSet::default();
    let inputs = [JavaType::Primitive(PrimitiveType::Int)];
    let target = crate::parser::parse_hierarchy_type(
        "java.util.function.IntFunction<java.lang.String<java.lang.Object>[]>",
    );
    assert!(
        array_constructor_reference_selection(
            "java.lang.String[]",
            &target,
            &inputs,
            "Host",
            &symbols,
            &env,
            &facts
        )
        .is_err()
    );
    let target =
        crate::parser::parse_hierarchy_type("java.util.function.IntFunction<java.lang.Object>");
    assert!(
        array_constructor_reference_selection(
            "Outer<?>.Inner[]",
            &target,
            &inputs,
            "Host",
            &symbols,
            &env,
            &facts
        )
        .is_err()
    );
}
#[test]
fn array_constructor_reference_replays_nominal_sam_instead_of_nullable_storage() {
    let output = crate::translate_source(
        "import java.util.function.IntFunction; class ArrayNominal {static String[] run(){IntFunction<String[]> f=String[]::new;String[] x=f.apply(2);if(x[0]!=null)throw new AssertionError();return x;}}",
    );
    assert!(
        !output
            .rust
            .contains("array constructor-reference selection failed"),
        "{}",
        output.rust
    );
}
#[test]
fn array_constructor_reference_preplans_nullable_outer_rows() {
    let output = crate::translate_source(
        "import java.util.function.IntFunction; class ArrayRows {static int run(){IntFunction<String[][]> f=String[][]::new;return f.apply(2)[0]==null?0:1;}}",
    );
    assert!(!output.rust.contains("compile_error!"), "{}", output.rust);
    assert!(
        output.rust.contains("IntFunction<Vec<Option<Vec<Option<"),
        "{}",
        output.rust
    );
}
#[test]
fn array_constructor_reference_commits_stream_support_for_expression_only_factory() {
    let output = crate::translate_source(
        "import java.util.stream.Stream; class ArrayStream {static String[] run(){return Stream.of(\"a\",\"b\").map(value->value).toArray(String[]::new);}}",
    );
    // Exercise the actual prepared owner and lexical imports before emission;
    // a lost factory/stage type must fail here with its precise producer shape.
    let source="import java.util.stream.Stream; class ArrayStream {static String[] run(){return Stream.of(\"a\",\"b\").map(value->value).toArray(String[]::new);}}";
    let imports=crate::parser::parse_java_source(source).program.imports;
    let build=planned_array_source(source);
    let c=&build.context;
    let owner=c.support_program.types.iter().find(|owner|owner.name=="ArrayStream").unwrap();
    let method=owner.members.iter().find_map(|m|match m{crate::java_ir::Member::Method(method) if method.name=="run"=>Some(method),_=>None}).unwrap();
    let sig=c.signatures.method_signature(owner,method).unwrap();
    let mut env=crate::expr_shape::shape_env_for_method(owner,method,sig,&c.signatures);
    env.set_scoped_type_prefix_bindings(c.source_symbols.scoped_type_prefix_bindings(&owner.name,&imports).unwrap());
    for import in &imports{if !import.is_static&&!import.is_wildcard{env.insert_static_type_alias(import.path.rsplit('.').next().unwrap(),&import.path);}}
    let ctx=crate::expr_shape::ExprShapeContext::new(Some(&c.signatures),Some(&c.representations),Some(&c.semantic.facts))
        .with_source_context(&c.source_symbols,Some(&owner.name));
    let crate::java_ir::Stmt::Return(Some(terminal))=&method.body.as_ref().unwrap().statements[0] else{panic!("actual terminal");};
    let crate::java_ir::Expr::Call{receiver:Some(mapped),..}=terminal else{panic!("actual terminal receiver");};
    let crate::java_ir::Expr::Call{receiver:Some(factory),..}=mapped.as_ref() else{panic!("actual mapped producer");};
    for (role,value) in [("factory",factory.as_ref()),("map",mapped.as_ref())]{
        let shape=crate::expr_shape::infer_expr_shape_with_context(value,&env,ctx);
        assert!(matches!(crate::types::without_nullable(&shape.java_ty),JavaType::Named{name,..} if crate::stdlib::canonical_external_receiver_type_key(name)=="Stream"),"{role}: {:?}",shape.java_ty);
    }
    let mut foreign=c.semantic.facts.clone();
    foreign.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
        type_name:"java.util.stream.Stream".into(),rust_type_name:"MappedStream".into(),reference_identity_method:None,
        provenance:crate::facts::FactProvenance::UserOverride});
    assert!(!crate::call_plan::native_reference_stream_default_backend(&foreign));
    assert!(!crate::call_plan::native_reference_stream_array_generator(terminal,env.type_env(),&foreign));
    let foreign_ctx=crate::expr_shape::ExprShapeContext::new(Some(&c.signatures),Some(&c.representations),Some(&foreign))
        .with_source_context(&c.source_symbols,Some(&owner.name));
    assert!(crate::expr_shape::native_owned_stream_stage_shape(mapped,&env,foreign_ctx).is_none(),"actual map cannot acquire default stream physical ABI under a foreign backend");
    assert!(
        output.rust.contains("pub struct JavaStream<T>"),
        "{}",
        output.rust
    );
    assert!(!output.rust.contains("Stream::of("), "{}", output.rust);
}

#[test]
fn array_constructor_reference_method_type_variable_does_not_capture_same_named_source() {
    let output = crate::translate_source(
        "class T{} interface Make {Object[] apply(int n);} class Host {static <T> Make run(){return T[]::new;}}",
    );
    assert!(
        output.diagnostics.has_errors() || output.rust.contains("non-reifiable"),
        "{}",
        output.rust
    );
}

fn planned_array_source(source:&str)->crate::BatchTranslationContextBuild {
    let parsed=crate::parser::parse_java_source(source);
    let imports=parsed.program.imports.clone();
    let mut program=parsed.program;
    let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut program,source)]).unwrap();
    crate::prepare_program_after_parse(&mut program,source);
    {let mut units=[&mut program];crate::qualify_duplicate_program_type_names(&mut units);
     let catalog=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);catalog.normalize(units[0]);
     crate::resolve::normalize_native_optional_units(&mut units);}
    let prepared=receipt.seal_prepared(&program,&[&program],crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&program);
    let build=crate::build_batch_translation_context(program,crate::java_ir::Program::default(),true,
        &crate::effective_external_facts_with_stdlib(&FactSet::default(),None),&emission,None,std::time::Instant::now(),Some(prepared));
    build
}

#[test]
fn array_constructor_reference_generator_result_domain_reaches_return_and_caller_without_null_widening(){
    let build=planned_array_source(include_str!("../tests/corpus/arrayfactory/StreamArrayFactoryAudit.java"));
    let c=&build.context;
    let owner=c.support_program.types.iter().find(|owner|owner.name=="StreamArrayFactoryAudit").unwrap();
    let method=|name:&str|owner.members.iter().find_map(|m|match m{
        crate::java_ir::Member::Method(method) if method.name==name || method.rust_name.as_deref()==Some(name)=>Some(method),_=>None}).unwrap();
    let collect=method("collect");let run=method("run");
    let actual_usage=c.semantic.usage.method_entries().find(|(key,_)|**key==crate::usage::UsageMethodKey::source_method(owner,collect)).unwrap().1;
    assert!(!actual_usage.native_checked_array_result_aliases().is_empty(),"actual source generator call must publish its real result alias edge");
    let collect_sig=c.signatures.method_signature(owner,collect).unwrap();
    let run_sig=c.signatures.method_signature(owner,run).unwrap();
    let generator=run_sig.locals().iter().find(|local|local.name()=="generator").unwrap().shape();
    let actual=run_sig.locals().iter().find(|local|local.name()=="actual").unwrap().shape();
    let callback_result=crate::shape_projection::native_collection_stored_child_shape(generator,0,&c.semantic.facts,&c.representations).unwrap();
    let result=collect_sig.return_shape().unwrap();
    assert!(callback_result.native_allocation.sync(),"actual saved static array domain");
    assert_eq!(result.native_allocation,callback_result.native_allocation,"terminal return must retain callback header domain");
    assert_eq!(actual.native_allocation,callback_result.native_allocation,"ordinary source caller must retain the same header");
    assert!(result.optional_element_type().is_none(),"terminal success checks callback null");
    assert!(actual.optional_element_type().is_none(),"successful caller storage remains non-null");
    let graph=crate::usage::build_call_graph_with_source_callback_symbols(&c.support_program,&c.semantic.facts,
        Some(c.signatures.source_callback_plan()),&c.source_symbols);
    let fallibility=crate::exception_plan::plan_program_fallibility_with_cast_context(&c.support_program,&graph,&c.semantic.facts,
        Some(&c.signatures),Some(&c.representations));
    assert!(fallibility.returns_result(&crate::usage::CallableKey::source_method_for_type(owner,collect)),"actual typed terminal protocol effects reach the method ABI");
    let rows=c.signatures.method_signature(owner,method("make_rows")).unwrap().return_shape().unwrap();
    let copied=run_sig.locals().iter().find(|local|local.name()=="copied").unwrap().shape();
    let returned_row=crate::shape_projection::native_collection_stored_child_shape(rows,0,&c.semantic.facts,&c.representations).unwrap();
    let copied_row=crate::shape_projection::native_collection_stored_child_shape(copied,0,&c.semantic.facts,&c.representations).unwrap();
    assert!(returned_row.native_allocation.sync(),"stream item row's actual static header reaches generator R child");
    assert_eq!(copied_row.native_allocation,returned_row.native_allocation,"nested returned rows retain the same domain");
}

#[test]
fn array_constructor_reference_stream_method_provider_cannot_acquire_builtin_terminal_or_producer(){
    use crate::facts::{CallableKey,Staticness,FacadeAbiFact,FacadeSlot,ReceiverAbi,ResultAbi,FactProvenance};
    let source="import java.util.stream.Stream; class ProviderStream {static String[] run(){return Stream.of(\"a\").map(value->value).toArray(String[]::new);}}";
    let build=planned_array_source(source);let c=&build.context;
    let owner=c.support_program.types.iter().find(|owner|owner.name=="ProviderStream").unwrap();
    let method=owner.members.iter().find_map(|m|match m{crate::java_ir::Member::Method(method) if method.name=="run"=>Some(method),_=>None}).unwrap();
    let mut env=crate::expr_shape::shape_env_for_method(owner,method,c.signatures.method_signature(owner,method).unwrap(),&c.signatures);
    let imports=crate::parser::parse_java_source(source).program.imports;
    env.set_scoped_type_prefix_bindings(c.source_symbols.scoped_type_prefix_bindings(&owner.name,&imports).unwrap());
    env.insert_static_type_alias("Stream","java.util.stream.Stream");
    let crate::java_ir::Stmt::Return(Some(terminal))=&method.body.as_ref().unwrap().statements[0] else{panic!("actual terminal");};
    let crate::java_ir::Expr::Call{receiver:Some(mapped),..}=terminal else{panic!("actual mapped receiver");};
    assert!(crate::call_plan::native_reference_stream_default_backend(&c.semantic.facts),"default current model: {:?}",c.semantic.facts.hierarchy_overrides.iter().filter(|row|row.type_name=="Stream"||row.type_name=="java.util.stream.Stream").collect::<Vec<_>>());
    assert!(crate::call_plan::native_reference_stream_array_generator(terminal,env.type_env(),&c.semantic.facts));
    let function=crate::parser::parse_hierarchy_type("java.util.function.IntFunction<java.lang.String[]>");
    let mapper=crate::parser::parse_hierarchy_type("java.util.function.Function<java.lang.String,java.lang.String>");
    let text=JavaType::Named{name:"java.lang.String".into(),args:vec![]};
    let mut unrelated=c.semantic.facts.clone();
    unrelated.facade_abi_facts.push(FacadeAbiFact{
        key:CallableKey::method_with_params("java.util.stream.Stream","toArray",Staticness::Instance,
            vec![crate::facts::TypePattern::exact("int")]),rust_path:"ForeignStream::unrelated_int".into(),receiver:ReceiverAbi::BorrowedSelf,
        args:vec![FacadeSlot::Owned],return_slot:FacadeSlot::Owned,result:ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,
        provenance:FactProvenance::UserOverride});
    assert!(unrelated.facade_abi_for_external_call("java.util.stream.Stream","toArray",1,&[function.clone()]).is_none());
    assert!(crate::call_plan::native_reference_stream_array_generator(terminal,env.type_env(),&unrelated),"unselected overload must not replace the actual provider");
    for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack]{
        for (name,argument,staticness) in [("toArray",function.clone(),Staticness::Instance),("map",mapper.clone(),Staticness::Instance),("of",text.clone(),Staticness::Static)]{
            let mut changed=c.semantic.facts.clone();
            changed.facade_abi_facts.push(FacadeAbiFact{
                key:CallableKey::method_with_params("java.util.stream.Stream",name,staticness,
                    vec![crate::facts::type_pattern_for_external_java_type(&argument)]),
                rust_path:format!("ForeignStream::{name}"),receiver:if staticness==Staticness::Static{ReceiverAbi::AssociatedFunction}else{ReceiverAbi::BorrowedSelf},args:vec![FacadeSlot::Owned],
                return_slot:FacadeSlot::Owned,result:ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,provenance,
            });
            assert_eq!(changed.facade_abi_for_external_call("java.util.stream.Stream",name,1,&[argument.clone()]).unwrap().rust_path,format!("ForeignStream::{name}"));
            assert!(crate::call_plan::native_reference_stream_default_backend(&changed),"this override changes only the method provider");
            assert!(!crate::call_plan::native_reference_stream_operation_backend(name,&[argument.clone()],&changed));
            assert!(!crate::call_plan::native_reference_stream_array_generator(terminal,env.type_env(),&changed));
            if name=="map"{
                let ctx=crate::expr_shape::ExprShapeContext::new(Some(&c.signatures),Some(&c.representations),Some(&changed))
                    .with_source_context(&c.source_symbols,Some(&owner.name));
                assert!(crate::expr_shape::native_owned_stream_stage_shape(mapped,&env,ctx).is_none());
            }
        }
        let mut changed=c.semantic.facts.clone();
        changed.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{
            receiver_type:Some("java.util.stream.Stream".into()),method_name:"toArray".into(),arg_count:Some(1),returns_result:false,provenance});
        assert_eq!(changed.external_rust_result_for_receiver(Some("java.util.stream.Stream"),"toArray",Some(1)).unwrap().provenance,provenance);
        assert!(!crate::call_plan::native_reference_stream_array_generator(terminal,env.type_env(),&changed));
        let mut changed=c.semantic.facts.clone();
        changed.external_rust_return_type_facts.push(crate::facts::ExternalRustReturnTypeFact{
            receiver_type:Some("java.util.stream.Stream".into()),method_name:"toArray".into(),arg_count:Some(1),rust_type_name:"ForeignArray".into(),
            return_slot:FacadeSlot::Owned,borrowed_return_recovery:None,provenance});
        assert_eq!(changed.external_rust_return_type_for_receiver(Some("java.util.stream.Stream"),"toArray",Some(1)).unwrap().provenance,provenance);
        assert!(!crate::call_plan::native_reference_stream_array_generator(terminal,env.type_env(),&changed));
    }
}

#[test]
fn array_constructor_reference_null_return_binding_publishes_actual_producer_retention(){
    let build=planned_array_source(include_str!("../tests/corpus/arrayfactory/StreamArrayStateAudit.java"));
    let c=&build.context;
    let owner=c.support_program.types.iter().find(|owner|owner.name=="StreamArrayStateAudit").unwrap();
    let method=|name:&str|owner.members.iter().find_map(|m|match m{
        crate::java_ir::Member::Method(method) if method.name==name || method.rust_name.as_deref()==Some(name)=>Some(method),_=>None}).unwrap();
    let run=method("run");
    let usage=c.semantic.usage.method_entries().find(|(key,_)|**key==crate::usage::UsageMethodKey::source_method(owner,run)).unwrap().1;
    let sig=c.signatures.method_signature(owner,run).unwrap();
    let binding=sig.locals().iter().find(|local|local.name()=="returning_null").expect("normalized actual receiver binding");
    let mut actual_terminal=None;
    crate::semantic_analysis::walk_block_exprs(run.body.as_ref().unwrap(),&mut |expr|{
        if matches!(expr,Expr::Call{receiver:Some(receiver),name,..} if matches!(receiver.as_ref(),Expr::Var(name, _)if name=="returning_null") && matches!(name.as_str(),"toArray"|"to_array")){
            actual_terminal=Some(expr.clone());
        }
    });
    let terminal=actual_terminal.expect("actual prepared returningNull terminal");
    let mut lexical=TypeEnv::new();
    assert!(!crate::call_plan::native_reference_stream_array_generator(&terminal,&lexical,&c.semantic.facts),"bare environment cannot certify the local receiver");
    lexical.insert_local("returning_null",binding.shape().java_ty.clone());
    assert!(crate::call_plan::native_reference_stream_array_generator(&terminal,&lexical,&c.semantic.facts),"actual current BindingId type repairs classification before storage/layout solving");
    assert!(usage.native_collection_retention_requirements().iter().any(|slot|
        slot.path.is_empty() && matches!(&slot.root,
            crate::usage::NativeCollectionStorageRoot::Origin(crate::usage::CollectionArgumentOrigin::MethodReturn(call))
            if call.declaring_type==owner.name && call.rust_name==method("null_array").rust_name.as_deref().unwrap_or("null_array"))),
        "discarded terminal must retain the exact selected producer header, without inventing a destination alias: {:?}",usage.native_collection_retention_requirements());
    let returned=c.signatures.method_signature(owner,method("null_array")).unwrap().return_shape().unwrap();
    assert!(returned.native_allocation.shared(),"actual selected Source callback must own the retained result header even when its body returns null");
    assert!(returned.optional_element_type().is_some(),"producer nullability is preserved separately from terminal success");
}

#[test]
fn array_constructor_reference_plain_object_birth_is_exact_not_an_erased_type_permission(){
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    let env=TypeEnv::new();let reps=crate::representation::RepresentationPlan::default();
    let expr=crate::parser::parse_expr("new Object()");
    assert!(crate::call_plan::native_plain_object_birth(&expr,&env,&facts,&reps));
    for raw in ["new Object(1)","new Object(){int x;}","new q.Missing()"]{
        assert!(!crate::call_plan::native_plain_object_birth(&crate::parser::parse_expr(raw),&env,&facts,&reps),"{raw}");
    }
    let mut custom=facts.clone();custom.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
        type_name:"java.lang.Object".into(),rust_type_name:"ForeignObject".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
    assert!(!crate::call_plan::native_plain_object_birth(&expr,&env,&custom,&reps));
    let mut selected_provider=facts.clone();
    selected_provider.facade_abi_facts.push(crate::facts::FacadeAbiFact{
        key:crate::facts::CallableKey::constructor("java.lang.Object",vec![]),rust_path:"ForeignObject::new".into(),
        receiver:crate::facts::ReceiverAbi::AssociatedFunction,args:vec![],return_slot:crate::facts::FacadeSlot::Owned,
        result:crate::facts::ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,
        provenance:crate::facts::FactProvenance::UserOverride});
    assert!(!crate::call_plan::native_plain_object_birth(&expr,&env,&selected_provider,&reps));
    for provenance in [crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack]{
        let mut selected_result=facts.clone();
        selected_result.external_constructor_rust_result_facts.push(crate::facts::ExternalConstructorRustResultFact{
            type_name:"java.lang.Object".into(),arg_count:0,returns_result:true,provenance});
        assert!(crate::call_plan::external_constructor_returns_rust_result(&crate::parser::parse_type("java.lang.Object"),0,&selected_result));
        assert!(!crate::call_plan::native_plain_object_birth(&expr,&env,&selected_result,&reps),"actual constructor Result provider must not acquire the builtin plain producer");
    }
    let mut selected_hierarchy=facts.clone();
    selected_hierarchy.hierarchy_overrides.push(crate::facts::HierarchyOverride{
        type_name:"java.lang.Object".into(),strategy:crate::facts::HierarchyStrategy::DynTrait{trait_name:"ForeignObject".into()},
        provenance:crate::facts::FactProvenance::ExternalLibraryPack});
    let selected_effective=crate::effective_facts::EffectiveFacts::new(&selected_hierarchy);
    assert!(selected_effective.native_erased_object_carrier(&crate::parser::parse_type("java.lang.Object")),"erased Java type alone does not select the physical header backend");
    assert!(!selected_effective.native_shared_reference_carrier(&crate::parser::parse_type("java.lang.Object")));
    assert!(!crate::call_plan::native_plain_object_birth(&expr,&env,&selected_hierarchy,&reps),"selected nonbuiltin hierarchy cannot acquire a default native Object birth");
    let mut source=crate::parser::parse_java_source("class Object {} class Host { Object make(){return new Object();}}");
    crate::prepare_program_after_parse(&mut source.program,"class Object {} class Host { Object make(){return new Object();}}");
    let selected=crate::resolve::resolve_program(&source.program,source.diagnostics);
    assert!(!crate::call_plan::native_plain_object_birth(&expr,&env,&selected.facts,&reps));
}

#[test]
fn array_constructor_reference_plain_object_array_uses_original_canonical_birth(){
    let output=crate::translate_source("class ObjectArrayBirth {static Object[] run(){return new Object[]{new Object()};}}");
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.find("impl ObjectArrayBirth {").unwrap();let body=&output.rust[owner..];
    assert!(!body.contains("fresh reference array initializer has no proved owning element-erasure recipe"));
    assert!(body.contains("JavaErasedValue::from_native_reference(std::rc::Rc::new(JavaPlainObject::new()))")
        || body.contains("JavaSyncErasedReference::from_native_reference(std::sync::Arc::new(JavaPlainObject::new()))"),"{body}");
}

#[test]
fn array_constructor_reference_stream_of_object_view_retains_actual_cursor_contract(){
    let output=crate::translate_source(r#"import java.util.stream.Stream; class ObjectArraySource {static String[] run(){Object[] values={"before",null}; Stream<Object> captured=Stream.of(values);values[0]="after";return captured.toArray(String[]::new);}}"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.find("impl ObjectArraySource {").unwrap();
    let body=&output.rust[owner..];let body=&body[..body.find("\n}\n").unwrap()];
    assert!(body.contains("JavaStream::from_reference_array("),"{body}");
    assert!(!body.contains("values.iter()"),"an owning operation view is not a Vec or eager snapshot");
    assert!(!body.contains("compile_error!"),"{body}");
}
