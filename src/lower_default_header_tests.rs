//! Current original SOURCE producer local storage and alias contracts.
use super::*;
const ORIGINAL: &str = include_str!("../tests/fixtures/DefaultHeaderProbe.java");
fn source_method<'a>(rust: &'a str, owner: &str, name: &str) -> &'a str {
    let owner_marker = format!("impl {owner} {{");
    let owner = rust.split(owner_marker.as_str()).nth(1).expect("actual SOURCE owner");
    let start = owner.find(&format!("pub fn {name}(")).expect("actual SOURCE method");
    let method = &owner[start..];
    let open = method.find('{').expect("body");
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for (offset, ch) in method[open..].char_indices() {
        if quoted {
            if escaped { escaped = false; } else if ch == '\\' { escaped = true; }
            else if ch == '"' { quoted = false; }
        } else if ch == '"' { quoted = true; }
        else if ch == '{' { depth += 1; }
        else if ch == '}' { depth -= 1; if depth == 0 { return &method[..open+offset+1]; } }
    }
    panic!("balanced SOURCE method body")
}
#[test]
fn wildcard_default_static_local_alias_and_raw_view_copy_original_header() {
    let translated = crate::translate_source(ORIGINAL);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    for name in ["copy_only", "raw_view"] {
        let method = source_method(&translated.rust, "DefaultHeaderProbe", name);
        assert!(method.contains("std::clone::Clone>::clone"), "owning original-header operation: {method}");
        assert!(!method.contains("compile_error!") && !method.contains("downcast")
            && !method.contains(".as_any()") && !method.contains("Box::new")
            && !method.contains(".apply(") && !method.contains("::apply("),
            "a Java reference copy must neither recover a payload nor invoke/replace the callback: {method}");
    }
    let method = source_method(&translated.rust, "DefaultHeaderProbe", "copy_only");
    assert_eq!(method.matches("__static_DEFAULT()").count(), 2,
        "one getter per original Java field read, including later reassignment: {method}");
    assert!(method.contains("Box<dyn DefaultProducer<JavaErasedValue, JavaException>>"),
        "local storage and initializer coercion must share the actual SOURCE physical header: {method}");
    let run = source_method(&translated.rust, "DefaultHeaderProbe", "run");
    assert_eq!(run.matches("DefaultHeaderProbe::read_default(").count() + run.matches("Self::read_default(").count(), 1,
        "selected source getter evaluated once: {run}");
}

// Reuse authentic sealed-original/current namespace + semantic + signature
// harness already present in lower_generic_return_carrier_tests.rs.
const PROOF_SOURCE: &str = r#"
interface Producer<T,E extends Throwable> {
 T apply(java.lang.String text) throws E;
 Producer<?,RuntimeException> DEFAULT = text -> text;
}
class P { static Producer<?,?> run() { return Producer.DEFAULT; } }
"#;
#[test]
fn wildcard_default_copy_requires_current_declaration_signature_and_emitter() {
    let ctx = super::generic_return_carrier_contracts::prepared(PROOF_SOURCE);
    let interface = ctx.program.types.iter().find(|ty| ty.name == "Producer").unwrap();
    assert!(ctx.representations.source_producer_declaration(interface,
        ctx.support_local_type_program, ctx.facts).is_some(), "exact current SOURCE proof");
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let target = ctx.signatures.required_method_signature(owner, method).return_shape().unwrap();
    assert!(current_source_producer_header_recipe_for_slot(target, ctx).is_some(),
        "actual settled current header proof, not trait spelling");
    let env = shape_env_for_method(owner, method,
        ctx.signatures.required_method_signature(owner, method), ctx.signatures);
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else { panic!("selected getter"); };
    let actual = physical_call_value_shape(expr, &env, ctx);
    assert!(current_source_producer_header_recipe_for_slot(&actual, ctx).is_some(),
        "selected static getter must publish actual owning header");
    let mut stale = ctx.support_local_type_program.clone();
    let producer = stale.types.iter_mut().find(|ty| ty.name == "Producer").unwrap();
    let sam = producer.members.iter_mut().find_map(|member| match member {
        Member::Method(method) if method.name == "apply" => Some(method), _ => None,
    }).unwrap();
    sam.return_type = JavaType::String;
    let stale_ctx = LowerCtx { support_local_type_program: Box::leak(Box::new(stale)), ..ctx };
    assert!(current_source_producer_header_recipe_for_slot(target, stale_ctx).is_none(),
        "changed SAM snapshot must not borrow cached header-copy permission");
    let missing = LowerCtx { source_emission: Box::leak(Box::new(std::sync::Arc::new(
        crate::source_emission::SourceEmissionPlan::default()))), ..ctx };
    assert!(current_source_producer_header_recipe_for_slot(target, missing).is_none(),
        "context-only original declaration is not an emitted copy implementation");
}

#[test]
fn completed_local_storage_preserves_full_null_nominal_and_domain_schema() {
    let ctx=super::generic_return_carrier_contracts::prepared(PROOF_SOURCE);
    let owner=ctx.program.types.iter().find(|ty|ty.name=="P").unwrap();
    let settled=ctx.signatures.required_method_signature(owner,ctx.current_method_decl.unwrap()).return_shape().unwrap().clone();
    let declared=settled.nominal_java_type().clone();
    let recipe=current_source_producer_header_recipe_for_slot(&settled,ctx).expect("authentic settled producer");
    for nullable in [false,true] {
        let mut pending=settled.clone();
        if nullable {pending.java_ty=crate::types::nullable_java_type(pending.java_ty);}
        pending.dispatch=DispatchShape::Concrete;pending.view=ViewShape::Native;
        let actual=completed_current_source_producer_local_shape(&pending,&declared,ctx).expect("current local storage completion");
        let mut expected=pending.clone();expected.dispatch=recipe.header.owned_shape.dispatch.clone();expected.view=recipe.header.owned_shape.view.clone();
        assert_eq!(actual,expected,"only missing dispatch/view may change");
        for ownership in [OwnershipShape::SharedBorrow,OwnershipShape::MutableBorrow,OwnershipShape::CopyValue] {
            let mut loan=pending.clone();loan.ownership=ownership;
            assert!(completed_current_source_producer_local_shape(&loan,&declared,ctx).is_none(),"storage proof cannot create ownership");
        }
        let mut erased=pending.clone();erased.dispatch=DispatchShape::ErasedObject;
        assert!(completed_current_source_producer_local_shape(&erased,&declared,ctx).is_none());
        let mut other=pending.clone();other.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,!pending.native_allocation.sync());
        assert!(completed_current_source_producer_local_shape(&other,&declared,ctx).is_none(),"no mutable/domain transplantation");
        let foreign=crate::parser::parse_type("foreign.Producer");
        assert!(completed_current_source_producer_local_shape(&pending,&foreign,ctx).is_none(),"same leaf is not selected original identity");
    }
}

#[test]
fn nullable_wildcard_reassignment_keeps_declared_owning_header() {
    let translated=crate::translate_source(ORIGINAL);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    for name in ["nullable_view","conditional_view"] {
    let body=source_method(&translated.rust,"DefaultHeaderProbe",name);
    assert!(!body.contains("compile_error!") && !body.contains("downcast") && !body.contains(".as_any()"),"{body}");
    assert!(body.contains("Option<Box<dyn DefaultProducer<JavaErasedValue, JavaException>>>"),"solved null carrier must survive typed assignment: {body}");
    assert!(body.contains("None"),"null storage must remain real: {body}");
    }
}
