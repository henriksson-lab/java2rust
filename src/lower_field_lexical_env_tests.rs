use super::*;
fn field<'a>(owner: &'a TypeDecl, name: &str) -> &'a FieldDecl {
    owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) if field.name == name => Some(field),
            _ => None,
        })
        .unwrap()
}
#[test]
fn fresh_field_scope_keeps_only_qualified_catalog_and_source_emission() {
    let int = JavaType::Primitive(PrimitiveType::Int);
    let shape = RustSlotShape::for_storage(int.clone());
    let mut caller = ShapeEnv::new();
    caller.set_current_type("Child");
    caller.insert_local_shape_with_java_type("VALUE", shape.clone(), int.clone());
    caller.insert_static_member_import("VALUE", "right.Constants");
    caller.insert_static_type_alias("WrongAlias", "right.Constants");
    caller.insert_field_shape("childOnly", shape.clone());
    caller.insert_type_field_shape("left.Constants", "VALUE", shape);
    caller.insert_type_param_bound("T", JavaType::String);
    let parsed = crate::parser::parse_java_source("class Emitted {}");
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&parsed.program);
    caller.set_source_emission(std::sync::Arc::new(emission));
    let mut fresh = ShapeEnv::new();
    fresh.inherit_qualified_field_catalog(&caller);
    assert!(fresh.local_shape("VALUE").is_none());
    assert!(fresh.field_shape("childOnly").is_none());
    assert!(
        fresh
            .type_env()
            .static_member_import_owner("VALUE")
            .is_none()
    );
    assert!(fresh.type_env().static_type_alias("WrongAlias").is_none());
    assert!(fresh.type_env().type_param_bound("T").is_none());
    assert_eq!(
        fresh.type_env().type_field_type("left.Constants", "VALUE"),
        Some(&int)
    );
    assert!(fresh.type_env().is_emitted_source_owner("Emitted"));
}
#[test]
fn inherited_field_env_selects_original_unit_import_over_caller_static_import() {
    let mut child = crate::parser::parse_java_source(
        "package p; import static right.Constants.VALUE; class Child extends Parent {Child(int VALUE){super(VALUE);}}",
    );
    let parent = crate::parser::parse_java_source(
        "package p; import static left.Constants.VALUE; class Parent {int parentField=VALUE; Parent(int VALUE){}}",
    );
    child.program.types.extend(parent.program.types);
    let base = enum_payload_location_test_ctx_from_parsed(child);
    let parent = base
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Parent")
        .unwrap();
    let original = field(parent, "parent_field");
    let ctx = LowerCtx {
        current_type: Some("Child"),
        inherited_method_declaring_type: Some(parent),
        current_field_initializer: Some((parent, original)),
        ..base
    };
    let int = JavaType::Primitive(PrimitiveType::Int);
    let mut caller = ShapeEnv::new();
    caller.insert_static_member_import("VALUE", "right.Constants");
    caller.insert_local_shape_with_java_type("VALUE", RustSlotShape::for_storage(int.clone()), int);
    let fresh = field_initializer_lexical_env(parent, original, &caller, ctx).unwrap();
    assert_eq!(
        fresh.type_env().static_member_import_owner("VALUE"),
        Some("left.Constants")
    );
    assert!(fresh.local_shape("VALUE").is_none());
    let imports = lexical_source_imports(ctx).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].path, "left.Constants.VALUE");
}
#[test]
fn inherited_field_env_maps_hidden_parent_field_and_preserves_value_prefix_veto() {
    let base = enum_payload_location_test_ctx(
        "class Math {} class Parent {int value=7; Object Math;} class Child extends Parent {int value=9;}",
    );
    let parent = base
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Parent")
        .unwrap();
    let child = base
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Child")
        .unwrap();
    let value = field(parent, "value");
    let ctx = LowerCtx {
        current_type: Some(&child.name),
        inherited_method_declaring_type: Some(parent),
        current_field_initializer: Some((parent, value)),
        ..base
    };
    let caller = crate::expr_shape::shape_env_for_type(child, ctx.signatures);
    let fresh = field_initializer_lexical_env(parent, value, &caller, ctx).unwrap();
    let expected = inherited_field_storage_rust_name(child, parent, "value", ctx).unwrap();
    assert_eq!(
        fresh.instance_field_access_name("value"),
        Some(expected.as_str())
    );
    let lowered = lower_expr_with_refinements(
        &Expr::Var("value".into(), Default::default()),
        &fresh,
        ctx,
        &ExprRefinements::default(),
    );
    assert_eq!(lowered, field_projection(this_expr(), &expected));
    assert!(
        selected_lexical_type_owner(&Expr::Var("Math".into(), Default::default()), &fresh, ctx).is_none(),
        "an actual lexical VALUE field still shadows a TYPE prefix after rebasing"
    );
}
#[test]
fn present_foreign_or_cloned_field_origin_fails_closed_without_physical_imports() {
    let base = enum_payload_location_test_ctx(
        "class Parent {int value=7;} class Child extends Parent {int value=9;}",
    );
    let parent = base
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Parent")
        .unwrap();
    let original = field(parent, "value");
    let cloned = original.clone();
    let ctx = LowerCtx {
        current_type: Some("Child"),
        current_field_initializer: Some((parent, &cloned)),
        ..base
    };
    let mut caller = ShapeEnv::new();
    caller.insert_static_member_import("VALUE", "right.Constants");
    assert!(field_initializer_lexical_env(parent, &cloned, &caller, ctx).is_none());
    assert!(lexical_source_imports(ctx).is_none());
    let lowered = lower_expr_with_refinements(
        &Expr::Literal(Literal::Int(7)),
        &caller,
        ctx,
        &ExprRefinements::default(),
    );
    assert!(matches!(lowered,RustExpr::MacroCall{ref macro_name,..}if macro_name=="compile_error"));
    let owner = parent.clone();
    let original = field(&owner, "value");
    let foreign = LowerCtx {
        current_field_initializer: Some((&owner, original)),
        ..base
    };
    assert!(!current_field_initializer_origin_is_valid(
        &owner, original, foreign
    ));
}
