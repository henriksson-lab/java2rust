//! Real original TYPE scopes must separate stream-spelled binders from runtime
//! operation headers before facts-only signature and rendering policies run.
use crate::{
    effective_facts::EffectiveFacts,
    facts::FactSet,
    java_ir::{JavaType, Member, Program, TypeDecl},
    representation::RepresentationPlan,
    signature::{SignaturePlan, MethodSignaturePlan},
    slot_shape::RustSlotShape,
};

struct Prepared {
    program: Program,
    facts: FactSet,
    representations: RepresentationPlan,
    signatures: SignaturePlan,
}
fn prepare(source: &str) -> Prepared {
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let census=crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program,source)]).expect("authentic original TYPE census");
    assert!(crate::prepare_program_after_parse(&mut parsed.program,source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let catalog=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(catalog.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let receipt=census.seal_prepared(&parsed.program,&[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,receipt).unwrap();
    let external=crate::effective_external_facts_with_stdlib(&FactSet::default(),None);
    let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,parsed.diagnostics,&symbols,&external);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    let mut semantic=crate::semantic_analysis::analyze_program_with_config(
        &resolved.program,&resolved.facts,&external,crate::semantic_analysis_config_from_facts(&external));
    semantic.facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(
        &resolved.program,&semantic.usage,&resolved.facts);
    let aliases=symbols.current_prepared_source_aliases(&resolved.program);
    let representations=crate::representation::plan_representations_with_prepared_source_aliases(
        &resolved.program,&semantic.facts,aliases.as_ref());
    let signatures=crate::signature::solve_signatures_with_facts(
        &resolved.program,&representations,&semantic.usage,&semantic.facts);
    Prepared{program:resolved.program,facts:semantic.facts,representations,signatures}
}
fn owner(prepared:&Prepared)->&TypeDecl { &prepared.program.types[0] }
fn named(ty:&JavaType)->&str {
    match crate::types::without_nullable(ty) {
        JavaType::Named{name,args} if args.is_empty()=>name,
        other=>panic!("expected exact binder/qualified reference, got {other:?}"),
    }
}
fn field<'a>(prepared:&'a Prepared,name:&str)->(&'a crate::java_ir::FieldDecl,&'a RustSlotShape){
    let owner=owner(prepared);
    let field=owner.members.iter().find_map(|member|if let Member::Field(field)=member{
        (field.name==name).then_some(field)
    }else{None}).unwrap();
    (field,prepared.signatures.field_shape_for_declared_field(owner,field).unwrap())
}
fn method<'a>(prepared:&'a Prepared,name:&str)->(&'a crate::java_ir::MethodDecl,&'a MethodSignaturePlan){
    let owner=owner(prepared);
    let method=owner.members.iter().find_map(|member|if let Member::Method(method)=member{
        (method.name==name).then_some(method)
    }else{None}).unwrap();
    (method,prepared.signatures.method_signature(owner,method).unwrap())
}
fn physical(prepared:&Prepared,shape:&RustSlotShape,binder:&str)->String {
    crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        shape,&prepared.facts,&prepared.representations)).replace(binder,"__BINDER__")
}
fn assert_binder(prepared:&Prepared,ty:&JavaType,fresh:&str,original:&str){
    assert_eq!(named(ty),fresh,"the actual prepared TYPE must retain its binder");
    if original!="T" {assert_ne!(fresh,original,"stream binder needs distinct original identity before native facts");}
    let effective=EffectiveFacts::new(&prepared.facts);
    assert!(!effective.native_input_stream_reference_environment(ty),"generic binder cannot own native IO: {ty:?}");
    assert!(!effective.native_file_input_stream_reference_carrier(ty),"generic binder cannot own descriptor state: {ty:?}");
    assert!(!effective.native_shared_reference_carrier(ty),"generic binder cannot acquire native header clone permission: {ty:?}");
}
fn assert_alpha_slot(left:&Prepared,left_shape:&RustSlotShape,left_binder:&str,right:&Prepared,right_shape:&RustSlotShape,right_binder:&str){
    assert_eq!(physical(left,left_shape,left_binder),physical(right,right_shape,right_binder),
        "stream-spelled binder must have the same physical ABI as T: {left_shape:?} versus {right_shape:?}");
    assert_eq!(left_shape.ownership,right_shape.ownership);
    assert_eq!(left_shape.view,right_shape.view);
    assert_eq!(left_shape.dispatch,right_shape.dispatch);
    assert_eq!(left_shape.native_allocation,right_shape.native_allocation);
}
fn assert_qualified_fields(prepared:&Prepared){
    let (fis,shape)=field(prepared,"native_fis");
    assert_eq!(named(&fis.ty),"java.io.FileInputStream","qualified platform TYPE must not be renamed with binder");
    assert!(EffectiveFacts::new(&prepared.facts).native_file_input_stream_reference_carrier(&fis.ty));
    assert!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        shape,&prepared.facts,&prepared.representations)).contains("FileInputStream"));
    let (base,_)=field(prepared,"native_base");
    assert_eq!(named(&base.ty),"java.io.InputStream");
    assert!(!EffectiveFacts::new(&prepared.facts).native_input_stream_reference_environment(&base.ty),
        "qualified opaque base ABI is not the newly admitted short runtime alias");
}

#[test]
fn class_stream_binders_have_t_field_parameter_and_return_abi_with_qualified_jdk_peers(){
    let source=|binder:&str|format!("class B<{binder}> {{ {binder} field; {binder} read(){{return field;}} {binder} id({binder} value){{return value;}} java.io.FileInputStream native_fis; java.io.InputStream native_base; }}");
    let control=prepare(&source("T"));let control_binder=&owner(&control).type_params[0];
    for original in ["InputStream","FileInputStream"] {
        let prepared=prepare(&source(original));let fresh=&owner(&prepared).type_params[0];
        assert_qualified_fields(&prepared);
        let (value,shape)=field(&prepared,"field");assert_binder(&prepared,&value.ty,fresh,original);
        assert_alpha_slot(&prepared,shape,fresh,&control,field(&control,"field").1,control_binder);
        for name in ["read","id"] {
            let (declaration,signature)=method(&prepared,name);let (_,expected)=method(&control,name);
            assert_binder(&prepared,&declaration.return_type,fresh,original);
            assert_alpha_slot(&prepared,signature.return_shape().unwrap(),fresh,&control,expected.return_shape().unwrap(),control_binder);
            if name=="id" {
                assert_binder(&prepared,&declaration.params[0].ty,fresh,original);
                assert_alpha_slot(&prepared,signature.params()[0].shape(),fresh,&control,expected.params()[0].shape(),control_binder);
            }
        }
    }
}

#[test]
fn method_stream_binders_have_t_parameter_and_return_abi_with_qualified_jdk_peers(){
    let source=|binder:&str|format!("class B {{ static <{binder}> {binder} id({binder} value){{return value;}} java.io.FileInputStream native_fis; java.io.InputStream native_base; }}");
    let control=prepare(&source("T"));let (control_method,control_signature)=method(&control,"id");let control_binder=&control_method.type_params[0];
    for original in ["InputStream","FileInputStream"] {
        let prepared=prepare(&source(original));assert_qualified_fields(&prepared);
        let (declaration,signature)=method(&prepared,"id");let fresh=&declaration.type_params[0];
        assert_binder(&prepared,&declaration.params[0].ty,fresh,original);
        assert_binder(&prepared,&declaration.return_type,fresh,original);
        assert_alpha_slot(&prepared,signature.params()[0].shape(),fresh,&control,control_signature.params()[0].shape(),control_binder);
        assert_alpha_slot(&prepared,signature.return_shape().unwrap(),fresh,&control,control_signature.return_shape().unwrap(),control_binder);
    }
}

#[test]
fn constructor_stream_binders_have_t_parameter_abi_with_qualified_jdk_peers(){
    let source=|binder:&str|format!("class B {{ <{binder}> B({binder} value){{}} java.io.FileInputStream native_fis; java.io.InputStream native_base; }}");
    let control=prepare(&source("T"));let control_owner=owner(&control);
    let control_constructor=control_owner.members.iter().find_map(|member|if let Member::Constructor(value)=member{Some(value)}else{None}).unwrap();
    let control_signature=control.signatures.constructor_signature(control_owner,control_constructor).unwrap();let control_binder=&control_constructor.type_params[0];
    for original in ["InputStream","FileInputStream"] {
        let prepared=prepare(&source(original));assert_qualified_fields(&prepared);let owner=owner(&prepared);
        let constructor=owner.members.iter().find_map(|member|if let Member::Constructor(value)=member{Some(value)}else{None}).unwrap();
        let signature=prepared.signatures.constructor_signature(owner,constructor).unwrap();let fresh=&constructor.type_params[0];
        assert_binder(&prepared,&constructor.params[0].ty,fresh,original);
        assert_alpha_slot(&prepared,signature.params()[0].shape(),fresh,&control,control_signature.params()[0].shape(),control_binder);
    }
}
