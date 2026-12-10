/// Collect an authenticated, nonnullable String identity key and boxed
/// Integer value. Both are final classes with pure equality and display.
pub fn java_collect_string_integer_map_result(
    pairs: impl Iterator<Item = Result<(JavaString, JavaBoxedInteger), JavaException>>,
) -> Result<std::collections::HashMap<JavaString, JavaBoxedInteger>, JavaException> {
    use std::collections::hash_map::Entry;

    let mut result = std::collections::HashMap::<JavaString, JavaBoxedInteger>::new();
    for pair in pairs {
        let (key, value) = pair?;
        match result.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(value);
            }
            Entry::Occupied(slot) => {
                // Equal String keys have identical UTF-16 contents. Retain the
                // code units, including any unpaired surrogates, in the message.
                let mut message = JavaUtf16::from_scalar("Duplicate key ");
                message.push_text(slot.key().payload());
                message.push_text(&JavaUtf16::from_scalar(&format!(
                    " (attempted merging values {} and {})",
                    slot.get().java_numeric_text(),
                    value.java_numeric_text(),
                )));
                return Err(JavaException::new("java.lang.IllegalStateException", JavaString::from_payload(message)));
            }
        }
    }
    Ok(result)
}
