// Preserve native validation's original UTF-16 input and diagnostic fields.
fn java_nio_path_error(error: java_default_unix_path_core::JavaUnixPathError) -> JavaException {
    java_nio_path_error_with_original_input(error,None)
}

fn java_nio_path_error_with_original_input(error: java_default_unix_path_core::JavaUnixPathError,
    original_input: Option<JavaFilePathString>) -> JavaException
{
    use java_default_unix_path_core::JavaUnixPathError;
    match error {
        JavaUnixPathError::NullFirst =>
            JavaException::from_constructor("NullPointerException", None, None),
        JavaUnixPathError::NullMoreArray => JavaException::new("NullPointerException",
            "Cannot read the array length because \"more\" is null"),
        JavaUnixPathError::NullSegment { .. } => JavaException::new("NullPointerException",
            "Cannot invoke \"String.isEmpty()\" because \"segment\" is null"),
        JavaUnixPathError::InvalidPath(error) => {
            let input=original_input.filter(|original|java_file_units(original)==error.input)
                .map(Into::into).unwrap_or_else(||
                    java_exception_text_from_utf16(JavaUtf16::from_units(error.input)));
            let reason=match error.reason {
                "Nul character not allowed"=>java_exception_text_literal("Nul character not allowed"),
                "Malformed input or input contains unmappable characters"=>
                    java_exception_text_literal("Malformed input or input contains unmappable characters"),
                reason=>java_exception_text_from_utf16(JavaUtf16::from_scalar(reason)),
            };
            JavaException::from_invalid_path(input,reason,error.index)
        },
        JavaUnixPathError::InvalidNameIndex { .. }
            | JavaUnixPathError::InvalidSubpath { .. } =>
            JavaException::from_constructor("IllegalArgumentException", None, None),
        JavaUnixPathError::DifferentFileSystem =>
            JavaException::from_constructor("ProviderMismatchException", None, None),
        JavaUnixPathError::InvalidDefaultDirectory =>
            panic!("unsupported default Unix filesystem directory"),
    }
}
