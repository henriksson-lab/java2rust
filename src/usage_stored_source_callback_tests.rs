//! Fresh callbacks stored in native containers retain their SOURCE SAM result domain.
use super::*;

fn analyzed(source: &str) -> (Program, crate::semantic_analysis::SemanticFacts) {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.extend_from(resolved.facts);
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program, &facts, &FactSet::default(),
    );
    (resolved.program, semantic)
}

fn source_type<'a>(types: &'a [TypeDecl], name: &str) -> &'a TypeDecl {
    fn find<'a>(types: &'a [TypeDecl], name: &str) -> Option<&'a TypeDecl> {
        for ty in types {
            if crate::java_signature::nested_source_type_suffix_alias_matches(&ty.name, name) {
                return Some(ty);
            }
            for member in &ty.members {
                if let Member::Type(child) = member {
                    if let Some(found) = find(std::slice::from_ref(child), name) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }
    find(types, name).unwrap_or_else(|| panic!("missing SOURCE owner {name}"))
}

fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a crate::java_ir::MethodDecl {
    owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == name => Some(method),
        _ => None,
    }).unwrap_or_else(|| panic!("missing method {}.{name}", owner.name))
}

fn assert_stored_callback_result(container_declarations: &str, stores: &str) {
    let source = format!(r#"
import java.util.Map;
import java.util.HashMap;
import java.util.List;
import java.util.ArrayList;
import java.util.Set;
import java.util.HashSet;
class P {{
 interface Converter<T,E extends Throwable> {{ T apply(String value) throws E; }}
 interface Other<T> {{ T apply(String value); }}
 static int calls;
 {container_declarations}
 static void run() {{
   {stores}
 }}
}}
"#);
    let (program, semantic) = analyzed(&source);
    let owner = source_type(&program.types, "P");
    let run = method(owner, "run");
    let usage = semantic.usage.source_method_usage(owner, run).unwrap();
    let converter = source_type(&program.types, "P.Converter");
    let other = source_type(&program.types, "P.Other");
    let is_result = |slot: &NativeCollectionStorageSlot, declaration: &TypeDecl| {
        slot.path.is_empty()
            && matches!(&slot.root,
                NativeCollectionStorageRoot::Origin(CollectionArgumentOrigin::MethodReturn(call))
                if call.rust_name == "apply"
                    && crate::java_signature::nested_source_type_suffix_alias_matches(
                        &call.declaring_type, &declaration.name))
    };
    assert!(usage.nullable_collection_storage_flows().iter().any(|(left, right)| {
        is_result(left, converter) && is_result(right, converter)
            && crate::types::optional_element_type(&left.ty).is_some()
            && crate::types::optional_element_type(&right.ty).is_some()
    }), "null callback must seed the declared SOURCE SAM return, independently of its generic storage child: {:?}", usage.nullable_collection_storage_flows());
    assert!(!usage.nullable_collection_storage_flows().iter().any(|(left, right)| {
        is_result(right, other) && crate::types::optional_element_type(&left.ty).is_some()
    }), "an unrelated SOURCE SAM sharing the method name must remain independent");

    let representations = crate::representation::plan_representations(&program, &semantic.facts);
    let signatures = crate::signature::solve_signatures_with_facts(
        &program, &representations, &semantic.usage, &semantic.facts,
    );
    for (declaration, nullable) in [(converter, true), (other, false)] {
        let result = signatures.method_signature(declaration, method(declaration, "apply"))
            .unwrap().return_shape().unwrap();
        assert_eq!(result.optional_element_type().is_some(), nullable,
            "{}.apply settled result: {result:?}", declaration.name);
    }
}

#[test]
fn wildcard_map_stored_expression_null_qualifies_source_sam_return() {
    assert_stored_callback_result(
        "static Map<Class<?>,Converter<?,? extends Throwable>> values = new HashMap<>();\nstatic Map<Class<?>,Other<?>> other = new HashMap<>();",
        "values.put(String.class, value -> null); other.put(String.class, value -> \"present\");",
    );
}

#[test]
fn wildcard_map_stored_block_null_qualifies_source_sam_return() {
    assert_stored_callback_result(
        "static Map<Class<?>,Converter<?,? extends Throwable>> values = new HashMap<>();\nstatic Map<Class<?>,Other<?>> other = new HashMap<>();",
        "values.put(String.class, value -> { calls++; return null; }); other.put(String.class, value -> { calls++; return \"present\"; });",
    );
}

#[test]
fn list_and_set_stored_null_callbacks_qualify_source_sam_return() {
    for (declaration, store) in [
        ("static List<Converter<?,? extends Throwable>> values = new ArrayList<>();\nstatic List<Other<?>> other = new ArrayList<>();",
         "values.add(value -> null); other.add(value -> \"present\");"),
        ("static Set<Converter<?,? extends Throwable>> values = new HashSet<>();\nstatic Set<Other<?>> other = new HashSet<>();",
         "values.add(value -> { calls++; return null; }); other.add(value -> \"present\");"),
    ] {
        assert_stored_callback_result(declaration, store);
    }
}
