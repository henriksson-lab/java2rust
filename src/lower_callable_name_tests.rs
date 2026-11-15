use super::*;
#[test]
fn qualified_callable_raw_slots_remain_callback_parameters() {
    for family in ["Fn", "FnMut", "FnOnce"] {
        for path in ["", "std::ops::", "::std::ops::", "core::ops::", "::core::ops::"] {
            for kind in ["impl", "dyn"] {
                let raw=RustType::Raw(format!("{kind} {path}{family}(i32) -> i32 + 'static"));
                assert!(rust_type_is_callback_param(&raw),"{raw:?}");
                let reference=RustType::Ref { mutable:true, lifetime:None, inner:Box::new(raw) };
                assert!(rust_type_is_callback_param(&reference));
            }
        }
    }
}
#[test]
fn source_fn_generic_interfaces_are_not_native_callable_slots() {
    for ty in ["dyn Fn<A, R>", "impl FnMut<A>", "dyn FnOnce<A>", "dyn FnWrapper(i32)",
        "dyn source::Fn(i32)", "Fn(i32)", "Box<dyn std::ops::Fn(i32)>"] {
        assert!(!rust_type_is_callback_param(&RustType::Raw(ty.into())),"{ty}");
    }
}
