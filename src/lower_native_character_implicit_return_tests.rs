//! Primitive return consumers discharge the actual Character header/null shell.
use crate::lower::*;
#[test]
fn nullable_character_unboxing_uses_physical_header_in_both_text_backends() {
    for managed_text in [false,true] {
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation=managed_text;
        let ctx=tests::lower_test_ctx_with_facts(facts);
        for ownership in [OwnershipShape::Owned,OwnershipShape::SharedBorrow] {
            let mut env=ShapeEnv::new();
            let mut shape=RustSlotShape::for_storage(crate::types::nullable_java_type(crate::java_character_reference_plan::java_type()));
            shape.ownership=ownership;
            env.insert_local_shape("value",shape);
            let value=lower_optional_boxed_primitive_expr_for_primitive_context(
                &Expr::Var("value".into(), Default::default()),PrimitiveType::Char,&env,ctx,&ExprRefinements::default()).unwrap();
            let text=emit::emit_expr(&value);
            assert!(text.contains(".char_value()"),"text={managed_text}, ownership={ownership:?}: {text}");
            assert!(!text.contains(".copied()"),"the owning header is never Copy: {text}");
            assert!(text.contains("Java null receiver"),"null fails at unboxing: {text}");
        }
    }
}
