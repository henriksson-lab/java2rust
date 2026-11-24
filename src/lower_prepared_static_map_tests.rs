use super::*;

#[test]
fn prepared_static_live_map_keeps_optional_owner_and_existing_shared_header() {
    let ctx = generic_return_carrier_contracts::prepared(
        r#"
import java.util.HashMap;
import java.util.Map;
class P {
    static HashMap<String,Integer> values = new HashMap<String,Integer>();
    static int run() {
        Map.Entry<String,Integer> entry = values.entrySet().iterator().next();
        return entry.setValue(7);
    }
}
"#,
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let field = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == "values" => Some(field),
            _ => None,
        })
        .unwrap();
    assert!(
        ctx.representations
            .static_field_needs_live_native_map(&owner.name, &field.name)
    );
    let shape = ctx.signatures.required_declared_field_shape(owner, field);
    assert!(shape.optional_element_type().is_some(), "{shape:?}");
    let base =
        rust_type_for_slot_with_facts_and_representations(&shape, ctx.facts, ctx.representations);
    let rendered = live_static_native_map_rust_type(owner, field, base.clone(), ctx);
    assert!(matches!(rendered, RustType::Option(_)), "{rendered:?}");
    let original = RustExpr::Var("retained_map".into());
    let wrapped = wrap_live_static_native_map_value(owner, field, original.clone(), ctx);
    let text = emit::emit_expr(&wrapped);
    if shape.native_allocation.shared() {
        assert_eq!(
            rendered, base,
            "solved allocation ABI cannot be replaced by a legacy tracked copy"
        );
        assert_eq!(
            wrapped, original,
            "retained header must remain the same allocation"
        );
    } else {
        assert!(text.contains(".map("), "{text}");
        assert!(
            !text.contains("Some("),
            "Option is transported, not nested: {text}"
        );
    }
    assert!(
        !text.contains("default()") && !text.contains("unwrap_or"),
        "null must remain null: {text}"
    );
}
