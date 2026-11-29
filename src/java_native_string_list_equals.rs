/// Compare snapshots admitted as nullable default-JDK String headers.
/// Collection owners and their loans stay outside this leaf kernel.
pub fn java_native_string_list_snapshot_equals(
    left: &[Option<JavaString>],
    right: &[Option<JavaString>],
) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| match (left, right) {
                (None, None) => true,
                (Some(left), Some(right)) => left.units() == right.units(),
                _ => false,
            })
}
