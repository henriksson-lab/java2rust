use super::*;

pub(super) fn emitted_method(rust: &str, owner: &str, name: &str) -> String {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).unwrap();
    let tree = parser.parse(rust, None).unwrap();
    assert!(!tree.root_node().has_error(), "generated Rust must parse");
    let mut found = Vec::new();
    let mut cursor = tree.root_node().walk();
    for implementation in tree.root_node().named_children(&mut cursor) {
        if implementation.kind() != "impl_item"
            || implementation.child_by_field_name("trait").is_some()
            || !implementation.child_by_field_name("type").is_some_and(|ty|
                ty.utf8_text(rust.as_bytes()).ok() == Some(owner))
        { continue; }
        let body = implementation.child_by_field_name("body").unwrap();
        let mut methods = body.walk();
        for method in body.named_children(&mut methods) {
            if method.kind() == "function_item"
                && method.child_by_field_name("name").is_some_and(|method|
                    method.utf8_text(rust.as_bytes()).ok() == Some(name))
            {
                found.push(method.utf8_text(rust.as_bytes()).unwrap().to_owned());
            }
        }
    }
    assert_eq!(found.len(), 1, "one actual {owner}::{name}");
    found.pop().unwrap()
}

#[test]
fn fallible_constructor_field_values_keep_the_constructor_result_boundary() {
    for body in [
        "this.value = Check.validate(input); if (flag) { after = 3; }",
        "this.value = Check.validate(this.before + input); if (flag) { after = 3; }",
        // Control: ordinary body-local declaration lowering already propagates.
        "int saved = Check.validate(input); this.value = saved;",
    ] {
        let source = format!(r#"
            class Check {{ static int validate(int value) {{
                if (value < 0) throw new IllegalArgumentException("invalid");
                return value;
            }} }}
            public class ConstructorFrameProbe {{
                int before = 1; int value; int after;
                public ConstructorFrameProbe(int input, boolean flag) {{ {body} }}
            }}
        "#);
        let translated = crate::translate_source(&source);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let constructor = emitted_method(&translated.rust, "ConstructorFrameProbe", "new");
        assert!(constructor.contains("Result<ConstructorFrameProbe, JavaException>"), "{constructor}");
        assert!(constructor.contains("Check::validate("), "{constructor}");
        assert_eq!(constructor.matches("Check::validate(").count(), 1, "evaluate the checked value once: {constructor}");
        assert!(!constructor.contains("uncaught Java exception"),
            "a constructor throw must reach its caller's catch/finally: {constructor}");
        assert!(constructor.contains('?'), "the checked call must discharge its Result: {constructor}");
        assert!(!constructor.contains("Ok(Ok("), "success is wrapped once: {constructor}");
    }
}

#[test]
fn class_literal_context_still_requires_the_original_current_body_node() {
    let parsed = crate::parser::parse_java_source(r#"
        class LexicalFrameProbe {
            static void accept(Class<?> type) {}
            static void original() { Runnable task = () -> accept(String.class); }
            static void other() {}
        }
    "#);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let owner = &parsed.program.types[0];
    let method = |name: &str| owner.members.iter().find_map(|member| match member {
        Member::Method(method) if method.name == name => Some(method), _ => None,
    }).unwrap();
    let original = method("original");
    let Stmt::VarDecl { initializer: Some(Expr::Lambda { body: LambdaBody::Expr(expr), .. }), .. }
        = &original.body.as_ref().unwrap().statements[0] else { panic!("original expression lambda"); };
    let Expr::Call { args, .. } = expr.as_ref() else { panic!("original callback call"); };
    let Expr::ClassLiteral(ty, origin) = &args[0] else { panic!("original class literal"); };
    let ctx = LowerCtx { program: &parsed.program, current_type: Some(&owner.name),
        current_method_decl: Some(original), ..super::tests::lower_test_ctx() };
    assert!(native_class_literal_original_context(ty, origin, ctx).is_some());
    let copied = args[0].clone();
    let Expr::ClassLiteral(copied_ty, copied_origin) = &copied else { unreachable!(); };
    assert!(native_class_literal_original_context(copied_ty, copied_origin, ctx).is_none(),
        "equal copied site/schema alone must not authorize a foreign body node");
    assert!(native_class_literal_original_context(ty, origin,
        LowerCtx { current_method_decl: Some(method("other")), ..ctx }).is_none());
}

#[test]
fn owned_class_literals_in_expression_callbacks_retain_the_creator_context() {
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole,
        OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    const SOURCE: &str = r#"
        package scope;
        public class LambdaTypeProbe {
            interface Action { void run() throws Throwable; }
            static Class<?> remembered;
            static String name;
            static void accept(Class<?> type) { remembered = type; }
            static void acceptName(String value) { name = value; }
            static class NoPublic { private NoPublic() {} }
            static Action bytes() { return () -> accept(Byte.class); }
            static Action characters() { return () -> accept(Character.class); }
            static Action dates() { return () -> accept(java.util.Date.class); }
            static Action nested() { return () -> acceptName(NoPublic.class.getName()); }
            static Action block() { return () -> { accept(Byte.class); }; }
        }
    "#;
    let directory = std::env::temp_dir().join(format!("source-frame-original-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&directory).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    let _cleanup = Cleanup(directory.clone());
    let path = directory.join("LambdaTypeProbe.java");
    std::fs::write(&path, SOURCE).unwrap();
    let parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let environment = std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![path.clone()],
        encoding: OriginalEncoding::Utf8, workspace: directory.join("owned"),
    }).unwrap());
    let units = [(path.clone(), &parsed)];
    let mut facts = FactSet::default();
    facts.native_process_launch_profile = Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
    facts.native_executable_class_profile = Some(crate::facts::NativeExecutableClassProfile::CompiledSourceClasspath);
    facts.original_object_equals_context = Some(environment.object_equals_context(&units).unwrap());
    facts.original_object_hash_context = Some(environment.object_hash_context(&units).unwrap());
    facts.original_raw_collection_context = Some(environment.raw_collection_context(&units).unwrap());
    let context = environment.type_selection_context(&[
        (path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let translated = crate::translate_source_with_facts_and_original_type_context(SOURCE, &facts,
        crate::OriginalTypeSelectionBinding { context: &context, units: &identities });
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(!translated.rust.contains("original class literal TYPE identity could not be proved"),
        "an analysis-only expression copy must not replace the original callback body");
    assert!(!translated.rust.contains("compile_error!"), "no unrelated refusal may mask the regression");
    for binary in ["java.lang.Byte", "java.lang.Character", "java.util.Date", "scope.LambdaTypeProbe$NoPublic"] {
        assert!(translated.rust.contains(&format!("::literal(\"{binary}\")")), "missing actual {binary} Class token");
    }
}
