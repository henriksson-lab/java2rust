use super::super::native_path_original_contracts::{
    prepared_batch_method, prepared_original_batch,
};
use super::*;
const SOURCE: &str = r#"import java.nio.charset.*;
class CoderOriginals {
 boolean same(CharsetEncoder value,Object other){Object erased=value;return value==erased&&erased==value&&erased.equals(other);}
 CharsetEncoder cast(Object value){return (CharsetEncoder)value;}
 boolean test(Object value){return value instanceof CharsetEncoder;}
}"#;
#[test]
fn builtin_coder_actual_methods_publish_original_owner_casts_and_membership() {
    let batch = prepared_original_batch(vec![("CoderOriginals.java", SOURCE)]);
    for name in ["same", "cast", "test"] {
        let (ctx, _, method) = prepared_batch_method(batch, "CoderOriginals", name);
        let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
        let f = super::super::lower_method(ctx.program, owner, method, ctx);
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(f)],
        });
        assert!(
            !text.contains("compile_error!"),
            "actual method {name}: {text}"
        );
        if name == "same" {
            assert!(text.contains("java_reference_equals("), "{text}");
            assert!(text.contains("java_erased_any_equals_result"), "{text}");
        }
        if name == "cast" {
            assert!(text.contains("_cast("), "{text}");
        }
        if name == "test" {
            assert!(text.contains("_is_instance("), "{text}");
        }
    }
}
#[test]
fn builtin_coder_headers_authenticate_domain_loans_nominal_owner_and_no_sync_promotion() {
    let batch = prepared_original_batch(vec![("CoderOriginals.java", SOURCE)]);
    let (ctx, env, _) = prepared_batch_method(batch, "CoderOriginals", "same");
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        for sync in [false, true] {
            let mut shape = RustSlotShape::for_storage(kind.java_type());
            if sync {
                shape.native_allocation =
                    crate::storage_strategy::StoragePlacement::new(true, false, true);
            }
            assert!(native_builtin_header(&shape, env.type_env(), ctx));
            let mut sync_object=RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.lang.Object"));
            sync_object.dispatch=DispatchShape::ErasedObject;
            sync_object.native_allocation=crate::storage_strategy::StoragePlacement::new(true,false,true);
            assert_eq!(producer_factory(&shape,&sync_object,ctx).is_some(),sync,"synchronized erasure requires actual synchronized owner");
            let mut loan = shape.clone();
            loan.ownership = OwnershipShape::SharedBorrow;
            assert!(native_builtin_header(&loan, env.type_env(), ctx));
            let mut nullable = shape.clone();
            nullable.java_ty = crate::types::optional_java_type(nullable.java_ty);
            assert!(native_builtin_header(&nullable, env.type_env(), ctx));
            let mut bad = shape.clone();
            bad.view = ViewShape::Str;
            assert!(!native_builtin_header(&bad, env.type_env(), ctx));
            let mut bad = shape.clone();
            bad.nominal_java_ty = Some(crate::parser::parse_hierarchy_type(
                "foreign.CharsetEncoder",
            ));
            assert!(!native_builtin_header(&bad, env.type_env(), ctx));
            let mut binder = env.type_env().clone();
            binder.insert_type_param_declaration("java", None);
            assert!(!native_builtin_header(&shape, &binder, ctx));
        }
    }
}
