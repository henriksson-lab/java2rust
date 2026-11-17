use super::*;

#[test]
fn class_chain_equals_ignores_abstract_interface_redeclaration_but_not_class_override() {
    let source = r#"class ComparatorProof {
        static class Identity implements java.util.Comparator<String> {
            public int compare(String left, String right) { return left.compareTo(right); }
        }
        static class Base { public boolean equals(Object other) { return true; } }
        static class Inherited extends Base implements java.util.Comparator<String> {
            public int compare(String left, String right) { return left.compareTo(right); }
        }
        static class Override implements java.util.Comparator<String> {
            public int compare(String left, String right) { return left.compareTo(right); }
            public boolean equals(Object other) { return other == this; }
        }
        static class Overload implements java.util.Comparator<String> {
            public int compare(String left, String right) { return left.compareTo(right); }
            public boolean equals(String other) { return true; }
        }
        abstract static class Abstract extends Base implements java.util.Comparator<String> {
            public abstract boolean equals(Object other);
        }
        static class Native extends Base implements java.util.Comparator<String> {
            public int compare(String left, String right) { return left.compareTo(right); }
            public native boolean equals(Object other);
        }
        static class Unavailable extends java.util.Date implements java.util.Comparator<String> {
            public int compare(String left, String right) { return left.compareTo(right); }
        }
        interface InterfaceOnly extends java.util.Comparator<String> { }
    }"#;
    let root = std::env::temp_dir().join(format!("java2rust-comparator-class-equals-{}",
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("ComparatorProof.java");
    std::fs::write(&path, source).unwrap();
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![path.clone()],
        encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap());
    let context = environment.object_equals_context(&[(path, &parsed)]).unwrap();
    let nested = |name: &str| parsed.program.types[0].members.iter().find_map(|member|
        if let crate::java_ir::Member::Type(ty) = member { (ty.name == name).then_some(ty) } else { None }).unwrap();
    for name in ["Identity", "Overload"] {
        assert_eq!(context.dispatch_for_type(nested(name)), Some(&VerifiedObjectEqualsDispatch::ObjectIdentity),
            "only the actual class-chain Object implementation authorizes identity: {name}");
    }
    for (name, selected_owner) in [("Inherited", "Base"), ("Override", "Override")] {
        let Some(VerifiedObjectEqualsDispatch::Source { declaration }) = context.dispatch_for_type(nested(name)) else {
            panic!("actual class override must retain its original declaration: {name}");
        };
        let method = nested(selected_owner).members.iter().find_map(|member|
            if let crate::java_ir::Member::Method(method) = member { (method.name == "equals").then_some(method) } else { None }).unwrap();
        assert!(VerifiedObjectEqualsContext::source_method_matches(declaration, method));
    }
    for name in ["Abstract", "Native", "Unavailable", "InterfaceOnly"] {
        assert!(context.dispatch_for_type(nested(name)).is_none(), "no concrete class implementation: {name}");
    }
    for name in ["Abstract", "Native", "Unavailable"] {
        let rows: Vec<_> = environment.object_equals.iter().filter(|row|
            row.canonical_owner == format!("ComparatorProof.{name}")).collect();
        assert_eq!(rows.len(), 1, "one exact original classification for {name}");
        let row = rows[0];
        assert_eq!(row.outcome, "OTHER", "no unavailable class implementation is SOURCE: {name}");
        assert!(row.method_source.is_none() && row.method_start_utf16.is_none()
            && row.method_end_utf16.is_none(), "no SOURCE method span may be published: {name}");
    }
    let mut stale = nested("Identity").clone();
    stale.span = nested("Overload").span;
    assert!(context.dispatch_for_type(&stale).is_none(), "class-chain publication still requires exact current declaration identity");
    std::fs::remove_dir_all(root).unwrap();
}
