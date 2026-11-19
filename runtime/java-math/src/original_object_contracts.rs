use super::*;

const INTEGERS: &[&str] = &[
    "0", "1", "-1", "127", "-128", "4294967295", "4294967296",
    "18446744073709551615", "-18446744073709551615", "18446745173221179393",
    "123456789012345678901234567890123456789012345678901234567890",
];
const DECIMALS: &[&str] = &[
    "0", "0.00", "1.0", "1.00", "-12345.67890", "1E+12", "-1E-12",
    "18446744073709551615.123456789", "-123456789012345678901234567890.00001",
    "-123.99", "4294967296.75", "-9223372036854775809.9", "1E+100", "1E-100", "0E+100",
];

#[test]
fn immutable_original_owner_exports_retain_birth_identity_and_scale_sensitive_values() {
    let integer = BigInteger::new("4294967296".encode_utf16().collect::<Vec<_>>()).unwrap();
    let original = integer.java_original_reference();
    let identity = integer.java_reference_identity();
    assert_eq!(identity, original.java_reference_identity());
    assert_eq!(identity, integer.java_sync_original_reference().java_reference_identity());
    assert_eq!(identity, integer.clone().java_reference_identity());
    assert!(!identity.is_null());
    let equal = BigInteger::new("4294967296".encode_utf16().collect::<Vec<_>>()).unwrap();
    assert_ne!(identity, equal.java_reference_identity());
    assert!(original.java_object_equals(Some(&equal)));
    assert!(!original.java_object_equals(None));
    assert_eq!(original.java_object_hash_code(), 31);
    drop(integer);
    assert_eq!(original.java_reference_identity(), identity, "export owns original allocation");
    assert_eq!(String::from_utf16(&original.java_object_to_string_utf16()).unwrap(), "4294967296");
    assert_eq!(original.java_original_class_name(), "java.math.BigInteger");
    assert!(original.java_original_class_parents().contains(&"java.lang.Number"));
    assert_eq!(BigInteger::value_of(1).java_reference_identity(), BigInteger::value_of(1).java_reference_identity());

    let decimal = BigDecimal::new("1.0").unwrap();
    let copy = decimal.java_original_reference();
    let different_scale = BigDecimal::new("1.00").unwrap();
    let equal_decimal = BigDecimal::new("1.0").unwrap();
    assert_eq!(decimal.java_reference_identity(), copy.java_reference_identity());
    assert_eq!(decimal.java_reference_identity(), decimal.java_sync_original_reference().java_reference_identity());
    assert_ne!(decimal.java_reference_identity(), equal_decimal.java_reference_identity());
    assert!(decimal.java_object_equals(Some(&equal_decimal)));
    assert!(!decimal.java_object_equals(Some(&different_scale)));
    assert!(!decimal.java_object_equals(None));
    assert_eq!(decimal.java_object_hash_code(), 311);
    assert_eq!(different_scale.java_object_hash_code(), 3102);
    assert_eq!(decimal.java_original_class_name(), "java.math.BigDecimal");
    assert!(decimal.java_original_class_parents().contains(&"java.io.Serializable"));
}

#[test]
fn original_object_operations_match_independent_jdk19_oracle() {
    use std::fmt::Write;
    use std::process::Command;
    let directory = std::env::temp_dir().join(format!("java_math_original_object_{}_{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&directory).unwrap();
    let source = directory.join("BigMathOriginalObjectOracle.java");
    std::fs::write(&source, include_str!("../tests/fixtures/BigMathOriginalObjectOracle.java")).unwrap();
    let javac = Command::new("/usr/lib/jvm/java-19-openjdk-amd64/bin/javac")
        .arg("-encoding").arg("UTF-8").arg("-d").arg(&directory).arg(&source).output().expect("established JDK19 javac");
    assert!(javac.status.success(), "{}", String::from_utf8_lossy(&javac.stderr));
    let java = Command::new("/usr/lib/jvm/java-19-openjdk-amd64/bin/java")
        .arg("-cp").arg(&directory).arg("BigMathOriginalObjectOracle").output().expect("established JDK19 java");
    assert!(java.status.success(), "{}", String::from_utf8_lossy(&java.stderr));
    let mut actual = String::new();
    macro_rules! row {
        ($kind:literal, $input:expr, $value:expr, $equal:expr) => {{
            let value = $value; let equal = $equal;
            let alias = value.java_original_reference();
            let parents = value.java_original_class_parents();
            writeln!(&mut actual, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                $kind, $input, String::from_utf16(&value.java_object_to_string_utf16()).unwrap(),
                value.java_object_hash_code(), value.java_object_equals(Some(&equal)), value.java_object_equals(None),
                value.java_reference_identity() == alias.java_reference_identity(),
                value.java_reference_identity() == equal.java_reference_identity(), value.java_original_class_name(),
                parents.contains(&"java.lang.Number"), parents.contains(&"java.lang.Object"),
                parents.contains(&"java.io.Serializable"), parents.contains(&"java.lang.Comparable"),
                value.java_number_int_value(), value.java_number_long_value(),
                value.java_number_float_value().to_bits(), value.java_number_double_value().to_bits()).unwrap();
        }};
    }
    for text in INTEGERS {
        let input = text.encode_utf16().collect::<Vec<_>>();
        row!("I", text, BigInteger::new(input.clone()).unwrap(), BigInteger::new(input).unwrap());
    }
    for text in DECIMALS {
        row!("D", text, BigDecimal::new(*text).unwrap(), BigDecimal::new(*text).unwrap());
    }
    let first = BigDecimal::new("1.0").unwrap(); let second = BigDecimal::new("1.00").unwrap();
    writeln!(&mut actual, "scale\t{}\t{}\t{}", first.java_object_equals(Some(&second)), first.java_object_hash_code(), second.java_object_hash_code()).unwrap();
    assert_eq!(actual, String::from_utf8(java.stdout).unwrap());
    std::fs::remove_dir_all(directory).unwrap();
}


#[test]
fn number_integral_exports_truncate_fraction_and_wrap_without_scale_powers() {
    for (text, int, long) in [
        ("-123.99", -123, -123),
        ("4294967296.75", 0, 4294967296),
        ("-9223372036854775809.9", -1, i64::MAX),
        ("1E+100", 0, 0), ("1E-100", 0, 0), ("0E+100", 0, 0),
    ] {
        let value = BigDecimal::new(text).unwrap();
        let identity = value.java_reference_identity();
        assert_eq!(value.java_number_int_value(), int, "{text}");
        assert_eq!(value.java_number_long_value(), long, "{text}");
        assert_eq!(value.java_reference_identity(), identity, "conversion preserves original owner");
    }
    // These two integral-only scale bounds verify bounded work; they do not
    // add elementary-function/float rounding compatibility requirements.
    for scale in [i32::MIN, i32::MAX] {
        for coefficient in [0, 1, -1] {
            let value = BigDecimal::from_parts(BigInt::from(coefficient), scale);
            assert_eq!(value.java_number_int_value(), 0);
            assert_eq!(value.java_number_long_value(), 0);
        }
    }
    let halfway = BigInteger::new("18446745173221179393".encode_utf16().collect::<Vec<_>>()).unwrap();
    assert_ne!(halfway.java_number_float_value(), halfway.java_number_double_value() as f32,
        "direct binary32 conversion avoids double rounding");
}
