use super::*;
fn virtual_unit(name: &str, source: &str) -> SourceUnit {
    SourceUnit {
        path: PathBuf::from(name),
        source: Arc::from(source),
        bytes: Arc::from(source.as_bytes()),
        encoding: SourceEncoding::Utf8,
    }
}
fn generated(rendered: &Rendered, name: &str) -> String {
    rendered
        .sources
        .iter()
        .find(|unit| unit.relative_path.ends_with(name))
        .unwrap()
        .text
        .to_string()
}
#[test]
fn original_headers_generics_modifiers_nesting_and_abstract_surface_survive() {
    let source = include_str!("../tests/fixtures/jvm_scaffold/Headers.java");
    let rendered = render(&[virtual_unit("Headers.java", source)], None).unwrap();
    let text = generated(&rendered, "Headers.java");
    for header in [
        "public class Headers<T extends Number>",
        "private volatile int argCount",
        "public synchronized <U extends CharSequence> U echo(final U value) throws IllegalArgumentException",
        "public static final class Nested implements java.util.function.Supplier<String>",
        "default T apply(T value)",
        "T abstractApply(T value);",
    ] {
        assert!(text.contains(header), "{header}\n{text}");
    }
    assert!(!text.contains("return 9137"));
    assert!(!text.contains("ORIGINAL_ALGORITHM_MUST_DISAPPEAR"));
    assert!(!text.contains("return argCount"));
    assert!(!text.contains("native U echo"));
    assert!(text.contains("return (U)(java2rust.generated.SourceBridge.invoke("));
    assert!(text.contains("new java.lang.Object[]{value}"));
    assert!(rendered.callbacks.iter().all(|callback| {
        rendered
            .frontiers
            .contains(&Frontier::UnboundCallback(callback.id()))
    }));
    assert!(
        rendered
            .callbacks
            .iter()
            .any(|callback| callback.owner().original_name() == "Nested")
    );
}
#[test]
fn constants_retain_only_scalar_literal_proof_and_mutable_arrays_are_callbacks() {
    let source = include_str!("../tests/fixtures/jvm_scaffold/Headers.java");
    let rendered = render(&[virtual_unit("Headers.java", source)], None).unwrap();
    let text = generated(&rendered, "Headers.java");
    assert!(text.contains("private static final int LIMIT = -2;"));
    assert!(text.contains("private static final String TEXT = \"constant\";"));
    assert!(!text.contains("EXTRA = {'?', '@'}"));
    assert!(!text.contains("new ArrayList<>"));
    let fields = rendered
        .callbacks
        .iter()
        .filter(|callback| callback.kind() == CallbackKind::FieldInitializerRhs)
        .collect::<Vec<_>>();
    assert_eq!(fields.len(), 3);
    assert!(
        fields
            .iter()
            .any(|callback| &source[callback.original_range()] == "{'?', '@'}")
    );
    assert!(
        fields
            .iter()
            .any(|callback| callback.java_result_type() == "List<T>")
    );
    assert!(
        fields
            .iter()
            .all(|callback| callback.parameter_names().is_empty())
    );
}
#[test]
fn unicode_escape_header_and_constant_spelling_are_not_normalized_by_rewrites() {
    let source = r#"class Escaped {static final String TEXT="\uu0041"; public java.lang.String écho(java.lang.String value){return "DROP_ORIGINAL";}}"#;
    let rendered = render(&[virtual_unit("Escaped.java", source)], None).unwrap();
    let text = generated(&rendered, "Escaped.java");
    assert!(text.contains("java.lang.String écho(java.lang.String value)"));
    assert!(!text.contains("DROP_ORIGINAL"));
    // Constant spelling is retained if it has literal proof, never decoded and
    // rendered back through a lossy String or arbitrary Unicode normalization.
    assert!(text.contains(r#"static final String TEXT="\uu0041";"#));
}
#[test]
fn escaped_identifier_remains_an_explicit_original_frontend_boundary() {
    let source = r#"class Escaped { public java.lang.String \uu0065cho(java.lang.String value){return value;} }"#;
    let parsed = crate::parser::parse_java_source(source);
    assert!(
        parsed.diagnostics.has_errors(),
        "escaped identifiers are not yet accepted by the original frontend"
    );
    let result = render(&[virtual_unit("Escaped.java", source)], None);
    assert!(
        matches!(result, Err(ref error) if error == "scaffold original parse failed"),
        "unsupported original syntax must never be emitted"
    );
}

#[test]
fn unsupported_kinds_duplicate_owners_and_bridge_qualifier_shadows_decline() {
    for source in [
        "enum E {A}",
        "record E(int value) {}",
        "@interface E {}",
        "class E {int java2rust;int read(){return java2rust;}}",
    ] {
        assert!(
            render(&[virtual_unit("E.java", source)], None).is_err(),
            "{source}"
        );
    }
    assert!(
        render(
            &[
                virtual_unit("A.java", "class A {}"),
                virtual_unit("Again.java", "class A {}")
            ],
            None
        )
        .is_err()
    );
}
#[test]
fn constructor_metadata_requires_actual_owned_edge_not_raw_arity_or_spelling() {
    let source = include_str!("../tests/fixtures/jvm_scaffold/Constructors.java");
    let error = match render(&[virtual_unit("Constructors.java", source)], None) {
        Ok(_) => panic!("raw source cannot select constructor"),
        Err(error) => error,
    };
    assert!(error.contains("owned original selection"), "{error}");
}
#[test]
fn exact_descriptor_formals_never_guess_nested_dollar_names() {
    let mut names = BTreeMap::new();
    names.insert("fixture.Outer$Inner".into(), "fixture.Outer.Inner".into());
    assert_eq!(
        descriptor_parameters("(ILjava/lang/String;[C)V", &names).unwrap(),
        ["int", "java.lang.String", "char[]"]
    );
    assert_eq!(
        descriptor_parameters("(Lfixture/Outer$Inner;)V", &names).unwrap(),
        ["fixture.Outer.Inner"]
    );
    assert!(descriptor_parameters("(Lforeign/Outer$Inner;)V", &names).is_err());
    assert!(descriptor_parameters("(I)Ljava/lang/Object;", &names).is_err());
}

fn scratch() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "java2rust-scaffold-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    root
}
fn owned(units: &[PathBuf], workspace: PathBuf) -> Arc<VerifiedOriginalEnvironment> {
    Arc::new(
        VerifiedOriginalEnvironment::analyze(
            &crate::original_java_authority::OwnedOriginalAnalysisRequest {
                jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
                source_files: units.to_vec(),
                encoding: crate::original_java_authority::OriginalEncoding::Utf8,
                workspace,
            },
        )
        .unwrap(),
    )
}
#[test]
#[ignore = "requires pinned JDK19; guarded metadata-only javac, no callback execution"]
fn owned_constructor_callbacks_compile_without_original_algorithms_and_keep_final_store_order() {
    let root = scratch();
    let input = root.join("Constructors.java");
    std::fs::write(
        &input,
        include_str!("../tests/fixtures/jvm_scaffold/Constructors.java"),
    )
    .unwrap();
    let environment = owned(std::slice::from_ref(&input), root.join("analysis"));
    let units = [SourceUnit::read(&input, SourceEncoding::Utf8).unwrap()];
    let planned = plan(environment, &units).unwrap();
    let source = planned
        .sources()
        .iter()
        .find(|source| source.relative_path().ends_with("Constructors.java"))
        .unwrap()
        .text();
    assert!(!source.contains("createMessage(messages)"));
    assert!(!source.contains("after = 3"));
    assert!(!source.contains("return 7"));
    assert!(source.find("this.key =").unwrap() < source.find("this.tail =").unwrap());
    assert_eq!(
        planned
            .callbacks()
            .iter()
            .filter(|c| c.kind() == CallbackKind::FieldInitializerRhs)
            .count(),
        1,
        "declaration initializer must not also be emitted in ctor body"
    );
    assert!(
        planned
            .frontiers()
            .iter()
            .any(|f| matches!(f, Frontier::ConstructorArgumentState(_)))
    );
    let closure = compile_headers(
        &planned,
        &JavacRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            workspace: root.join("headers"),
            classpath: vec![],
        },
    )
    .unwrap();
    assert!(closure.class_bytes("fixture.Constructors").is_some());
    assert!(closure.class_bytes("fixture.MessageException").is_some());
    assert!(!closure.plan().frontiers().is_empty());
}
#[test]
#[ignore = "requires explicit untouched Commons CLI1.9.0 checkout and pinned JDK19"]
fn actual_cli_complete_header_closure_is_metadata_only_with_every_body_unbound() {
    let checkout = PathBuf::from(
        std::env::var_os("JAVA2RUST_COMMONS_CLI_SOURCE").expect("explicit pinned CLI source"),
    );
    let directory = checkout.join("src/main/java/org/apache/commons/cli");
    let mut files = std::fs::read_dir(&directory)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("java"))
        .collect::<Vec<_>>();
    files.sort();
    assert_eq!(files.len(), 26);
    let root = scratch();
    let environment = owned(&files, root.join("analysis"));
    let units = files
        .iter()
        .map(|p| SourceUnit::read(p, SourceEncoding::Utf8).unwrap())
        .collect::<Vec<_>>();
    let planned = plan(environment, &units).unwrap();
    let closure = compile_headers(
        &planned,
        &JavacRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            workspace: root.join("headers"),
            classpath: vec![],
        },
    )
    .unwrap();
    assert_eq!(
        closure.classes().len(),
        32,
        "31 named CLI types plus external Bridge"
    );
    for name in [
        "Option",
        "Option$Builder",
        "Converter",
        "DeprecatedAttributes",
        "DeprecatedAttributes$Builder",
        "OptionValidator",
    ] {
        assert!(
            closure
                .class_bytes(&format!("org.apache.commons.cli.{name}"))
                .is_some()
        );
    }
    assert!(closure.plan().callbacks().len() > 100);
    assert!(closure.plan().callbacks().iter().all(|c| {
        closure
            .plan()
            .frontiers()
            .contains(&Frontier::UnboundCallback(c.id()))
    }));
}
