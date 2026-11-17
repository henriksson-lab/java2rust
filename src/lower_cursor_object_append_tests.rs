use super::*;

fn facts() -> FactSet { let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;facts }
fn object() -> JavaType {JavaType::Named{name:"java.lang.Object".into(),args:vec![]}}
fn cursor(owner:&str,nullable:bool)->RustSlotShape {
    let child=if nullable{crate::types::nullable_java_type(object())}else{object()};
    let mut shape=RustSlotShape::for_storage(JavaType::Named{name:owner.into(),args:vec![child]});
    shape.erased_reference_storage.require_canonical_at(&[0]);shape
}

#[test]
fn selected_enumeration_and_iterator_reads_publish_actual_owned_nullable_headers() {
    let facts=facts();let reps=RepresentationPlan::default();
    for (owner,method) in [("java.util.Iterator","next"),("java.util.Enumeration","nextElement")] {
        for nullable in [false,true] {
            let mut env=ShapeEnv::new();env.insert_local_shape("cursor",cursor(owner,nullable));
            let expr=crate::parser::parse_expr(&format!("cursor.{method}()"));
            let shape=crate::expr_shape::native_stored_call_result_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&facts))).unwrap();
            assert_eq!(shape.ownership,OwnershipShape::Owned);assert_eq!(shape.optional_element_type().is_some(),nullable);
            assert!(crate::erased_reference_storage::canonical_header_slot(&shape,&facts));
            let expected=if nullable{"Option<JavaErasedValue>"}else{"JavaErasedValue"};
            assert_eq!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&shape,&facts,&reps)),expected);
        }
    }
    let mut env=ShapeEnv::new();env.insert_local_shape("cursor",cursor("foreign.Enumeration",false));
    let expr=crate::parser::parse_expr("cursor.nextElement()");
    assert!(crate::expr_shape::native_stored_call_result_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&facts))).is_none());
    let mut env=ShapeEnv::new();env.insert_local_shape("cursor",cursor("Enumeration",false));env.insert_type_param_declaration("Enumeration",None);
    assert!(crate::expr_shape::native_stored_call_result_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&facts))).is_none());
}

#[test]
fn owned_cursor_append_stages_once_without_erased_recovery_and_uses_checked_nullable_display() {
    for nullable in [false,true] {
        let mut env=ShapeEnv::new();env.insert_local_shape("cursor",cursor("java.util.Iterator",nullable));
        env.insert_local_shape("out",RustSlotShape::for_storage(JavaType::Named{name:"StringBuilder".into(),args:vec![]}));
        let ctx=LowerCtx{result_propagation_mode:ResultPropagationMode::Propagate,..tests::lower_test_ctx_with_facts(facts())};
        let expr=crate::parser::parse_expr("out.append(cursor.next())");
        let (value,_)=lower_native_object_append(&expr,&env,ctx).unwrap();let rust=emit::emit_expr(&value);
        assert_eq!(rust.matches("next_result()").count(),1,"{rust}");
        assert!(!rust.contains("java_clone_erased_object_ref"),"a checked owned cursor item must not be recopied or borrow-guessed: {rust}");
        assert!(rust.contains(if nullable{"java_generic_optional_to_string_result"}else{"java_erased_object_to_string_result"}),"{rust}");
        assert!(rust.find("let __java_append_checked_receiver").unwrap()<rust.find("_to_string_result").unwrap(),"null receiver policy precedes virtual display: {rust}");
    }
}

fn owned_translation(source:&str)->crate::Translation {
    use crate::original_java_authority::{OriginalEncoding,OriginalTypeUnitRole,OwnedOriginalAnalysisRequest,VerifiedOriginalEnvironment};
    let root=std::env::temp_dir().join(format!("java2rust-cursor-append-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
    let file=root.join(format!("{}.java",parsed.program.types[0].name));std::fs::write(&file,source).unwrap();
    let environment=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("analysis")}).unwrap());
    let context=environment.type_selection_context(&[(file.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
    let mut facts=facts();facts.original_object_equals_context=Some(environment.object_equals_context(&[(file.clone(),&parsed)]).unwrap());
    facts.original_raw_collection_context=Some(environment.raw_collection_context(&[(file.clone(),&parsed)]).unwrap());
    let units=[(Some(file.as_path()),OriginalTypeUnitRole::Primary)];
    let output=crate::translate_source_with_facts_and_original_type_context(source,&facts,crate::OriginalTypeSelectionBinding{context:&context,units:&units});
    std::fs::remove_dir_all(root).unwrap();output
}
fn method<'a>(rust:&'a str,owner:&str,name:&str)->&'a str {
    let body=rust.split(&format!("impl {owner} {{")).nth(1).expect(rust);
    let start=body.find(&format!("fn {name}")).expect(body);let body=&body[start..];
    let end=body[3..].find("\n    pub fn ").map_or(body.len(),|index|index+3);&body[..end]
}

#[test]
fn original_append_fixture_carries_copy_demand_through_wildcard_parameter_and_cursor() {
    let output=owned_translation(include_str!("../tests/fixtures/CliObjectAppendProbe.java"));
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let render=method(&output.rust,"CliObjectAppendProbe","render");
    assert!(render.contains("JavaErasedValue"),"original stored/read Object position must reach cursor ABI: {render}");
    assert!(!render.contains("Option<Box<dyn std::any::Any>>"),"copied erased storage cannot require dynAny Clone: {render}");
    assert!(render.contains("java_generic_optional_to_string_result"),"nullable display must retain checked callback effects: {render}");
    let run=method(&output.rust,"CliObjectAppendProbe","run");
    assert!(!run.contains("java_clone_erased_object_ref(cursor.next_result()")&&!run.contains("java_clone_erased_object_ref(failure.next_result()"),"owned checked cursor output cannot enter a borrowed clone helper: {run}");
}

pub(super) const NULLABLE_THROW_SOURCE:&str="import java.util.*; public class NullableObjectAppendProbe {static int calls; static class Throwing {public String toString(){calls++;throw new IllegalStateException();}}public static int run(){List<Object> values=new ArrayList<Object>();values.add(null);values.add(new Throwing());Iterator<?> cursor=values.iterator();StringBuilder out=new StringBuilder();try{while(cursor.hasNext()){out.append(cursor.next());}return 1;}catch(IllegalStateException expected){}return calls==1?0:2;}}";
#[test]
fn nullable_cursor_display_propagates_source_throw_instead_of_infallible_display_panic() {
    let output=owned_translation(NULLABLE_THROW_SOURCE);assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let run=method(&output.rust,"NullableObjectAppendProbe","run");
    assert!(run.contains("JavaIterator<Option<JavaErasedValue>>"),"{run}");
    assert!(run.contains("java_generic_optional_to_string_result")&&run.contains("IllegalStateException"),"{run}");
    assert!(!run.contains("java_erased_object_to_string("),"optional value must preserve checked virtual display: {run}");
}

#[test]
fn selected_cursor_provider_or_source_receiver_cannot_supply_native_read_shape() {
    let mut env=ShapeEnv::new();env.insert_local_shape("cursor",cursor("java.util.Enumeration",false));
    let expr=crate::parser::parse_expr("cursor.nextElement()");let reps=RepresentationPlan::default();
    for provenance in [crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack] {
        let mut changed=facts();changed.facade_abi_facts.push(crate::facts::FacadeAbiFact{key:crate::facts::CallableKey::method("java.util.Enumeration","nextElement",crate::facts::Staticness::Unknown,0),rust_path:"provider::next".into(),receiver:crate::facts::ReceiverAbi::BorrowedSelf,args:vec![],return_slot:crate::facts::FacadeSlot::Owned,result:crate::facts::ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,provenance});
        assert!(crate::expr_shape::native_stored_call_result_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&changed))).is_none());
    }
    let parsed=crate::parser::parse_java_source("class Enumeration {Object nextElement(){return null;}}");
    let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
    let mut changed=facts();changed.extend_from(resolved.facts);
    let mut env=ShapeEnv::new();env.insert_local_shape("cursor",cursor("Enumeration",false));
    assert!(crate::expr_shape::native_stored_call_result_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&changed))).is_none());
}

#[test]
fn selected_properties_query_only_source_keys_request_local_header_without_store_escape() {
    let source="import java.util.Properties; class OnlyQuery {public int hashCode(){return 7;} public boolean equals(Object other){return this==other;}} class PropertyQueries {Object read(Properties props,OnlyQuery key){return props.get(key);} boolean contains(Properties props,OnlyQuery key){return props.containsKey(key);}}";
    let parsed=crate::parser::parse_java_source(source);
    let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    let mut facts=facts();facts.extend_from(resolved.facts);
    let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&facts,&FactSet::default());
    let mut selected=0;
    for (_,usage) in semantic.usage.method_entries() {
        let rows=usage.native_object_query_source_headers();
        if rows.iter().any(|(owner,_,source)|owner=="OnlyQuery"&&source.as_ref().is_some_and(|slot|slot.path.is_empty())) {
            selected+=1;
            assert!(usage.native_properties_source_retentions().is_empty(),"a query must not become a stored Properties entry");
        }
    }
    assert_eq!(selected,2,"get and containsKey need the actual Source header even when no store creates one");
}

#[test]
fn inline_cursor_factory_provider_cannot_inherit_the_container_canonical_child() {
    let mut env=ShapeEnv::new();let mut values=RustSlotShape::for_storage(JavaType::Named{name:"java.util.List".into(),args:vec![object()]});
    values.erased_reference_storage.require_canonical_at(&[0]);env.insert_local_shape("values",values);
    let expr=crate::parser::parse_expr("values.iterator().next()");let reps=RepresentationPlan::default();let native=facts();
    let read=crate::expr_shape::native_stored_call_result_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&native))).unwrap();
    assert!(crate::erased_reference_storage::canonical_header_slot(&read,&native),"default factory copies its actual header");
    for provenance in [crate::facts::FactProvenance::UserOverride,crate::facts::FactProvenance::ExternalLibraryPack] {
        let mut provider=facts();provider.facade_abi_facts.push(crate::facts::FacadeAbiFact{key:crate::facts::CallableKey::method("java.util.List","iterator",crate::facts::Staticness::Unknown,0),rust_path:"provider::cursor".into(),receiver:crate::facts::ReceiverAbi::BorrowedSelf,args:vec![],return_slot:crate::facts::FacadeSlot::Owned,result:crate::facts::ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,provenance});
        let shape=crate::expr_shape::native_stored_call_result_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&provider)));
        assert!(!shape.as_ref().is_some_and(|shape|crate::erased_reference_storage::canonical_header_slot(shape,&provider)),"custom factory owns its output ABI; collection canonical child is not evidence: {shape:?}");
    }
}


#[test]
fn source_used_only_by_list_store_is_born_in_original_header_before_cursor_copy() {
    let source = "import java.util.*; public class ListOnlySourceBirth {static int calls; static class OnlyStored {public String toString(){calls++;return \"stored\";}}public static int run(){List<Object> values=new ArrayList<Object>();values.add(new OnlyStored());Iterator<?> cursor=values.iterator();StringBuilder out=new StringBuilder();out.append(cursor.next());return calls==1&&out.toString().equals(\"stored\")?0:1;}}";
    let output = owned_translation(source);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let run = method(&output.rust, "ListOnlySourceBirth", "run");
    assert!(!run.contains("compile_error!"), "fresh SOURCE List storage must acquire its own producer obligation: {run}");
    // The original payload constructor can stay private to the allocation
    // producer. Verify the actual owning-reference birth, not a guessed ABI
    // for every function named `new` in the runtime/support bundle.
    let owner = "ListOnlySourceBirth_OnlyStored";
    let constructor = method(&output.rust, owner, "new");
    let stage = run.split("__java_canonical_erasure_source: ").nth(1).expect(run);
    let declared = stage.split(" = ").next().expect(stage);
    let local_header = format!("std::rc::Rc<{owner}>");
    let mutable_header = format!("std::rc::Rc<std::cell::RefCell<{owner}>>");
    assert!(declared == local_header || declared == mutable_header,
        "actual original allocation must be an owning Local header: {stage}");
    let construction = stage.split(';').next().expect(stage);
    let owns_at_constructor = constructor.contains(&format!("fn new() -> {declared}"));
    if !owns_at_constructor {
        assert!(constructor.contains(&format!("fn new() -> {owner} {{")), "{constructor}");
        let allocation = if declared == local_header {
            format!("std::rc::Rc::new({owner}::new())")
        } else {
            format!("std::rc::Rc::new(std::cell::RefCell::new({owner}::new()))")
        };
        assert!(construction.contains(&allocation), "the fresh payload is wrapped exactly at original birth: {construction}");
        assert_eq!(construction.matches("std::rc::Rc::new(").count(), 1, "exactly one fresh owning header: {construction}");
    }
    assert_eq!(run.matches(&format!("{owner}::new(")).count(), 1, "construct the original once: {run}");
    assert!(!construction.contains("clone"), "copying the payload cannot manufacture original identity: {construction}");
    assert_eq!(run.matches(&format!("{owner}::__java_erased_reference_with_object_equals(")).count(), 1,
        "store uses the selected typed original factory once: {run}");
    assert!(run.contains("JavaIterator<JavaErasedValue>") && run.contains("java_erased_object_to_string_result"),
        "actual owning cursor item and checked virtual display must agree: {run}");
    assert!(!run.contains("java_clone_erased_object_ref"), "owned cursor result is not recopied: {run}");
}


#[test]
fn list_source_header_domain_uses_actual_child_domain_without_granting_canonical_copy() {
    let facts = facts(); let reps = RepresentationPlan::default();
    for sync in [false, true] {
        let mut list = RustSlotShape::for_storage(JavaType::Named { name: "java.util.List".into(), args: vec![object()] });
        list.require_native_allocation_at(&[0], crate::storage_strategy::StoragePlacement::new(true, false, sync));
        let domain = crate::plan_contracts::native_list_source_header_domain(&list, &[0], &facts, &reps).unwrap();
        assert!(domain.shared()); assert!(!domain.interior_mutable()); assert_eq!(domain.sync(), sync);
        assert!(!list.erased_reference_storage.paths().any(|_| true), "header retention is independent of original canonical-copy proof");
        assert!(crate::plan_contracts::native_list_source_header_domain(&list, &[], &facts, &reps).is_none());
        assert!(crate::plan_contracts::native_list_source_header_domain(&list, &[1], &facts, &reps).is_none());
    }
    for owner in ["foreign.List", "java.util.Set"] {
        let list = RustSlotShape::for_storage(JavaType::Named { name: owner.into(), args: vec![object()] });
        assert!(crate::plan_contracts::native_list_source_header_domain(&list, &[0], &facts, &reps).is_none());
    }
}

#[test]
fn selected_list_source_store_provider_source_and_foreign_receivers_add_no_retention() {
    let source = "import java.util.List; class Item {} class Stores {void keep(List<Object> list){list.add(new Item());}}";
    let parsed = crate::parser::parse_java_source(source);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    for provenance in [crate::facts::FactProvenance::UserOverride, crate::facts::FactProvenance::ExternalLibraryPack] {
        let mut facts = facts(); facts.extend_from(resolved.facts.clone());
        facts.facade_abi_facts.push(crate::facts::FacadeAbiFact {
            key: crate::facts::CallableKey::method_with_params("java.util.List", "add", crate::facts::Staticness::Instance,
                vec![crate::facts::TypePattern::exact("Item")]),
            rust_path: "provider::add".into(), receiver: crate::facts::ReceiverAbi::BorrowedSelf,
            args: vec![crate::facts::FacadeSlot::Owned], return_slot: crate::facts::FacadeSlot::Owned,
            result: crate::facts::ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None, provenance,
        });
        // A pack fact's mere presence is not selected ABI authority: an
        // Any-parameter declaration may lose to a more-specific builtin.
        // Verify the exact invocation selects this concrete provider first.
        let item = JavaType::Named { name: "Item".into(), args: vec![] };
        let selected = facts.facade_abi_for_external_call("java.util.List", "add", 1, &[item])
            .expect("selected exact Item provider facade");
        assert_eq!(selected.provenance, provenance, "negative must exercise selected provider, not an unused fact: {selected:?}");
        assert_eq!(selected.rust_path, "provider::add");
        let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &facts, &FactSet::default());
        let rows = semantic.usage.method_entries().flat_map(|(key,body)|
            body.native_list_source_header_retentions().iter().map(move |row| (key,row))).collect::<Vec<_>>();
        assert!(rows.is_empty(), "selected provider {provenance:?} must own its storage ABI; unexpected rows: {rows:?}");
    }
    for source in [
        "class Item {} class List<T> {void add(T value){}} class Stores {void keep(List<Object> list){list.add(new Item());}}",
        "class Item {} class Stores {void keep(foreign.List<Object> list){list.add(new Item());}}",
    ] {
        let parsed = crate::parser::parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = facts(); facts.extend_from(resolved.facts);
        let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &facts, &FactSet::default());
        let rows = semantic.usage.method_entries().flat_map(|(key,body)|
            body.native_list_source_header_retentions().iter().map(move |row| (key,row))).collect::<Vec<_>>();
        assert!(rows.is_empty(), "SOURCE/foreign receiver has no native List store permission: {source}; unexpected rows: {rows:?}");
    }
}
