use super::*;
#[test]
fn cast_null_reference_list_ingress_preserves_nullable_elements_until_consumer() {
    let source="import java.util.*; class NullableListIngressProbe { static List<Integer> values(){return Arrays.asList((Integer)null,9);} static List<Integer> one(){return Arrays.asList((Integer)null);} static List<Integer> local(Integer value){return Arrays.asList(value,9);} }";
    let translated=crate::translate_source(source);assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let owner=translated.rust.split("impl NullableListIngressProbe {").nth(1).unwrap();
    for name in ["values","one"] {
        let marker=format!("fn {name}");let start=owner.find(&marker).unwrap();let remainder=&owner[start..];let end=remainder[3..].find("fn ").map(|index|index+3).unwrap_or(remainder.len());let method=&remainder[..end];
        assert!(method.contains("None")&&method.contains("Option<"),"selected Java null element has actual nullable storage: {method}");
        assert!(!method.contains("Java null receiver"),"null element is not dereferenced during Arrays.asList construction: {method}");
    }
}
#[test]
fn reference_null_predicate_preserves_reference_array_and_source_selection_boundaries() {
    for expression in ["null","(Integer)null","(java.lang.Integer)null","(Object)(Integer)null"]{
        assert!(crate::types::is_null_reference_expression(&crate::parser::parse_expr(expression)),"{expression}");
    }
    for expression in ["(int)0","value","(Integer)factory()"]{
        assert!(!crate::types::is_null_reference_expression(&crate::parser::parse_expr(expression)),"{expression}");
    }
    let source="class Arrays {static Object asList(Object first,int second){return first;}} class SourceListBoundary {Object run(){return Arrays.asList((Integer)null,9);}}";
    let translated=crate::translate_source(source);assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    assert!(!translated.rust.contains("java_native_collection_as_list"),"SOURCE Arrays call must keep its selected SOURCE operation");
}

#[test]
fn lone_untyped_null_is_a_null_varargs_array_not_a_nullable_element() {
    let translated=crate::translate_source("import java.util.*; class NullVarargsArrayProbe {static Object value(){return Arrays.asList(null);}} ");
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let owner=translated.rust.split("impl NullVarargsArrayProbe {").nth(1).unwrap();
    assert!(owner.contains("NullPointerException")||owner.contains("Java null"),"null varargs array must throw rather than create List[null]: {owner}");
}
