/// Fresh default-charset byte array for the pinned JDK19 UTF-8 environment.
/// Finalizing the snapshot replaces a trailing isolated high surrogate.
pub fn java_string_get_bytes(
    value: impl JavaTextView,
) -> std::sync::Arc<std::sync::Mutex<Vec<i8>>> {
    let mut encoder = JavaUtf8Encoder::default();
    let mut bytes = encoder.encode(value.java_text_view().units());
    bytes.extend(encoder.finish());
    std::sync::Arc::new(std::sync::Mutex::new(
        bytes.into_iter().map(|byte| byte as i8).collect(),
    ))
}
