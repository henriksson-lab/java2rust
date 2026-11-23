// Preserve native validation's original UTF-16 input and diagnostic fields.
fn java_nio_path_error(error: java_default_unix_path_core::JavaUnixPathError) -> JavaException {
    use java_default_unix_path_core::JavaUnixPathError;
    match error {
        JavaUnixPathError::NullFirst =>
            JavaException::from_constructor("NullPointerException", None, None),
        JavaUnixPathError::NullMoreArray => JavaException::new("NullPointerException",
            "Cannot read the array length because \"more\" is null"),
        JavaUnixPathError::NullSegment { .. } => JavaException::new("NullPointerException",
            "Cannot invoke \"String.isEmpty()\" because \"segment\" is null"),
        JavaUnixPathError::InvalidPath(error) =>
            JavaException::from_invalid_path_units(error.input, error.reason, error.index),
        JavaUnixPathError::InvalidNameIndex { .. }
            | JavaUnixPathError::InvalidSubpath { .. } =>
            JavaException::from_constructor("IllegalArgumentException", None, None),
        JavaUnixPathError::DifferentFileSystem =>
            JavaException::from_constructor("ProviderMismatchException", None, None),
        JavaUnixPathError::InvalidDefaultDirectory =>
            panic!("unsupported default Unix filesystem directory"),
    }
}
