use super::*;

fn solve(source: &str, configure: impl FnOnce(&mut FactSet)) -> (Program, SignaturePlan, FactSet, RepresentationPlan) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program,source)])
        .expect("authentic original TYPE census");
    assert!(crate::prepare_program_after_parse(&mut parsed.program,source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let receipt = census.seal_prepared(&parsed.program,&[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,receipt).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts(); facts.java_string_identity_representation = true;
    configure(&mut facts);
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,parsed.diagnostics,&symbols,&facts);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let semantic = crate::semantic_analysis::analyze_program(&resolved.program,&facts,&FactSet::default());
    let mut facts = semantic.facts;
    let mut reps = crate::representation::plan_representations(&resolved.program,&facts);
    let plan = solve_signatures_and_provider_storage(&resolved.program,&mut reps,&semantic.usage,&mut facts,
        &resolved.program,None).into_parts().0;
    (resolved.program,plan,facts,reps)
}

fn local<'a>(locals: &'a [LocalPlan], name: &str) -> &'a RustSlotShape {
    let prepared_name = crate::parser::expression_identifier_name(name);
    let mut found = locals.iter().filter(|local| local.binding().name() == prepared_name);
    let result = found.next().unwrap_or_else(|| panic!("missing original local {name}: {locals:?}"));
    assert!(found.next().is_none(), "ambiguous original local {name}");
    result.shape()
}
fn cursor_nullable(shape: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan) -> bool {
    let child = crate::shape_projection::native_collection_stored_child_shape(shape,0,facts,reps)
        .unwrap_or_else(|| panic!("actual cursor child: {shape:?}"));
    child.optional_element_type().is_some()
}
const MIXED: &str = r#"import java.util.List; import java.util.ArrayList; import java.util.Iterator;
class CursorDomains {
 static class Item { int value; }
 static int run() {
  List<Item> required = new ArrayList<Item>(); required.add(new Item());
  List<Item> nullable = new ArrayList<Item>(); nullable.add(null);
  Iterator<Item> missingCursor = nullable.iterator();
  Iterator<Item> foundCursor = required.iterator();
  Item missing = missingCursor.next(); Item found = foundCursor.next();
  Iterator<Item> alias = missingCursor;
  Iterator<Item> rebound = required.iterator(); rebound = nullable.iterator();
  Item reboundValue = rebound.next();
  List<Item> later = new ArrayList<Item>(); later.add(new Item());
  Iterator<Item> laterCursor = later.iterator(); later.add(null);
  Item laterValue = laterCursor.next();
  return (missing == null && alias.next() == null && reboundValue == null) ? found.value : 0;
 }
 CursorDomains() {
  List<Item> required = new ArrayList<Item>(); required.add(new Item());
  List<Item> nullable = new ArrayList<Item>(); nullable.add(null);
  Iterator<Item> missingCursor = nullable.iterator();
  Iterator<Item> foundCursor = required.iterator();
  Item missing = missingCursor.next(); Item found = foundCursor.next();
  if (missing == null) found.value = 1;
 }
}"#;
#[test]
fn nullable_sibling_factory_does_not_change_required_iterator_or_read_result() {
    let (program,plan,facts,reps)=solve(MIXED, |_|{});
    let owner=program.types.iter().find(|ty|ty.name=="CursorDomains").unwrap();
    let method=owner.members.iter().find_map(|member| match member { Member::Method(method) if method.name=="run"=>Some(method), _=>None }).unwrap();
    let locals=plan.method_local_shapes_or_empty(owner,method);
    assert!(!cursor_nullable(local(locals,"foundCursor"),&facts,&reps));
    assert!(cursor_nullable(local(locals,"missingCursor"),&facts,&reps));
    assert!(local(locals,"missing").optional_element_type().is_some(),"{:?}",local(locals,"missing"));
    assert!(local(locals,"found").optional_element_type().is_none(),"{:?}",local(locals,"found"));
}
#[test]
fn exact_nullable_alias_and_later_reassignment_remain_nullable() {
    let (program,plan,facts,reps)=solve(MIXED, |_|{});
    let owner=program.types.iter().find(|ty|ty.name=="CursorDomains").unwrap();
    let method=owner.members.iter().find_map(|member| match member { Member::Method(method) if method.name=="run"=>Some(method), _=>None }).unwrap();
    let locals=plan.method_local_shapes_or_empty(owner,method);
    for name in ["alias","rebound","laterCursor"] {
        assert!(cursor_nullable(local(locals,name),&facts,&reps),"{name}: {:?}",local(locals,name));
    }
    for name in ["reboundValue","laterValue"] {
        assert!(local(locals,name).optional_element_type().is_some(),"{name}: {:?}",local(locals,name));
    }
}
#[test]
fn constructor_cursor_nullability_uses_its_own_original_receiver() {
    let (program,plan,facts,reps)=solve(MIXED, |_|{});
    let owner=program.types.iter().find(|ty|ty.name=="CursorDomains").unwrap();
    let ctor=owner.members.iter().find_map(|member| match member {Member::Constructor(ctor)=>Some(ctor),_=>None}).unwrap();
    let signature=plan.constructor_signature(owner,ctor).unwrap();
    assert!(!cursor_nullable(local(&signature.locals,"foundCursor"),&facts,&reps));
    assert!(cursor_nullable(local(&signature.locals,"missingCursor"),&facts,&reps));
    assert!(local(&signature.locals,"missing").optional_element_type().is_some());
    assert!(local(&signature.locals,"found").optional_element_type().is_none());
}
#[test]
fn unchanged_retained_sort_fixture_has_matching_required_and_nullable_cursor_children() {
    let (program,plan,facts,reps)=solve(include_str!("../tests/fixtures/CliRetainedListSortProbe.java"), |_|{});
    let owner=program.types.iter().find(|ty|ty.name=="CliRetainedListSortProbe").unwrap();
    let method=owner.members.iter().find_map(|member| match member { Member::Method(method) if method.name=="run"=>Some(method), _=>None }).unwrap();
    let locals=plan.method_local_shapes_or_empty(owner,method);
    for name in ["old","live"] {
        assert!(!cursor_nullable(local(locals,name),&facts,&reps),"{name}: {:?}",local(locals,name));
    }
    assert!(cursor_nullable(local(locals,"arrayCursor"),&facts,&reps),"reference-array child keeps its original null shell");
}
