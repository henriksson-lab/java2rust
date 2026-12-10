/// A null survives the erased interface cast. The invocation then fails
/// after the right operand is evaluated, as it would for any null receiver.
enum JavaNaturalOrderReceiver {
    Null,
    Comparable(Box<dyn JavaCanonicalComparable>),
}

fn java_prepare_natural_order_receiver(
    value: Option<&JavaErasedValue>,
) -> Result<JavaNaturalOrderReceiver, JavaException> {
    let Some(value) = value else {
        return Ok(JavaNaturalOrderReceiver::Null);
    };
    let selected = java_source_interface_projection::<Box<dyn JavaCanonicalComparable>, _>(value)
        .or_else(|| {
            let recovered = java_source_capture_reference(value.as_any())?;
            java_source_interface_projection::<Box<dyn JavaCanonicalComparable>, _>(&recovered)
        });
    if let Some(selected) = selected {
        return Ok(JavaNaturalOrderReceiver::Comparable(selected));
    }
    let class = java_erased_any_class_known(value)
        .expect("unsupported Java natural order: missing original Comparable receiver class");
    let name = class.get_name();
    macro_rules! select_native {
        ($ty:ty, $cmp:expr) => {
            java_native_natural_order_receiver::<$ty>(value, class, $cmp)
        };
    }
    let receiver = match name.as_str() {
        "java.lang.Boolean" => select_native!(bool, |left, right| left.cmp(right) as i32),
        "java.lang.String" => select_native!(JavaString, |left, right| left.java_compare(right)),
        "java.lang.Byte" => select_native!(JavaBoxedByte, |left, right| {
            (left.primitive_value() as i32) - (right.primitive_value() as i32)
        }),
        "java.lang.Short" => select_native!(JavaBoxedShort, |left, right| {
            (left.primitive_value() as i32) - (right.primitive_value() as i32)
        }),
        "java.lang.Integer" => select_native!(JavaBoxedInteger, |left, right| {
            left.primitive_value().cmp(&right.primitive_value()) as i32
        }),
        "java.lang.Long" => select_native!(JavaBoxedLong, |left, right| {
            left.primitive_value().cmp(&right.primitive_value()) as i32
        }),
        "java.lang.Float" => select_native!(JavaBoxedFloat, |left, right| {
            left.primitive_value()
                .java_tree_cmp(&right.primitive_value()) as i32
        }),
        "java.lang.Double" => select_native!(JavaBoxedDouble, |left, right| {
            left.primitive_value()
                .java_tree_cmp(&right.primitive_value()) as i32
        }),
        "java.lang.Character" => select_native!(JavaBoxedCharacter, |left, right| {
            left.char_value().widen_i32() - right.char_value().widen_i32()
        }),
        _ => match JavaClass::<()>::literal("java.lang.Comparable").is_assignable_from(&class) {
            Ok(false) => {
                return Err(JavaException::new(
                    "ClassCastException",
                    format!("{name} cannot be cast to java.lang.Comparable"),
                ));
            }
            Ok(true) => panic!(
                "unsupported Java natural order: missing original Comparable dispatch for {name}"
            ),
            Err(error) => panic!(
                "unsupported Java natural order: incomplete Comparable receiver metadata: {error:?}"
            ),
        },
    };
    Ok(JavaNaturalOrderReceiver::Comparable(receiver))
}

fn java_native_natural_order_receiver<T: Clone + std::any::Any>(
    left: &JavaErasedValue,
    left_class: JavaClass<()>,
    compare: fn(&T, &T) -> i32,
) -> Box<dyn JavaCanonicalComparable> {
    let left = java_erased_object_downcast_ref::<T, _>(left)
        .expect("unsupported Java natural order: missing original receiver header")
        .clone();
    Box::new(JavaCanonicalComparableOperation::from_fn(move |right| {
        let right = right.ok_or_else(|| {
            JavaException::new("NullPointerException", "Comparable argument is null")
        })?;
        let right_class = java_erased_any_class_known(right)
            .expect("unsupported Java natural order: missing original argument class");
        let matches = left_class
            .original_reference_identity()
            .zip(right_class.original_reference_identity())
            .expect("unsupported Java natural order: missing original Class identity");
        if matches.0 != matches.1 {
            return Err(JavaException::new(
                "ClassCastException",
                format!(
                    "{} cannot be cast to {}",
                    right_class.get_name(),
                    left_class.get_name()
                ),
            ));
        }
        let right = java_erased_object_downcast_ref::<T, _>(right)
            .expect("unsupported Java natural order: missing original argument header");
        Ok(compare(&left, right))
    }))
}

fn java_natural_order_compare(
    left: &JavaNaturalOrderReceiver,
    right: Option<&JavaErasedValue>,
) -> Result<std::cmp::Ordering, JavaException> {
    java_invoke_prepared_comparable(left, right).map(|result| result.cmp(&0))
}

fn java_invoke_prepared_comparable(
    left: &JavaNaturalOrderReceiver,
    right: Option<&JavaErasedValue>,
) -> Result<i32, JavaException> {
    match left {
        JavaNaturalOrderReceiver::Null => Err(JavaException::new(
            "NullPointerException",
            "Comparable receiver is null",
        )),
        JavaNaturalOrderReceiver::Comparable(operation) => operation.java_compare_to_object(right),
    }
}

fn java_check_retained_comparable_argument(argument: Option<&JavaErasedValue>) -> Result<(), JavaException> {
    let Some(argument) = argument else { return Ok(()); };
    if java_source_interface_projection::<Box<dyn JavaCanonicalComparable>, _>(argument).is_some() {
        return Ok(());
    }
    let class = java_erased_any_class_known(argument)
        .expect("unsupported Java Comparable argument: missing original runtime class");
    if JavaClass::<()>::literal("java.lang.Comparable").is_assignable_from(&class)
        .expect("unsupported Java Comparable argument: missing original class relation")
    {
        Ok(())
    } else {
        Err(JavaException::new("ClassCastException", format!("{} cannot be cast to java.lang.Comparable", class.get_name())))
    }
}
