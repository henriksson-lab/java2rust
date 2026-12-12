use crate::call_plan::{
    CallTargetPlan, NativeCollectionMethod, NativeCollectionNewTarget,
    NativeCollectionStaticMethod, NativeJavaInstanceMethod, NativeJavaStaticMethod,
    NativeStringNewTarget, NewTargetPlan,
};
use crate::coercion::deref_borrowed_projection;
use crate::coercion::{
    IndexToUsizeProjection, JavaDisplayPlan, apply_java_display_plan,
    array_blocking_queue_empty_new_projection, array_blocking_queue_from_source_projection,
    array_blocking_queue_with_capacity_projection, arrays_as_list_projection,
    arrays_binary_search_projection, arrays_binary_search_range_projection,
    arrays_compare_projection, arrays_compare_range_projection, arrays_copy_of_projection,
    arrays_copy_of_range_projection, arrays_deep_equals_projection,
    arrays_deep_hash_code_projection, arrays_deep_to_string_projection, arrays_equals_projection,
    arrays_equals_range_projection, arrays_hash_code_projection, arrays_mismatch_projection,
    arrays_mismatch_range_projection, arrays_to_string_projection,
    clone_optional_erased_object_vec_ref_once, collection_remove_if_projection,
    collections_empty_list_projection, collections_empty_map_projection,
    collections_empty_set_projection, collections_empty_sorted_set_projection,
    collections_n_copies_projection, collections_singleton_list_projection,
    collections_singleton_map_projection, collections_singleton_projection,
    collections_unmodifiable_projection, erased_object_box_projection,
    erased_object_constructor_projection, expr_is_result_propagated,
    external_crate_associated_path_projection, external_crate_path_projection,
    external_facade_rust_path_projection, facade_method_name, field_projection,
    file_exists_projection, force_shared_borrow_projection, free_function_path_projection,
    function_call_projection, index_to_usize_projection, java_class_literal_path_projection,
    java_class_static_path_projection, java_integral_parse_null_argument_as_number_format,
    java_iterator_from_collection_projection,
    java_iterator_from_erased_object_collection_projection, java_list_hash_code_projection,
    java_list_iterator_from_collection_at_projection,
    java_list_iterator_from_collection_projection, java_map_hash_code_projection,
    java_plain_object_constructor_projection, java_set_hash_code_projection,
    java_value_hash_code_projection, len_i32_projection, math_abs_projection,
    math_floor_div_projection, math_floor_mod_projection, math_max_projection, math_min_projection,
    math_pow_projection, math_round_projection, math_to_int_exact_projection,
    native_collection_default_constructor_projection, native_collection_empty_new_projection,
    native_collection_from_source_projection, native_collection_from_typed_source_projection,
    native_collection_with_capacity_projection, objects_equals_projection,
    objects_is_null_projection, objects_non_null_projection, objects_require_non_null_projection,
    optional_get_owned_value_result_projection, optional_of_projection,
    optional_or_else_owned_value_projection, owned_collection_to_vec_projection_for_receiver_type,
    owned_map_keys_vec_projection, owned_map_values_vec_projection,
    owner_associated_path_projection, primitive_f64_binary_method_projection,
    primitive_f64_method_projection, primitive_hash_code_projection, primitive_is_nan_projection,
    primitive_number_value_projection, primitive_parse_projection,
    primitive_parse_radix_projection, receiver_method_call_projection,
    receiver_method_call_projection_exact, rust_string_literal_projection,
    rust_type_associated_path_projection, self_associated_path_projection,
    sequence_index_of_projection, string_char_at_result_projection,
    string_compare_to_ignore_case_projection, string_compare_to_projection,
    string_equals_ignore_case_projection, string_format_projection,
    string_get_bytes_projection,
    string_get_bytes_result_projection, string_hash_code_projection, string_index_of_projection,
    string_join_collection_projection, string_join_varargs_projection,
    string_last_index_of_projection, string_literal_from_rust_char_literal_expr,
    string_matches_projection, string_replace_all_projection, string_replace_first_projection,
    string_split_projection, string_substring_projection, string_substring_to_end_projection,
    string_to_char_array_projection, strip_redundant_java_null_expect_after_unwrap,
    system_exit_projection, thread_sleep_projection,
    unwrap_result_or_panic_uncaught_java_exception,
};
use crate::facts::FactSet;
use crate::facts::ReceiverAbi;
use crate::java_ir::{Expr, JavaType, LambdaBody, PrimitiveType};
use crate::output_markers::noop_facade_method_call_site_marker;
use crate::representation::RepresentationPlan;
use crate::rust_ir::{
    RustClosureBody, RustClosureParam, RustExpr, RustExprShape, RustStmt, RustType,
};
use crate::shape_projection::shape_is_erased_object_boundary;
use crate::slot_render::{
    rust_type_for_java_type_with_facts, rust_type_for_slot_with_facts,
    rust_type_for_slot_with_facts_and_representations,
};
use crate::slot_shape::OwnershipShape;
use crate::stream_lowering::{StreamLambdaValue, emit_stream_lambda_body_expr};

pub fn apply_call_target(
    target: &CallTargetPlan<'_>,
    lowered_receiver: Option<RustExpr>,
    args: Vec<RustExpr>,
) -> RustExpr {
    apply_call_target_with_facts(target, lowered_receiver, args, &FactSet::default())
}

pub(crate) fn apply_call_target_with_facts(
    target: &CallTargetPlan<'_>,
    lowered_receiver: Option<RustExpr>,
    args: Vec<RustExpr>,
    facts: &FactSet,
) -> RustExpr {
    match target {
        CallTargetPlan::StaticSelf { rust_name } => {
            function_call_projection(self_associated_path_projection(rust_name), args)
        }
        CallTargetPlan::StaticOwner { owner, rust_name }
            if static_owner_simple_name(owner) == "String"
                && matches!(rust_name.as_str(), "valueOf" | "value_of")
                && args.len() == 1 =>
        {
            string_value_of_lowered_arg_to_string(
                args.into_iter()
                    .next()
                    .expect("String.valueOf target checked one argument"),
            )
        }
        CallTargetPlan::StaticOwner { owner, rust_name }
            if matches!(rust_name.as_str(), "valueOf" | "value_of")
                && args.len() == 1
                && owner
                    .rsplit("::")
                    .next()
                    .and_then(|simple| simple.chars().next())
                    .is_some_and(|ch| ch.is_ascii_lowercase()) =>
        {
            let owner = crate::call_plan::rust_static_owner_type_name(owner);
            function_call_projection(
                rust_type_associated_path_projection(
                    crate::rust_ir::RustType::Named(owner),
                    "value_of",
                ),
                args,
            )
        }
        CallTargetPlan::StaticOwner { owner, rust_name } => {
            function_call_projection(owner_associated_path_projection(owner, rust_name), args)
        }
        CallTargetPlan::InstanceReceiver { rust_name, .. } => {
            receiver_method_call_projection_exact(
                lowered_receiver.expect("receiver target must provide lowered receiver"),
                rust_name,
                args,
            )
        }
        CallTargetPlan::FallbackReceiver { rust_name, .. } => {
            receiver_method_call_projection_exact(
                lowered_receiver.expect("receiver target must provide lowered receiver"),
                rust_name,
                args,
            )
        }
        CallTargetPlan::InstanceSelf { rust_name } => receiver_method_call_projection_exact(
            RustExpr::Var("self".to_string()),
            rust_name,
            args,
        ),
        CallTargetPlan::FallbackSelf { rust_name } => receiver_method_call_projection_exact(
            RustExpr::Var("self".to_string()),
            rust_name,
            args,
        ),
        CallTargetPlan::FallbackFree { rust_name } => {
            function_call_projection(free_function_path_projection(rust_name), args)
        }
        CallTargetPlan::JavaClassStatic { rust_name } => {
            function_call_projection(java_class_static_path_projection(rust_name), args)
        }
        CallTargetPlan::NativeCollectionMethod {
            method,
            receiver_ty,
            ..
        } => apply_native_collection_method(
            lowered_receiver.expect("native collection target must provide receiver"),
            receiver_ty.as_ref(),
            *method,
            args,
        ),
        CallTargetPlan::NativeCollectionStatic { method } => {
            apply_native_collection_static_method(*method, args)
        }
        CallTargetPlan::NativeJavaInstance { method, .. } => apply_native_java_instance_method(
            lowered_receiver.expect("native Java instance target must provide receiver"),
            *method,
            args,
        ),
        CallTargetPlan::NativeJavaStatic { method } => {
            apply_native_java_static_method(*method, args, facts)
        }
        CallTargetPlan::ExternalCrateReceiver {
            crate_name,
            rust_name,
            ..
        } => {
            let mut all_args = Vec::with_capacity(args.len() + 1);
            all_args.push(
                lowered_receiver.expect("external crate receiver target must provide receiver"),
            );
            all_args.extend(args);
            function_call_projection(
                external_crate_path_projection(crate_name, rust_name),
                all_args,
            )
        }
        CallTargetPlan::ExternalFacadeReceiver {
            rust_path,
            receiver_abi,
            noop_facade_method_call,
            receiver_type,
            method_name,
            arg_count,
            ..
        } => {
            let lowered = if *receiver_abi == ReceiverAbi::AssociatedFunction {
                function_call_projection(external_facade_rust_path_projection(rust_path), args)
            } else {
                apply_external_facade_receiver_call(
                    lowered_receiver.expect("external facade target must provide receiver"),
                    rust_path,
                    *receiver_abi,
                    args,
                )
            };
            if *noop_facade_method_call {
                mark_noop_facade_method_call_site(lowered, receiver_type, method_name, *arg_count)
            } else {
                lowered
            }
        }
        CallTargetPlan::SuperBoundary {
            declaring_type,
            rust_name,
            ..
        } => apply_super_boundary_call(declaring_type, rust_name, args),
    }
}

fn static_owner_simple_name(owner: &str) -> &str {
    owner
        .rsplit([':', '.', '$'])
        .find(|part| !part.is_empty())
        .unwrap_or(owner)
        .trim_start_matches('<')
        .trim_end_matches('>')
}

fn mark_noop_facade_method_call_site(
    expr: RustExpr,
    receiver_type: &str,
    method_name: &str,
    arg_count: usize,
) -> RustExpr {
    RustExpr::MarkedBlock {
        marker: noop_facade_method_call_site_marker(receiver_type, method_name, arg_count),
        expr: Box::new(expr),
    }
}

fn apply_external_facade_receiver_call(
    receiver: RustExpr,
    rust_path: &str,
    receiver_abi: ReceiverAbi,
    args: Vec<RustExpr>,
) -> RustExpr {
    if rust_path == "str::chars::nth" {
        let Some(index) = args.into_iter().next() else {
            return compile_error_call("Java String.charAt requires an index");
        };
        return unwrap_result_or_panic_uncaught_java_exception(string_char_at_result_projection(
            receiver, index,
        ));
    }
    match receiver_abi {
        ReceiverAbi::FreeFunction => {
            let mut all_args = Vec::with_capacity(args.len() + 1);
            all_args.push(receiver);
            all_args.extend(args);
            function_call_projection(external_facade_rust_path_projection(rust_path), all_args)
        }
        ReceiverAbi::AssociatedFunction => {
            function_call_projection(external_facade_rust_path_projection(rust_path), args)
        }
        ReceiverAbi::BorrowedSelf | ReceiverAbi::MutBorrowedSelf | ReceiverAbi::OwnedSelf => {
            receiver_method_call_projection_exact(receiver, &facade_method_name(rust_path), args)
        }
    }
}

fn apply_super_boundary_call(
    declaring_type: &str,
    rust_name: &str,
    args: Vec<RustExpr>,
) -> RustExpr {
    if rust_name == "read_3" && declaring_type.contains("InputStream") {
        return receiver_method_call_projection_exact(
            field_projection(RustExpr::Var("self".to_string()), "r#in"),
            "read_3",
            args,
        );
    }
    compile_error_call(&format!(
        "unsupported Java super call: {declaring_type}.{rust_name} requires class hierarchy lowering"
    ))
}

fn unit_expr() -> RustExpr {
    RustExpr::Tuple(Vec::new())
}

fn default_trait_expr() -> RustExpr {
    function_call_projection(RustExpr::path(["Default", "default"]), Vec::new())
}

fn compile_error_call(message: &str) -> RustExpr {
    crate::unsupported::compile_error_expr(message)
}

fn string_value_of_lowered_arg_to_string(value: RustExpr) -> RustExpr {
    apply_java_display_plan(
        string_value_of_lowered_arg_for_display(value),
        JavaDisplayPlan::FormatValue,
    )
}

fn string_value_of_lowered_arg_for_display(value: RustExpr) -> RustExpr {
    strip_terminal_java_null_receiver_expect_chain(value.clone())
        .map(|optional| apply_java_display_plan(optional, JavaDisplayPlan::OptionalString))
        .unwrap_or(value)
}

fn strip_terminal_java_null_receiver_expect_chain(expr: RustExpr) -> Option<RustExpr> {
    match expr {
        RustExpr::MethodCall {
            receiver,
            method,
            args,
        } if method == "expect"
            && matches!(
                args.as_slice(),
                [RustExpr::Literal(message)] if message == "\"Java null receiver\""
            ) =>
        {
            let receiver = *receiver;
            Some(
                strip_terminal_java_null_receiver_expect_chain(receiver.clone())
                    .unwrap_or(receiver),
            )
        }
        RustExpr::Shaped { expr, .. } => strip_terminal_java_null_receiver_expect_chain(*expr),
        RustExpr::WithRuntime { expr, needs } => strip_terminal_java_null_receiver_expect_chain(*expr).map(|expr| needs.preserve(expr)), 
        RustExpr::Grouped(expr) => strip_terminal_java_null_receiver_expect_chain(*expr),
        _ => None,
    }
}

fn math_arity_error(java_name: &str, expected: &str) -> RustExpr {
    compile_error_call(&format!("Math.{java_name} requires {expected}"))
}

fn apply_native_java_instance_method(
    receiver: RustExpr,
    method: NativeJavaInstanceMethod,
    args: Vec<RustExpr>,
) -> RustExpr {
    match method {
        NativeJavaInstanceMethod::StreamIterator => {
            receiver_method_call_projection(receiver, "iterator_result", args)
        }
        NativeJavaInstanceMethod::IteratorHasNext => {
            receiver_method_call_projection(receiver, "has_next_result", args)
        }
        NativeJavaInstanceMethod::IteratorNext => {
            receiver_method_call_projection(receiver, "next_result", args)
        }
        NativeJavaInstanceMethod::StreamLimit => {
            receiver_method_call_projection(receiver, "limit_result", args)
        }
        NativeJavaInstanceMethod::StreamSequential => {
            receiver_method_call_projection(receiver, "sequential", args)
        }
        NativeJavaInstanceMethod::StreamClose => {
            receiver_method_call_projection(receiver, "close", args)
        }
        NativeJavaInstanceMethod::ReferenceStreamClose => {
            receiver_method_call_projection(receiver, "close_result", args)
        }
        NativeJavaInstanceMethod::ReferenceStreamOnClose => {
            let Ok([handler]): Result<[RustExpr; 1], _> = args.try_into() else {
                return compile_error_call("Stream.onClose requires one Runnable");
            };
            let invoke = receiver_method_call_projection(
                RustExpr::Var("__java_close_handler".into()), "run_result", Vec::new(),
            );
            let retain = RustExpr::Closure {
                is_move: true,
                params: vec![RustClosureParam {
                    pattern: "__java_close_handler".into(),
                    ty: Some("Runnable".into()),
                }],
                return_type: None,
                body: RustClosureBody::Expr(Box::new(RustExpr::Closure {
                    is_move: true,
                    params: Vec::new(),
                    return_type: None,
                    body: RustClosureBody::Expr(Box::new(invoke)),
                })),
            };
            let handler = receiver_method_call_projection(handler, "map", vec![retain]);
            crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeRunnable)
                .preserve(receiver_method_call_projection(receiver, "on_close_result", vec![handler]))
        }
        NativeJavaInstanceMethod::PrintStreamFormat => {
            let stream_name = "__java_format_stream";
            let text_name = "__java_format_text";
            RustExpr::Block {
                stmts: vec![
                    RustStmt::Let {
                        mutable: false,
                        name: stream_name.to_string(),
                        ty: None,
                        value: Some(receiver_method_call_projection(
                            receiver,
                            "clone",
                            Vec::new(),
                        )),
                    },
                    RustStmt::Let {
                        mutable: false,
                        name: text_name.to_string(),
                        ty: None,
                        value: Some(string_format_projection(args)),
                    },
                    RustStmt::Expr(receiver_method_call_projection(
                        RustExpr::Var(stream_name.to_string()),
                        "print",
                        vec![RustExpr::Var(text_name.to_string())],
                    )),
                ],
                tail: Some(Box::new(RustExpr::Var(stream_name.to_string()))),
            }
        }
        NativeJavaInstanceMethod::EnumName => {
            receiver_method_call_projection(receiver, "name", args)
        }
        NativeJavaInstanceMethod::StringLen => function_call_projection(
            RustExpr::path(["java_string_length"]),
            vec![force_shared_borrow_projection(
                strip_redundant_java_null_expect_after_unwrap(receiver),
            )],
        ),
        NativeJavaInstanceMethod::StringIsEmpty => {
            receiver_method_call_projection(receiver, "is_empty", args)
        }
        NativeJavaInstanceMethod::StringTrim => receiver_method_call_projection(
            receiver_method_call_projection(receiver, "trim", args),
            "to_string",
            Vec::new(),
        ),
        NativeJavaInstanceMethod::StringToLowercase => {
            receiver_method_call_projection(receiver, "to_lowercase", args)
        }
        NativeJavaInstanceMethod::StringToUppercase => {
            receiver_method_call_projection(receiver, "to_uppercase", args)
        }
        NativeJavaInstanceMethod::StringToString => {
            receiver_method_call_projection(receiver, "to_string", args)
        }
        NativeJavaInstanceMethod::ObjectToString => {
            apply_java_display_plan(receiver, JavaDisplayPlan::ErasedObject)
        }
        NativeJavaInstanceMethod::VirtualObjectToString => function_call_projection(
            RustExpr::path(["java_generic_object_string_result"]),
            vec![function_call_projection(
                RustExpr::path(["Some"]),
                vec![force_shared_borrow_projection(receiver)],
            )],
        ),
        NativeJavaInstanceMethod::SourceObjectToString => {
            receiver_method_call_projection(receiver, "to_string", args)
        }
        NativeJavaInstanceMethod::SourceHashCode => java_value_hash_code_projection(receiver),
        NativeJavaInstanceMethod::StringContains => {
            apply_string_search_helper(receiver, args, "java_string_contains", "contains")
        }
        NativeJavaInstanceMethod::StringStartsWith => {
            apply_string_search_helper(receiver, args, "java_string_starts_with", "startsWith")
        }
        NativeJavaInstanceMethod::StringEndsWith => {
            apply_string_search_helper(receiver, args, "java_string_ends_with", "endsWith")
        }
        NativeJavaInstanceMethod::BitSetGet => {
            receiver_method_call_projection(receiver, "get", args)
        }
        NativeJavaInstanceMethod::FileExists => file_exists_projection(receiver),
        NativeJavaInstanceMethod::ReaderReady => RustExpr::Literal("true".to_string()),
        NativeJavaInstanceMethod::ReaderReadLine => {
            receiver_method_call_projection(receiver, "read_line", args)
        }
        NativeJavaInstanceMethod::UnsupportedBufferOperation => compile_error_call(
            "unsupported native buffer get/put overload: requires an exact current native ABI; unimplemented buffer operations cannot discard values or synthesize successful facades",
        ),
        NativeJavaInstanceMethod::StringReplace => apply_string_replace(receiver, args),
        NativeJavaInstanceMethod::StringReplaceFirst => apply_string_replace_first(receiver, args),
        NativeJavaInstanceMethod::StringReplaceAll => apply_string_replace_all(receiver, args),
        NativeJavaInstanceMethod::StringMatches => apply_string_matches_helper(receiver, args),
        NativeJavaInstanceMethod::StringSplit | NativeJavaInstanceMethod::StringSplitLiteral => {
            apply_string_split(receiver, args)
        }
        NativeJavaInstanceMethod::StringSubstring => apply_string_substring(receiver, args),
        NativeJavaInstanceMethod::StringToCharArray => string_to_char_array_projection(receiver),
        NativeJavaInstanceMethod::StringHashCode => string_hash_code_projection(receiver),
        NativeJavaInstanceMethod::StringGetBytes => string_get_bytes_projection(receiver),
        NativeJavaInstanceMethod::StringGetBytesWithCharset => {
            let charset = args
                .into_iter()
                .next()
                .unwrap_or_else(|| RustExpr::Literal("\"UTF-8\"".to_string()));
            unwrap_result_or_panic_uncaught_java_exception(string_get_bytes_result_projection(
                receiver, charset,
            ))
        }
        NativeJavaInstanceMethod::StringIndexOf => apply_string_index_of(receiver, args),
        NativeJavaInstanceMethod::StringLastIndexOf => apply_string_last_index_of(receiver, args),
        NativeJavaInstanceMethod::StringCharAt => apply_string_char_at(receiver, args),
        NativeJavaInstanceMethod::StringCompareTo => apply_string_compare_to(receiver, args),
        NativeJavaInstanceMethod::StringCompareToIgnoreCase => {
            apply_string_compare_to_ignore_case(receiver, args)
        }
        NativeJavaInstanceMethod::StringEqualsIgnoreCase => {
            apply_string_equals_ignore_case(receiver, args)
        }
        NativeJavaInstanceMethod::OptionalIsPresent => {
            receiver_method_call_projection(receiver, "is_some", Vec::new())
        }
        NativeJavaInstanceMethod::OptionalGet => unwrap_result_or_panic_uncaught_java_exception(
            optional_get_owned_value_result_projection(receiver),
        ),
        NativeJavaInstanceMethod::OptionalOrElse => {
            let Some(fallback) = args.into_iter().next() else {
                return compile_error_call("Java Optional.orElse requires one argument");
            };
            optional_or_else_owned_value_projection(receiver, fallback)
        }
        NativeJavaInstanceMethod::CharacterCharValue => receiver_method_call_projection_exact(receiver, "char_value", vec![]),
        NativeJavaInstanceMethod::PrimitiveNumberValue { source, target } => {
            apply_primitive_number_value(receiver, source, target)
        }
        NativeJavaInstanceMethod::PrimitiveHashCode { source } => {
            primitive_hash_code_projection(owned_primitive_receiver(receiver), source)
        }
        NativeJavaInstanceMethod::PrimitiveCompareTo { source } => {
            apply_primitive_compare_to(receiver, args, source)
        }
        NativeJavaInstanceMethod::BoxedPrimitiveCompareTo { source } => {
            // Selection proved the actual numeric wrapper operation. Argument
            // lowering already consumes its primitive formal; demand only the
            // receiver's scalar value here, never compare/copy wrapper payloads.
            apply_primitive_compare_to(
                receiver_method_call_projection_exact(receiver, "primitive_value", vec![]),
                args, source,
            )
        }
        NativeJavaInstanceMethod::DecimalFormatFormat => {
            let Some(value) = args.into_iter().next() else {
                return compile_error_call("Java DecimalFormat.format requires one argument");
            };
            receiver_method_call_projection(receiver, "format", vec![value])
        }
        NativeJavaInstanceMethod::MessageFormatFormat => {
            let Some(value) = args.into_iter().next() else {
                return compile_error_call("Java MessageFormat.format requires one argument");
            };
            receiver_method_call_projection(receiver, "format", vec![value])
        }
        NativeJavaInstanceMethod::VirtualObjectEquals => {
            let Some(other) = args.into_iter().next() else {
                return compile_error_call("Java equals requires one argument");
            };
            function_call_projection(
                RustExpr::path(["java_erased_any_equals_result"]),
                vec![
                    force_shared_borrow_projection(receiver),
                    function_call_projection(
                        RustExpr::path(["Some"]),
                        vec![force_shared_borrow_projection(other)],
                    ),
                ],
            )
        }
        NativeJavaInstanceMethod::Equals => {
            let Some(other) = args.into_iter().next() else {
                return compile_error_call("Java equals requires one argument");
            };
            objects_equals_projection(receiver, other)
        }
    }
}

fn apply_primitive_number_value(
    receiver: RustExpr,
    source: Option<PrimitiveType>,
    target: PrimitiveType,
) -> RustExpr {
    if source == Some(target) {
        return receiver;
    }
    primitive_number_value_projection(receiver, target)
}

fn apply_primitive_compare_to(
    receiver: RustExpr,
    args: Vec<RustExpr>,
    source: PrimitiveType,
) -> RustExpr {
    let Some(other) = args.into_iter().next() else {
        return compile_error_call("Java boxed primitive compareTo requires one argument");
    };
    crate::coercion::typed_primitive_compare_projection(
        owned_primitive_receiver(receiver),
        other,
        source,
    )
}

fn owned_primitive_receiver(receiver: RustExpr) -> RustExpr {
    if receiver.recorded_slot_shape().is_some_and(|shape| {
        matches!(
            shape.ownership,
            OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
        )
    }) {
        deref_borrowed_projection(receiver)
    } else {
        receiver
    }
}

fn apply_string_char_at(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    let Some(index) = args.into_iter().next() else {
        return compile_error_call("Java String.charAt requires an index");
    };
    unwrap_result_or_panic_uncaught_java_exception(string_char_at_result_projection(
        receiver, index,
    ))
}

fn apply_string_index_of(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    let mut args = args.into_iter();
    let Some(needle) = args.next() else {
        return compile_error_call("Java String.indexOf requires at least one argument");
    };
    string_index_of_projection(receiver, needle, args.next())
}

fn apply_string_last_index_of(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    let mut args = args.into_iter();
    let Some(needle) = args.next() else {
        return compile_error_call("Java String.lastIndexOf requires at least one argument");
    };
    string_last_index_of_projection(receiver, needle, args.next())
}

fn apply_string_replace(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call("Java String.replace requires two arguments");
    }
    let mut args = args.into_iter();
    let pattern = args.next().unwrap();
    let replacement = string_replace_replacement_projection(args.next().unwrap());
    receiver_method_call_projection(receiver, "replace", vec![pattern, replacement])
}

fn string_replace_replacement_projection(replacement: RustExpr) -> RustExpr {
    if let Some(literal) = string_literal_from_rust_char_literal_expr(&replacement) {
        RustExpr::Literal(literal)
    } else {
        replacement
    }
}

fn apply_string_replace_first(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call("Java String.replaceFirst requires two arguments");
    }
    let mut args = args.into_iter();
    let regex = args.next().unwrap();
    let replacement = args.next().unwrap();
    string_replace_first_projection(receiver, regex, replacement)
}

fn apply_string_replace_all(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call("Java String.replaceAll requires two arguments");
    }
    let mut args = args.into_iter();
    let regex = args.next().unwrap();
    let replacement = args.next().unwrap();
    string_replace_all_projection(receiver, regex, replacement)
}

fn apply_string_matches_helper(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call("Java String.matches requires one argument");
    }
    string_matches_projection(receiver, args.into_iter().next().unwrap())
}

fn apply_string_search_helper(
    receiver: RustExpr,
    args: Vec<RustExpr>,
    helper: &str,
    java_method: &str,
) -> RustExpr {
    let [needle] = args.as_slice() else {
        return compile_error_call(&format!("Java String.{java_method} requires one argument"));
    };
    function_call_projection(
        free_function_path_projection(helper),
        vec![receiver, needle.clone()],
    )
}

fn apply_string_substring(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    match args.len() {
        1 => {
            let mut args = args.into_iter();
            let begin = args.next().unwrap();
            string_substring_to_end_projection(receiver, begin)
        }
        2 => {
            let mut args = args.into_iter();
            let begin = args.next().unwrap();
            let end = args.next().unwrap();
            string_substring_projection(receiver, begin, end)
        }
        _ => compile_error_call("Java String.substring requires one or two arguments"),
    }
}

fn apply_string_compare_to(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    let Some(other) = args.into_iter().next() else {
        return compile_error_call("Java String.compareTo requires one argument");
    };
    string_compare_to_projection(receiver, other)
}

fn apply_string_compare_to_ignore_case(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    let Some(other) = args.into_iter().next() else {
        return compile_error_call("Java String.compareToIgnoreCase requires one argument");
    };
    string_compare_to_ignore_case_projection(receiver, other)
}

fn apply_string_equals_ignore_case(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    let Some(other) = args.into_iter().next() else {
        return compile_error_call("Java String.equalsIgnoreCase requires one argument");
    };
    string_equals_ignore_case_projection(receiver, other)
}

fn apply_string_split(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.is_empty() || args.len() > 2 {
        return compile_error_call("Java String.split requires one or two arguments");
    }
    let regex = args.remove(0);
    let limit = args
        .pop()
        .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
    string_split_projection(receiver, regex, limit)
}

pub(crate) fn native_checked_numeric_result_projection(
    method: NativeJavaStaticMethod,
    args: &[RustExpr],
) -> Option<RustExpr> {
    let (primitive, remainder, operation) = match method {
        NativeJavaStaticMethod::MathMultiplyExact { primitive } => (primitive, None, "checked_mul"),
        NativeJavaStaticMethod::MathAddExact { primitive } => (primitive, None, "checked_add"),
        NativeJavaStaticMethod::MathSubtractExact { primitive } => (primitive, None, "checked_sub"),
        NativeJavaStaticMethod::IntegralUnsignedDivision {
            primitive,
            remainder,
        } => (primitive, Some(remainder), if remainder { "checked_rem" } else { "checked_div" }),
        _ => return None,
    };
    let [left, right] = args else {
        return None;
    };
    Some(crate::coercion::integral_checked_binary_result_projection(
        left.clone(),
        right.clone(),
        primitive,
        remainder,
        operation,
    ))
}

fn apply_native_java_static_method(
    method: NativeJavaStaticMethod,
    args: Vec<RustExpr>,
    facts: &FactSet,
) -> RustExpr {
    match method {
        NativeJavaStaticMethod::ClassForName => {
            if args.len()!=1 {return compile_error_call("native Class.forName requires the selected String descriptor");}
            // The selected argument plan owns an Option<JavaString>; retain
            // UTF16/null and the runtime's Result channel for caller policy.
            function_call_projection(RustExpr::generic_path(["JavaClass"],vec![RustType::Unit],Some("for_native_name_result")),args)
        }
        NativeJavaStaticMethod::MathMultiplyExact { .. }
        | NativeJavaStaticMethod::MathAddExact { .. }
        | NativeJavaStaticMethod::MathSubtractExact { .. }
        | NativeJavaStaticMethod::IntegralUnsignedDivision { .. } => {
            let Some(result) = native_checked_numeric_result_projection(method, &args) else {
                return compile_error_call("checked numeric operation requires two arguments");
            };
            crate::coercion::unwrap_result_or_panic_uncaught_java_exception(result)
        }
        NativeJavaStaticMethod::MathRandom => {
            if !args.is_empty() {
                return compile_error_call("Math.random requires zero arguments");
            }
            crate::runtime_support::RuntimeNeeds::one(
                crate::runtime_support::RuntimeNeed::NativeMathRandom,
            ).preserve(function_call_projection(
                RustExpr::path(["JavaRandomState", "math_random"]),
                Vec::new(),
            ))
        }
        NativeJavaStaticMethod::MathNextDown { primitive } => {
            if args.len() != 1 {
                return compile_error_call("Math.nextDown requires one argument");
            }
            function_call_projection(
                RustExpr::path([if primitive == PrimitiveType::Double {
                    "java_math_next_down_f64"
                } else {
                    "java_math_next_down_f32"
                }]),
                args,
            )
        }
        NativeJavaStaticMethod::MathScalb { primitive } => {
            if args.len() != 2 {
                return compile_error_call("Math.scalb requires two arguments");
            }
            function_call_projection(
                RustExpr::path([if primitive == PrimitiveType::Double {
                    "java_math_scalb_f64"
                } else {
                    "java_math_scalb_f32"
                }]),
                args,
            )
        }
        NativeJavaStaticMethod::MathGetExponent { source } => {
            let Some(value) = args.into_iter().next() else {
                return compile_error_call("Math.getExponent requires one argument");
            };
            crate::coercion::math_get_exponent_projection(value, source)
        }
        NativeJavaStaticMethod::MathCopySign {
            primitive,
            magnitude,
            sign,
        } => {
            let mut args = args.into_iter();
            let (Some(left), Some(right)) = (args.next(), args.next()) else {
                return compile_error_call("Math.copySign requires two arguments");
            };
            crate::coercion::math_copy_sign_projection(left, right, primitive, magnitude, sign)
        }
        NativeJavaStaticMethod::IntegralToString { .. } => {
            if !matches!(args.len(), 1 | 2) {
                return compile_error_call("integral toString requires one or two arguments");
            }
            let mut args = args.into_iter();
            let value = RustExpr::Cast {
                expr: Box::new(args.next().unwrap()),
                ty: "i64".into(),
            };
            let radix = args
                .next()
                .unwrap_or_else(|| RustExpr::Literal("10".into()));
            function_call_projection(
                RustExpr::path(["java_integral_to_string"]),
                vec![value, radix],
            )
        }
        NativeJavaStaticMethod::IntegralFormat { primitive, radix } => {
            let Some(value) = args.into_iter().next() else {
                return compile_error_call("integral radix formatting requires one argument");
            };
            RustExpr::MacroCall {
                macro_name: "format".into(),
                args: vec![
                    rust_string_literal_projection(match radix {
                        16 => "{:x}",
                        8 => "{:o}",
                        _ => "{:b}",
                    }),
                    RustExpr::Cast {
                        expr: Box::new(value),
                        ty: if primitive == PrimitiveType::Long {
                            "u64"
                        } else {
                            "u32"
                        }
                        .into(),
                    },
                ],
            }
        }
        NativeJavaStaticMethod::IntegerToUnsignedLong => {
            let Some(value) = args.into_iter().next() else {
                return compile_error_call("Integer.toUnsignedLong requires one argument");
            };
            RustExpr::Cast {
                expr: Box::new(RustExpr::Cast {
                    expr: Box::new(value),
                    ty: "u32".into(),
                }),
                ty: "i64".into(),
            }
        }
        NativeJavaStaticMethod::IntegralCompare {
            primitive,
            unsigned,
        } => {
            let [left, right]: [RustExpr; 2] = match args.try_into() {
                Ok(args) => args,
                Err(_) => return compile_error_call("integral comparison requires two arguments"),
            };
            crate::coercion::integral_compare_projection(left, right, primitive, unsigned)
        }
        NativeJavaStaticMethod::FloatingCompare { primitive } => {
            let mut args = args.into_iter();
            let (Some(left), Some(right)) = (args.next(), args.next()) else {
                return compile_error_call("floating comparison requires two arguments");
            };
            crate::coercion::typed_primitive_compare_projection(left, right, primitive)
        }
        NativeJavaStaticMethod::MathMax { primitive } => {
            let mut args = args.into_iter();
            let Some(left) = args.next() else {
                return compile_error_call("Math.max requires two arguments");
            };
            let Some(right) = args.next() else {
                return compile_error_call("Math.max requires two arguments");
            };
            math_max_projection(left, right, primitive)
        }
        NativeJavaStaticMethod::MathMin { primitive } => {
            let mut args = args.into_iter();
            let Some(left) = args.next() else {
                return compile_error_call("Math.min requires two arguments");
            };
            let Some(right) = args.next() else {
                return compile_error_call("Math.min requires two arguments");
            };
            math_min_projection(left, right, primitive)
        }
        NativeJavaStaticMethod::MathLog => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.log requires one argument");
            };
            primitive_f64_method_projection(arg, "ln")
        }
        NativeJavaStaticMethod::MathLog10 => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.log10 requires one argument");
            };
            primitive_f64_method_projection(arg, "log10")
        }
        NativeJavaStaticMethod::MathExp => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.exp requires one argument");
            };
            primitive_f64_method_projection(arg, "exp")
        }
        NativeJavaStaticMethod::MathSqrt => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.sqrt requires one argument");
            };
            primitive_f64_method_projection(arg, "sqrt")
        }
        NativeJavaStaticMethod::MathPow => {
            let mut args = args.into_iter();
            let Some(base) = args.next() else {
                return compile_error_call("Math.pow requires two arguments");
            };
            let Some(exponent) = args.next() else {
                return compile_error_call("Math.pow requires two arguments");
            };
            math_pow_projection(base, exponent)
        }
        NativeJavaStaticMethod::MathCeil => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.ceil requires one argument");
            };
            primitive_f64_method_projection(arg, "ceil")
        }
        NativeJavaStaticMethod::MathFloor => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.floor requires one argument");
            };
            primitive_f64_method_projection(arg, "floor")
        }
        NativeJavaStaticMethod::MathUnaryF64 {
            java_name,
            rust_method,
        } => {
            let Some(arg) = args.into_iter().next() else {
                return math_arity_error(java_name, "one argument");
            };
            primitive_f64_method_projection(arg, rust_method)
        }
        NativeJavaStaticMethod::MathBinaryF64 {
            java_name,
            rust_method,
        } => {
            let mut args = args.into_iter();
            let Some(left) = args.next() else {
                return math_arity_error(java_name, "two arguments");
            };
            let Some(right) = args.next() else {
                return math_arity_error(java_name, "two arguments");
            };
            primitive_f64_binary_method_projection(left, right, rust_method)
        }
        NativeJavaStaticMethod::MathRound { source } => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.round requires one argument");
            };
            math_round_projection(arg, source)
        }
        NativeJavaStaticMethod::MathAbs { source } => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.abs requires one argument");
            };
            math_abs_projection(arg, source)
        }
        NativeJavaStaticMethod::MathToIntExact => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Math.toIntExact requires one argument");
            };
            math_to_int_exact_projection(arg)
        }
        NativeJavaStaticMethod::MathFloorDiv { primitive } => {
            let mut args = args.into_iter();
            let Some(left) = args.next() else {
                return compile_error_call("Math.floorDiv requires two arguments");
            };
            let Some(right) = args.next() else {
                return compile_error_call("Math.floorDiv requires two arguments");
            };
            math_floor_div_projection(left, right, primitive)
        }
        NativeJavaStaticMethod::MathFloorMod {
            primitive,
            return_primitive,
        } => {
            let mut args = args.into_iter();
            let Some(left) = args.next() else {
                return compile_error_call("Math.floorMod requires two arguments");
            };
            let Some(right) = args.next() else {
                return compile_error_call("Math.floorMod requires two arguments");
            };
            math_floor_mod_projection(left, right, primitive, return_primitive)
        }
        NativeJavaStaticMethod::BooleanParseBoolean => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Boolean.parseBoolean requires one argument");
            };
            receiver_method_call_projection_exact(
                arg,
                "is_some_and",
                vec![RustExpr::Closure {
                    is_move: false,
                    params: vec![RustClosureParam {
                        pattern: "value".to_string(),
                        ty: None,
                    }],
                    return_type: None,
                    body: RustClosureBody::Expr(Box::new(receiver_method_call_projection_exact(
                        RustExpr::Var("value".to_string()),
                        "eq_ignore_ascii_case",
                        vec![rust_string_literal_projection("true")],
                    ))),
                }],
            )
        }
        NativeJavaStaticMethod::IntegerParseInt => {
            let mut args = args.into_iter();
            let Some(arg) = args.next() else {
                return compile_error_call("Integer.parseInt requires at least one argument");
            };
            let arg = java_integral_parse_null_argument_as_number_format(arg);
            match args.next() {
                Some(radix) => primitive_parse_radix_projection(arg, radix, PrimitiveType::Int),
                None => primitive_parse_projection(arg, PrimitiveType::Int),
            }
        }
        NativeJavaStaticMethod::IntegerDecode | NativeJavaStaticMethod::IntegerValueOfString => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Integer.decode/valueOf requires one argument");
            };
            let arg = java_integral_parse_null_argument_as_number_format(arg);
            primitive_parse_projection(arg, PrimitiveType::Int)
        }
        NativeJavaStaticMethod::IntegralSignum { primitive }
        | NativeJavaStaticMethod::IntegralBitCount { primitive }
        | NativeJavaStaticMethod::IntegralZeroCount { primitive, .. } => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("integral bit counting requires one argument");
            };
            let operation = match method {
                NativeJavaStaticMethod::IntegralSignum { .. } => "signum",
                NativeJavaStaticMethod::IntegralZeroCount { leading: true, .. } => "leading_zeros",
                NativeJavaStaticMethod::IntegralZeroCount { leading: false, .. } => {
                    "trailing_zeros"
                }
                _ => "count_ones",
            };
            let arg = RustExpr::Cast {
                expr: Box::new(arg),
                ty: crate::emit::emit_type(
                    &crate::operator_lowering::rust_type_for_java_primitive(primitive),
                ),
            };
            RustExpr::Cast {
                expr: Box::new(receiver_method_call_projection_exact(
                    RustExpr::Grouped(Box::new(arg)),
                    operation,
                    Vec::new(),
                )),
                ty: "i32".to_string(),
            }
        }
        NativeJavaStaticMethod::IntegralRotate { primitive, left } => {
            let Ok([value, distance]) = <[RustExpr; 2]>::try_from(args) else {
                return compile_error_call("integral rotation requires two arguments");
            };
            receiver_method_call_projection_exact(
                RustExpr::Grouped(Box::new(RustExpr::Cast {
                    expr: Box::new(value),
                    ty: crate::emit::emit_type(
                        &crate::operator_lowering::rust_type_for_java_primitive(primitive),
                    ),
                })),
                if left { "rotate_left" } else { "rotate_right" },
                vec![RustExpr::Cast {
                    expr: Box::new(distance),
                    ty: "u32".into(),
                }],
            )
        }
        NativeJavaStaticMethod::ByteParseByte => {
            let mut args = args.into_iter();
            let Some(arg) = args.next() else {
                return compile_error_call("Byte.parseByte requires at least one argument");
            };
            let arg = java_integral_parse_null_argument_as_number_format(arg);
            match args.next() {
                Some(radix) => primitive_parse_radix_projection(arg, radix, PrimitiveType::Byte),
                None => primitive_parse_projection(arg, PrimitiveType::Byte),
            }
        }
        NativeJavaStaticMethod::ShortParseShort => {
            let mut args = args.into_iter();
            let Some(arg) = args.next() else {
                return compile_error_call("Short.parseShort requires at least one argument");
            };
            let arg = java_integral_parse_null_argument_as_number_format(arg);
            match args.next() {
                Some(radix) => primitive_parse_radix_projection(arg, radix, PrimitiveType::Short),
                None => primitive_parse_projection(arg, PrimitiveType::Short),
            }
        }
        NativeJavaStaticMethod::LongParseLong => {
            let mut args = args.into_iter();
            let Some(arg) = args.next() else {
                return compile_error_call("Long.parseLong requires at least one argument");
            };
            let arg = java_integral_parse_null_argument_as_number_format(arg);
            match args.next() {
                Some(radix) => primitive_parse_radix_projection(arg, radix, PrimitiveType::Long),
                None => primitive_parse_projection(arg, PrimitiveType::Long),
            }
        }
        NativeJavaStaticMethod::FloatParseFloat => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Float.parseFloat requires one argument");
            };
            primitive_parse_projection(arg, PrimitiveType::Float)
        }
        NativeJavaStaticMethod::DoubleParseDouble => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Double.parseDouble requires one argument");
            };
            primitive_parse_projection(arg, PrimitiveType::Double)
        }
        NativeJavaStaticMethod::FloatingToString { source } => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Float/Double.toString requires one argument");
            };
            function_call_projection(
                RustExpr::Var(
                    match source {
                        PrimitiveType::Float => "java_float_to_string",
                        PrimitiveType::Double => "java_double_to_string",
                        _ => unreachable!("floating toString source must be float or double"),
                    }
                    .to_string(),
                ),
                vec![arg],
            )
        }
        NativeJavaStaticMethod::FloatingClassification { predicate, .. } => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Floating-point classification requires one argument");
            };
            receiver_method_call_projection_exact(arg, predicate, Vec::new())
        }
        NativeJavaStaticMethod::FloatingIsNaN => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Float.isNaN/Double.isNaN requires one argument");
            };
            primitive_is_nan_projection(arg)
        }
        NativeJavaStaticMethod::CharacterScalarValueOf => {
            if args.len() != 1 { return compile_error_call("selected scalar Character.valueOf requires one char argument"); }
            args.into_iter().next().unwrap()
        }
        NativeJavaStaticMethod::CharacterValueOf => {
            if args.len() != 1 { return compile_error_call("Character.valueOf requires one char argument"); }
            function_call_projection(RustExpr::raw_leaf("JavaBoxedCharacter::value_of"), args)
        }
        NativeJavaStaticMethod::BoxedNumericTextFactory { primitive, decode } => {
            let mut args = args.into_iter();
            let Some(text) = args.next() else { return compile_error_call("numeric text factory requires text"); };
            if decode { return compile_error_call("numeric decode requires the lossless text runtime"); }
            let parsed = match args.next() {
                Some(radix) => crate::coercion::primitive_parse_radix_result_projection(text, radix, primitive),
                None => crate::coercion::primitive_parse_result_projection(text, primitive),
            };
            receiver_method_call_projection_exact(parsed, "map", vec![RustExpr::raw_leaf(format!("{}::value_of", crate::java_number_plan::numeric_wrapper_rust_name(primitive).unwrap()))])
        }
        NativeJavaStaticMethod::BoxedPrimitiveValueOf { primitive } => {
            // Arguments keep their primitive ABI; the factory creates the
            // named wrapper header after widening or checked unboxing.
            if args.len() != 1 {
                return compile_error_call("primitive valueOf requires one argument");
            }
            let value = args.into_iter().next().unwrap();
            if let Some(wrapper) = crate::java_number_plan::numeric_wrapper_rust_name(primitive) {
                function_call_projection(RustExpr::raw_leaf(format!("{wrapper}::value_of")), vec![value])
            } else { value }
        }
        NativeJavaStaticMethod::CharacterToChars => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Character.toChars requires one argument");
            };
            let result = function_call_projection(
                RustExpr::path(["java_character_to_chars_result"]),
                vec![arg],
            );
            unwrap_result_or_panic_uncaught_java_exception(result)
        }
        NativeJavaStaticMethod::CharacterToString => {
            if args.len() != 1 {
                return compile_error_call("Character.toString requires one argument");
            }
            let result =
                function_call_projection(RustExpr::path(["java_character_to_string_result"]), args);
            let text = crate::coercion::unwrap_result_or_panic_uncaught_java_exception(result);
            let scalar = receiver_method_call_projection_exact(text, "scalar_string", Vec::new());
            receiver_method_call_projection_exact(
                scalar,
                "expect",
                vec![rust_string_literal_projection(
                    "Character text requires a lossless Java String carrier",
                )],
            )
        }
        NativeJavaStaticMethod::CharacterIsWhitespace => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Character.isWhitespace requires one argument");
            };
            function_call_projection(RustExpr::path(["java_character_is_whitespace"]), vec![arg])
        }
        NativeJavaStaticMethod::CharacterDigitChar => {
            let mut arguments = args.into_iter();
            let (Some(character), Some(radix), None) =
                (arguments.next(), arguments.next(), arguments.next())
            else {
                return compile_error_call("Character.digit(char,int) requires two arguments");
            };
            let unit = receiver_method_call_projection_exact(character, "as_u16", Vec::new());
            function_call_projection(RustExpr::path(["java_numeric_digit_char"]), vec![unit, radix])
        }
        NativeJavaStaticMethod::CharacterIsJavaIdentifierPartChar => {
            let mut arguments = args.into_iter();
            let Some(arg) = arguments.next() else {
                return compile_error_call("Character.isJavaIdentifierPart(char) requires one argument");
            };
            if arguments.next().is_some() {
                return compile_error_call("Character.isJavaIdentifierPart(char) requires one argument");
            }
            function_call_projection(RustExpr::path(["java_character_is_java_identifier_part_char"]), vec![arg])
        }
        NativeJavaStaticMethod::CharacterPredicate {
            java_name,
            primitive,
        } => {
            if args.len() != 1 {
                return compile_error_call(&format!("Character.{java_name} requires one argument"));
            }
            let operation = match (java_name, primitive) {
                ("isLetter", PrimitiveType::Char) => "java_character_is_letter_unit",
                ("isLetter", PrimitiveType::Int) => "java_character_is_letter_point",
                ("isDigit", PrimitiveType::Char) => "java_character_is_digit_unit",
                ("isDigit", PrimitiveType::Int) => "java_character_is_digit_point",
                _ => return compile_error_call("unsupported Character classification intrinsic"),
            };
            crate::runtime_support::RuntimeNeeds::one(
                crate::runtime_support::RuntimeNeed::NativeCharacterClassification,
            ).preserve(function_call_projection(RustExpr::path([operation]), args))
        }
        NativeJavaStaticMethod::CharacterTransform { primitive, upper } => {
            if args.len() != 1 {
                return compile_error_call("Character case conversion requires one argument");
            }
            let operation = match (primitive, upper) {
                (PrimitiveType::Char, true) => "java_character_upper_unit",
                (PrimitiveType::Char, false) => "java_character_lower_unit",
                (_, true) => "java_character_upper_point",
                (_, false) => "java_character_lower_point",
            };
            crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeCharacterCase)
                .preserve(function_call_projection(RustExpr::path([operation]), args))
        }
        NativeJavaStaticMethod::SystemCurrentTimeMillis => {
            if !args.is_empty() {return compile_error_call("native System.currentTimeMillis requires zero arguments");}
            RustExpr::WithRuntime {
                expr:Box::new(function_call_projection(RustExpr::path([crate::native_process_clock::RUST_PATH]),vec![])),
                needs:crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeProcess),
            }
        }
        NativeJavaStaticMethod::SystemIdentityHashCode => compile_error_call("System.identityHashCode requires a proved canonical reference operand"),
        NativeJavaStaticMethod::SystemGc => unit_expr(),
        NativeJavaStaticMethod::SystemExit => {
            let Some(status) = args.into_iter().next() else {
                return compile_error_call("System.exit requires one argument");
            };
            system_exit_projection(status)
        }
        NativeJavaStaticMethod::ThreadSleep => {
            if args.len() != 1 && args.len() != 2 {
                return compile_error_call("Thread.sleep requires one or two arguments");
            }
            let mut args = args.into_iter();
            let Some(millis) = args.next() else {
                return compile_error_call("Thread.sleep requires one argument");
            };
            thread_sleep_projection(millis, args.next())
        }
        NativeJavaStaticMethod::StringFormat => string_format_projection(args),
        NativeJavaStaticMethod::StringJoin => apply_string_join(args),
        NativeJavaStaticMethod::StringValueOf => {
            let Ok([value]) = <[RustExpr; 1]>::try_from(args) else {
                return compile_error_call("String.valueOf requires one argument");
            };
            string_value_of_lowered_arg_to_string(value)
        }
        NativeJavaStaticMethod::StringValueOfCharRange => {
            if args.len() != 3 {
                return compile_error_call("String.valueOf(char[], int, int) requires three arguments");
            }
            apply_native_string_new_target(NativeStringNewTarget::FromCharRange, args, facts)
        }
        NativeJavaStaticMethod::OptionalEmpty => {
            if !args.is_empty() {
                return compile_error_call("Optional.empty requires no arguments");
            }
            RustExpr::shaped(
                RustExprShape::OptionalConstructed,
                RustExpr::Var("None".to_string()),
            )
        }
        NativeJavaStaticMethod::OptionalOf => {
            let Some(value) = args.into_iter().next() else {
                return compile_error_call("Optional.of requires one argument");
            };
            let value = if crate::coercion::checked_identity_argument_is_nullable(&value, facts) {
                crate::coercion::unwrap_java_null_receiver_projection(value)
            } else { value };
            optional_of_projection(value)
        }
        NativeJavaStaticMethod::OptionalOfNullable => {
            let Some(value) = args.into_iter().next() else {
                return compile_error_call("Optional.ofNullable requires one argument");
            };
            let shape = value.recorded_slot_shape().cloned().map(|mut payload| {
                if let Some(required) = crate::types::nullable_element_type(&payload.java_ty) {
                    payload.java_ty = required;
                }
                crate::expr_shape::native_cursor_shape_with_element("java.util.Optional", payload)
            });
            RustExpr::shaped_as(RustExprShape::OptionalConstructed, shape, value)
        }
        NativeJavaStaticMethod::ObjectsEquals => {
            let mut args = args.into_iter();
            let Some(left) = args.next() else {
                return compile_error_call("Objects.equals requires two arguments");
            };
            let Some(right) = args.next() else {
                return compile_error_call("Objects.equals requires two arguments");
            };
            objects_equals_projection(left, right)
        }
        NativeJavaStaticMethod::ObjectsToString => {
            let mut args = args.into_iter();
            let Some(value) = args.next() else {
                return compile_error_call("Objects.toString requires one or two arguments");
            };
            if args.next().is_some() {
                return compile_error_call(
                    "Objects.toString with a default requires shaped lowering",
                );
            }
            string_value_of_lowered_arg_to_string(value)
        }
        NativeJavaStaticMethod::ObjectsRequireNonNull => {
            let mut args = args.into_iter();
            let Some(value) = args.next() else {
                return compile_error_call("Objects.requireNonNull requires one or two arguments");
            };
            match args.next() {
                None => objects_require_non_null_projection(value, facts),
                Some(message) if args.next().is_none() => {
                    let nullable = crate::coercion::checked_identity_argument_is_nullable(&value, facts);
                    let value_name = "_java_require_non_null_value";
                    let tail = RustExpr::Var(value_name.to_string());
                    let tail = if nullable {
                        let exception = function_call_projection(
                            RustExpr::path(["JavaException", "from_constructor"]),
                            vec![
                                rust_string_literal_projection("NullPointerException"),
                                RustExpr::Var("_java_require_non_null_message".into()),
                                RustExpr::Var("None".into()),
                            ],
                        );
                        crate::coercion::java_null_check_with_exception_projection(tail, exception)
                    } else {
                        tail
                    };
                    RustExpr::Block {
                        stmts: vec![
                            RustStmt::Let {
                                mutable: false,
                                name: value_name.to_string(),
                                ty: None,
                                value: Some(value),
                            },
                            RustStmt::Let {
                                mutable: false,
                                name: "_java_require_non_null_message".to_string(),
                                ty: Some(crate::rust_ir::RustType::Option(Box::new(
                                    crate::rust_ir::RustType::Named("JavaExceptionText".into()),
                                ))),
                                value: Some(message),
                            },
                        ],
                        tail: Some(Box::new(tail)),
                    }
                }
                Some(_) => {
                    compile_error_call("Objects.requireNonNull requires one or two arguments")
                }
            }
        }
        NativeJavaStaticMethod::ObjectsNonNull => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Objects.nonNull requires one argument");
            };
            objects_non_null_projection(arg)
        }
        NativeJavaStaticMethod::ObjectsIsNull => {
            let Some(arg) = args.into_iter().next() else {
                return compile_error_call("Objects.isNull requires one argument");
            };
            objects_is_null_projection(arg)
        }

    }
}

fn apply_string_join(args: Vec<RustExpr>) -> RustExpr {
    let mut args = args.into_iter();
    let Some(delimiter) = args.next() else {
        return compile_error_call("String.join requires arguments");
    };
    let Some(values) = args.next() else {
        return compile_error_call("String.join requires values");
    };
    let rest = args.collect::<Vec<_>>();
    if !rest.is_empty() {
        let mut varargs = Vec::with_capacity(rest.len() + 1);
        varargs.push(values);
        varargs.extend(rest);
        return string_join_varargs_projection(delimiter, varargs);
    }
    string_join_collection_projection(delimiter, values)
}

pub(crate) fn primitive_stream_generate_projection(
    kind: crate::call_plan::PrimitiveStreamKind,
    supplier: RustExpr,
) -> RustExpr {
    let method = crate::stdlib::functional_interface_shape(kind.supplier_name())
        .expect("primitive stream supplier descriptor")
        .result_method_name();
    let invoke = RustExpr::MethodCall {
        receiver: Box::new(RustExpr::Var("__java_stream_supplier".into())),
        method,
        args: Vec::new(),
    };
    stream_generate_projection(supplier, invoke)
}

/// Retain the supplier now; run its checked invocation and output adaptation
/// only when the stream cursor asks for another element.
pub(crate) fn stream_generate_projection(supplier: RustExpr, invoke: RustExpr) -> RustExpr {
    let retain = RustExpr::Closure {
        is_move: true,
        params: vec![RustClosureParam { pattern: "__java_stream_supplier".into(), ty: None }],
        return_type: None,
        body: RustClosureBody::Expr(Box::new(RustExpr::Closure {
            is_move: true,
            params: Vec::new(),
            return_type: None,
            body: RustClosureBody::Expr(Box::new(invoke)),
        })),
    };
    let supplier = RustExpr::MethodCall {
        receiver: Box::new(supplier),
        method: "map".into(),
        args: vec![retain],
    };
    function_call_projection(RustExpr::path(["JavaStream", "generate_result"]), vec![supplier])
}

fn apply_native_collection_static_method(
    method: NativeCollectionStaticMethod,
    args: Vec<RustExpr>,
) -> RustExpr {
    match method {
        NativeCollectionStaticMethod::StreamGenerate => compile_error_call(
            "generic Stream.generate requires its solved Supplier result contract",
        ),
        NativeCollectionStaticMethod::PrimitiveStreamGenerate { kind } => {
            let Some(supplier) = args.into_iter().next() else {
                return compile_error_call("primitive stream generate requires a supplier");
            };
            primitive_stream_generate_projection(kind, supplier)
        }
        NativeCollectionStaticMethod::SpliteratorUnknownSize => function_call_projection(
            RustExpr::path(["JavaIteratorSpliterator", "unknown_size_result"]),
            args,
        ),
        NativeCollectionStaticMethod::StreamFromSpliterator => function_call_projection(
            RustExpr::path(["JavaStream", "from_spliterator_result"]),
            args,
        ),
        NativeCollectionStaticMethod::ArraysAsList => arrays_as_list_projection(args),
        NativeCollectionStaticMethod::ArraysEquals => {
            let left = args.first().cloned().unwrap_or_else(unit_expr);
            match args.as_slice() {
                [_, right] => arrays_equals_projection(left, right.clone()),
                [_, left_from, left_to, right, right_from, right_to] => {
                    arrays_equals_range_projection(
                        left,
                        left_from.clone(),
                        left_to.clone(),
                        right.clone(),
                        right_from.clone(),
                        right_to.clone(),
                    )
                }
                _ => arrays_equals_projection(left, unit_expr()),
            }
        }
        NativeCollectionStaticMethod::ArraysDeepEquals => {
            let left = args.first().cloned().unwrap_or_else(unit_expr);
            let right = args.get(1).cloned().unwrap_or_else(unit_expr);
            arrays_deep_equals_projection(left, right)
        }
        NativeCollectionStaticMethod::ArraysBinarySearch => {
            let source = args
                .first()
                .cloned()
                .unwrap_or_else(collections_empty_list_projection);
            match args.as_slice() {
                [_, key] => arrays_binary_search_projection(source, key.clone()),
                [_, from, to, key] => arrays_binary_search_range_projection(
                    source,
                    from.clone(),
                    to.clone(),
                    key.clone(),
                ),
                _ => arrays_binary_search_projection(source, unit_expr()),
            }
        }
        NativeCollectionStaticMethod::ArraysCompare => {
            let left = args
                .first()
                .cloned()
                .unwrap_or_else(collections_empty_list_projection);
            match args.as_slice() {
                [_, right] => arrays_compare_projection(left, right.clone()),
                [_, left_from, left_to, right, right_from, right_to] => {
                    arrays_compare_range_projection(
                        left,
                        left_from.clone(),
                        left_to.clone(),
                        right.clone(),
                        right_from.clone(),
                        right_to.clone(),
                    )
                }
                _ => arrays_compare_projection(left, collections_empty_list_projection()),
            }
        }
        NativeCollectionStaticMethod::ArraysMismatch => {
            let left = args
                .first()
                .cloned()
                .unwrap_or_else(collections_empty_list_projection);
            match args.as_slice() {
                [_, right] => arrays_mismatch_projection(left, right.clone()),
                [_, left_from, left_to, right, right_from, right_to] => {
                    arrays_mismatch_range_projection(
                        left,
                        left_from.clone(),
                        left_to.clone(),
                        right.clone(),
                        right_from.clone(),
                        right_to.clone(),
                    )
                }
                _ => arrays_mismatch_projection(left, collections_empty_list_projection()),
            }
        }
        NativeCollectionStaticMethod::ArraysHashCode => args
            .first()
            .cloned()
            .map(arrays_hash_code_projection)
            .unwrap_or_else(|| RustExpr::Literal("0".to_string())),
        NativeCollectionStaticMethod::ArraysDeepHashCode => args
            .first()
            .cloned()
            .map(arrays_deep_hash_code_projection)
            .unwrap_or_else(|| RustExpr::Literal("1".to_string())),
        NativeCollectionStaticMethod::ArraysCopyOf => {
            let source = args
                .first()
                .cloned()
                .unwrap_or_else(collections_empty_list_projection);
            let len = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
            arrays_copy_of_projection(source, len)
        }
        NativeCollectionStaticMethod::ArraysCopyOfRange => {
            let source = args
                .first()
                .cloned()
                .unwrap_or_else(collections_empty_list_projection);
            let from = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
            let to = args
                .get(2)
                .cloned()
                .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
            arrays_copy_of_range_projection(source, from, to)
        }
        NativeCollectionStaticMethod::ArraysToString => args
            .first()
            .cloned()
            .map(arrays_to_string_projection)
            .unwrap_or_else(|| RustExpr::Literal("\"[]\"".to_string())),
        NativeCollectionStaticMethod::ArraysDeepToString => args
            .first()
            .cloned()
            .map(arrays_deep_to_string_projection)
            .unwrap_or_else(|| RustExpr::Literal("\"[]\"".to_string())),
        NativeCollectionStaticMethod::CollectionsEmptyList => collections_empty_list_projection(),
        NativeCollectionStaticMethod::CollectionsEmptySet => collections_empty_set_projection(),
        NativeCollectionStaticMethod::CollectionsEmptyMap => collections_empty_map_projection(),
        NativeCollectionStaticMethod::CollectionsEmptySortedSet => {
            collections_empty_sorted_set_projection()
        }
        NativeCollectionStaticMethod::CollectionsUnmodifiableCollection
        | NativeCollectionStaticMethod::CollectionsUnmodifiableList
        | NativeCollectionStaticMethod::CollectionsUnmodifiableSet
        | NativeCollectionStaticMethod::CollectionsUnmodifiableMap => args
            .first()
            .cloned()
            .map(collections_unmodifiable_projection)
            .unwrap_or_else(default_trait_expr),
        NativeCollectionStaticMethod::CollectionsSingleton => {
            let value = args.first().cloned().unwrap_or_else(unit_expr);
            collections_singleton_projection(value)
        }
        NativeCollectionStaticMethod::CollectionsSingletonList => {
            let value = args.first().cloned().unwrap_or_else(unit_expr);
            collections_singleton_list_projection(value)
        }
        NativeCollectionStaticMethod::CollectionsSingletonMap => {
            let key = args.first().cloned().unwrap_or_else(unit_expr);
            let value = args.get(1).cloned().unwrap_or_else(unit_expr);
            collections_singleton_map_projection(key, value)
        }
        NativeCollectionStaticMethod::CollectionsNCopies => {
            let count = args
                .first()
                .cloned()
                .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
            let value = args.get(1).cloned().unwrap_or_else(unit_expr);
            collections_n_copies_projection(count, value)
        }
        NativeCollectionStaticMethod::EnumSetOf => RustExpr::Call {
            function: Box::new(RustExpr::path(["std", "collections", "BTreeSet", "from"])),
            args: vec![RustExpr::ArrayLiteral(args)],
        },
        NativeCollectionStaticMethod::EnumSetAllOf => {
            let class_token = args.into_iter().next().unwrap_or_else(unit_expr);
            native_collection_from_source_projection(
                crate::stdlib::JavaCollectionKind::SortedSet,
                receiver_method_call_projection(class_token, "enum_constants", Vec::new()),
            )
        }
        NativeCollectionStaticMethod::EnumSetComplementOf => function_call_projection(
            free_function_path_projection("java_enum_set_complement"),
            vec![force_shared_borrow_projection(
                args.into_iter()
                    .next()
                    .unwrap_or_else(collections_empty_sorted_set_projection),
            )],
        ),
    }
}

pub(crate) fn apply_collection_remove_if(receiver: RustExpr, predicate: &Expr) -> Option<RustExpr> {
    let Expr::Lambda { params, body , ..} = predicate else {
        return None;
    };
    let param = &params.first()?.name;
    let LambdaBody::Expr(body) = body else {
        return None;
    };
    let predicate = emit_stream_lambda_body_expr(body, param, StreamLambdaValue::BorrowedItem)?;
    Some(collection_remove_if_projection(receiver, param, predicate))
}

fn apply_native_collection_method(
    receiver: RustExpr,
    receiver_ty: Option<&JavaType>,
    method: NativeCollectionMethod,
    mut args: Vec<RustExpr>,
) -> RustExpr {
    if matches!(method, NativeCollectionMethod::ToString) {
        let helper = if receiver_ty
            .and_then(crate::stdlib::java_collection_kind_for_type)
            .is_some_and(|kind| kind.is_map_like())
        {
            "java_map_to_string"
        } else {
            "java_collection_iter_to_string"
        };
        return function_call_projection(
            RustExpr::path([helper]),
            vec![receiver_method_call_projection_exact(
                receiver,
                "iter",
                Vec::new(),
            )],
        );
    }
    if matches!(method, NativeCollectionMethod::Len) {
        return len_i32_projection(strip_redundant_java_null_expect_after_unwrap(receiver));
    }
    let receiver = if matches!(method, NativeCollectionMethod::IsEmpty) {
        strip_redundant_java_null_expect_after_unwrap(receiver)
    } else {
        receiver
    };
    if matches!(method, NativeCollectionMethod::MapKeys) {
        return owned_map_keys_vec_projection(receiver);
    }
    if matches!(method, NativeCollectionMethod::MapValues) {
        return owned_map_values_vec_projection(receiver);
    }
    if matches!(method, NativeCollectionMethod::MapFirstKey) {
        return map_first_key_projection(receiver);
    }
    if matches!(method, NativeCollectionMethod::MapLastKey) {
        return map_last_key_projection(receiver);
    }
    if matches!(
        method,
        NativeCollectionMethod::MapLowerKey
            | NativeCollectionMethod::MapFloorKey
            | NativeCollectionMethod::MapCeilingKey
            | NativeCollectionMethod::MapHigherKey
    ) {
        return apply_sorted_map_navigation_key(receiver, method, args);
    }
    if matches!(method, NativeCollectionMethod::MapContainsValue) {
        return apply_map_contains_value(receiver, args);
    }
    if matches!(method, NativeCollectionMethod::MapGetOrDefault) {
        return apply_map_get_or_default(receiver, args);
    }
    if matches!(method, NativeCollectionMethod::MapPutIfAbsent) {
        return apply_map_put_if_absent(receiver, args);
    }
    if let NativeCollectionMethod::ToArray { has_destination } = method {
        if has_destination {
            return crate::unsupported::collection_array_destination_expr();
        }
        return owned_collection_to_vec_projection_for_receiver_type(receiver, receiver_ty);
    }
    if matches!(method, NativeCollectionMethod::Iterator) {
        return if native_collection_iterator_needs_erased_object_clone(receiver_ty) {
            java_iterator_from_erased_object_collection_projection(receiver)
        } else {
            java_iterator_from_collection_projection(receiver)
        };
    }
    if matches!(method, NativeCollectionMethod::ListIterator) {
        if let Some(index) = args.pop() {
            return java_list_iterator_from_collection_at_projection(receiver, index);
        }
        return java_list_iterator_from_collection_projection(receiver);
    }
    if native_collection_mutation_needs_erased_object_arg(receiver_ty, method)
        && let Some(arg) = args.get_mut(0)
    {
        *arg = erased_object_box_projection(arg.clone());
    }
    let rust_name = match method {
        NativeCollectionMethod::ToString => {
            unreachable!("native collection formatting handled above")
        }
        NativeCollectionMethod::Len => "len",
        NativeCollectionMethod::IsEmpty => "is_empty",
        NativeCollectionMethod::Clear => "clear",
        NativeCollectionMethod::ListHashCode => {
            return java_list_hash_code_projection(receiver);
        }
        NativeCollectionMethod::ListAdd => {
            return apply_list_add(receiver, args);
        }
        NativeCollectionMethod::QueueInsert {
            front,
            returns_bool,
        } => {
            if front {
                args.insert(0, RustExpr::Literal("0".into()));
            }
            return RustExpr::Block {
                stmts: vec![RustStmt::Expr(receiver_method_call_projection_exact(
                    receiver,
                    if front { "insert" } else { "push" },
                    args,
                ))],
                tail: returns_bool.then(|| Box::new(RustExpr::Literal("true".into()))),
            };
        }
        NativeCollectionMethod::PriorityQueueAdd => {
            return apply_priority_queue_add(receiver, args);
        }
        NativeCollectionMethod::ArrayBlockingQueueAdd => {
            return apply_array_blocking_queue_add(receiver, args);
        }
        NativeCollectionMethod::ArrayBlockingQueueOffer => {
            return apply_array_blocking_queue_offer(receiver, args);
        }
        NativeCollectionMethod::ArrayBlockingQueueTimedOffer => {
            return apply_array_blocking_queue_timed_offer(receiver, args);
        }
        NativeCollectionMethod::ArrayBlockingQueuePut => {
            return apply_array_blocking_queue_put(receiver, args);
        }
        NativeCollectionMethod::ArrayBlockingQueueTake => {
            return apply_array_blocking_queue_take(receiver, args);
        }
        NativeCollectionMethod::ArrayBlockingQueueTimedPoll => {
            return apply_array_blocking_queue_timed_poll(receiver, args);
        }
        NativeCollectionMethod::ArrayBlockingQueueRemainingCapacity => {
            return array_blocking_queue_remaining_capacity_projection(receiver);
        }
        NativeCollectionMethod::ListInsert => {
            return apply_list_insert(receiver, args);
        }
        NativeCollectionMethod::ListGet => {
            return apply_list_get(receiver, args);
        }
        NativeCollectionMethod::ListSubList => {
            return apply_list_sub_list(receiver, args);
        }
        NativeCollectionMethod::ListIndexOf => {
            return apply_list_index_of(receiver, args);
        }
        NativeCollectionMethod::ListSet => {
            return apply_list_set(receiver, args);
        }
        NativeCollectionMethod::ListRemoveIndex => {
            return apply_list_remove_index(receiver, args);
        }
        NativeCollectionMethod::ListRemoveObject => {
            return apply_list_remove_object(receiver, args);
        }
        NativeCollectionMethod::QueueElement => {
            return queue_element_projection(receiver);
        }
        NativeCollectionMethod::QueueLastElement => {
            return queue_last_element_projection(receiver);
        }
        NativeCollectionMethod::QueuePeek => {
            return queue_peek_projection(receiver);
        }
        NativeCollectionMethod::QueuePoll => {
            return queue_poll_projection(receiver);
        }
        NativeCollectionMethod::QueueRemove => {
            return queue_remove_projection(receiver);
        }
        NativeCollectionMethod::QueueLastRemove => {
            return queue_last_remove_projection(receiver);
        }
        NativeCollectionMethod::Contains => "contains",
        NativeCollectionMethod::SetHashCode => {
            return java_set_hash_code_projection(receiver);
        }
        NativeCollectionMethod::SetInsert => "insert",
        NativeCollectionMethod::SetRemove => "remove",
        NativeCollectionMethod::AddAll => {
            return apply_native_collection_add_all(receiver, args);
        }
        NativeCollectionMethod::RemoveAll => {
            return apply_native_collection_remove_all(receiver, args);
        }
        NativeCollectionMethod::ContainsAll => {
            return apply_native_collection_contains_all(receiver, args);
        }
        NativeCollectionMethod::RetainAll => {
            return apply_native_collection_retain_all(receiver, args);
        }
        NativeCollectionMethod::Extend => "extend",
        NativeCollectionMethod::MapHashCode => {
            return java_map_hash_code_projection(receiver);
        }
        NativeCollectionMethod::MapInsert => "insert",
        NativeCollectionMethod::MapPutIfAbsent => {
            unreachable!("MapPutIfAbsent is rendered from contains_key/get/insert")
        }
        NativeCollectionMethod::MapGet => "get",
        NativeCollectionMethod::MapGetOrDefault => {
            unreachable!("MapGetOrDefault is rendered from get(...).cloned().unwrap_or(...)")
        }
        NativeCollectionMethod::MapRemove => "remove",
        NativeCollectionMethod::MapContainsKey => "contains_key",
        NativeCollectionMethod::MapContainsValue => {
            unreachable!("MapContainsValue is rendered from values().any(...)")
        }
        NativeCollectionMethod::MapKeys => unreachable!("MapKeys is rendered as an owned key view"),
        NativeCollectionMethod::MapValues => {
            unreachable!("MapValues is rendered as an owned value view")
        }
        NativeCollectionMethod::MapIter => "iter",
        NativeCollectionMethod::MapFirstKey => unreachable!("MapFirstKey is rendered from keys"),
        NativeCollectionMethod::MapLastKey => unreachable!("MapLastKey is rendered from keys"),
        NativeCollectionMethod::MapLowerKey
        | NativeCollectionMethod::MapFloorKey
        | NativeCollectionMethod::MapCeilingKey
        | NativeCollectionMethod::MapHigherKey => {
            unreachable!("sorted-map navigation keys are rendered from ranges")
        }
        NativeCollectionMethod::Iterator => unreachable!("Iterator is rendered as JavaIterator"),
        NativeCollectionMethod::ListIterator => {
            unreachable!("ListIterator is rendered as JavaListIterator")
        }
        NativeCollectionMethod::ToArray { .. } => {
            unreachable!("ToArray is rendered as an owned Vec")
        }
    };
    receiver_method_call_projection_exact(receiver, rust_name, args)
}

fn map_first_key_projection(receiver: RustExpr) -> RustExpr {
    unwrap_result_or_panic_uncaught_java_exception(map_first_key_result_projection(receiver))
}

fn map_last_key_projection(receiver: RustExpr) -> RustExpr {
    unwrap_result_or_panic_uncaught_java_exception(map_last_key_result_projection(receiver))
}

pub(crate) fn map_first_key_result_projection(receiver: RustExpr) -> RustExpr {
    map_key_result_projection(receiver, "next", "Java TreeMap.firstKey on empty map")
}

pub(crate) fn map_last_key_result_projection(receiver: RustExpr) -> RustExpr {
    map_key_result_projection(receiver, "next_back", "Java TreeMap.lastKey on empty map")
}

fn map_key_result_projection(receiver: RustExpr, iterator_method: &str, message: &str) -> RustExpr {
    let key_ref = receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(receiver, "keys", Vec::new()),
        iterator_method,
        Vec::new(),
    );
    let key_ref = receiver_method_call_projection_exact(
        key_ref,
        "ok_or_else",
        vec![RustExpr::Closure {
            is_move: false,
            params: Vec::new(),
            return_type: None,
            body: crate::rust_ir::RustClosureBody::Expr(Box::new(
                crate::exception_lowering::new_exception_expr(
                    "NoSuchElementException",
                    rust_string_literal_projection(message),
                ),
            )),
        }],
    );
    receiver_method_call_projection_exact(
        key_ref,
        "map",
        vec![RustExpr::Closure {
            is_move: false,
            return_type: None,
            params: vec![RustClosureParam {
                pattern: "value".to_string(),
                ty: None,
            }],
            body: RustClosureBody::Expr(Box::new(receiver_method_call_projection_exact(
                RustExpr::Var("value".to_string()),
                "clone",
                Vec::new(),
            ))),
        }],
    )
}

fn apply_sorted_map_navigation_key(
    receiver: RustExpr,
    method: NativeCollectionMethod,
    args: Vec<RustExpr>,
) -> RustExpr {
    let key = args.first().cloned().unwrap_or_else(unit_expr);
    let range = match method {
        NativeCollectionMethod::MapLowerKey => sorted_map_range_bounds(
            sorted_map_unbounded_bound(),
            sorted_map_excluded_bound(sorted_map_navigation_key_value(key)),
        ),
        NativeCollectionMethod::MapFloorKey => sorted_map_range_bounds(
            sorted_map_unbounded_bound(),
            sorted_map_included_bound(sorted_map_navigation_key_value(key)),
        ),
        NativeCollectionMethod::MapCeilingKey => sorted_map_range_bounds(
            sorted_map_included_bound(sorted_map_navigation_key_value(key)),
            sorted_map_unbounded_bound(),
        ),
        NativeCollectionMethod::MapHigherKey => sorted_map_range_bounds(
            sorted_map_excluded_bound(sorted_map_navigation_key_value(key)),
            sorted_map_unbounded_bound(),
        ),
        _ => unreachable!("checked sorted-map navigation method"),
    };
    let entry = receiver_method_call_projection_exact(receiver, "range::<_, _>", vec![range]);
    let entry = receiver_method_call_projection_exact(
        entry,
        if matches!(
            method,
            NativeCollectionMethod::MapLowerKey | NativeCollectionMethod::MapFloorKey
        ) {
            "next_back"
        } else {
            "next"
        },
        Vec::new(),
    );
    receiver_method_call_projection_exact(
        entry,
        "map",
        vec![RustExpr::Closure {
            is_move: false,
            params: vec![RustClosureParam {
                pattern: "(key, _)".to_string(),
                ty: None,
            }],
            return_type: None,
            body: RustClosureBody::Expr(Box::new(receiver_method_call_projection_exact(
                RustExpr::Var("key".to_string()),
                "clone",
                Vec::new(),
            ))),
        }],
    )
}

fn sorted_map_navigation_key_value(key: RustExpr) -> RustExpr {
    receiver_method_call_projection_exact(RustExpr::Grouped(Box::new(key)), "clone", Vec::new())
}

fn sorted_map_range_bounds(start: RustExpr, end: RustExpr) -> RustExpr {
    RustExpr::Tuple(vec![start, end])
}

fn sorted_map_unbounded_bound() -> RustExpr {
    RustExpr::path(["std", "ops", "Bound", "Unbounded"])
}

fn sorted_map_included_bound(value: RustExpr) -> RustExpr {
    function_call_projection(
        RustExpr::path(["std", "ops", "Bound", "Included"]),
        vec![value],
    )
}

fn sorted_map_excluded_bound(value: RustExpr) -> RustExpr {
    function_call_projection(
        RustExpr::path(["std", "ops", "Bound", "Excluded"]),
        vec![value],
    )
}

fn native_collection_mutation_needs_erased_object_arg(
    receiver_ty: Option<&JavaType>,
    method: NativeCollectionMethod,
) -> bool {
    if !matches!(
        method,
        NativeCollectionMethod::ListAdd
            | NativeCollectionMethod::PriorityQueueAdd
            | NativeCollectionMethod::ArrayBlockingQueueAdd
            | NativeCollectionMethod::ArrayBlockingQueueOffer
            | NativeCollectionMethod::ListInsert
            | NativeCollectionMethod::SetInsert
    ) {
        return false;
    }
    receiver_ty
        .and_then(crate::types::sequence_element_type)
        .is_some_and(|element_ty| matches!(element_ty, JavaType::Wildcard(_)))
}

fn native_collection_iterator_needs_erased_object_clone(receiver_ty: Option<&JavaType>) -> bool {
    receiver_ty
        .and_then(|receiver_ty| {
            crate::types::sequence_element_type(receiver_ty).or_else(|| {
                crate::call_plan::raw_sequence_receiver_erased_element_type(receiver_ty)
            })
        })
        .is_some_and(|element_ty| {
            let element_ty = crate::types::generic_read_type_ref(&element_ty);
            matches!(element_ty, JavaType::Wildcard(_))
                || matches!(
                    element_ty,
                    JavaType::Named { name, .. } | JavaType::Unknown(name)
                        if matches!(name.as_str(), "Object" | "java.lang.Object")
                )
        })
}

fn apply_list_add(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call("Java List.add(value) requires one value argument");
    }
    let value = args.pop().expect("len checked");
    RustExpr::Block {
        stmts: vec![RustStmt::Expr(receiver_method_call_projection_exact(
            receiver,
            "push",
            vec![value],
        ))],
        tail: Some(Box::new(RustExpr::Literal("true".to_string()))),
    }
}

fn apply_priority_queue_add(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call("Java PriorityQueue.add(value) requires one value argument");
    }
    let value = args.pop().expect("len checked");
    RustExpr::Block {
        stmts: vec![
            RustStmt::Expr(receiver_method_call_projection_exact(
                receiver.clone(),
                "push",
                vec![value],
            )),
            RustStmt::Expr(receiver_method_call_projection_exact(
                receiver,
                "sort",
                Vec::new(),
            )),
        ],
        tail: Some(Box::new(RustExpr::Literal("true".to_string()))),
    }
}

fn apply_array_blocking_queue_add(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call(
            "Java ArrayBlockingQueue.add(value) requires one value argument",
        );
    }
    unwrap_result_or_panic_uncaught_java_exception(array_blocking_queue_add_result_projection(
        receiver, args,
    ))
}

fn apply_array_blocking_queue_offer(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call(
            "Java ArrayBlockingQueue.offer(value) requires one value argument",
        );
    }
    unwrap_result_or_panic_uncaught_java_exception(array_blocking_queue_offer_result_projection(
        receiver, args,
    ))
}

fn apply_array_blocking_queue_timed_offer(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 3 {
        return compile_error_call(
            "Java ArrayBlockingQueue.offer(value, timeout, unit) requires three arguments",
        );
    }
    unwrap_result_or_panic_uncaught_java_exception(
        array_blocking_queue_timed_offer_result_projection(receiver, args),
    )
}

fn apply_array_blocking_queue_timed_poll(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call(
            "Java ArrayBlockingQueue.poll(timeout, unit) requires two arguments",
        );
    }
    unwrap_result_or_panic_uncaught_java_exception(
        array_blocking_queue_timed_poll_result_projection(receiver, args),
    )
}

fn apply_array_blocking_queue_put(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call(
            "Java ArrayBlockingQueue.put(value) requires one value argument",
        );
    }
    unwrap_result_or_panic_uncaught_java_exception(array_blocking_queue_put_result_projection(
        receiver, args,
    ))
}

fn apply_array_blocking_queue_take(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    if !args.is_empty() {
        return compile_error_call("Java ArrayBlockingQueue.take() requires no arguments");
    }
    unwrap_result_or_panic_uncaught_java_exception(array_blocking_queue_take_result_projection(
        receiver,
    ))
}

pub(crate) fn array_blocking_queue_add_result_projection(
    receiver: RustExpr,
    mut args: Vec<RustExpr>,
) -> RustExpr {
    if args.len() != 1 {
        return function_call_projection(
            RustExpr::Var("Err".to_string()),
            vec![crate::exception_lowering::new_exception_expr(
                "IllegalStateException",
                rust_string_literal_projection(
                    "Java ArrayBlockingQueue.add(value) requires one value argument",
                ),
            )],
        );
    }
    let value = args.pop().expect("len checked");
    if array_blocking_queue_value_is_literal_null(&value) {
        return function_call_projection(
            RustExpr::Var("Err".to_string()),
            vec![array_blocking_queue_null_element_exception_expr()],
        );
    }
    let value_name = "__java_array_blocking_queue_value";
    let value_var = RustExpr::Var(value_name.to_string());
    array_blocking_queue_evaluate_value_before_capacity(
        value_name,
        value,
        RustExpr::If {
            condition: Box::new(array_blocking_queue_has_capacity_expr(receiver.clone())),
            then_expr: Box::new(RustExpr::Block {
                stmts: vec![RustStmt::Expr(receiver_method_call_projection_exact(
                    receiver,
                    "push",
                    vec![value_var],
                ))],
                tail: Some(Box::new(function_call_projection(
                    ok_bool_java_exception_path_projection(),
                    vec![RustExpr::Literal("true".to_string())],
                ))),
            }),
            else_expr: Box::new(function_call_projection(
                RustExpr::Var("Err".to_string()),
                vec![array_blocking_queue_full_exception_expr("add")],
            )),
        },
    )
}

pub(crate) fn array_blocking_queue_offer_result_projection(
    receiver: RustExpr,
    mut args: Vec<RustExpr>,
) -> RustExpr {
    let value = args.pop().expect("len checked");
    if array_blocking_queue_value_is_literal_null(&value) {
        return function_call_projection(
            RustExpr::Var("Err".to_string()),
            vec![array_blocking_queue_null_element_exception_expr()],
        );
    }
    let value_name = "__java_array_blocking_queue_value";
    let value_var = RustExpr::Var(value_name.to_string());
    array_blocking_queue_evaluate_value_before_capacity(
        value_name,
        value,
        RustExpr::If {
            condition: Box::new(array_blocking_queue_has_capacity_expr(receiver.clone())),
            then_expr: Box::new(RustExpr::Block {
                stmts: vec![RustStmt::Expr(receiver_method_call_projection_exact(
                    receiver,
                    "push",
                    vec![value_var],
                ))],
                tail: Some(Box::new(function_call_projection(
                    ok_bool_java_exception_path_projection(),
                    vec![RustExpr::Literal("true".to_string())],
                ))),
            }),
            else_expr: Box::new(function_call_projection(
                ok_bool_java_exception_path_projection(),
                vec![RustExpr::Literal("false".to_string())],
            )),
        },
    )
}

pub(crate) fn array_blocking_queue_timed_offer_result_projection(
    receiver: RustExpr,
    mut args: Vec<RustExpr>,
) -> RustExpr {
    if args.len() != 3 {
        return compile_error_call(
            "Java ArrayBlockingQueue.offer(value, timeout, unit) requires three arguments",
        );
    }
    let unit = args.pop().expect("len checked");
    let timeout = args.pop().expect("len checked");
    let value = args.pop().expect("len checked");
    let value_name = "__java_array_blocking_queue_timed_offer_value";
    RustExpr::Block {
        stmts: vec![
            RustStmt::Let {
                mutable: false,
                name: value_name.to_string(),
                ty: None,
                value: Some(value),
            },
            RustStmt::Let {
                mutable: false,
                name: "__java_array_blocking_queue_timed_offer_timeout".to_string(),
                ty: None,
                value: Some(timeout),
            },
            RustStmt::Let {
                mutable: false,
                name: "__java_array_blocking_queue_timed_offer_unit".to_string(),
                ty: None,
                value: Some(unit),
            },
        ],
        tail: Some(Box::new(array_blocking_queue_offer_result_projection(
            receiver,
            vec![RustExpr::Var(value_name.to_string())],
        ))),
    }
}

pub(crate) fn array_blocking_queue_timed_poll_result_projection(
    receiver: RustExpr,
    mut args: Vec<RustExpr>,
) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call(
            "Java ArrayBlockingQueue.poll(timeout, unit) requires two arguments",
        );
    }
    let unit = args.pop().expect("len checked");
    let timeout = args.pop().expect("len checked");
    RustExpr::Block {
        stmts: vec![
            RustStmt::Let {
                mutable: false,
                name: "__java_array_blocking_queue_timed_poll_timeout".to_string(),
                ty: None,
                value: Some(timeout),
            },
            RustStmt::Let {
                mutable: false,
                name: "__java_array_blocking_queue_timed_poll_unit".to_string(),
                ty: None,
                value: Some(unit),
            },
        ],
        tail: Some(Box::new(function_call_projection(
            RustExpr::generic_path(
                ["Ok"],
                vec![
                    RustType::Named("_".to_string()),
                    RustType::Named("JavaException".to_string()),
                ],
                Option::<&str>::None,
            ),
            vec![queue_poll_projection(receiver)],
        ))),
    }
}

pub(crate) fn array_blocking_queue_take_result_projection(receiver: RustExpr) -> RustExpr {
    RustExpr::If {
        condition: Box::new(receiver_method_call_projection_exact(
            receiver.clone(),
            "is_empty",
            Vec::new(),
        )),
        then_expr: Box::new(function_call_projection(
            RustExpr::Var("Err".to_string()),
            vec![crate::exception_lowering::new_exception_expr(
                "InterruptedException",
                rust_string_literal_projection(
                    "Java ArrayBlockingQueue.take would block on empty queue",
                ),
            )],
        )),
        else_expr: Box::new(function_call_projection(
            RustExpr::Var("Ok".to_string()),
            vec![receiver_method_call_projection_exact(
                receiver,
                "remove",
                vec![RustExpr::Literal("0".to_string())],
            )],
        )),
    }
}

fn array_blocking_queue_remaining_capacity_projection(receiver: RustExpr) -> RustExpr {
    RustExpr::Cast {
        expr: Box::new(RustExpr::Binary {
            op: "-".to_string(),
            left: Box::new(receiver_method_call_projection_exact(
                receiver.clone(),
                "capacity",
                Vec::new(),
            )),
            right: Box::new(receiver_method_call_projection_exact(
                receiver,
                "len",
                Vec::new(),
            )),
        }),
        ty: "i32".to_string(),
    }
}

pub(crate) fn array_blocking_queue_put_result_projection(
    receiver: RustExpr,
    mut args: Vec<RustExpr>,
) -> RustExpr {
    if args.len() != 1 {
        return function_call_projection(
            RustExpr::Var("Err".to_string()),
            vec![crate::exception_lowering::new_exception_expr(
                "InterruptedException",
                rust_string_literal_projection(
                    "Java ArrayBlockingQueue.put(value) requires one value argument",
                ),
            )],
        );
    }
    let value = args.pop().expect("len checked");
    if array_blocking_queue_value_is_literal_null(&value) {
        return function_call_projection(
            RustExpr::Var("Err".to_string()),
            vec![array_blocking_queue_null_element_exception_expr()],
        );
    }
    let value_name = "__java_array_blocking_queue_value";
    let value_var = RustExpr::Var(value_name.to_string());
    array_blocking_queue_evaluate_value_before_capacity(
        value_name,
        value,
        RustExpr::If {
            condition: Box::new(array_blocking_queue_has_capacity_expr(receiver.clone())),
            then_expr: Box::new(RustExpr::Block {
                stmts: vec![RustStmt::Expr(receiver_method_call_projection_exact(
                    receiver,
                    "push",
                    vec![value_var],
                ))],
                tail: Some(Box::new(function_call_projection(
                    ok_unit_java_exception_path_projection(),
                    vec![RustExpr::Tuple(Vec::new())],
                ))),
            }),
            else_expr: Box::new(function_call_projection(
                RustExpr::Var("Err".to_string()),
                vec![array_blocking_queue_would_block_exception_expr()],
            )),
        },
    )
}

fn array_blocking_queue_evaluate_value_before_capacity(
    value_name: &str,
    value: RustExpr,
    tail: RustExpr,
) -> RustExpr {
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name: value_name.to_string(),
            ty: None,
            value: Some(value),
        }],
        tail: Some(Box::new(tail)),
    }
}

fn ok_bool_java_exception_path_projection() -> RustExpr {
    RustExpr::generic_path(
        ["Ok"],
        vec![
            RustType::Named("bool".to_string()),
            RustType::Named("JavaException".to_string()),
        ],
        Option::<&str>::None,
    )
}

fn ok_unit_java_exception_path_projection() -> RustExpr {
    RustExpr::generic_path(
        ["Ok"],
        vec![
            RustType::Tuple(Vec::new()),
            RustType::Named("JavaException".to_string()),
        ],
        Option::<&str>::None,
    )
}

fn array_blocking_queue_has_capacity_expr(receiver: RustExpr) -> RustExpr {
    RustExpr::Binary {
        op: "<".to_string(),
        left: Box::new(receiver_method_call_projection_exact(
            receiver.clone(),
            "len",
            Vec::new(),
        )),
        right: Box::new(receiver_method_call_projection_exact(
            receiver,
            "capacity",
            Vec::new(),
        )),
    }
}

fn array_blocking_queue_value_is_literal_null(value: &RustExpr) -> bool {
    match value.unshaped() {
        RustExpr::Var(name) | RustExpr::Literal(name) if name == "None" => true,
        RustExpr::Path(segments) => matches!(segments.as_slice(), [name] if name == "None"),
        RustExpr::GenericPath { base, member, .. } => {
            member.is_none() && matches!(base.as_slice(), [name] if name == "None")
        }
        _ => false,
    }
}

fn array_blocking_queue_null_element_exception_expr() -> RustExpr {
    crate::exception_lowering::new_exception_expr(
        "NullPointerException",
        rust_string_literal_projection("Java ArrayBlockingQueue does not permit null elements"),
    )
}

fn array_blocking_queue_full_exception_expr(method: &str) -> RustExpr {
    crate::exception_lowering::new_exception_expr(
        "IllegalStateException",
        rust_string_literal_projection(&format!("Java ArrayBlockingQueue.{method} on full queue")),
    )
}

fn array_blocking_queue_would_block_exception_expr() -> RustExpr {
    crate::exception_lowering::new_exception_expr(
        "InterruptedException",
        rust_string_literal_projection("Java ArrayBlockingQueue.put would block on full queue"),
    )
}

fn apply_list_insert(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call(
            "Java List.add(index, value) requires index and value arguments",
        );
    }
    let value = args.pop().expect("len checked");
    let index = args.pop().expect("len checked");
    receiver_method_call_projection_exact(
        receiver,
        "insert",
        vec![
            index_to_usize_projection(index, IndexToUsizeProjection::StreamLambdaArgument),
            value,
        ],
    )
}

pub(crate) fn list_insert_result_projection(
    receiver: RustExpr,
    index: RustExpr,
    value: RustExpr,
) -> RustExpr {
    let index_name = "__java_list_insert_index";
    let index_usize_name = "__java_list_insert_index_usize";
    let index_var = RustExpr::Var(index_name.to_string());
    let index_usize_var = RustExpr::Var(index_usize_name.to_string());
    let out_of_bounds = list_index_out_of_bounds_exception_expr();
    let insert_value = receiver_method_call_projection_exact(
        receiver.clone(),
        "insert",
        vec![index_usize_var.clone(), value],
    );
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name: index_name.to_string(),
            ty: None,
            value: Some(index),
        }],
        tail: Some(Box::new(RustExpr::If {
            condition: Box::new(RustExpr::Binary {
                op: "<".to_string(),
                left: Box::new(index_var.clone()),
                right: Box::new(RustExpr::Literal("0".to_string())),
            }),
            then_expr: Box::new(function_call_projection(
                RustExpr::Var("Err".to_string()),
                vec![out_of_bounds.clone()],
            )),
            else_expr: Box::new(RustExpr::Block {
                stmts: vec![RustStmt::Let {
                    mutable: false,
                    name: index_usize_name.to_string(),
                    ty: None,
                    value: Some(RustExpr::Cast {
                        expr: Box::new(index_var),
                        ty: "usize".to_string(),
                    }),
                }],
                tail: Some(Box::new(RustExpr::If {
                    condition: Box::new(RustExpr::Binary {
                        op: ">".to_string(),
                        left: Box::new(index_usize_var.clone()),
                        right: Box::new(receiver_method_call_projection_exact(
                            receiver,
                            "len",
                            Vec::new(),
                        )),
                    }),
                    then_expr: Box::new(function_call_projection(
                        RustExpr::Var("Err".to_string()),
                        vec![out_of_bounds],
                    )),
                    else_expr: Box::new(RustExpr::Block {
                        stmts: vec![RustStmt::Expr(insert_value)],
                        tail: Some(Box::new(function_call_projection(
                            RustExpr::Var("Ok".to_string()),
                            vec![RustExpr::Tuple(Vec::new())],
                        ))),
                    }),
                })),
            }),
        })),
    }
}

fn apply_list_index_of(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    let Some(needle) = args.into_iter().next() else {
        return compile_error_call("Java List.indexOf requires one argument");
    };
    sequence_index_of_projection(receiver, needle)
}

fn apply_list_get(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call("Java List.get requires one index argument");
    }
    let index = args.pop().expect("len checked");
    receiver_method_call_projection_exact(
        receiver,
        "get",
        vec![index_to_usize_projection(
            index,
            IndexToUsizeProjection::StreamLambdaArgument,
        )],
    )
}

pub(crate) fn list_get_result_projection(receiver: RustExpr, index: RustExpr) -> RustExpr {
    let index_name = "__java_list_get_index";
    let index_var = RustExpr::Var(index_name.to_string());
    let value = receiver_method_call_projection_exact(
        receiver,
        "get",
        vec![RustExpr::Cast {
            expr: Box::new(index_var.clone()),
            ty: "usize".to_string(),
        }],
    );
    let value = receiver_method_call_projection_exact(value, "cloned", Vec::new());
    let out_of_bounds = crate::exception_lowering::new_exception_expr(
        "IndexOutOfBoundsException",
        rust_string_literal_projection("Java list index out of bounds"),
    );
    let missing_value = receiver_method_call_projection_exact(
        value,
        "ok_or_else",
        vec![RustExpr::Closure {
            is_move: false,
            params: Vec::new(),
            return_type: None,
            body: RustClosureBody::Expr(Box::new(out_of_bounds.clone())),
        }],
    );
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name: index_name.to_string(),
            ty: None,
            value: Some(index),
        }],
        tail: Some(Box::new(RustExpr::If {
            condition: Box::new(RustExpr::Binary {
                op: "<".to_string(),
                left: Box::new(index_var),
                right: Box::new(RustExpr::Literal("0".to_string())),
            }),
            then_expr: Box::new(function_call_projection(
                RustExpr::Var("Err".to_string()),
                vec![out_of_bounds],
            )),
            else_expr: Box::new(missing_value),
        })),
    }
}

pub(crate) fn list_get_optional_erased_object_vec_result_projection(
    receiver: RustExpr,
    index: RustExpr,
) -> RustExpr {
    let index_name = "__java_list_get_index";
    let index_var = RustExpr::Var(index_name.to_string());
    let value = receiver_method_call_projection_exact(
        receiver,
        "get",
        vec![RustExpr::Cast {
            expr: Box::new(index_var.clone()),
            ty: "usize".to_string(),
        }],
    );
    let value = receiver_method_call_projection_exact(
        value,
        "map",
        vec![RustExpr::Closure {
            is_move: false,
            params: vec![RustClosureParam {
                pattern: "value".to_string(),
                ty: None,
            }],
            return_type: None,
            body: RustClosureBody::Expr(Box::new(clone_optional_erased_object_vec_ref_once(
                RustExpr::Var("value".to_string()),
            ))),
        }],
    );
    let out_of_bounds = crate::exception_lowering::new_exception_expr(
        "IndexOutOfBoundsException",
        rust_string_literal_projection("Java list index out of bounds"),
    );
    let missing_value = receiver_method_call_projection_exact(
        value,
        "ok_or_else",
        vec![RustExpr::Closure {
            is_move: false,
            params: Vec::new(),
            return_type: None,
            body: RustClosureBody::Expr(Box::new(out_of_bounds.clone())),
        }],
    );
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name: index_name.to_string(),
            ty: None,
            value: Some(index),
        }],
        tail: Some(Box::new(RustExpr::If {
            condition: Box::new(RustExpr::Binary {
                op: "<".to_string(),
                left: Box::new(index_var),
                right: Box::new(RustExpr::Literal("0".to_string())),
            }),
            then_expr: Box::new(function_call_projection(
                RustExpr::Var("Err".to_string()),
                vec![out_of_bounds],
            )),
            else_expr: Box::new(missing_value),
        })),
    }
}

fn apply_list_sub_list(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call("Java List.subList requires begin and end indexes");
    }
    let end = args.pop().expect("len checked");
    let begin = args.pop().expect("len checked");
    let begin = index_to_usize_projection(begin, IndexToUsizeProjection::StreamLambdaArgument);
    let end = index_to_usize_projection(end, IndexToUsizeProjection::StreamLambdaArgument);
    receiver_method_call_projection_exact(
        RustExpr::Index(
            Box::new(receiver),
            Box::new(RustExpr::Range {
                start: Box::new(begin),
                end: Box::new(end),
                inclusive: false,
            }),
        ),
        "to_vec",
        Vec::new(),
    )
}

pub(crate) fn list_sub_list_result_projection(
    receiver: RustExpr,
    begin: RustExpr,
    end: RustExpr,
) -> RustExpr {
    let begin_name = "__java_list_sub_list_begin";
    let end_name = "__java_list_sub_list_end";
    let begin_var = RustExpr::Var(begin_name.to_string());
    let end_var = RustExpr::Var(end_name.to_string());
    let begin_usize = RustExpr::Cast {
        expr: Box::new(begin_var.clone()),
        ty: "usize".to_string(),
    };
    let end_usize = RustExpr::Cast {
        expr: Box::new(end_var.clone()),
        ty: "usize".to_string(),
    };
    let out_of_bounds = list_index_out_of_bounds_exception_expr();
    let invalid_order = RustExpr::Binary {
        op: "<".to_string(),
        left: Box::new(end_var.clone()),
        right: Box::new(begin_var.clone()),
    };
    let invalid_bounds = RustExpr::Binary {
        op: "||".to_string(),
        left: Box::new(RustExpr::Binary {
            op: "<".to_string(),
            left: Box::new(begin_var.clone()),
            right: Box::new(RustExpr::Literal("0".to_string())),
        }),
        right: Box::new(RustExpr::Binary {
            op: ">".to_string(),
            left: Box::new(end_var.clone()),
            right: Box::new(len_i32_projection(receiver.clone())),
        }),
    };
    let slice = RustExpr::Index(
        Box::new(receiver),
        Box::new(RustExpr::Range {
            start: Box::new(begin_usize),
            end: Box::new(end_usize),
            inclusive: false,
        }),
    );
    RustExpr::Block {
        stmts: vec![
            RustStmt::Let {
                mutable: false,
                name: begin_name.to_string(),
                ty: None,
                value: Some(begin),
            },
            RustStmt::Let {
                mutable: false,
                name: end_name.to_string(),
                ty: None,
                value: Some(end),
            },
        ],
        tail: Some(Box::new(RustExpr::If {
            condition: Box::new(invalid_bounds),
            then_expr: Box::new(function_call_projection(
                RustExpr::Var("Err".to_string()),
                vec![out_of_bounds],
            )),
            else_expr: Box::new(RustExpr::If {
                condition: Box::new(invalid_order),
                then_expr: Box::new(function_call_projection(
                    RustExpr::Var("Err".to_string()),
                    vec![list_invalid_range_exception_expr()],
                )),
                else_expr: Box::new(function_call_projection(
                    RustExpr::Var("Ok".to_string()),
                    vec![receiver_method_call_projection_exact(
                        slice,
                        "to_vec",
                        Vec::new(),
                    )],
                )),
            }),
        })),
    }
}

fn apply_list_set(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call("Java List.set requires index and value arguments");
    }
    let value = args.pop().expect("len checked");
    let index = args.pop().expect("len checked");
    let index_name = "__java_list_set_index";
    let index_expr = RustExpr::Var(index_name.to_string());
    RustExpr::Block {
        stmts: vec![
            RustStmt::Let {
                mutable: false,
                name: index_name.to_string(),
                ty: None,
                value: Some(index_to_usize_projection(
                    index,
                    IndexToUsizeProjection::StreamLambdaArgument,
                )),
            },
            RustStmt::Let {
                mutable: false,
                name: "__java_list_set_value".into(),
                ty: None,
                value: Some(value),
            },
        ],
        tail: Some(Box::new(function_call_projection(
            RustExpr::raw_leaf("std::mem::replace"),
            vec![
                RustExpr::Unary {
                    op: "&mut ".to_string(),
                    expr: Box::new(RustExpr::Index(Box::new(receiver), Box::new(index_expr))),
                },
                RustExpr::Var("__java_list_set_value".into()),
            ],
        ))),
    }
}

pub(crate) fn list_set_result_projection(
    receiver: RustExpr,
    index: RustExpr,
    value: RustExpr,
) -> RustExpr {
    let index_name = "__java_list_set_index";
    let index_usize_name = "__java_list_set_index_usize";
    let receiver_name = "__java_list_set_receiver";
    let slot_name = "__java_list_set_slot";
    let index_var = RustExpr::Var(index_name.to_string());
    let index_usize_var = RustExpr::Var(index_usize_name.to_string());
    let out_of_bounds = list_index_out_of_bounds_exception_expr();
    let slot = RustExpr::Try(Box::new(ok_or_else_java_exception_projection(
        receiver_method_call_projection_exact(
            RustExpr::Var(receiver_name.to_string()),
            "get_mut",
            vec![index_usize_var],
        ),
        out_of_bounds.clone(),
    )));
    RustExpr::Block {
        stmts: vec![
            RustStmt::Let {
                mutable: false,
                name: index_name.to_string(),
                ty: None,
                value: Some(index),
            },
            RustStmt::Let {
                // Java evaluates the replacement before bounds checks and before
                // acquiring a mutable slot. It may read this same list.
                mutable: false,
                name: "__java_list_set_value".into(),
                ty: None,
                value: Some(value),
            },
        ],
        tail: Some(Box::new(RustExpr::If {
            condition: Box::new(RustExpr::Binary {
                op: "<".to_string(),
                left: Box::new(index_var.clone()),
                right: Box::new(RustExpr::Literal("0".to_string())),
            }),
            then_expr: Box::new(function_call_projection(
                RustExpr::Var("Err".to_string()),
                vec![out_of_bounds],
            )),
            else_expr: Box::new(RustExpr::Block {
                stmts: vec![
                    RustStmt::Let {
                        mutable: false,
                        name: receiver_name.to_string(),
                        ty: None,
                        // A hierarchy field accessor may return a temporary
                        // `RefMut<Vec<_>>`. Borrowing that temporary in a let
                        // initializer extends it through the replacement,
                        // while the same projection also handles an ordinary
                        // Vec place without moving it.
                        value: Some(RustExpr::Unary {
                            op: "&mut ".to_string(),
                            expr: Box::new(receiver),
                        }),
                    },
                    RustStmt::Let {
                        mutable: false,
                        name: index_usize_name.to_string(),
                        ty: None,
                        value: Some(RustExpr::Cast {
                            expr: Box::new(index_var),
                            ty: "usize".to_string(),
                        }),
                    },
                    RustStmt::Let {
                        mutable: false,
                        name: slot_name.to_string(),
                        ty: None,
                        value: Some(slot),
                    },
                ],
                tail: Some(Box::new(function_call_projection(
                    RustExpr::Var("Ok".to_string()),
                    vec![function_call_projection(
                        RustExpr::raw_leaf("std::mem::replace"),
                        vec![
                            RustExpr::Var(slot_name.to_string()),
                            RustExpr::Var("__java_list_set_value".into()),
                        ],
                    )],
                ))),
            }),
        })),
    }
}

fn list_index_out_of_bounds_exception_expr() -> RustExpr {
    crate::exception_lowering::new_exception_expr(
        "IndexOutOfBoundsException",
        rust_string_literal_projection("Java list index out of bounds"),
    )
}

fn list_invalid_range_exception_expr() -> RustExpr {
    crate::exception_lowering::new_exception_expr(
        "IllegalArgumentException",
        rust_string_literal_projection("fromIndex > toIndex"),
    )
}

fn ok_or_else_java_exception_projection(value: RustExpr, exception: RustExpr) -> RustExpr {
    receiver_method_call_projection_exact(
        value,
        "ok_or_else",
        vec![RustExpr::Closure {
            is_move: false,
            params: Vec::new(),
            return_type: None,
            body: RustClosureBody::Expr(Box::new(exception)),
        }],
    )
}

fn apply_list_remove_index(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call("Java List.remove(int) requires one index argument");
    }
    let index = args.pop().expect("len checked");
    receiver_method_call_projection_exact(
        receiver,
        "remove",
        vec![index_to_usize_projection(
            index,
            IndexToUsizeProjection::StreamLambdaArgument,
        )],
    )
}

pub(crate) fn list_remove_index_result_projection(receiver: RustExpr, index: RustExpr) -> RustExpr {
    let index_name = "__java_list_remove_index";
    let index_usize_name = "__java_list_remove_index_usize";
    let old_name = "__java_list_remove_old";
    let index_var = RustExpr::Var(index_name.to_string());
    let index_usize_var = RustExpr::Var(index_usize_name.to_string());
    let out_of_bounds = list_index_out_of_bounds_exception_expr();
    let old_value = receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(
            receiver.clone(),
            "get",
            vec![index_usize_var.clone()],
        ),
        "cloned",
        Vec::new(),
    );
    let old_value = RustExpr::Try(Box::new(ok_or_else_java_exception_projection(
        old_value,
        out_of_bounds.clone(),
    )));
    let remove_value =
        receiver_method_call_projection_exact(receiver, "remove", vec![index_usize_var]);
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name: index_name.to_string(),
            ty: None,
            value: Some(index),
        }],
        tail: Some(Box::new(RustExpr::If {
            condition: Box::new(RustExpr::Binary {
                op: "<".to_string(),
                left: Box::new(index_var.clone()),
                right: Box::new(RustExpr::Literal("0".to_string())),
            }),
            then_expr: Box::new(function_call_projection(
                RustExpr::Var("Err".to_string()),
                vec![out_of_bounds],
            )),
            else_expr: Box::new(RustExpr::Block {
                stmts: vec![
                    RustStmt::Let {
                        mutable: false,
                        name: index_usize_name.to_string(),
                        ty: None,
                        value: Some(RustExpr::Cast {
                            expr: Box::new(index_var),
                            ty: "usize".to_string(),
                        }),
                    },
                    RustStmt::Let {
                        mutable: false,
                        name: old_name.to_string(),
                        ty: None,
                        value: Some(old_value),
                    },
                    RustStmt::Expr(remove_value),
                ],
                tail: Some(Box::new(function_call_projection(
                    RustExpr::Var("Ok".to_string()),
                    vec![RustExpr::Var(old_name.to_string())],
                ))),
            }),
        })),
    }
}

fn queue_remove_projection(receiver: RustExpr) -> RustExpr {
    unwrap_result_or_panic_uncaught_java_exception(queue_remove_result_projection(receiver))
}

fn queue_last_remove_projection(receiver: RustExpr) -> RustExpr {
    unwrap_result_or_panic_uncaught_java_exception(queue_last_remove_result_projection(receiver))
}

fn queue_element_projection(receiver: RustExpr) -> RustExpr {
    unwrap_result_or_panic_uncaught_java_exception(queue_element_result_projection(receiver))
}

fn queue_last_element_projection(receiver: RustExpr) -> RustExpr {
    unwrap_result_or_panic_uncaught_java_exception(queue_last_element_result_projection(receiver))
}

fn queue_peek_projection(receiver: RustExpr) -> RustExpr {
    receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(
            receiver,
            "get",
            vec![RustExpr::Literal("0".to_string())],
        ),
        "cloned",
        Vec::new(),
    )
}

fn queue_poll_projection(receiver: RustExpr) -> RustExpr {
    RustExpr::If {
        condition: Box::new(receiver_method_call_projection_exact(
            receiver.clone(),
            "is_empty",
            Vec::new(),
        )),
        then_expr: Box::new(RustExpr::Var("None".to_string())),
        else_expr: Box::new(function_call_projection(
            RustExpr::Var("Some".to_string()),
            vec![receiver_method_call_projection_exact(
                receiver,
                "remove",
                vec![RustExpr::Literal("0".to_string())],
            )],
        )),
    }
}

pub(crate) fn queue_element_result_projection(receiver: RustExpr) -> RustExpr {
    let value = receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(
            receiver,
            "get",
            vec![RustExpr::Literal("0".to_string())],
        ),
        "cloned",
        Vec::new(),
    );
    ok_or_else_java_exception_projection(value, queue_no_such_element_exception_expr("element"))
}

pub(crate) fn queue_last_element_result_projection(receiver: RustExpr) -> RustExpr {
    let value = receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(receiver, "last", Vec::new()),
        "cloned",
        Vec::new(),
    );
    ok_or_else_java_exception_projection(value, queue_no_such_element_exception_expr("getLast"))
}

pub(crate) fn queue_remove_result_projection(receiver: RustExpr) -> RustExpr {
    let no_such_element = queue_no_such_element_exception_expr("remove");
    RustExpr::If {
        condition: Box::new(receiver_method_call_projection_exact(
            receiver.clone(),
            "is_empty",
            Vec::new(),
        )),
        then_expr: Box::new(function_call_projection(
            RustExpr::Var("Err".to_string()),
            vec![no_such_element],
        )),
        else_expr: Box::new(function_call_projection(
            RustExpr::Var("Ok".to_string()),
            vec![receiver_method_call_projection_exact(
                receiver,
                "remove",
                vec![RustExpr::Literal("0".to_string())],
            )],
        )),
    }
}

pub(crate) fn queue_last_remove_result_projection(receiver: RustExpr) -> RustExpr {
    ok_or_else_java_exception_projection(
        receiver_method_call_projection_exact(receiver, "pop", Vec::new()),
        queue_no_such_element_exception_expr("removeLast"),
    )
}

fn queue_no_such_element_exception_expr(method: &str) -> RustExpr {
    crate::exception_lowering::new_exception_expr(
        "NoSuchElementException",
        rust_string_literal_projection(&format!("Java Queue.{method} on empty queue")),
    )
}

fn apply_list_remove_object(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call("Java List.remove(Object) requires one argument");
    }
    let needle = args.pop().expect("len checked");
    let needle_name = "__java_list_remove_needle";
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name: needle_name.to_string(),
            ty: None,
            value: Some(needle),
        }],
        tail: Some(Box::new(RustExpr::Match {
            expr: Box::new(receiver_method_call_projection_exact(
                receiver_method_call_projection_exact(receiver.clone(), "iter", Vec::new()),
                "position",
                vec![RustExpr::Closure {
                    is_move: false,
                    return_type: None,
                    params: vec![RustClosureParam {
                        pattern: "item".to_string(),
                        ty: None,
                    }],
                    body: RustClosureBody::Expr(Box::new(RustExpr::Binary {
                        op: "==".to_string(),
                        left: Box::new(RustExpr::Var("item".to_string())),
                        right: Box::new(RustExpr::Var(needle_name.to_string())),
                    })),
                }],
            )),
            arms: vec![
                crate::rust_ir::RustMatchArm {
                    pattern: "Some(__java_list_remove_index)".to_string(),
                    body: RustExpr::Block {
                        stmts: vec![RustStmt::Expr(receiver_method_call_projection_exact(
                            receiver,
                            "remove",
                            vec![RustExpr::Var("__java_list_remove_index".to_string())],
                        ))],
                        tail: Some(Box::new(RustExpr::Literal("true".to_string()))),
                    },
                },
                crate::rust_ir::RustMatchArm {
                    pattern: "None".to_string(),
                    body: RustExpr::Literal("false".to_string()),
                },
            ],
        })),
    }
}

fn apply_map_contains_value(receiver: RustExpr, args: Vec<RustExpr>) -> RustExpr {
    let Some(needle) = args.into_iter().next() else {
        return compile_error_call("Java Map.containsValue requires one argument");
    };
    receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(receiver, "values", Vec::new()),
        "any",
        vec![RustExpr::Closure {
            is_move: false,
            return_type: None,
            params: vec![RustClosureParam {
                pattern: "value".to_string(),
                ty: None,
            }],
            body: RustClosureBody::Expr(Box::new(RustExpr::Binary {
                op: "==".to_string(),
                left: Box::new(RustExpr::Var("value".to_string())),
                right: Box::new(needle),
            })),
        }],
    )
}

fn apply_map_get_or_default(_receiver: RustExpr, _args: Vec<RustExpr>) -> RustExpr {
    // This low-level renderer has neither Java evaluation-order staging nor
    // a selected value/header-copy receipt. Full-context lowering owns both.
    compile_error_call("Map.getOrDefault requires its selected full-context receiver and value-copy contract")
}

fn apply_map_put_if_absent(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 2 {
        return compile_error_call("Java Map.putIfAbsent requires two arguments");
    }
    let value = args.pop().expect("len checked");
    let key = args.pop().expect("len checked");
    let key_name = "__java_put_if_absent_key";
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name: key_name.to_string(),
            ty: None,
            value: Some(key),
        }],
        tail: Some(Box::new(RustExpr::If {
            condition: Box::new(receiver_method_call_projection_exact(
                receiver.clone(),
                "contains_key",
                vec![RustExpr::Unary {
                    op: "&".to_string(),
                    expr: Box::new(RustExpr::Var(key_name.to_string())),
                }],
            )),
            then_expr: Box::new(receiver_method_call_projection_exact(
                receiver_method_call_projection_exact(
                    receiver.clone(),
                    "get",
                    vec![RustExpr::Unary {
                        op: "&".to_string(),
                        expr: Box::new(RustExpr::Var(key_name.to_string())),
                    }],
                ),
                "cloned",
                Vec::new(),
            )),
            else_expr: Box::new(RustExpr::Block {
                stmts: vec![RustStmt::Expr(receiver_method_call_projection_exact(
                    receiver,
                    "insert",
                    vec![RustExpr::Var(key_name.to_string()), value],
                ))],
                tail: Some(Box::new(RustExpr::Var("None".to_string()))),
            }),
        })),
    }
}

pub(crate) fn apply_native_collection_extend(receiver: RustExpr, arg: RustExpr) -> RustExpr {
    receiver_method_call_projection_exact(receiver, "extend", vec![arg])
}

fn apply_native_collection_add_all(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call("Java Collection.addAll(source) requires one source argument");
    }
    let source = args.remove(0);
    let before = "__java_add_all_before";
    RustExpr::Block {
        stmts: vec![
            RustStmt::Let {
                mutable: false,
                name: before.to_string(),
                ty: None,
                value: Some(receiver_method_call_projection_exact(
                    receiver.clone(),
                    "len",
                    Vec::new(),
                )),
            },
            RustStmt::Expr(apply_native_collection_extend(receiver.clone(), source)),
        ],
        tail: Some(Box::new(RustExpr::Binary {
            op: "!=".to_string(),
            left: Box::new(receiver_method_call_projection_exact(
                receiver,
                "len",
                Vec::new(),
            )),
            right: Box::new(RustExpr::Var(before.to_string())),
        })),
    }
}

fn apply_native_collection_remove_all(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call(
            "Java Collection.removeAll(source) requires one source argument",
        );
    }
    let source = args.remove(0);
    let values = "__java_remove_all_values";
    let before = "__java_remove_all_before";
    if collection_bulk_source_aliases_receiver(&source, &receiver) {
        return RustExpr::Block {
            stmts: vec![
                RustStmt::Let {
                    mutable: false,
                    name: before.to_string(),
                    ty: None,
                    value: Some(receiver_method_call_projection_exact(
                        receiver.clone(),
                        "len",
                        Vec::new(),
                    )),
                },
                RustStmt::Expr(receiver_method_call_projection_exact(
                    receiver.clone(),
                    "clear",
                    Vec::new(),
                )),
            ],
            tail: Some(Box::new(RustExpr::Binary {
                op: "!=".to_string(),
                left: Box::new(RustExpr::Var(before.to_string())),
                right: Box::new(RustExpr::Literal("0".to_string())),
            })),
        };
    }
    RustExpr::Block {
        stmts: vec![
            RustStmt::Let {
                mutable: false,
                name: values.to_string(),
                ty: None,
                value: Some(source),
            },
            RustStmt::Let {
                mutable: false,
                name: before.to_string(),
                ty: None,
                value: Some(receiver_method_call_projection_exact(
                    receiver.clone(),
                    "len",
                    Vec::new(),
                )),
            },
            RustStmt::Expr(receiver_method_call_projection_exact(
                receiver.clone(),
                "retain",
                vec![RustExpr::Closure {
                    is_move: false,
                    params: vec![RustClosureParam {
                        pattern: "value".to_string(),
                        ty: None,
                    }],
                    return_type: None,
                    body: RustClosureBody::Expr(Box::new(RustExpr::Unary {
                        op: "!".to_string(),
                        expr: Box::new(receiver_method_call_projection_exact(
                            RustExpr::Var(values.to_string()),
                            "contains",
                            vec![RustExpr::Var("value".to_string())],
                        )),
                    })),
                }],
            )),
        ],
        tail: Some(Box::new(RustExpr::Binary {
            op: "!=".to_string(),
            left: Box::new(receiver_method_call_projection_exact(
                receiver,
                "len",
                Vec::new(),
            )),
            right: Box::new(RustExpr::Var(before.to_string())),
        })),
    }
}

fn apply_native_collection_contains_all(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call(
            "Java Collection.containsAll(source) requires one source argument",
        );
    }
    let source = args.remove(0);
    if collection_bulk_source_aliases_receiver(&source, &receiver) {
        return RustExpr::Literal("true".to_string());
    }
    receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(source, "iter", Vec::new()),
        "all",
        vec![RustExpr::Closure {
            is_move: false,
            params: vec![RustClosureParam {
                pattern: "value".to_string(),
                ty: None,
            }],
            return_type: None,
            body: RustClosureBody::Expr(Box::new(receiver_method_call_projection_exact(
                receiver,
                "contains",
                vec![RustExpr::Var("value".to_string())],
            ))),
        }],
    )
}

fn apply_native_collection_retain_all(receiver: RustExpr, mut args: Vec<RustExpr>) -> RustExpr {
    if args.len() != 1 {
        return compile_error_call(
            "Java Collection.retainAll(source) requires one source argument",
        );
    }
    let source = args.remove(0);
    if collection_bulk_source_aliases_receiver(&source, &receiver) {
        return RustExpr::Literal("false".to_string());
    }
    let values = "__java_retain_all_values";
    let before = "__java_retain_all_before";
    RustExpr::Block {
        stmts: vec![
            RustStmt::Let {
                mutable: false,
                name: values.to_string(),
                ty: None,
                value: Some(source),
            },
            RustStmt::Let {
                mutable: false,
                name: before.to_string(),
                ty: None,
                value: Some(receiver_method_call_projection_exact(
                    receiver.clone(),
                    "len",
                    Vec::new(),
                )),
            },
            RustStmt::Expr(receiver_method_call_projection_exact(
                receiver.clone(),
                "retain",
                vec![RustExpr::Closure {
                    is_move: false,
                    params: vec![RustClosureParam {
                        pattern: "value".to_string(),
                        ty: None,
                    }],
                    return_type: None,
                    body: RustClosureBody::Expr(Box::new(receiver_method_call_projection_exact(
                        RustExpr::Var(values.to_string()),
                        "contains",
                        vec![RustExpr::Var("value".to_string())],
                    ))),
                }],
            )),
        ],
        tail: Some(Box::new(RustExpr::Binary {
            op: "!=".to_string(),
            left: Box::new(receiver_method_call_projection_exact(
                receiver,
                "len",
                Vec::new(),
            )),
            right: Box::new(RustExpr::Var(before.to_string())),
        })),
    }
}

fn collection_bulk_source_aliases_receiver(source: &RustExpr, receiver: &RustExpr) -> bool {
    // Identical rendered calls are not identical Java objects: each call must
    // execute, and can return a different collection or throw independently.
    if source == receiver && collection_bulk_receiver_is_stable_place(receiver) {
        return true;
    }
    match source {
        RustExpr::Shaped { expr, .. } | RustExpr::WithRuntime { expr, .. } | RustExpr::PostfixComment { expr, .. } => {
            collection_bulk_source_aliases_receiver(expr, receiver)
        }
        RustExpr::MethodCall {
            receiver: clone_receiver,
            method,
            args,
        } if method == "clone" && args.is_empty() => {
            clone_receiver.as_ref() == receiver
                && collection_bulk_receiver_is_stable_place(receiver)
        }
        _ => false,
    }
}

fn collection_bulk_receiver_is_stable_place(expr: &RustExpr) -> bool {
    match expr {
        RustExpr::Var(_) => true,
        RustExpr::Field(receiver, _) => collection_bulk_receiver_is_stable_place(receiver),
        RustExpr::Shaped { expr, .. } | RustExpr::WithRuntime { expr, .. }
        | RustExpr::PostfixComment { expr, .. }
        | RustExpr::Grouped(expr) => collection_bulk_receiver_is_stable_place(expr),
        _ => false,
    }
}

pub(crate) fn apply_class_literal_token(ty: &JavaType, facts: &FactSet) -> RustExpr {
    let plan = crate::stdlib::class_literal_token_plan(ty, facts);
    apply_planned_class_literal_token(plan.java_name(), plan.rust_type().clone())
}

pub(crate) fn apply_class_literal_token_with_rust_type(
    ty: &JavaType,
    rust_type: RustType,
) -> RustExpr {
    apply_planned_class_literal_token(&crate::stdlib::class_literal_java_name(ty), rust_type)
}

pub(crate) fn apply_planned_class_literal_token(java_name: &str, rust_type: RustType) -> RustExpr {
    function_call_projection(
        java_class_literal_path_projection(rust_type),
        vec![rust_string_literal_projection(java_name)],
    )
}

pub fn apply_new_target_with_facts(
    target: &NewTargetPlan,
    args: Vec<RustExpr>,
    facts: &FactSet,
) -> RustExpr {
    apply_new_target_with_optional_representations(target, args, facts, None)
}

pub fn apply_new_target_with_facts_and_representations(
    target: &NewTargetPlan,
    args: Vec<RustExpr>,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> RustExpr {
    apply_new_target_with_optional_representations(target, args, facts, Some(representations))
}

fn apply_new_target_with_optional_representations(
    target: &NewTargetPlan,
    args: Vec<RustExpr>,
    facts: &FactSet,
    representations: Option<&RepresentationPlan>,
) -> RustExpr {
    if matches!(target.construction_kind(),crate::call_plan::NewConstructionKind::Anonymous(_)){
        return crate::unsupported::compile_error_expr("unsupported Java expression: anonymous construction requires a ready lifted provider, not a body-free constructor");
    }
    if let Some(external_crate) = target.external_crate() {
        return function_call_projection(
            external_crate_associated_path_projection(
                external_crate.crate_name(),
                external_crate.type_name(),
                external_crate.rust_name(),
            ),
            args,
        );
    }
    if let Some(native_collection) = target.native_collection() {
        return apply_native_collection_new_target(
            target,
            native_collection,
            args,
            facts,
            representations,
        );
    }
    if let Some(native_string) = target.native_string() {
        return apply_native_string_new_target(native_string, args, facts);
    }
    if target.rust_name() == "new"
        && args.len() == 1
        && boxed_primitive_constructor_owner(&target.owner_shape().java_ty)
    {
        return args
            .into_iter()
            .next()
            .expect("checked boxed primitive constructor arity");
    }
    if matches!(
        &target.owner_shape().java_ty,
        JavaType::Named { name, .. } | JavaType::Unknown(name)
            if name == "Object" || name == "java.lang.Object"
    ) && !crate::effective_facts::EffectiveFacts::new(facts)
        .parsed_source_controls_native_carrier(&target.owner_shape().java_ty)
    {
        if !matches!(target.construction_kind(),crate::call_plan::NewConstructionKind::Plain){
            return crate::unsupported::compile_error_expr("unsupported Java expression: Object construction has no body-free construction proof");
        }
        return java_plain_object_constructor_projection();
    }
    if shape_is_erased_object_boundary(target.owner_shape()) {
        return erased_object_constructor_projection(args);
    }
    if target.rust_name() == "new"
        && args.is_empty()
        && let Some(sequence_like) =
            sequence_like_empty_native_collection_projection(target, facts, representations)
    {
        return sequence_like;
    }
    let constructed = function_call_projection(
        constructor_owner_associated_path_projection(
            target.owner_shape(),
            target.rust_name(),
            facts,
            representations,
        ),
        args,
    );
    wrap_source_hierarchy_carrier_constructor_value(constructed, target, representations)
}

fn wrap_source_hierarchy_carrier_constructor_value(
    constructed: RustExpr,
    target: &NewTargetPlan,
    representations: Option<&RepresentationPlan>,
) -> RustExpr {
    let Some(representations) = representations else {
        return constructed;
    };
    let owner_name = match &target.owner_shape().java_ty {
        crate::java_ir::JavaType::Named { name, .. } | crate::java_ir::JavaType::Unknown(name) => {
            name.as_str()
        }
        _ => {
            return constructed;
        }
    };
    wrap_source_hierarchy_carrier_value(constructed, owner_name, representations)
}

pub(crate) fn wrap_source_hierarchy_carrier_value(
    constructed: RustExpr,
    owner_name: &str,
    representations: &RepresentationPlan,
) -> RustExpr {
    wrap_source_hierarchy_constructor_payload(constructed, owner_name, representations, false)
}

/// A source constructor with an owning publication contract has already
/// allocated this header. Only select the exact class's carrier variant.
pub(crate) fn wrap_source_hierarchy_carrier_constructor_handle(
    handle: RustExpr,
    owner_name: &str,
    representations: &RepresentationPlan,
) -> RustExpr {
    wrap_source_hierarchy_constructor_payload(handle, owner_name, representations, true)
}

fn wrap_source_hierarchy_constructor_payload(
    constructed: RustExpr,
    owner_name: &str,
    representations: &RepresentationPlan,
    already_owns_header: bool,
) -> RustExpr {
    if owner_name.is_empty() {
        return constructed;
    }
    let Some((carrier_name, owner_variant)) =
        representations.source_hierarchy_carrier_constructor_parts(owner_name)
    else {
        return constructed;
    };
    // The carrier declaration treats each variant payload as a storage slot:
    // if the represented source type is shared, the variant stores its
    // planned handle (`Rc<T>`, `Rc<RefCell<T>>`, ...), not a bare `T`.
    // Construct the payload from that same placement decision.  Keeping this
    // at the carrier boundary makes declaration and construction agree for
    // every source hierarchy instead of teaching individual constructor call
    // sites about the enum's representation.
    let placement = representations.storage_placement_for(owner_name);
    let result_propagated = expr_is_result_propagated(&constructed);
    let payload = if !already_owns_header && placement.shared() && placement.is_implemented() {
        crate::slot_render::storage_placement_construction_expr(placement, constructed)
    } else {
        constructed
    };
    let wrapped = function_call_projection(
        RustExpr::path([carrier_name, owner_variant.as_str()]),
        vec![payload],
    );
    // The enum constructor changes only the representation of the already
    // produced payload. If the source constructor was unwrapped with `?`, keep
    // that fact visible through the carrier boundary so return lowering does
    // not append a second `?` to the infallible enum variant expression.
    if result_propagated {
        RustExpr::shaped(RustExprShape::ResultPropagated, wrapped)
    } else {
        wrapped
    }
}

/// Wraps an already-materialized source storage handle in its hierarchy
/// carrier.  Unlike `wrap_source_hierarchy_carrier_value`, this must not apply
/// the source type's storage placement again: callers use it for Java `this`
/// and other values that are already `Rc<_>`/`Rc<RefCell<_>>` handles.
pub(crate) fn wrap_source_hierarchy_carrier_handle_value(
    handle: RustExpr,
    owner_name: &str,
    representations: &RepresentationPlan,
) -> RustExpr {
    let Some((carrier_name, owner_variant)) = representations
        .source_hierarchy_carrier_constructor_parts(owner_name)
        .or_else(|| representations.source_hierarchy_carrier_parts_for_variant(owner_name))
    else {
        return handle;
    };
    function_call_projection(
        RustExpr::path([carrier_name, owner_variant.as_str()]),
        vec![handle],
    )
}

pub(crate) fn wrap_source_hierarchy_carrier_handle_value_for_target(
    handle: RustExpr,
    owner_name: &str,
    target_name: &str,
    representations: &RepresentationPlan,
) -> Option<RustExpr> {
    let (carrier, variant) =
        representations.source_hierarchy_carrier_parts_for_target(target_name, owner_name)?;
    Some(function_call_projection(
        RustExpr::path([carrier, variant.as_str()]),
        vec![handle],
    ))
}

pub(crate) fn wrap_source_hierarchy_carrier_variant_value(
    value: RustExpr,
    owner_name: &str,
    representations: &RepresentationPlan,
) -> RustExpr {
    let placement = representations.storage_placement_for(owner_name);
    let payload = if placement.shared() && placement.is_implemented() {
        crate::slot_render::storage_placement_construction_expr(placement, value)
    } else {
        value
    };
    wrap_source_hierarchy_carrier_handle_value(payload, owner_name, representations)
}

pub(crate) fn constructor_owner_associated_path_projection(
    owner_shape: &crate::slot_shape::RustSlotShape,
    member: &str,
    facts: &FactSet,
    representations: Option<&RepresentationPlan>,
) -> RustExpr {
    if let JavaType::Named { name, .. } | JavaType::Unknown(name) = &owner_shape.java_ty {
        // Construction and value slots must name the same native carrier.
        // Keep this exact-qualified: a source builder lookalike is not a JDK
        // builder and retains its ordinary declaration name.
        let owner = crate::java_append_plan::qualified_native_builder_name(name)
            .or_else(|| (!crate::effective_facts::EffectiveFacts::new(facts).parsed_source_controls_native_carrier(&owner_shape.java_ty) && name=="java.io.PrintStream").then_some("crate::PrintStream"))
            .or_else(|| {
                (!crate::effective_facts::EffectiveFacts::new(facts)
                    .parsed_source_controls_native_carrier(&owner_shape.java_ty))
                    .then(|| crate::slot_render::qualified_native_reader_carrier_name(name))
                    .flatten()
            })
            .map(str::to_owned)
            .unwrap_or_else(|| crate::java_naming::rust_name_for_java_named_type(name));
        if let JavaType::Named { args, .. } = &owner_shape.java_ty
            && !args.is_empty()
            && facts
                .type_capability_overrides_for(&owner_shape.java_ty)
                .any(|fact| fact.provenance == crate::facts::FactProvenance::ParsedSource)
        {
            // The constructor belongs to the source declaration, not its
            // Rc/enum storage carrier. Its generic arguments nevertheless use
            // the same representation projection as every other type use.
            let effective_facts = crate::effective_facts::EffectiveFacts::new(facts);
            let rust_args = args
                .iter()
                .map(|arg| {
                    representations.map_or_else(
                        || {
                            crate::slot_render::rust_type_for_java_generic_arg_with_effective_facts(
                                arg,
                                &effective_facts,
                            )
                        },
                        |representations| {
                            crate::slot_render::rust_type_for_java_generic_arg_with_representations(
                                arg,
                                &effective_facts,
                                representations,
                            )
                        },
                    )
                })
                .collect();
            return rust_type_associated_path_projection(
                crate::slot_render::rust_generic_type(owner, rust_args),
                member,
            );
        }
        return owner_associated_path_projection(&owner, member);
    }
    rust_type_associated_path_projection(rust_type_for_slot_with_facts(owner_shape, facts), member)
}

fn boxed_primitive_constructor_owner(java_ty: &JavaType) -> bool {
    match java_ty {
        JavaType::Nullable(inner) => boxed_primitive_constructor_owner(inner),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            crate::stdlib::boxed_primitive_type(name.rsplit('.').next().unwrap_or(name)).is_some()
        }
        JavaType::Primitive(_)
        | JavaType::String
        | JavaType::Void
        | JavaType::Array(_)
        | JavaType::Intersection(_)
        | JavaType::Wildcard(_) => false,
    }
}

fn apply_native_string_new_target(
    target: NativeStringNewTarget,
    args: Vec<RustExpr>,
    facts: &FactSet,
) -> RustExpr {
    if let Some(function) = target.array_runtime_function() {
        let values = args
            .into_iter()
            .enumerate()
            .map(|(index, value)| {
                if index == 0 || target.charset_argument_index() == Some(index) {
                    force_shared_borrow_projection(value)
                } else {
                    value
                }
            })
            .collect::<Vec<_>>();
        let payload = unwrap_result_or_panic_uncaught_java_exception(function_call_projection(
            RustExpr::path([function]),
            values,
        ));
        return if facts.java_string_identity_representation {
            function_call_projection(
                RustExpr::path(["JavaString", "from_payload"]),
                vec![payload],
            )
        } else {
            receiver_method_call_projection_exact(
                receiver_method_call_projection_exact(payload, "scalar_string", vec![]),
                "expect",
                vec![RustExpr::Literal(
                    "\"Java UTF-16 requires the lossless String ABI\"".into(),
                )],
            )
        };
    }
    string_from_string_constructor_expr(args)
}

fn string_from_string_constructor_expr(args: Vec<RustExpr>) -> RustExpr {
    let value = args
        .into_iter()
        .next()
        .expect("checked Java String constructor arity");
    receiver_method_call_projection_exact(value, "clone", Vec::new())
}

fn apply_native_collection_new_target(
    target: &NewTargetPlan,
    native_collection: NativeCollectionNewTarget,
    mut args: Vec<RustExpr>,
    facts: &FactSet,
    representations: Option<&RepresentationPlan>,
) -> RustExpr {
    if (target.owner_shape().view == crate::slot_shape::ViewShape::JavaSemanticHash
        || representations.is_some_and(|representations| {
            representations.uses_comparator_backed_native_map_carrier()
        }))
        && native_collection_new_target_kind(native_collection).is_map_like()
    {
        let kind = native_collection_new_target_kind(native_collection);
        return match native_collection {
            NativeCollectionNewTarget::Empty { .. } => function_call_projection(
                RustExpr::path(
                    if matches!(kind, crate::stdlib::JavaCollectionKind::SortedMap) {
                        vec!["JavaSemanticHashMap", "new_naturally_ordered"]
                    } else {
                        vec!["JavaSemanticHashMap", "new"]
                    },
                ),
                Vec::new(),
            ),
            NativeCollectionNewTarget::WithCapacity { .. } => {
                let capacity = args
                    .pop()
                    .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
                function_call_projection(
                    RustExpr::path(["JavaSemanticHashMap", "with_capacity"]),
                    vec![index_to_usize_projection(
                        capacity,
                        IndexToUsizeProjection::StreamLambdaArgument,
                    )],
                )
            }
            NativeCollectionNewTarget::FromSource { .. } => args
                .pop()
                .map(|source| {
                    receiver_method_call_projection_exact(
                        receiver_method_call_projection_exact(source, "into_iter", Vec::new()),
                        "collect",
                        Vec::new(),
                    )
                })
                .unwrap_or_else(|| {
                    function_call_projection(
                        RustExpr::path(["JavaSemanticHashMap", "new"]),
                        Vec::new(),
                    )
                }),
            NativeCollectionNewTarget::CaseInsensitiveStringMap { .. } => function_call_projection(
                RustExpr::path(["JavaSemanticHashMap", "new_case_insensitive_strings"]),
                Vec::new(),
            ),
            NativeCollectionNewTarget::FromSingleArg { .. }
                if matches!(kind, crate::stdlib::JavaCollectionKind::SortedMap) =>
            {
                compile_error_call("unsupported comparator-backed Java map constructor")
            }
            NativeCollectionNewTarget::FromSingleArg { .. } => args.pop().unwrap_or_else(|| {
                function_call_projection(RustExpr::path(["JavaSemanticHashMap", "new"]), Vec::new())
            }),
            _ => compile_error_call("unsupported comparator-backed Java map constructor"),
        };
    }
    let is_priority_queue =
        crate::stdlib::java_type_is_priority_queue(&target.owner_shape().java_ty);
    let is_array_blocking_queue =
        crate::stdlib::java_type_is_array_blocking_queue(&target.owner_shape().java_ty);
    if matches!(
        native_collection_new_target_kind(native_collection),
        crate::stdlib::JavaCollectionKind::Set
            | crate::stdlib::JavaCollectionKind::SortedSet
            | crate::stdlib::JavaCollectionKind::InsertionOrderedSet
    ) && (target.owner_shape().view == crate::slot_shape::ViewShape::JavaSemanticHash
        || representations
            .map(|representations| {
                crate::slot_render::java_set_uses_hash_free_carrier_with_representations(
                    &target.owner_shape().java_ty,
                    facts,
                    representations,
                )
            })
            .unwrap_or_else(|| {
                crate::slot_render::java_set_uses_hash_free_carrier(
                    &target.owner_shape().java_ty,
                    facts,
                )
            }))
    {
        let semantic_set = target.owner_shape().view
            == crate::slot_shape::ViewShape::JavaSemanticHash
            || representations.is_some_and(|representations| {
                crate::slot_render::java_set_uses_semantic_equality_carrier_with_representations(
                    &target.owner_shape().java_ty,
                    representations,
                )
            });
        if !semantic_set {
            return match native_collection {
                NativeCollectionNewTarget::Empty { .. } => {
                    native_collection_empty_new_projection(crate::stdlib::JavaCollectionKind::List)
                }
                NativeCollectionNewTarget::WithCapacity { .. } => {
                    let capacity = args
                        .pop()
                        .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
                    native_collection_with_capacity_projection(
                        crate::stdlib::JavaCollectionKind::List,
                        capacity,
                    )
                }
                NativeCollectionNewTarget::FromSource { .. }
                | NativeCollectionNewTarget::FromSingleArg { .. } => {
                    args.pop().unwrap_or_else(|| {
                        native_collection_default_constructor_projection(
                            crate::stdlib::JavaCollectionKind::List,
                        )
                    })
                }
                NativeCollectionNewTarget::CaseInsensitiveStringMap { .. }
                | NativeCollectionNewTarget::PriorityQueueComparatorUnsupported { .. } => {
                    priority_queue_comparator_constructor_unsupported_projection()
                }
                NativeCollectionNewTarget::PriorityQueueComparatorCallback { .. } => args
                    .pop()
                    .map(|comparator| {
                        priority_queue_with_callback_comparator_projection(
                            comparator,
                            priority_queue_element_rust_type(target, facts),
                        )
                    })
                    .unwrap_or_else(priority_queue_empty_new_projection),
                NativeCollectionNewTarget::PriorityQueueComparatorFacade { .. } => args
                    .pop()
                    .map(|comparator| {
                        priority_queue_with_comparator_facade_projection(
                            comparator,
                            priority_queue_element_rust_type(target, facts),
                        )
                    })
                    .unwrap_or_else(priority_queue_empty_new_projection),
                NativeCollectionNewTarget::PriorityQueueComparator { .. } => args
                    .pop()
                    .map(|comparator| {
                        priority_queue_with_comparator_projection(
                            comparator,
                            priority_queue_element_rust_type(target, facts),
                        )
                    })
                    .unwrap_or_else(priority_queue_empty_new_projection),
            };
        }
        let semantic_set_name = if matches!(
            native_collection_new_target_kind(native_collection),
            crate::stdlib::JavaCollectionKind::SortedSet
        ) {
            "JavaSemanticTreeSet"
        } else {
            "JavaSemanticHashSet"
        };
        return match native_collection {
            NativeCollectionNewTarget::Empty { .. } => {
                function_call_projection(RustExpr::path([semantic_set_name, "new"]), Vec::new())
            }
            NativeCollectionNewTarget::WithCapacity { .. } => {
                let capacity = args
                    .pop()
                    .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
                function_call_projection(
                    RustExpr::path([semantic_set_name, "with_capacity"]),
                    vec![index_to_usize_projection(
                        capacity,
                        IndexToUsizeProjection::StreamLambdaArgument,
                    )],
                )
            }
            NativeCollectionNewTarget::FromSource { .. }
            | NativeCollectionNewTarget::FromSingleArg { .. } => args
                .pop()
                .map(|source| {
                    receiver_method_call_projection_exact(source, "into_iter", Vec::new())
                })
                .map(|iter| {
                    receiver_method_call_projection_exact(
                        iter,
                        &format!("collect::<{semantic_set_name}<_>>"),
                        Vec::new(),
                    )
                })
                .unwrap_or_else(|| {
                    function_call_projection(RustExpr::path([semantic_set_name, "new"]), Vec::new())
                }),
            NativeCollectionNewTarget::CaseInsensitiveStringMap { .. }
            | NativeCollectionNewTarget::PriorityQueueComparatorUnsupported { .. } => {
                priority_queue_comparator_constructor_unsupported_projection()
            }
            NativeCollectionNewTarget::PriorityQueueComparatorCallback { .. } => args
                .pop()
                .map(|comparator| {
                    priority_queue_with_callback_comparator_projection(
                        comparator,
                        priority_queue_element_rust_type(target, facts),
                    )
                })
                .unwrap_or_else(priority_queue_empty_new_projection),
            NativeCollectionNewTarget::PriorityQueueComparatorFacade { .. } => args
                .pop()
                .map(|comparator| {
                    priority_queue_with_comparator_facade_projection(
                        comparator,
                        priority_queue_element_rust_type(target, facts),
                    )
                })
                .unwrap_or_else(priority_queue_empty_new_projection),
            NativeCollectionNewTarget::PriorityQueueComparator { .. } => args
                .pop()
                .map(|comparator| {
                    priority_queue_with_comparator_projection(
                        comparator,
                        priority_queue_element_rust_type(target, facts),
                    )
                })
                .unwrap_or_else(priority_queue_empty_new_projection),
        };
    }
    match native_collection {
        NativeCollectionNewTarget::Empty { .. } if is_priority_queue => {
            priority_queue_empty_new_projection()
        }
        NativeCollectionNewTarget::Empty { .. } if is_array_blocking_queue => {
            array_blocking_queue_empty_new_projection()
        }
        NativeCollectionNewTarget::Empty { kind } => {
            if matches!(kind, crate::stdlib::JavaCollectionKind::List) {
                sequence_like_empty_native_collection_projection(target, facts, representations)
                    .unwrap_or_else(|| native_collection_empty_new_projection(kind))
            } else {
                native_collection_empty_new_projection(kind)
            }
        }
        NativeCollectionNewTarget::WithCapacity { .. } if is_priority_queue => {
            let capacity = args
                .pop()
                .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
            priority_queue_with_capacity_projection(capacity)
        }
        NativeCollectionNewTarget::WithCapacity { .. } if is_array_blocking_queue => {
            let capacity = args
                .pop()
                .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
            array_blocking_queue_with_capacity_projection(capacity)
        }
        NativeCollectionNewTarget::WithCapacity { kind } => {
            let capacity = args
                .pop()
                .unwrap_or_else(|| RustExpr::Literal("0".to_string()));
            native_collection_with_capacity_projection(kind, capacity)
        }
        NativeCollectionNewTarget::FromSource { .. } if is_priority_queue => args
            .pop()
            .map(priority_queue_from_source_projection)
            .unwrap_or_else(priority_queue_empty_new_projection),
        NativeCollectionNewTarget::FromSource { .. } if is_array_blocking_queue => args
            .pop()
            .map(array_blocking_queue_from_source_projection)
            .unwrap_or_else(array_blocking_queue_empty_new_projection),
        NativeCollectionNewTarget::FromSource { kind, source_kind } => args
            .pop()
            .map(|source| native_collection_from_typed_source_projection(kind, source_kind, source))
            .unwrap_or_else(|| native_collection_default_constructor_projection(kind)),
        NativeCollectionNewTarget::FromSingleArg { .. } if is_priority_queue => args
            .pop()
            .unwrap_or_else(priority_queue_empty_new_projection),
        NativeCollectionNewTarget::FromSingleArg { .. } if is_array_blocking_queue => args
            .pop()
            .unwrap_or_else(array_blocking_queue_empty_new_projection),
        NativeCollectionNewTarget::FromSingleArg { kind } => args
            .pop()
            .unwrap_or_else(|| native_collection_default_constructor_projection(kind)),
        NativeCollectionNewTarget::CaseInsensitiveStringMap { .. } => function_call_projection(
            RustExpr::path(["JavaSemanticHashMap", "new_case_insensitive_strings"]),
            Vec::new(),
        ),
        NativeCollectionNewTarget::PriorityQueueComparatorUnsupported { .. } => {
            priority_queue_comparator_constructor_unsupported_projection()
        }
        NativeCollectionNewTarget::PriorityQueueComparatorCallback { .. } => args
            .pop()
            .map(|comparator| {
                priority_queue_with_callback_comparator_projection(
                    comparator,
                    priority_queue_element_rust_type(target, facts),
                )
            })
            .unwrap_or_else(priority_queue_empty_new_projection),
        NativeCollectionNewTarget::PriorityQueueComparatorFacade { .. } => args
            .pop()
            .map(|comparator| {
                priority_queue_with_comparator_facade_projection(
                    comparator,
                    priority_queue_element_rust_type(target, facts),
                )
            })
            .unwrap_or_else(priority_queue_empty_new_projection),
        NativeCollectionNewTarget::PriorityQueueComparator { .. } => args
            .pop()
            .map(|comparator| {
                priority_queue_with_comparator_projection(
                    comparator,
                    priority_queue_element_rust_type(target, facts),
                )
            })
            .unwrap_or_else(priority_queue_empty_new_projection),
    }
}

fn priority_queue_empty_new_projection() -> RustExpr {
    function_call_projection(RustExpr::path(["JavaPriorityQueue", "new"]), Vec::new())
}

fn priority_queue_with_capacity_projection(capacity: RustExpr) -> RustExpr {
    function_call_projection(
        RustExpr::path(["JavaPriorityQueue", "with_capacity"]),
        vec![index_to_usize_projection(
            capacity,
            IndexToUsizeProjection::StreamLambdaArgument,
        )],
    )
}

fn priority_queue_from_source_projection(source: RustExpr) -> RustExpr {
    receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(source, "into_iter", Vec::new()),
        "collect",
        Vec::new(),
    )
}

fn priority_queue_element_rust_type(target: &NewTargetPlan, facts: &FactSet) -> Option<RustType> {
    let JavaType::Named { args, .. } = &target.owner_shape().java_ty else {
        return None;
    };
    args.first()
        .map(|element| rust_type_for_java_type_with_facts(element, facts))
}

fn priority_queue_with_comparator_projection(
    comparator: RustExpr,
    element_ty: Option<RustType>,
) -> RustExpr {
    let comparison =
        unwrap_result_or_panic_uncaught_java_exception(priority_queue_comparator_compare_call());
    priority_queue_with_comparator_compare_projection(comparator, element_ty, comparison)
}

fn priority_queue_with_comparator_facade_projection(
    comparator: RustExpr,
    element_ty: Option<RustType>,
) -> RustExpr {
    priority_queue_with_comparator_compare_projection(
        comparator,
        element_ty,
        priority_queue_comparator_compare_call(),
    )
}

fn priority_queue_comparator_compare_call() -> RustExpr {
    receiver_method_call_projection_exact(
        RustExpr::Var("__java_comparator".to_string()),
        "compare",
        vec![
            receiver_method_call_projection_exact(
                RustExpr::Var("a".to_string()),
                "clone",
                Vec::new(),
            ),
            receiver_method_call_projection_exact(
                RustExpr::Var("b".to_string()),
                "clone",
                Vec::new(),
            ),
        ],
    )
}

fn priority_queue_with_comparator_compare_projection(
    comparator: RustExpr,
    element_ty: Option<RustType>,
    comparison: RustExpr,
) -> RustExpr {
    let param_ty = element_ty.map(|ty| {
        crate::emit::emit_type(&RustType::Ref {
            mutable: false,
            lifetime: None,
            inner: Box::new(ty),
        })
    });
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: true,
            name: "__java_comparator".to_string(),
            ty: None,
            value: Some(comparator),
        }],
        tail: Some(Box::new(function_call_projection(
            RustExpr::path(["JavaPriorityQueue", "with_comparator"]),
            vec![RustExpr::Closure {
                is_move: true,
                params: vec![
                    RustClosureParam {
                        pattern: "a".to_string(),
                        ty: param_ty.clone(),
                    },
                    RustClosureParam {
                        pattern: "b".to_string(),
                        ty: param_ty,
                    },
                ],
                return_type: None,
                body: RustClosureBody::Expr(Box::new(comparison)),
            }],
        ))),
    }
}

fn priority_queue_with_callback_comparator_projection(
    comparator: RustExpr,
    element_ty: Option<RustType>,
) -> RustExpr {
    let comparison = function_call_projection(
        RustExpr::Var("__java_comparator".to_string()),
        vec![
            receiver_method_call_projection_exact(
                RustExpr::Var("a".to_string()),
                "clone",
                Vec::new(),
            ),
            receiver_method_call_projection_exact(
                RustExpr::Var("b".to_string()),
                "clone",
                Vec::new(),
            ),
        ],
    );
    let param_ty = element_ty.map(|ty| {
        crate::emit::emit_type(&RustType::Ref {
            mutable: false,
            lifetime: None,
            inner: Box::new(ty),
        })
    });
    RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: true,
            name: "__java_comparator".to_string(),
            ty: None,
            value: Some(comparator),
        }],
        tail: Some(Box::new(function_call_projection(
            RustExpr::path(["JavaPriorityQueue", "with_comparator"]),
            vec![RustExpr::Closure {
                is_move: true,
                params: vec![
                    RustClosureParam {
                        pattern: "a".to_string(),
                        ty: param_ty.clone(),
                    },
                    RustClosureParam {
                        pattern: "b".to_string(),
                        ty: param_ty,
                    },
                ],
                return_type: None,
                body: RustClosureBody::Expr(Box::new(comparison)),
            }],
        ))),
    }
}

fn priority_queue_comparator_constructor_unsupported_projection() -> RustExpr {
    compile_error_call(
        "Java PriorityQueue(Comparator) requires comparator-backed priority-queue support",
    )
}

fn sequence_like_empty_native_collection_projection(
    target: &NewTargetPlan,
    facts: &FactSet,
    representations: Option<&RepresentationPlan>,
) -> Option<RustExpr> {
    let element_ty = if let Some(representations) = representations {
        match rust_type_for_slot_with_facts_and_representations(
            target.owner_shape(),
            facts,
            representations,
        ) {
            RustType::Vec(element_ty) => *element_ty,
            _ => return None,
        }
    } else {
        let element_ty = facts.sequence_element_type_for(&target.owner_shape().java_ty)?;
        rust_type_for_java_type_with_facts(&element_ty, facts)
    };
    Some(function_call_projection(
        RustExpr::GenericPath {
            base: vec!["Vec".to_string()],
            args: vec![element_ty],
            member: Some("new".to_string()),
        },
        Vec::new(),
    ))
}

fn native_collection_new_target_kind(
    target: NativeCollectionNewTarget,
) -> crate::stdlib::JavaCollectionKind {
    match target {
        NativeCollectionNewTarget::Empty { kind }
        | NativeCollectionNewTarget::WithCapacity { kind }
        | NativeCollectionNewTarget::FromSource { kind, .. }
        | NativeCollectionNewTarget::FromSingleArg { kind }
        | NativeCollectionNewTarget::CaseInsensitiveStringMap { kind }
        | NativeCollectionNewTarget::PriorityQueueComparatorUnsupported { kind }
        | NativeCollectionNewTarget::PriorityQueueComparatorCallback { kind }
        | NativeCollectionNewTarget::PriorityQueueComparatorFacade { kind }
        | NativeCollectionNewTarget::PriorityQueueComparator { kind } => kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_generate_projection_retains_supplier_before_lazy_checked_draw() {
        let supplier = function_call_projection(RustExpr::path(["capture_supplier"]), vec![]);
        let draw = function_call_projection(RustExpr::path(["checked_draw_and_convert"]), vec![]);
        let rendered = crate::emit::emit_expr(&stream_generate_projection(supplier, draw));
        assert!(rendered.contains("JavaStream::generate_result"), "{rendered}");
        assert_eq!(rendered.matches("capture_supplier()").count(), 1, "{rendered}");
        assert_eq!(rendered.matches("checked_draw_and_convert()").count(), 1, "{rendered}");
        let lazy = rendered.find("move ||").expect("zero-input lazy producer");
        assert!(rendered.find("checked_draw_and_convert()").unwrap() > lazy, "{rendered}");
        assert!(rendered.contains(".map(move |__java_stream_supplier|"),
            "nullable supplier reaches checked factory without invocation: {rendered}");
    }

    #[test]
    fn iterator_reads_erase_only_the_effective_object_domain() {
        for (ty, erased) in [
            ("List<O>", false),
            ("List<? extends O>", false),
            ("List<? extends Object>", true),
            ("List<? super O>", true),
            ("List<?>", true),
        ] {
            let ty = crate::parser::parse_hierarchy_type(ty);
            assert_eq!(
                native_collection_iterator_needs_erased_object_clone(Some(&ty)),
                erased
            );
        }
    }
    use crate::emit;

    #[test]
    fn bulk_collection_alias_proof_requires_a_stable_local() {
        let local = RustExpr::Var("items".to_string());
        assert!(collection_bulk_source_aliases_receiver(&local, &local));
        let field = RustExpr::Field(Box::new(local), "items".to_string());
        assert!(collection_bulk_source_aliases_receiver(&field, &field));
        let call = function_call_projection(RustExpr::path(["next_collection"]), Vec::new());
        assert!(!collection_bulk_source_aliases_receiver(&call, &call));
        let cloned_call = receiver_method_call_projection_exact(call.clone(), "clone", Vec::new());
        assert!(!collection_bulk_source_aliases_receiver(
            &cloned_call,
            &call
        ));
        let field_of_call = RustExpr::Field(Box::new(call), "items".to_string());
        assert!(!collection_bulk_source_aliases_receiver(
            &field_of_call,
            &field_of_call
        ));
    }

    #[test]
    fn class_literal_token_application_stays_structured() {
        assert_eq!(
            apply_class_literal_token(&JavaType::String, &FactSet::default()),
            RustExpr::Call {
                function: Box::new(RustExpr::GenericPath {
                    base: vec!["JavaClass".to_string()],
                    args: vec![RustType::String],
                    member: Some("literal".to_string()),
                }),
                args: vec![RustExpr::Literal("\"java.lang.String\"".to_string())],
            }
        );
    }

    #[test]
    fn optional_get_native_fallback_uses_uncaught_java_exception_adapter() {
        let receiver = Expr::Var("value".to_string(), Default::default());
        let target = CallTargetPlan::NativeJavaInstance {
            receiver: &receiver,
            method: NativeJavaInstanceMethod::OptionalGet,
        };

        let lowered = apply_call_target(
            &target,
            Some(RustExpr::Var("value".to_string())),
            Vec::new(),
        );

        assert_eq!(
            emit::emit_expr(&lowered),
            "value.as_ref().map(|value| (*value).clone()).ok_or_else(|| JavaException::new(\"NoSuchElementException\", \"Java Optional.get on empty value\".to_string())).unwrap_or_else(|ex| panic!(\"uncaught Java exception: {:?}\", ex))"
        );
    }

    #[test]
    fn tree_map_last_key_native_fallback_uses_uncaught_java_exception_adapter() {
        let receiver = Expr::Var("values".to_string(), Default::default());
        let target = CallTargetPlan::NativeCollectionMethod {
            receiver: &receiver,
            receiver_ty: None,
            method: NativeCollectionMethod::MapLastKey,
        };

        let lowered = apply_call_target(
            &target,
            Some(RustExpr::Var("values".to_string())),
            Vec::new(),
        );

        assert_eq!(
            emit::emit_expr(&lowered),
            "values.keys().next_back().ok_or_else(|| JavaException::new(\"NoSuchElementException\", \"Java TreeMap.lastKey on empty map\".to_string())).map(|value| value.clone()).unwrap_or_else(|ex| panic!(\"uncaught Java exception: {:?}\", ex))"
        );
    }

    #[test]
    fn string_char_at_native_fallback_uses_uncaught_java_exception_adapter() {
        let receiver = Expr::Var("value".to_string(), Default::default());
        let target = CallTargetPlan::NativeJavaInstance {
            receiver: &receiver,
            method: NativeJavaInstanceMethod::StringCharAt,
        };

        let lowered = apply_call_target(
            &target,
            Some(RustExpr::Var("value".to_string())),
            vec![RustExpr::Var("index".to_string())],
        );

        assert_eq!(
            emit::emit_expr(&lowered),
            "java_string_char_at_result(&value, index).unwrap_or_else(|ex| panic!(\"uncaught Java exception: {:?}\", ex))"
        );
    }

    #[test]
    fn string_search_methods_use_owned_or_borrowed_needle_adapter() {
        let receiver = Expr::Var("value".to_string(), Default::default());
        for (method, helper) in [
            (
                NativeJavaInstanceMethod::StringContains,
                "java_string_contains",
            ),
            (
                NativeJavaInstanceMethod::StringStartsWith,
                "java_string_starts_with",
            ),
            (
                NativeJavaInstanceMethod::StringEndsWith,
                "java_string_ends_with",
            ),
        ] {
            let target = CallTargetPlan::NativeJavaInstance {
                receiver: &receiver,
                method,
            };
            let lowered = apply_call_target(
                &target,
                Some(RustExpr::Var("value".to_string())),
                vec![RustExpr::Var("needle".to_string())],
            );

            assert_eq!(
                emit::emit_expr(&lowered),
                format!("{helper}(value, needle)")
            );
        }
    }

    #[test]
    fn one_arg_substring_evaluates_receiver_once() {
        let receiver = Expr::Var("value".to_string(), Default::default());
        let target = CallTargetPlan::NativeJavaInstance {
            receiver: &receiver,
            method: NativeJavaInstanceMethod::StringSubstring,
        };
        let lowered = apply_call_target(
            &target,
            Some(RustExpr::Call {
                function: Box::new(RustExpr::Var("make_value".to_string())),
                args: Vec::new(),
            }),
            vec![RustExpr::Literal("1".to_string())],
        );
        let rendered = emit::emit_expr(&lowered);

        assert_eq!(rendered.matches("make_value()").count(), 1, "{rendered}");
        assert!(
            rendered.contains("let __java_string_receiver = make_value()"),
            "{rendered}"
        );
        assert!(
            rendered.contains("__java_string_receiver.len() as i32"),
            "{rendered}"
        );
    }

    #[test]
    fn integral_parse_native_fallback_maps_optional_string_arg_to_number_format_input() {
        let target = CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::IntegerParseInt,
        };
        let lowered = apply_call_target(
            &target,
            None,
            vec![RustExpr::MethodCall {
                receiver: Box::new(RustExpr::Var("s".to_string())),
                method: "as_ref".to_string(),
                args: Vec::new(),
            }],
        );

        assert_eq!(
            emit::emit_expr(&lowered),
            "s.as_ref().map(|value| std::convert::AsRef::<str>::as_ref(value)).unwrap_or(\"null\").parse::<i32>().map_err(|err| JavaException::from_display(\"NumberFormatException\", err)).unwrap_or_else(|ex| panic!(\"uncaught Java exception: {:?}\", ex))"
        );
    }

    #[test]
    fn list_insert_result_projection_checks_java_index_bounds() {
        let lowered = list_insert_result_projection(
            RustExpr::Var("values".to_string()),
            RustExpr::Var("index".to_string()),
            RustExpr::Var("value".to_string()),
        );
        let rendered = emit::emit_expr(&lowered);

        assert!(
            rendered.contains("__java_list_insert_index < 0")
                && rendered.contains("__java_list_insert_index_usize > values.len()")
                && rendered.contains("IndexOutOfBoundsException")
                && rendered.contains("values.insert(__java_list_insert_index_usize, value);")
                && rendered.contains("Ok(())"),
            "{rendered}"
        );
    }

    #[test]
    fn list_set_result_projection_extends_temporary_mutable_receiver_lifetime() {
        let lowered = list_set_result_projection(
            RustExpr::MethodCall {
                receiver: Box::new(RustExpr::Var("carrier".to_string())),
                method: "values_mut".to_string(),
                args: Vec::new(),
            },
            RustExpr::Var("index".to_string()),
            RustExpr::Var("value".to_string()),
        );
        let rendered = emit::emit_expr(&lowered);

        assert!(
            rendered.contains("let __java_list_set_receiver = &mut carrier.values_mut();")
                && rendered.contains("__java_list_set_receiver.get_mut(")
                && rendered
                    .contains("std::mem::replace(__java_list_set_slot, __java_list_set_value)"),
            "{rendered}"
        );
    }

    #[test]
    fn list_replacement_evaluates_value_before_mutable_slot_and_bounds_checks() {
        let value = RustExpr::MethodCall {
            receiver: Box::new(RustExpr::Var("values".into())),
            method: "read_value".into(),
            args: vec![],
        };
        for projected in [
            apply_list_set(
                RustExpr::Var("values".into()),
                vec![RustExpr::Literal("-1".into()), value.clone()],
            ),
            list_set_result_projection(
                RustExpr::Var("values".into()),
                RustExpr::Literal("-1".into()),
                value,
            ),
        ] {
            let rendered = emit::emit_expr(&projected);
            let replacement = rendered
                .find("let __java_list_set_value = values.read_value();")
                .unwrap();
            let mutable = rendered.find("&mut values").unwrap();
            assert!(replacement < mutable, "{rendered}");
            if let Some(check) = rendered.find("if __java_list_set_index < 0") {
                assert!(replacement < check, "{rendered}");
            }
        }
    }

    #[test]
    fn constructor_owner_path_uses_source_type_not_storage_type() {
        let owner_shape = crate::slot_shape::RustSlotShape::for_storage(JavaType::Named {
            name: "Wrapper".to_string(),
            args: Vec::new(),
        });

        let path = constructor_owner_associated_path_projection(
            &owner_shape,
            "new",
            &FactSet::default(),
            None,
        );

        assert_eq!(emit::emit_expr(&path), "Wrapper::new");
    }

    #[test]
    fn constructor_owner_path_distinguishes_native_and_source_builders() {
        for (java_name, rust_name) in [
            ("java.lang.StringBuilder", "StringBuilder"),
            ("java.lang.StringBuffer", "StringBuffer"),
            ("example.StringBuilder", "ExampleStringBuilder"),
            ("example.StringBuffer", "ExampleStringBuffer"),
        ] {
            let owner = crate::slot_shape::RustSlotShape::for_storage(JavaType::Named {
                name: java_name.into(),
                args: vec![],
            });
            let path = constructor_owner_associated_path_projection(
                &owner,
                "new_0",
                &FactSet::default(),
                None,
            );
            assert_eq!(emit::emit_expr(&path), format!("{rust_name}::new_0"));
        }
    }
}


/// New identity-key admission is distinct from legacy structural collection
/// kinds. It closes both Object operations for one current physical header;
/// neither source naming nor equality alone grants hashing permission.
#[derive(Debug, Clone)]
pub(crate) struct CertifiedIdentitySetKey {
    original: crate::java_ir::SourceTypeNames,
    stored: crate::rust_ir::RustType,
    non_null_header: crate::rust_ir::RustType,
}
impl CertifiedIdentitySetKey {
    pub(crate) fn stored_type(&self) -> &crate::rust_ir::RustType {
        &self.stored
    }
    pub(crate) fn header_type(&self) -> &crate::rust_ir::RustType {
        &self.non_null_header
    }
    pub(crate) fn same_source_header(&self, other: &Self) -> bool {
        self.original == other.original && self.non_null_header == other.non_null_header
    }
    pub(crate) fn agrees(&self, other: &Self) -> bool {
        self.original == other.original
            && self.stored == other.stored
            && self.non_null_header == other.non_null_header
    }
    pub(crate) fn select(
        key: &crate::slot_shape::RustSlotShape,
        program: &crate::java_ir::Program,
        summary: &crate::java_ir::Program,
        prepared: &crate::original_string_type_binding::PreparedOriginalTypeReplay,
        emission: &crate::source_emission::SourceEmissionPlan,
        facts: &crate::facts::FactSet,
        reps: &crate::representation::RepresentationPlan,
        signatures: &crate::signature::SignaturePlan,
        binders: &std::collections::BTreeSet<String>,
    ) -> Option<Self> {
        use crate::java_ir::{JavaType, Member, Modifier, TypeDecl, TypeKind};
        if !prepared.matches_current_declaration_census(program) {
            return None;
        }
        // A genuine semantic Optional is not a nullable source-key wrapper.
        let JavaType::Named {
            name: logical,
            args,
        } = key.nominal_java_type()
        else {
            return None;
        };
        let in_lexical_binder_frame =
            |name: &str| binders.contains(name.split('.').next().unwrap_or(name));
        let physical_name = match &key.java_ty {
            JavaType::Named { name, .. } => Some(name.as_str()),
            JavaType::Nullable(inner) => match inner.as_ref() {
                JavaType::Named { name, .. } => Some(name.as_str()),
                _ => None,
            },
            _ => None,
        };
        if !args.is_empty()
            || in_lexical_binder_frame(logical)
            || physical_name.is_none_or(in_lexical_binder_frame)
        {
            return None;
        }
        fn visit<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
            for ty in types {
                out.push(ty);
                for m in &ty.members {
                    if let Member::Type(child) = m {
                        visit(std::slice::from_ref(child), out);
                    }
                }
            }
        }
        let mut owners = Vec::new();
        visit(&program.types, &mut owners);
        // The selected function witnesses refer to the generated runtime's
        // module-local type namespace. A source type with that emitted name
        // is a collision, never a replacement runtime witness.
        if owners.iter().any(|ty| {
            let Some(names) = &ty.source_names else {
                return false;
            };
            emission.rust_owner(&names.canonical).is_some_and(|name| {
                matches!(
                    name,
                    "JavaNativeCollection"
                        | "JavaSyncNativeCollection"
                        | "JavaMapKey"
                        | "JavaHashCode"
                        | "JavaCanonicalObjectEquals"
                        | "JavaErasedValue"
                        | "JavaException"
                        | "Vec"
                        | "Option"
                        | "Result"
                )
            })
        }) {
            return None;
        }
        let mut hits = owners.into_iter().filter(|ty| {
            ty.name == *logical
                || ty
                    .source_names
                    .as_ref()
                    .is_some_and(|n| n.canonical == *logical || n.binary == *logical)
        });
        let owner = hits.next()?;
        if hits.next().is_some() {
            return None;
        }
        let names = owner.source_names.as_ref()?;
        let origin = names.original_declaration.as_ref()?;
        if owner.kind != TypeKind::Class
            || owner.compiler_anonymous_origin.is_some()
            || !owner.type_params.is_empty()
            || owner.modifiers.contains(&Modifier::Abstract)
            || owner.extends.is_some()
            || !emission.contains_declaration(owner)
        {
            return None;
        }
        let raw = crate::parser::parse_java_source(&origin.original_source_arc());
        if raw.diagnostics.has_errors() {
            return None;
        }
        fn find<'a>(
            types: &'a [TypeDecl],
            wanted: &crate::java_ir::SourceTypeNames,
            parents: &mut Vec<&'a TypeDecl>,
            out: &mut Vec<(&'a TypeDecl, Vec<&'a TypeDecl>)>,
        ) {
            for ty in types {
                if ty.source_names.as_ref() == Some(wanted) {
                    out.push((ty, parents.clone()));
                }
                parents.push(ty);
                for m in &ty.members {
                    if let Member::Type(child) = m {
                        find(std::slice::from_ref(child), wanted, parents, out);
                    }
                }
                parents.pop();
            }
        }
        let mut raw_hits = Vec::new();
        find(&raw.program.types, names, &mut Vec::new(), &mut raw_hits);
        let [(original, parents)] = raw_hits.as_slice() else {
            return None;
        };
        let closed_header = |a: &TypeDecl, b: &TypeDecl| {
            a.source_names == b.source_names
                && a.kind == b.kind
                && a.type_params == b.type_params
                && a.type_param_bounds == b.type_param_bounds
                && a.modifiers == b.modifiers
                && a.extends == b.extends
                && a.implements == b.implements
                && a.permits == b.permits
        };
        if !closed_header(original, owner)
            || original.extends.is_some()
            || parents.iter().any(|p| !p.type_params.is_empty())
        {
            return None;
        }
        // Raw and current exact method inventories both matter: removing an
        // override during preparation cannot create default-Object authority.
        let no_hash = |ty: &TypeDecl| {
            ty.members.iter().all(|m| match m {
                Member::Method(method) => {
                    !method.params.is_empty()
                        || !matches!(method.name.as_str(), "hashCode" | "hash_code")
                }
                Member::Unsupported { .. } => false,
                _ => true,
            })
        };
        // A newly inserted equals implementation cannot borrow the raw
        // default operation's owner receipt. This first slice excludes even
        // harmless source equals overloads rather than guessing descriptors.
        let no_equals = |ty: &TypeDecl| {
            ty.members.iter().all(|member| !matches!(member,
            Member::Method(method) if matches!(method.name.as_str(), "equals" | "equals_with_outer")))
        };
        if !no_hash(original)
            || !no_hash(owner)
            || !no_equals(original)
            || !no_equals(owner)
            || crate::stdlib::source_java_hash_method_for_type(owner, program).is_some()
        {
            return None;
        }
        use crate::original_java_authority::VerifiedObjectEqualsDispatch;
        if !matches!(
            facts
                .original_object_equals_context
                .as_ref()?
                .dispatch_for_type(owner),
            Some(VerifiedObjectEqualsDispatch::ObjectIdentity)
        ) {
            return None;
        }
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        for name in [&owner.name, &names.canonical, &names.binary] {
            if effective
                .external_rust_crate_mapping_pack_for_type(name)
                .is_some()
                || effective.external_crate_rust_type_name_for(name).is_some()
                || facts.type_capability_overrides.iter().any(|f| {
                    f.provenance == crate::facts::FactProvenance::UserOverride
                        && crate::facts::external_type_name_matches(&f.type_name, name)
                })
                || reps.type_representations().any(|r| {
                    r.provenance() == crate::representation::RepresentationProvenance::UserOverride
                        && crate::facts::external_type_name_matches(r.java_name(), name)
                })
            {
                return None;
            }
        }
        if !effective.allows_platform_hierarchy_fallback("java.lang.Object")
            || !crate::stdlib::source_java_hash_protocol_is_supported(
                owner, program, facts, reps, signatures,
            )
        {
            return None;
        }
        let header=crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(owner,program,summary,facts,reps, signatures)?;
        if !header.placement.shared() || !header.placement.is_implemented() {
            return None;
        }
        let rust_owner = emission.rust_owner(&names.canonical)?;
        if header.physical_header != header.placement.wrap(rust_owner.to_owned()) {
            return None;
        }
        let mut required = key.clone();
        required.java_ty = key
            .optional_element_type()
            .unwrap_or_else(|| key.java_ty.clone());
        required.ownership = crate::slot_shape::OwnershipShape::Owned;
        let actual = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &required, facts, reps,
        );
        if crate::emit::emit_type(&actual) != header.physical_header {
            return None;
        }
        let mut stored = key.clone();
        stored.ownership = crate::slot_shape::OwnershipShape::Owned;
        Some(Self {
            original: names.clone(),
            stored: crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                &stored, facts, reps,
            ),
            non_null_header: actual,
        })
    }
}

/// Exact current default backend gate, shared with allocation seeding. The
/// allocation requirement itself never grants a key-operation capability.
pub(crate) fn default_identity_hash_set_constructor(
    ty: &crate::java_ir::JavaType,
    resolved: Option<&crate::java_ir::ResolvedConstructor>,
    program: &crate::java_ir::Program,
    facts: &crate::facts::FactSet,
    reps: &crate::representation::RepresentationPlan,
    binders: &std::collections::BTreeSet<String>,
) -> bool {
    use crate::java_ir::{JavaType, Member, TypeDecl};
    let JavaType::Named {
        name: requested, ..
    } = ty
    else {
        return false;
    };
    if requested != "java.util.HashSet"
        || binders.contains(requested.split('.').next().unwrap_or(requested))
        || [
            "JavaNativeCollection",
            "JavaSyncNativeCollection",
            "JavaMapKey",
            "JavaHashCode",
            "JavaCanonicalObjectEquals",
            "JavaErasedValue",
            "JavaException",
            "Option",
            "Result",
            "Vec",
            "std",
        ]
        .iter()
        .any(|n| binders.contains(*n))
    {
        return false;
    }
    if let Some(resolved) = resolved {
        if !matches!(
            resolved.declaring_type.as_str(),
            "HashSet" | "java.util.HashSet"
        ) {
            return false;
        }
        if !matches!(&resolved.constructed_type,JavaType::Named{name,..}if matches!(name.as_str(),"HashSet"|"java.util.HashSet"))
        {
            return false;
        }
    }
    fn source(types: &[TypeDecl], name: &str) -> bool {
        types.iter().any(|ty| {
            ty.name == name
                || ty
                    .source_names
                    .as_ref()
                    .is_some_and(|n| n.canonical == name || n.binary == name)
                || ty.members.iter().any(
                    |m| matches!(m,Member::Type(child)if source(std::slice::from_ref(child),name)),
                )
        })
    }
    if source(&program.types, requested) {
        return false;
    }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    for name in [requested.as_str(), "java.util.HashSet"] {
        if !effective.allows_platform_hierarchy_fallback(name)
            || effective
                .external_rust_crate_mapping_pack_for_type(name)
                .is_some()
            || effective.external_crate_rust_type_name_for(name).is_some()
            || facts.type_capability_overrides.iter().any(|f| {
                f.provenance == crate::facts::FactProvenance::UserOverride
                    && crate::facts::external_type_name_matches(&f.type_name, name)
            })
            || reps.type_representations().any(|r| {
                matches!(
                    r.provenance(),
                    crate::representation::RepresentationProvenance::ParsedSource
                        | crate::representation::RepresentationProvenance::UserOverride
                ) && r.java_name() == name
            })
        {
            return false;
        }
    }
    crate::instantiated_native_ancestry::positive_public_jdk_type_name("java.util", "HashSet")
        .as_deref()
        == Some("java.util.HashSet")
}

#[cfg(test)]
mod certified_identity_set_owner_contracts {
    use super::*;
    use crate::{
        facts::{FactProvenance, TypeCapabilityOverride},
        representation::RepresentationPlan,
    };
    use std::collections::BTreeSet;
    fn named(name: &str) -> JavaType {
        JavaType::Named {
            name: name.into(),
            args: vec![],
        }
    }
    fn selected(
        name: &str,
        program: &crate::java_ir::Program,
        facts: &FactSet,
        binders: &[&str],
    ) -> bool {
        default_identity_hash_set_constructor(
            &named(name),
            None,
            program,
            facts,
            &RepresentationPlan::default(),
            &binders
                .iter()
                .map(|v| v.to_string())
                .collect::<BTreeSet<_>>(),
        )
    }
    #[test]
    fn identity_set_birth_requires_canonical_default_backend_without_owner_or_binder_substitution()
    {
        let empty = crate::java_ir::Program::default();
        let facts = FactSet::default();
        assert!(selected("java.util.HashSet", &empty, &facts, &[]));
        for owner in [
            "HashSet",
            "foreign.HashSet",
            "foreign.java.util.HashSet",
            "java.util.Owner.HashSet",
        ] {
            assert!(
                !selected(owner, &empty, &facts, &[]),
                "unproved constructor owner {owner}"
            );
        }
        // Fully qualified spelling does not beat a lexical Java prefix or the
        // actual emitted runtime type namespace used by the selected factory.
        for binder in [
            "java",
            "JavaNativeCollection",
            "JavaSyncNativeCollection",
            "JavaMapKey",
            "JavaHashCode",
            "JavaCanonicalObjectEquals",
            "JavaErasedValue",
            "JavaException",
            "Option",
            "Result",
            "Vec",
            "std",
        ] {
            assert!(!selected("java.util.HashSet", &empty, &facts, &[binder]));
        }
        let source = crate::parser::parse_java_source("package java.util; class HashSet {}");
        assert!(!source.diagnostics.has_errors());
        assert!(!selected("java.util.HashSet", &source.program, &facts, &[]));
        let mut overridden = facts.clone();
        overridden
            .type_capability_overrides
            .push(TypeCapabilityOverride {
                type_name: "java.util.HashSet".into(),
                copy: None,
                clone: None,
                string_like: None,
                sequence_like: None,
                implements: vec![],
                extends: Some(named("foreign.Parent")),
                final_type: None,
                object_safe_trait: None,
                provenance: FactProvenance::UserOverride,
            });
        assert!(!selected("java.util.HashSet", &empty, &overridden, &[]));
        let mut mapped = facts.clone();
        mapped
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.util.HashSet".into(),
                rust_type_name: "HashSet".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            });
        assert!(
            !selected("java.util.HashSet", &empty, &mapped, &[]),
            "matching Rust leaf never cancels a mapped-backend veto"
        );
        assert!(
            selected("java.util.HashSet", &empty, &facts, &["HashSet"]),
            "the native FQName is independent from an unrelated simple binder; raw simple TYPEs still decline"
        );
        let wrong_constructor = crate::java_ir::ResolvedConstructor {
            invocation: None,
            declaring_type: "foreign.HashSet".into(),
            rust_name: "new".into(),
            constructed_type: named("java.util.HashSet"),
            params: vec![],
            arg_coercions: vec![],
        };
        assert!(!default_identity_hash_set_constructor(
            &named("java.util.HashSet"),
            Some(&wrong_constructor),
            &empty,
            &facts,
            &RepresentationPlan::default(),
            &BTreeSet::new()
        ));
        // Disabling fact packs never disables the default native backend.
        let mut no_packs = facts.clone();
        no_packs.disable_builtin_external_packs = true;
        assert!(selected("java.util.HashSet", &empty, &no_packs, &[]));
    }
}

#[cfg(test)]
mod certified_identity_set_operation_contracts {
    use super::*;
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use std::{path::PathBuf, sync::Arc};
    fn owned(source: &str) -> (crate::Translation, String) {
        let root = std::env::temp_dir().join(format!(
            "java2rust-identity-set-operation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("IdentityBirth.java");
        std::fs::write(&path, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let env = Arc::new(
            VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
                source_files: vec![path.clone()],
                encoding: OriginalEncoding::Utf8,
                workspace: root.join("analysis"),
            })
            .unwrap(),
        );
        let context = env
            .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
            .unwrap();
        let units = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
        let mut facts = FactSet::default();
        facts.original_object_equals_context = Some(
            env.object_equals_context(&[(path.clone(), &parsed)])
                .unwrap(),
        );
        let output = crate::translate_source_with_facts_and_original_type_context(
            source,
            &facts,
            crate::OriginalTypeSelectionBinding {
                context: &context,
                units: &units,
            },
        );
        let changed = source.replace("class Key {", "class Key { int changedHeader;");
        let stale = crate::translate_source_with_facts_and_original_type_context(
            &changed,
            &facts,
            crate::OriginalTypeSelectionBinding {
                context: &context,
                units: &units,
            },
        );
        assert!(
            stale.diagnostics.has_errors(),
            "changed raw source cannot borrow the original scope/census"
        );
        std::fs::remove_dir_all(root).unwrap();
        (output, changed)
    }
    #[test]
    fn identity_set_constructor_requires_both_default_object_operations_on_the_current_header() {
        let base = "import java.util.Collection; class IdentityBirth { static class Key { int value; Key(int n){value=n;} } static Collection<Key> copy(Collection<Key> input){return new java.util.HashSet<Key>(input);} static Key alias(Key key){return key;} static boolean same(Key a,Key b){return a==b;} }";
        let (positive, _) = owned(base);
        assert!(
            !positive.diagnostics.has_errors(),
            "{:?}",
            positive.diagnostics
        );
        assert!(
            positive.rust.contains("__java_identity_set_hash_witness"),
            "actual selected constructor must be nonvacuous"
        );
        assert!(positive.rust.contains("__java_identity_set_equals_witness"));
        // Object.equals identity does not certify an overridden hashCode,
        // including its effects/exceptions. No hash is invoked or bypassed by
        // this new Set selector for the custom-key domain.
        for method in [
            "public int hashCode(){throw new IllegalStateException();}",
            "public boolean equals(Object other){return true;}",
        ] {
            let source = base.replace("int value;", &format!("{method} int value;"));
            let (negative, _) = owned(&source);
            assert!(
                !negative.rust.contains("__java_identity_set_hash_witness"),
                "custom operation acquired identity Set authority: {method}"
            );
            assert!(!negative.rust.contains("__java_identity_set_equals_witness"));
        }
        let shadow_source = "package identitykeys; import java.util.Collection; class Key { int value; Key(int n){value=n;} } class IdentityBirth { static Key alias(Key key){return key;} static boolean same(Key a,Key b){return a==b;} static Collection<identitykeys.Key> concrete(Collection<identitykeys.Key> xs){return new java.util.HashSet<identitykeys.Key>(xs);} static <Key> Collection<Key> shadow(Collection<Key> xs){return new java.util.HashSet<Key>(xs);} static <Key> Collection<identitykeys.Key> qualified(Collection<identitykeys.Key> xs){return new java.util.HashSet<identitykeys.Key>(xs);} }";
        let mut raw = crate::parser::parse_java_source(shadow_source).program;
        assert!(
            crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
                &mut raw,
                shadow_source
            )])
            .is_ok()
        );
        crate::prepare_program_after_parse(&mut raw, shadow_source);
        let catalogue = crate::scoped_type_parameters::BinderCatalog::collect(&mut raw);
        catalogue.normalize(&mut raw);
        let owner = raw
            .types
            .iter()
            .find(|ty| {
                ty.source_names
                    .as_ref()
                    .is_some_and(|n| n.canonical == "identitykeys.IdentityBirth")
            })
            .unwrap();
        let shadow = owner
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) if method.name == "shadow" => Some(method),
                _ => None,
            })
            .unwrap();
        assert_eq!(shadow.type_params.len(), 1);
        assert_ne!(
            shadow.type_params[0], "Key",
            "the real reserved source-name collision must be normalized before admission"
        );
        assert_eq!(
            crate::types::sequence_element_type(&shadow.params[0].ty),
            Some(JavaType::Named {
                name: shadow.type_params[0].clone(),
                args: vec![]
            }),
            "normalization keeps the generic argument bound to its own original method ordinal"
        );
        let (shadowed, _) = owned(shadow_source);
        assert!(
            !shadowed.diagnostics.has_errors(),
            "{:?}",
            shadowed.diagnostics
        );
        let methods = &shadowed.rust[shadowed
            .rust
            .find("impl IdentityBirth")
            .expect("actual source owner implementation")..];
        let method = |name: &str| {
            let start = methods
                .find(&format!("pub fn {name}"))
                .expect("actual current source method");
            let body = &methods[start..];
            let end = body.find("\n    }\n").expect("source method terminator");
            &body[..end]
        };
        assert!(
            method("concrete").contains("__java_identity_set_hash_witness"),
            "the unrelated concrete source Key has an actual positive Eq+hash/header path"
        );
        assert!(
            !method("shadow").contains("__java_identity_set_hash_witness"),
            "a method TYPEVAR cannot borrow the unrelated source Key's operation receipt"
        );
        assert!(
            method("qualified").contains("__java_identity_set_hash_witness"),
            "a qualified genuine source owner remains independent from the same-leaf method binder"
        );
        let no_context = crate::translate_source(base);
        assert!(
            !no_context.rust.contains("__java_identity_set_hash_witness"),
            "legacy JVM-free call cannot mint owned equals authority"
        );
    }
}

#[cfg(test)]
mod selected_boxed_compare_operand_contracts {
    use super::*;
    #[test]
    fn direct_boxed_comparison_demands_receiver_and_argument_primitive_values() {
        let translated=crate::translate_source("class BoxedCompareOperands { static int compare(Integer left,Integer right){return left.compareTo(right);} }");
        assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
        let owner=translated.rust.split("impl BoxedCompareOperands {").nth(1).expect("actual SOURCE probe owner");
        let method=owner.split("pub fn compare(").nth(1).expect("actual compare method");
        let method=&method[..method.find("\n    }").expect("method end")];
        assert!(method.contains("java_primitive_compare_to"),"{method}");
        assert_eq!(method.matches("primitive_value()").count(),2,"both actual boxed operands unbox once: {method}");
        assert!(!method.contains("wrapping_sub"),"comparison cannot overflow: {method}");
    }
}

#[cfg(test)]
mod native_process_clock_emission_contracts {
    use super::*;
    #[test]
    fn clock_commits_only_the_existing_native_process_runtime_need() {
        let call=apply_native_java_static_method(NativeJavaStaticMethod::SystemCurrentTimeMillis,vec![],&FactSet::default());
        let needs=crate::runtime_support::RuntimeNeeds::of_expr(&call).dependency_closure();
        assert!(needs.contains(crate::runtime_support::RuntimeNeed::NativeProcess));
        assert!(!needs.contains(crate::runtime_support::RuntimeNeed::NativeTextFacades));
        assert!(!needs.contains(crate::runtime_support::RuntimeNeed::NativeStreams));
        assert_eq!(crate::emit::emit_expr(&call),"java_native_process_current_time_millis()");
    }
}
