/// Original erased entry of the selected Java Comparable implementation.
/// The caller performs the interface cast before evaluating its right operand.
pub trait JavaCanonicalComparable {
    fn java_compare_to_object(&self, right: Option<&JavaErasedValue>)
    -> Result<i32, JavaException>;
}

pub struct JavaCanonicalComparableOperation<F>(F);

impl<F> JavaCanonicalComparableOperation<F>
where
    F: Fn(Option<&JavaErasedValue>) -> Result<i32, JavaException>,
{
    pub fn from_fn(operation: F) -> Self {
        Self(operation)
    }
}

impl<F> JavaCanonicalComparable for JavaCanonicalComparableOperation<F>
where
    F: Fn(Option<&JavaErasedValue>) -> Result<i32, JavaException>,
{
    fn java_compare_to_object(
        &self,
        right: Option<&JavaErasedValue>,
    ) -> Result<i32, JavaException> {
        (self.0)(right)
    }
}

impl JavaErasedValue {
    pub fn with_java_canonical_comparable_projection<F>(self, factory: F) -> Self
    where
        F: Fn() -> Box<dyn JavaCanonicalComparable> + 'static,
    {
        self.with_source_interface_projection::<Box<dyn JavaCanonicalComparable>, _>(factory)
    }
}

/// A null survives the erased interface cast. The invocation then fails
/// after the right operand is evaluated, as it would for any null receiver.
enum JavaNaturalOrderReceiver {
    Null,
    Comparable(Box<dyn JavaCanonicalComparable>),
}

fn java_prepare_natural_order_receiver(
    value: &Option<JavaErasedValue>,
) -> Result<JavaNaturalOrderReceiver, JavaException> {
    let Some(value) = value.as_ref() else {
        return Ok(JavaNaturalOrderReceiver::Null);
    };
    if let Some(selected) =
        java_source_interface_projection::<Box<dyn JavaCanonicalComparable>, _>(value)
    {
        return Ok(JavaNaturalOrderReceiver::Comparable(selected));
    }
    let class = java_erased_any_class_known(value)
        .expect("unsupported natural array order: missing original Comparable receiver class");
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
                "unsupported natural array order: missing original Comparable dispatch for {name}"
            ),
            Err(error) => panic!(
                "unsupported natural array order: incomplete Comparable receiver metadata: {error:?}"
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
        .expect("unsupported natural array order: missing original receiver header")
        .clone();
    Box::new(JavaCanonicalComparableOperation::from_fn(move |right| {
        let right = right.ok_or_else(|| {
            JavaException::new("NullPointerException", "Comparable argument is null")
        })?;
        let right_class = java_erased_any_class_known(right)
            .expect("unsupported natural array order: missing original argument class");
        let matches = left_class
            .original_reference_identity()
            .zip(right_class.original_reference_identity())
            .expect("unsupported natural array order: missing original Class identity");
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
            .expect("unsupported natural array order: missing original argument header");
        Ok(compare(&left, right))
    }))
}

fn java_natural_order_compare(
    left: &JavaNaturalOrderReceiver,
    right: &Option<JavaErasedValue>,
) -> Result<std::cmp::Ordering, JavaException> {
    match left {
        JavaNaturalOrderReceiver::Null => Err(JavaException::new(
            "NullPointerException",
            "Comparable receiver is null",
        )),
        JavaNaturalOrderReceiver::Comparable(operation) => operation
            .java_compare_to_object(right.as_ref())
            .map(|result| result.cmp(&0)),
    }
}

fn java_natural_sort_reference_slot(value: &dyn std::any::Any) -> Option<JavaErasedValue> {
    if let Some(header) = java_erased_reference_header_from_transport(value) {
        return Some(header);
    }
    // Some typed codecs transport the original immutable native header
    // directly. Its Clone is the original reference-copy operation.
    macro_rules! copy_native {
        ($($ty:ty),* $(,)?) => {$(
            if let Some(header) = value.downcast_ref::<$ty>() {
                return Some(JavaErasedValue::from_native_reference(header.clone()));
            }
        )*};
    }
    copy_native!(
        JavaString,
        JavaBoxedByte,
        JavaBoxedShort,
        JavaBoxedInteger,
        JavaBoxedLong,
        JavaBoxedFloat,
        JavaBoxedDouble,
        JavaBoxedCharacter,
    );
    None
}

pub fn java_sort_reference_array_result(
    array: &JavaReferenceArrayView,
) -> Result<(), JavaException> {
    // Keep the private algorithm with this operation when the generated
    // package shares the function between source units.
    mod java_reference_array_timsort {
        //! Fallible reference-array sorting for the selected OpenJDK Comparable sort.
        //! The caller owns array validation and independently authenticates operations.

        use std::cmp::Ordering;

        const MIN_MERGE: usize = 32;
        const INITIAL_GALLOP: i32 = 7;

        #[derive(Clone, Copy)]
        struct Run {
            start: usize,
            len: usize,
        }

        impl Run {
            fn end(self) -> usize {
                self.start + self.len
            }
        }

        /// First array/dispatch failure, or the sort's own comparison-contract failure.
        #[derive(Debug, PartialEq, Eq)]
        pub enum CheckedSortError<E> {
            Operation(E),
            ComparisonContract,
        }

        impl<E> From<E> for CheckedSortError<E> {
            fn from(error: E) -> Self {
                Self::Operation(error)
            }
        }

        /// Sort the current original array in place. The caller supplies its validated
        /// Java array length. `H::clone` must copy a header without invoking Java code.
        /// Read and write callbacks must finish their storage loans before returning.
        /// Prepare owns the Java Comparable cast, while compare owns the invocation
        /// (including its null receiver and bridge semantics).
        pub fn sort_reference_array<H: Clone, C, E>(
            length: usize,
            read: impl Fn(usize) -> Result<H, E>,
            write: impl Fn(usize, H) -> Result<(), E>,
            mut prepare: impl FnMut(&H) -> Result<C, E>,
            mut compare: impl FnMut(&C, &H) -> Result<Ordering, E>,
        ) -> Result<(), CheckedSortError<E>> {
            if length < 2 {
                return Ok(());
            }
            if length < MIN_MERGE {
                let run_end = make_initial_run_ascending(
                    0,
                    length,
                    &read,
                    &write,
                    &mut prepare,
                    &mut compare,
                )?;
                extend_run_by_binary_insertion(
                    0,
                    length,
                    run_end,
                    &read,
                    &write,
                    &mut prepare,
                    &mut compare,
                )?;
                return Ok(());
            }
            let min_run = minimum_run_length(length);
            let mut start = 0;
            let mut stack = Vec::new();
            let mut min_gallop = INITIAL_GALLOP;
            while start < length {
                let run_end = make_initial_run_ascending(
                    start,
                    length,
                    &read,
                    &write,
                    &mut prepare,
                    &mut compare,
                )?;
                let end = run_end.max(start + min_run.min(length - start));
                extend_run_by_binary_insertion(
                    start,
                    end,
                    run_end,
                    &read,
                    &write,
                    &mut prepare,
                    &mut compare,
                )?;
                stack.push(Run {
                    start,
                    len: end - start,
                });
                while let Some(index) = collapse_index(&stack) {
                    merge_at(
                        index,
                        &mut stack,
                        &read,
                        &write,
                        &mut prepare,
                        &mut compare,
                        &mut min_gallop,
                    )?;
                }
                start = end;
            }
            while stack.len() > 1 {
                let mut index = stack.len() - 2;
                if index > 0 && stack[index - 1].len < stack[index + 1].len {
                    index -= 1;
                }
                merge_at(
                    index,
                    &mut stack,
                    &read,
                    &write,
                    &mut prepare,
                    &mut compare,
                    &mut min_gallop,
                )?;
            }
            Ok(())
        }

        fn make_initial_run_ascending<H, C, E>(
            start: usize,
            end: usize,
            read: &impl Fn(usize) -> Result<H, E>,
            write: &impl Fn(usize, H) -> Result<(), E>,
            prepare_compare: &mut impl FnMut(&H) -> Result<C, E>,
            compare: &mut impl FnMut(&C, &H) -> Result<Ordering, E>,
        ) -> Result<usize, E> {
            if start + 1 == end {
                return Ok(end);
            }
            let mut less_than_previous = |index| {
                let receiver = prepare_compare(&read(index)?)?;
                Ok(compare(&receiver, &read(index - 1)?)?.is_lt())
            };
            let descending = less_than_previous(start + 1)?;
            let mut run_end = start + 2;
            while run_end < end && less_than_previous(run_end)? == descending {
                run_end += 1;
            }
            if descending {
                for offset in 0..(run_end - start) / 2 {
                    let left = start + offset;
                    let right = run_end - offset - 1;
                    let saved = read(left)?;
                    write(left, read(right)?)?;
                    write(right, saved)?;
                }
            }
            Ok(run_end)
        }

        fn extend_run_by_binary_insertion<H, C, E>(
            start: usize,
            end: usize,
            run_end: usize,
            read: &impl Fn(usize) -> Result<H, E>,
            write: &impl Fn(usize, H) -> Result<(), E>,
            prepare_compare: &mut impl FnMut(&H) -> Result<C, E>,
            compare: &mut impl FnMut(&C, &H) -> Result<Ordering, E>,
        ) -> Result<(), E> {
            for index in run_end.max(start + 1)..end {
                let pivot = read(index)?;
                let comparable_pivot = prepare_compare(&pivot)?;
                let mut left = start;
                let mut right = index;
                while left < right {
                    let middle = left + (right - left) / 2;
                    if compare(&comparable_pivot, &read(middle)?)?.is_lt() {
                        right = middle;
                    } else {
                        left = middle + 1;
                    }
                }
                // All comparisons precede the shift, and every successful pivot is
                // committed before the next comparison can observe the live array.
                for destination in (left + 1..=index).rev() {
                    write(destination, read(destination - 1)?)?;
                }
                write(left, pivot)?;
            }
            Ok(())
        }

        fn minimum_run_length(mut length: usize) -> usize {
            let mut discarded_one = 0;
            while length >= MIN_MERGE {
                discarded_one |= length & 1;
                length >>= 1;
            }
            length + discarded_one
        }

        fn collapse_index(stack: &[Run]) -> Option<usize> {
            let mut index = stack.len().checked_sub(2)?;
            let current = stack[index].len;
            let next = stack[index + 1].len;
            if (index > 0 && stack[index - 1].len <= current + next)
                || (index > 1 && stack[index - 2].len <= current + stack[index - 1].len)
            {
                if stack[index - 1].len < next {
                    index -= 1;
                }
                Some(index)
            } else {
                (current <= next).then_some(index)
            }
        }

        // Match the exponential probe order on each side of the initial hint. Equal
        // elements lie to the right for the lower bound and to the left for the upper bound.
        fn gallop<H, C, E>(
            key: &C,
            length: usize,
            hint: usize,
            upper: bool,
            read: impl Fn(usize) -> Result<H, E>,
            compare: &mut impl FnMut(&C, &H) -> Result<Ordering, E>,
        ) -> Result<usize, E> {
            let mut moves_right = |index| {
                let ordering = compare(key, &read(index)?)?;
                Ok(ordering == Ordering::Greater || (upper && ordering == Ordering::Equal))
            };
            let mut previous = 0;
            let mut offset = 1;
            let (mut low, mut high) = if moves_right(hint)? {
                let limit = length - hint;
                while offset < limit && moves_right(hint + offset)? {
                    previous = offset;
                    offset = offset.saturating_mul(2).saturating_add(1);
                }
                (hint + previous + 1, hint + offset.min(limit))
            } else {
                let limit = hint + 1;
                while offset < limit && !moves_right(hint - offset)? {
                    previous = offset;
                    offset = offset.saturating_mul(2).saturating_add(1);
                }
                (hint + 1 - offset.min(limit), hint - previous)
            };
            while low < high {
                let middle = low + (high - low) / 2;
                if moves_right(middle)? {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            Ok(high)
        }

        fn merge_at<H: Clone, C, E>(
            index: usize,
            stack: &mut Vec<Run>,
            read: &impl Fn(usize) -> Result<H, E>,
            write: &impl Fn(usize, H) -> Result<(), E>,
            prepare: &mut impl FnMut(&H) -> Result<C, E>,
            compare: &mut impl FnMut(&C, &H) -> Result<Ordering, E>,
            min_gallop: &mut i32,
        ) -> Result<(), CheckedSortError<E>> {
            let mut left = stack[index];
            let mut right = stack[index + 1];
            stack[index].len += right.len;
            stack.remove(index + 1);
            let first_right = prepare(&read(right.start)?)?;
            let start_shift = gallop(
                &first_right,
                left.len,
                0,
                true,
                |offset| read(left.start + offset),
                compare,
            )?;
            left.start += start_shift;
            left.len -= start_shift;
            if left.len == 0 {
                return Ok(());
            }
            let last_left = prepare(&read(left.end() - 1)?)?;
            right.len = gallop(
                &last_left,
                right.len,
                right.len - 1,
                false,
                |offset| read(right.start + offset),
                compare,
            )?;
            if right.len == 0 {
                return Ok(());
            }
            if left.len <= right.len {
                merge_low(left, right, read, write, prepare, compare, min_gallop)
            } else {
                merge_high(left, right, read, write, prepare, compare, min_gallop)
            }
        }

        fn copy_within<H, E>(
            start: usize,
            destination: usize,
            count: usize,
            read: &impl Fn(usize) -> Result<H, E>,
            write: &impl Fn(usize, H) -> Result<(), E>,
        ) -> Result<(), E> {
            if start < destination {
                for offset in (0..count).rev() {
                    write(destination + offset, read(start + offset)?)?;
                }
            } else {
                for offset in 0..count {
                    write(destination + offset, read(start + offset)?)?;
                }
            }
            Ok(())
        }

        fn write_buffer<H: Clone, E>(
            buffer: &[H],
            destination: usize,
            write: &impl Fn(usize, H) -> Result<(), E>,
        ) -> Result<(), E> {
            for (offset, value) in buffer.iter().cloned().enumerate() {
                write(destination + offset, value)?;
            }
            Ok(())
        }

        fn merge_low<H: Clone, C, E>(
            left: Run,
            right: Run,
            read: &impl Fn(usize) -> Result<H, E>,
            write: &impl Fn(usize, H) -> Result<(), E>,
            prepare: &mut impl FnMut(&H) -> Result<C, E>,
            compare: &mut impl FnMut(&C, &H) -> Result<Ordering, E>,
            min_gallop: &mut i32,
        ) -> Result<(), CheckedSortError<E>> {
            let buffer: Vec<H> = (left.start..left.end())
                .map(read)
                .collect::<Result<_, _>>()?;
            let (mut left_pos, mut right_pos, mut out) = (0, right.start, left.start);
            write(out, read(right_pos)?)?;
            right_pos += 1;
            out += 1;
            if right_pos == right.end() {
                write_buffer(&buffer, out, write)?;
                return Ok(());
            }
            let mut threshold = *min_gallop;
            if buffer.len() > 1 {
                'outer: loop {
                    let (mut left_wins, mut right_wins) = (0, 0);
                    loop {
                        let key = prepare(&read(right_pos)?)?;
                        if compare(&key, &buffer[left_pos])?.is_lt() {
                            write(out, read(right_pos)?)?;
                            right_pos += 1;
                            right_wins += 1;
                            left_wins = 0;
                            out += 1;
                            if right_pos == right.end() {
                                break 'outer;
                            }
                        } else {
                            write(out, buffer[left_pos].clone())?;
                            left_pos += 1;
                            left_wins += 1;
                            right_wins = 0;
                            out += 1;
                            if buffer.len() - left_pos == 1 {
                                break 'outer;
                            }
                        }
                        if (left_wins | right_wins) >= threshold {
                            break;
                        }
                    }
                    loop {
                        let key = prepare(&read(right_pos)?)?;
                        let left_count = gallop(
                            &key,
                            buffer.len() - left_pos,
                            0,
                            true,
                            |index| Ok(buffer[left_pos + index].clone()),
                            compare,
                        )?;
                        write_buffer(&buffer[left_pos..left_pos + left_count], out, write)?;
                        out += left_count;
                        left_pos += left_count;
                        if buffer.len() - left_pos <= 1 {
                            break 'outer;
                        }
                        write(out, read(right_pos)?)?;
                        out += 1;
                        right_pos += 1;
                        if right_pos == right.end() {
                            break 'outer;
                        }
                        let key = prepare(&buffer[left_pos])?;
                        let right_count = gallop(
                            &key,
                            right.end() - right_pos,
                            0,
                            false,
                            |index| read(right_pos + index),
                            compare,
                        )?;
                        copy_within(right_pos, out, right_count, read, write)?;
                        out += right_count;
                        right_pos += right_count;
                        if right_pos == right.end() {
                            break 'outer;
                        }
                        write(out, buffer[left_pos].clone())?;
                        out += 1;
                        left_pos += 1;
                        if buffer.len() - left_pos == 1 {
                            break 'outer;
                        }
                        threshold -= 1;
                        if left_count < INITIAL_GALLOP as usize
                            && right_count < INITIAL_GALLOP as usize
                        {
                            break;
                        }
                    }
                    threshold = threshold.max(0) + 2;
                }
                *min_gallop = threshold.max(1);
            }
            match buffer.len() - left_pos {
                0 => Err(CheckedSortError::ComparisonContract),
                1 => {
                    let tail = right.end() - right_pos;
                    copy_within(right_pos, out, tail, read, write)?;
                    write(out + tail, buffer[left_pos].clone())?;
                    Ok(())
                }
                _ => {
                    write_buffer(&buffer[left_pos..], out, write)?;
                    Ok(())
                }
            }
        }

        fn merge_high<H: Clone, C, E>(
            left: Run,
            right: Run,
            read: &impl Fn(usize) -> Result<H, E>,
            write: &impl Fn(usize, H) -> Result<(), E>,
            prepare: &mut impl FnMut(&H) -> Result<C, E>,
            compare: &mut impl FnMut(&C, &H) -> Result<Ordering, E>,
            min_gallop: &mut i32,
        ) -> Result<(), CheckedSortError<E>> {
            let buffer: Vec<H> = (right.start..right.end())
                .map(read)
                .collect::<Result<_, _>>()?;
            let (mut left_end, mut right_end, mut out_end) =
                (left.end() - 1, buffer.len(), right.end() - 1);
            write(out_end, read(left_end)?)?;
            if left_end == left.start {
                write_buffer(&buffer, out_end - right_end, write)?;
                return Ok(());
            }
            let mut threshold = *min_gallop;
            if right_end > 1 {
                'outer: loop {
                    let (mut left_wins, mut right_wins) = (0, 0);
                    loop {
                        let key = prepare(&buffer[right_end - 1])?;
                        if compare(&key, &read(left_end - 1)?)?.is_lt() {
                            left_end -= 1;
                            out_end -= 1;
                            write(out_end, read(left_end)?)?;
                            left_wins += 1;
                            right_wins = 0;
                            if left_end == left.start {
                                break 'outer;
                            }
                        } else {
                            right_end -= 1;
                            out_end -= 1;
                            write(out_end, buffer[right_end].clone())?;
                            right_wins += 1;
                            left_wins = 0;
                            if right_end == 1 {
                                break 'outer;
                            }
                        }
                        if (left_wins | right_wins) >= threshold {
                            break;
                        }
                    }
                    loop {
                        let key = prepare(&buffer[right_end - 1])?;
                        let left_len = left_end - left.start;
                        let left_count = left_len
                            - gallop(
                                &key,
                                left_len,
                                left_len - 1,
                                true,
                                |index| read(left.start + index),
                                compare,
                            )?;
                        left_end -= left_count;
                        out_end -= left_count;
                        copy_within(left_end, out_end, left_count, read, write)?;
                        if left_end == left.start {
                            break 'outer;
                        }
                        right_end -= 1;
                        out_end -= 1;
                        write(out_end, buffer[right_end].clone())?;
                        if right_end == 1 {
                            break 'outer;
                        }
                        let key = prepare(&read(left_end - 1)?)?;
                        let right_count = right_end
                            - gallop(
                                &key,
                                right_end,
                                right_end - 1,
                                false,
                                |index| Ok(buffer[index].clone()),
                                compare,
                            )?;
                        out_end -= right_count;
                        write_buffer(&buffer[right_end - right_count..right_end], out_end, write)?;
                        right_end -= right_count;
                        if right_end <= 1 {
                            break 'outer;
                        }
                        left_end -= 1;
                        out_end -= 1;
                        write(out_end, read(left_end)?)?;
                        if left_end == left.start {
                            break 'outer;
                        }
                        threshold -= 1;
                        if left_count < INITIAL_GALLOP as usize
                            && right_count < INITIAL_GALLOP as usize
                        {
                            break;
                        }
                    }
                    threshold = threshold.max(0) + 2;
                }
                *min_gallop = threshold.max(1);
            }
            match right_end {
                0 => Err(CheckedSortError::ComparisonContract),
                1 => {
                    let tail = left_end - left.start;
                    copy_within(left.start, out_end - tail, tail, read, write)?;
                    write(out_end - tail - 1, buffer[0].clone())?;
                    Ok(())
                }
                _ => {
                    write_buffer(&buffer[..right_end], out_end - right_end, write)?;
                    Ok(())
                }
            }
        }
    }

    use java_reference_array_timsort::CheckedSortError;
    let read = |index: usize| {
        let value = array.get_result(index as i32)?;
        Ok(value.map(|value| {
            java_natural_sort_reference_slot(value.as_ref()).expect(
                "unsupported natural array order: element lacks its original reference header",
            )
        }))
    };
    let write = |index: usize, value: Option<JavaErasedValue>| {
        array.set_result(
            index as i32,
            value.map(|item| Box::new(item) as Box<dyn std::any::Any>),
        )
    };
    java_reference_array_timsort::sort_reference_array(
        array.length() as usize,
        read,
        write,
        java_prepare_natural_order_receiver,
        java_natural_order_compare,
    )
    .map_err(|error| match error {
        CheckedSortError::Operation(error) => error,
        CheckedSortError::ComparisonContract => JavaException::new(
            "IllegalArgumentException",
            "Comparison method violates its general contract!",
        ),
    })
}
