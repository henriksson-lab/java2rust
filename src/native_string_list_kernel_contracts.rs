//! Kernel contracts using the real emitted native String representation.
#[test]
fn native_string_list_snapshot_kernel_preserves_null_order_utf16_and_headers() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let translated = crate::translate_source_with_facts(
        "class StringListKernelAnchor { static String keep(String value) { return value; } }",
        &facts,
    );
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    assert!(
        translated.rust.contains("pub struct JavaUtf16String"),
        "must test real emitted native String, not a replacement stub"
    );
    let kernel = if translated
        .rust
        .contains("pub fn java_native_string_list_snapshot_equals(")
    {
        ""
    } else {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/java_native_string_list_equals.rs"
        ))
    };
    let body = r#"
mod string_list_kernel_probe {
    use super::*;
    fn header(units: &[u16]) -> JavaString { JavaString::from_units(units.to_vec()) }
    pub fn run() {
        let a = header(&[97]);
        let same_content = header(&[97]);
        assert!(!a.java_identity_eq(&same_content), "distinct headers are deliberate");
        let alias = a.clone();
        let left = vec![Some(a.clone()), None, Some(header(&[0xd800, 0, 0xdc00]))];
        let right = vec![Some(same_content.clone()), None, Some(header(&[0xd800, 0, 0xdc00]))];
        assert!(java_native_string_list_snapshot_equals(&left, &right));
        assert!(java_native_string_list_snapshot_equals(&[], &[]));
        assert!(java_native_string_list_snapshot_equals(&[None], &[None]));
        assert!(!java_native_string_list_snapshot_equals(&left, &right[..2]));
        assert!(!java_native_string_list_snapshot_equals(&[Some(a.clone())], &[None]));
        assert!(!java_native_string_list_snapshot_equals(&[None], &[Some(a.clone())]));
        assert!(!java_native_string_list_snapshot_equals(
            &[Some(a.clone()), None], &[None, Some(a.clone())]));
        // Lone high/low surrogates must stay distinct from each other and U+FFFD.
        for other in [vec![0xdc00], vec![0xfffd], vec![0xd801]] {
            assert!(!java_native_string_list_snapshot_equals(
                &[Some(header(&[0xd800]))], &[Some(header(&other))]));
        }
        assert!(!java_native_string_list_snapshot_equals(
            &[Some(header(&[0xd83d, 0xde00]))], &[Some(header(&[0xfffd]))]));
        assert!(a.java_identity_eq(&alias));
        assert!(left[0].as_ref().unwrap().java_identity_eq(&a));
        assert!(right[0].as_ref().unwrap().java_identity_eq(&same_content));
        assert_eq!(left[2].as_ref().unwrap().units(), &[0xd800, 0, 0xdc00]);
    }
}
fn main() {
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    unsafe {
        std::env::set_var("PATH", "");
        std::env::set_var("JAVA_HOME", "/__string_list_kernel_no_jvm__");
    }
    string_list_kernel_probe::run();
}
"#;
    let source = format!("{}\n{kernel}\n{body}", translated.rust);
    let root = std::env::temp_dir().join(format!(
        "native_string_list_kernel_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("probe.rs");
    let binary = root.join("probe");
    std::fs::write(&path, source).unwrap();
    let mut libraries = Vec::new();
    for bundle in translated.runtime_bundles() {
        let export = root.join(format!("runtime-bundle-{}", bundle.name()));
        bundle.write_to(&export).unwrap();
        let name = bundle.cargo_package_name().replace('-', "_");
        let library = root.join(format!("lib{name}.rlib"));
        let compiled = std::process::Command::new("rustc")
            .args(["--edition=2024", "--crate-type=rlib", "--crate-name"])
            .arg(&name)
            .args([
                "-C",
                "debuginfo=0",
                "-C",
                "debug-assertions=on",
                "-C",
                "overflow-checks=on",
            ])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs"))
            .arg("-o")
            .arg(&library)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}; retained {}",
            String::from_utf8_lossy(&compiled.stderr),
            root.display()
        );
        libraries.push((name, library));
    }
    let mut command = std::process::Command::new("rustc");
    command
        .args([
            "--edition=2024",
            "--crate-name",
            "native_string_list_kernel_probe",
            "-C",
            "debuginfo=0",
            "-C",
            "debug-assertions=on",
            "-C",
            "overflow-checks=on",
        ])
        .arg(&path)
        .arg("-o")
        .arg(&binary);
    for (name, library) in libraries {
        command
            .arg("--extern")
            .arg(format!("{name}={}", library.display()));
    }
    let compiled = command.output().unwrap();
    assert!(
        compiled.status.success(),
        "{}; retained {}",
        String::from_utf8_lossy(&compiled.stderr),
        root.display()
    );
    let run = std::process::Command::new(&binary)
        .env("RUST_MIN_STACK", "8388608")
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}; retained {}",
        String::from_utf8_lossy(&run.stderr),
        root.display()
    );
    std::fs::remove_dir_all(root).unwrap();
}
