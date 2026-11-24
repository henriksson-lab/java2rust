#[test]
fn shared_initialization_runtime_uses_actual_throwable_and_text_support() {
    for managed in [false, true] {
        let output = {
            let mut facts = crate::stdlib::rust_stdlib_signature_facts();
            facts.java_string_identity_representation = managed;
            let source = r#"class ClassInitializationTextAnchor {
                    static String text(String value){return value;}
                    static Throwable failure(){return new java.lang.Exception("anchor");}
                }"#;
            let output = if managed {
                // The maintained public pipeline selects lossless text.
                crate::translate_source_with_facts(source, &facts)
            } else {
                // Exercise the real legacy/component renderer explicitly.
                // The public semantic pipeline selects managed text even if
                // the supplied flag is false; it is not a scalar profile API.
                let parsed = crate::parser::parse_java_source(source);
                assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
                let resolved = crate::resolve::resolve_program_with_source_program_and_facts(
                    &parsed.program, parsed.diagnostics, &parsed.program, &facts);
                assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
                facts.extend_from(resolved.facts);
                facts.java_string_identity_representation = false;
                let lowered = crate::lower::lower_program_with_facts(
                    &resolved.program, resolved.diagnostics, &facts);
                crate::Translation {
                    rust: crate::emit::emit_file(lowered.file()),
                    diagnostics: lowered.diagnostics().clone(),
                }
            };
            assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
            output
        };
        let mut runtime = output.rust.clone();
        assert!(runtime.contains(if managed { "pub type JavaExceptionText = JavaString;" }
            else { "pub type JavaExceptionText = String;" }), "requested text support domain must remain explicit");
        if !runtime.contains("pub struct JavaClassInitializationState") {
            runtime.push_str(include_str!("java_class_initialization_state.rs"));
        }
        runtime.push_str("\nmod class_initialization_runtime_probe {\n");
        runtime.push_str(include_str!("java_class_initialization_state_runtime_tests.rs"));
        if managed { runtime.push_str("\n#[test] fn lossless_runtime_diagnostic(){lossless_diagnostic();}\n"); }
        runtime.push_str("\n}\n");
        let root = std::env::temp_dir().join(format!("class_init_runtime_{}_{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("probe.rs"); let binary = root.join("probe");
        std::fs::write(&source, runtime).unwrap();
        let mut libraries = Vec::new();
        for bundle in output.runtime_bundles() {
            let export = root.join(format!("runtime-bundle-{}", bundle.name())); bundle.write_to(&export).unwrap();
            let name = bundle.cargo_package_name().replace('-', "_"); let library = root.join(format!("lib{name}.rlib"));
            let compiled = std::process::Command::new("rustc").args(["--edition=2024", "--crate-type=rlib", "--crate-name"]).arg(&name)
                .args(["-C", "debuginfo=0", "-C", "debug-assertions=on", "-C", "overflow-checks=on"])
                .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
            assert!(compiled.status.success(), "{}; retained {}", String::from_utf8_lossy(&compiled.stderr), root.display());
            libraries.push((name, library));
        }
        let mut command = std::process::Command::new("rustc");
        command.args(["--edition=2024", "--test", "--crate-name", "class_initialization_runtime_probe", "-C", "debuginfo=0", "-C", "debug-assertions=on", "-C", "overflow-checks=on"])
            .arg(&source).arg("-o").arg(&binary);
        for (name, library) in libraries { command.arg("--extern").arg(format!("{name}={}", library.display())); }
        let compiled = command.output().unwrap();
        assert!(compiled.status.success(), "{}; retained {}", String::from_utf8_lossy(&compiled.stderr), root.display());
        let run = std::process::Command::new(&binary).env("RUST_MIN_STACK", "8388608").output().unwrap();
        assert!(run.status.success(), "{}\n{}; RUST_MIN_STACK=8388608; retained {}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr), root.display());
        std::fs::remove_dir_all(root).unwrap();
    }
}
