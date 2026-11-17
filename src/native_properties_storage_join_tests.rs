use super::*;

fn prepared(source:&str,facts:&FactSet)->(Program,FactSet){
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).expect("authentic complete raw TYPE census with explicit imports");
    let pending=crate::prepare_program_after_parse(&mut parsed.program,source);
    assert!(pending.is_empty(),"{source}: {pending:?}");
    crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut[&mut parsed.program]);
    let receipt=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,receipt).unwrap();
    let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,facts);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    (resolved.program,resolved.facts)
}
fn solve(source:&str)->(Program,SignaturePlan,FactSet,RepresentationPlan){
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let (program,resolved_facts)=prepared(source,&facts);facts.extend_from(resolved_facts);
    let semantic=crate::semantic_analysis::analyze_program(&program,&facts,&FactSet::default());
    let mut facts=semantic.facts;
    let mut reps=crate::representation::plan_representations(&program,&facts);
    let plan=solve_signatures_and_provider_storage(&program,&mut reps,&semantic.usage,&mut facts,&program,None).into_parts().0;
    (program,plan,facts,reps)
}
fn method<'a>(plan:&'a SignaturePlan,owner:&str,name:&str)->&'a MethodSignaturePlan{
    plan.methods.iter().find(|(key,_)|key.type_name()==owner&&key.rust_name==name).map(|(_,value)|value).expect(name)
}
#[test]
fn genuine_properties_stores_retain_source_key_and_value_at_receiver_root(){
    let(_,plan,facts,reps)=solve(r#"import java.util.Properties;
        class LocalKey{int count;} class SyncKey{int count;}
        class Stores{
          static Properties global=new Properties();
          static void local(LocalKey key,LocalKey value){Properties p=new Properties();p.put(key,value);}
          static void shared(SyncKey key,SyncKey value){global.put(key,value);}
        }"#);
    assert!(!plan.native_contracts.properties_source_header_retentions.is_empty());
    for(_,target)in &plan.native_contracts.properties_source_header_retentions{assert!(target.path.is_empty(),"Properties has no Java generic children");}
    for (owner,sync) in [("LocalKey",false),("SyncKey",true)]{
        let providers=plan.native_contracts.source_protocol_providers.iter().filter(|p|p.type_name==owner).collect::<Vec<_>>();
        assert!(!providers.is_empty(),"{owner}");
        assert!(providers.iter().all(|p|p.physical.shared()&&p.physical.sync()==sync),"{owner}: {providers:?}");
    }
    let shared=method(&plan,"Stores","shared");
    assert!(shared.params.iter().all(|p|p.shape.ownership==OwnershipShape::Owned),"{shared:?}");
    let report=plan.resolved_native_contracts(&facts).with_representations(&reps).check();
    assert!(!report.diagnostics.iter().any(|d|d.code=="native_contract_source_provider_domain"),"{report:?}");
}
#[test]
fn defaults_closure_runs_result_to_original_and_preserves_local_read_view_direction(){
    let(_,plan,_,_)=solve(r#"import java.util.Properties; class Defaults{
        static Properties result=make(new Properties());
        static Properties make(Properties defaults){return new Properties(defaults);}
        static Properties local(Properties defaults){Properties value=new Properties(defaults);return value;}
    }"#);
    let make=method(&plan,"Defaults","make");
    assert!(make.return_shape.as_ref().unwrap().native_allocation.sync(),"{make:?}");
    assert!(make.params[0].shape.native_allocation.sync(),"{make:?}");
    assert!(!plan.native_contracts.properties_defaults.is_empty());
    let(_,local_plan,_,_)=solve(r#"import java.util.Properties; class LocalDefaults{
        static Properties global=new Properties();
        static Properties local(){Properties value=new Properties(global);return value;}
    }"#);
    let local=method(&local_plan,"LocalDefaults","local");
    assert!(!local.return_shape.as_ref().unwrap().native_allocation.sync(),"Sync defaults alone cannot promote a local owner: {local:?}");
}
#[test]
fn source_sync_owner_closes_its_properties_field_before_birth(){
    let(_,plan,_,_)=solve(r#"import java.util.Properties;
        class HolderKey{Properties values=new Properties();}
        class Keep{static Properties global=new Properties();static void save(HolderKey key){global.put(key,key);}}"#);
    let field=plan.field_shape("HolderKey","values").expect("actual SOURCE field");
    assert!(field.native_allocation.sync(),"retained Sync SOURCE owner contains actual Sync Properties: {field:?}");
    assert!(field.nested_native_allocations.is_empty(),"no fabricated generic Properties entry slots: {field:?}");
}
#[test]
fn source_foreign_provider_and_binder_properties_do_not_publish_native_store_obligations(){
    for source in [
        "class Key{} class Properties{Object put(Object k,Object v){return null;}} class Scope{static void call(Properties p,Key k){p.put(k,k);}}",
        "class Key{} class Scope<Properties>{static void empty(){} Properties value;}",
    ]{
        let(_,plan,_,_)=solve(source);
        assert!(plan.native_contracts.properties_source_header_retentions.is_empty());
    }
    assert!(crate::source_generic_allocations::native_argument_allocation_target(&crate::parser::parse_hierarchy_type("java.util.Properties"),&[]));
    assert!(!crate::source_generic_allocations::native_argument_allocation_target(&crate::parser::parse_hierarchy_type("java.util.Properties"),&[0]));
    assert!(!crate::source_generic_allocations::native_argument_allocation_target(&crate::parser::parse_hierarchy_type("foreign.Properties"),&[]));
    let expr=crate::parser::parse_expr("new Properties(17)");
    assert!(crate::native_properties_plan::select(&expr,&crate::types::TypeEnv::new(),&crate::stdlib::rust_stdlib_signature_facts()).is_none(),"capacity is a separate constructor, not a defaults original");
}

#[test]
fn selected_results_keep_nominal_wildcard_canonical_storage_and_nullable_string(){
    let(_,plan,_,_)=solve(r#"import java.util.Properties; import java.util.Enumeration;
        class Results {
            static Enumeration<?> names(Properties p){Enumeration<?> first=p.propertyNames();Enumeration<?> second=first;return second;}
            static String text(Properties p){String value=p.getProperty("key");return value;}
            static Enumeration<?> through(Enumeration<?> input){return input;}
            static Enumeration<?> again(Properties p){return through(names(p));}
        }"#);
    let names=method(&plan,"Results","names");
    for shape in names.locals.iter().map(|local|&local.shape).chain(names.return_shape.iter()){
        assert!(matches!(&shape.java_ty,JavaType::Named{name,args} if matches!(name.as_str(),"Enumeration"|"java.util.Enumeration")
            &&matches!(args.as_slice(),[JavaType::Named{name,args}] if name=="java.lang.Object"&&args.is_empty())),"{shape:?}");
        assert!(matches!(shape.nominal_java_type(),JavaType::Named{args,..} if matches!(args.as_slice(),[JavaType::Wildcard(None)])),"{shape:?}");
        assert!(shape.erased_reference_storage.at(&[0])==crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader,"actual fixed-backend Object storage: {shape:?}");
    }
    for name in ["through","again"]{
        let result=method(&plan,"Results",name).return_shape.as_ref().unwrap();
        assert_eq!(result.erased_reference_storage.at(&[0]),crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader,"{name}: {result:?}");
    }
    let text=method(&plan,"Results","text").return_shape.as_ref().unwrap();
    assert_eq!(text.java_ty,crate::types::nullable_java_type(JavaType::String),"{text:?}");
}

#[test]
fn selected_put_provider_cannot_mint_builtin_source_retention(){
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let (program,resolved_facts)=prepared("import java.util.Properties; class Key{} class Scope{static void save(Properties props,Key key){props.put(key,key);}}",&facts);facts.extend_from(resolved_facts);
    facts.facade_abi_facts.push(crate::facts::FacadeAbiFact{
        key:crate::facts::CallableKey::method("java.util.Properties","put",crate::facts::Staticness::Unknown,2),rust_path:"provider::put".into(),
        receiver:crate::facts::ReceiverAbi::BorrowedSelf,args:vec![crate::facts::FacadeSlot::Owned,crate::facts::FacadeSlot::Owned],
        return_slot:crate::facts::FacadeSlot::Owned,result:crate::facts::ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,
        provenance:crate::facts::FactProvenance::UserOverride,
    });
    let semantic=crate::semantic_analysis::analyze_program(&program,&facts,&FactSet::default());
    assert!(semantic.usage.method_entries().all(|(_,usage)|usage.native_properties_source_retentions().is_empty()));
    assert!(!crate::source_generic_allocations::native_argument_allocation_target(&crate::parser::parse_hierarchy_type("java.util.Properties<String,Object>"),&[]));
}

#[test]
fn retained_source_key_constructor_can_keep_the_actual_properties_owner_header() {
    let (_, plan, facts, reps) = solve(r#"import java.util.Properties;
        class OwnedKey {
            final Properties owner;
            OwnedKey(Properties owner) { this.owner = owner; }
            int observe() { return owner.size(); }
        }
        class Entry {
            static void run() { Properties owner = new Properties(); owner.put(new OwnedKey(owner), "value"); }
        }"#);
    let report = plan.resolved_native_contracts(&facts).with_representations(&reps).check();
    assert!(!report.diagnostics.iter().any(|diagnostic|
        diagnostic.code == "native_contract_non_native_position"
        || diagnostic.code == "native_contract_missing_requirement"), "{report:?}");
    let constructor = plan.constructors.iter().find(|(key,_)| key.type_name() == "OwnedKey")
        .map(|(_,constructor)|constructor).expect("original key constructor");
    assert_eq!(constructor.params.len(), 1);
    let owner = &constructor.params[0].shape;
    assert!(crate::native_properties_storage::object_storage_domain(owner, &facts, &reps).is_some(), "{owner:?}");
}

#[test]
fn selected_fresh_properties_cursor_keeps_actual_item_even_when_only_exception_read_is_used() {
    let (_, plan, facts, reps) = solve(r#"import java.util.Properties; import java.util.Enumeration;
        class FreshNames {
            static void read() {
                Enumeration<?> empty = new Properties().propertyNames();
                try { empty.nextElement(); } catch (java.util.NoSuchElementException expected) { }
            }
        }"#);
    let read = method(&plan, "FreshNames", "read");
    let empty = read.locals.iter().find(|local| local.name() == "empty").expect("real empty binding");
    assert_eq!(empty.shape.erased_reference_storage.at(&[0]),
        crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader, "{empty:?}");
    assert!(matches!(empty.shape.nominal_java_type(), JavaType::Named { args, .. }
        if matches!(args.as_slice(), [JavaType::Wildcard(None)])), "{empty:?}");
    let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(&empty.shape, &facts, &reps);
    assert_eq!(rendered, crate::rust_ir::RustType::Generic {
        base: "Enumeration".into(), args: vec![crate::rust_ir::RustType::Named("JavaErasedValue".into())],
    });
}

#[test]
fn properties_object_inputs_publish_canonical_original_abi_across_real_local_and_return_edges() {
    let (_, plan, facts, reps) = solve(r#"import java.util.Properties;
        class ObjectInputs {
            static int effects;
            static Object value() { effects++; return "value"; }
            static Object identity(Object input) { return input; }
            static void save(Properties properties) {
                Object previous = new Object();
                Object alias = previous;
                properties.put("old", alias);
                properties.put(null, identity(value()));
            }
        }"#);
    let save = method(&plan, "ObjectInputs", "save");
    let mut endpoints = save.locals.iter().filter(|local| matches!(local.name(), "previous" | "alias"))
        .map(|local| &local.shape).collect::<Vec<_>>();
    let value = method(&plan, "ObjectInputs", "value");
    let identity = method(&plan, "ObjectInputs", "identity");
    endpoints.extend(value.return_shape.iter());
    endpoints.extend(identity.return_shape.iter());
    endpoints.push(&identity.params[0].shape);
    assert_eq!(endpoints.len(), 5, "all original producer/binding/call endpoints are represented");
    for shape in endpoints {
        assert_eq!(shape.erased_reference_storage.at(&[]),
            crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader, "{shape:?}");
        let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, &facts, &reps);
        assert!(!crate::emit::emit_type(&rendered).contains("dyn std::any::Any"), "{shape:?}: {rendered:?}");
    }
}

#[test]
fn replacement_properties_put_does_not_canonicalize_an_unrelated_object_producer() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let (program, resolved) = prepared(r#"import java.util.Properties;
        class ExternalStore { static Object value() { return "value"; }
            static void save(Properties properties) { properties.put("key", value()); } }"#, &facts);
    facts.extend_from(resolved);
    facts.facade_abi_facts.push(crate::facts::FacadeAbiFact {
        key: crate::facts::CallableKey::method("java.util.Properties", "put", crate::facts::Staticness::Unknown, 2),
        rust_path: "provider::put".into(), receiver: crate::facts::ReceiverAbi::BorrowedSelf,
        args: vec![crate::facts::FacadeSlot::Owned; 2], return_slot: crate::facts::FacadeSlot::Owned,
        result: crate::facts::ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None,
        provenance: crate::facts::FactProvenance::UserOverride,
    });
    let semantic = crate::semantic_analysis::analyze_program(&program, &facts, &FactSet::default());
    assert!(semantic.usage.method_entries().all(|(_, usage)| usage.native_properties_object_inputs().is_empty()));
}

#[test]
fn original_native_string_cast_local_keeps_its_header_after_canonical_cursor_read() {
    let (_, plan, facts, reps) = solve(r#"import java.util.Properties; import java.util.Enumeration;
        class CastName {
            static boolean read(Properties values) {
                Enumeration<?> names = values.propertyNames();
                String name = (String) names.nextElement();
                return "key".equals(name);
            }
        }"#);
    let read = method(&plan, "CastName", "read");
    let name = read.locals.iter().find(|local| local.name() == "name").expect("actual name binding");
    assert!(native_jdk_string_return_type(name.shape.nominal_java_type(), &facts), "{name:?}");
    assert_eq!(name.shape.dispatch, DispatchShape::Concrete, "{name:?}");
    assert_ne!(name.shape.view, ViewShape::ErasedObjectView, "{name:?}");
    let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(&name.shape, &facts, &reps);
    let text = crate::emit::emit_type(&rendered);
    assert!(text.contains("JavaString") && !text.contains("dyn std::any::Any"), "{name:?}: {text}");
}

#[test]
fn native_string_local_normalization_requires_both_real_endpoints_and_default_backend() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let native = JavaType::Named { name: "java.lang.String".into(), args: vec![] };
    let erased = vec![SignatureConstraint::RequiredDispatch(DispatchShape::ErasedObject),
        SignatureConstraint::RequiredView(ViewShape::ErasedObjectView)];
    let mut positive = erased.clone();
    assert!(normalize_declared_native_string_local_constraints(&native, &native, &facts, &mut positive));
    assert!(positive.contains(&SignatureConstraint::RequiredDispatch(DispatchShape::Concrete)));
    for (actual, declared) in [
        (JavaType::Named { name: "p.String".into(), args: vec![] }, native.clone()),
        (native.clone(), JavaType::Named { name: "p.String".into(), args: vec![] }),
        (JavaType::Named { name: "java.lang.Object".into(), args: vec![] }, native.clone()),
    ] {
        let mut constraints = erased.clone();
        assert!(!normalize_declared_native_string_local_constraints(&actual, &declared, &facts, &mut constraints));
        assert_eq!(constraints, erased);
    }
    for source in [
        "class String {} class SourceScope { String value; }",
        "class BinderScope<String> { String value; }",
    ] {
        let (program, selected_facts) = prepared(source, &facts);
        let field_type = program.types.iter().flat_map(|owner| owner.members.iter()).find_map(|member|
            if let Member::Field(field) = member { Some(&field.ty) } else { None }).expect("authentic SOURCE/binder declaration");
        let mut constraints = erased.clone();
        assert!(!normalize_declared_native_string_local_constraints(field_type, field_type, &selected_facts, &mut constraints),
            "an original SOURCE/binder String is not the platform header: {field_type:?}");
        assert_eq!(constraints, erased);
    }
    for provenance in [crate::facts::FactProvenance::UserOverride, crate::facts::FactProvenance::ExternalLibraryPack] {
        let mut mapped = facts.clone();
        mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(), rust_type_name: "JavaString".into(),
            reference_identity_method: None, provenance,
        });
        let mut constraints = erased.clone();
        assert!(!normalize_declared_native_string_local_constraints(&native, &native, &mapped, &mut constraints));
        assert_eq!(constraints, erased, "same Rust spelling cannot certify the original String backend");
    }
}

#[test]
fn properties_string_product_preserves_actual_stored_source_chain_and_immutable_header_requirements() {
    let (_, plan, facts, reps) = solve(r#"import java.util.Properties;
        import java.util.List; import java.util.ArrayList; import java.util.Objects;
        class StringEntry {
            String name;
            StringEntry(String name) { this.name = name; }
            void set(String name) { this.name = name; }
            String get() { return name; }
            public int hashCode() { return Objects.hash(name); }
        }
        class StringDomain {
            static List<StringEntry> entries = new ArrayList<StringEntry>();
            static String read(StringEntry entry) { String local = entry.get(); return local; }
            static void save(Properties properties) {
                String loaded = properties.getProperty("name");
                StringEntry entry = new StringEntry(loaded);
                entries.add(entry);
                String replacement = properties.getProperty("replacement");
                entry.set(replacement);
                String local = read(entry);
                Objects.hash(local);
                StringBuilder sink = new StringBuilder();
                sink.append(loaded);
                sink.append(entry.name);
                sink.append(entry.get());
                sink.append(local);
            }
        }"#);
    let field = plan.field_shape("StringEntry", "name").expect("actual SOURCE String field");
    assert!(crate::native_jdk_string::slot_owner(field, &EffectiveFacts::new(&facts)).is_some(), "{field:?}");
    let mut string_requirements = 0;
    for requirement in &plan.native_contracts.requirements {
        let crate::plan_contracts::SlotResolution::Resolved(shape) = plan.native_contract_shape(&requirement.slot.node) else { continue; };
        if !requirement.slot.path.is_empty()
            || crate::native_jdk_string::slot_owner(shape, &EffectiveFacts::new(&facts)).is_none() { continue; }
        string_requirements += 1;
        assert_eq!(shape.native_allocation.join(requirement.placement), shape.native_allocation,
            "a selected String publication must preserve the actual accumulated header domain: {requirement:?}; {shape:?}");
        assert!(!requirement.placement.interior_mutable(), "immutable String never acquires a mutable payload shell: {requirement:?}");
    }
    assert!(string_requirements > 0, "the actual selected StringBuilder append call graph must exercise String header requirements, not merely empty validation");
    for name in ["get", "set"] {
        let method = method(&plan, "StringEntry", name);
        for shape in method.return_shape.iter().chain(method.params.iter().map(|param| &param.shape)) {
            if crate::native_jdk_string::slot_owner(shape, &EffectiveFacts::new(&facts)).is_some() {
                assert!(!crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, &facts, &reps)).contains("RefCell"), "String stores its existing immutable header: {shape:?}");
            }
        }
    }
    let report = plan.resolved_native_contracts(&facts).with_representations(&reps).check();
    assert!(!report.diagnostics.iter().any(|diagnostic| diagnostic.code == "native_contract_missing_requirement"), "{report:?}");
}
