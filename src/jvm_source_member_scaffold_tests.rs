use super::*;

#[test]
fn original_lookup_members_are_source_owned_exact_and_catalog_local() {
    let root = std::env::temp_dir().join(format!(
        "source-lookup-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
    ));
    std::fs::create_dir(&root).unwrap();
    let sources = [
        ("Probe.java", r#"package scoped;
public class Probe {
 private static Object __java2rust_original_lookup_0(){ return null; }
 public static java.util.function.Supplier<String> factory(){ return String::new; }
 public static class Nested {
  public static java.util.function.Supplier<String> factory(){ return String::new; }
 }
}"#),
        ("Face.java", r#"package scoped;
public interface Face {
 static java.util.function.Supplier<String> factory(){ return String::new; }
}"#),
        ("Plain.java", "package scoped; public class Plain { public static int value(){return 3;} }"),
    ];
    let mut paths = vec![];
    for (name, source) in sources {
        let path = root.join(name);
        std::fs::write(&path, source).unwrap();
        paths.push(path);
    }
    let jdk = std::env::var_os("JAVA_HOME").map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let environment = Arc::new(VerifiedOriginalEnvironment::analyze_jvm(
        &crate::original_java_authority::OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(), source_files: paths.clone(),
            encoding: crate::original_java_authority::OriginalEncoding::Utf8,
            workspace: root.join("original"),
        },
    ).unwrap());
    let units = paths.iter().map(|p| SourceUnit::read(p, SourceEncoding::Utf8).unwrap()).collect::<Vec<_>>();
    let headers = plan(environment.clone(), &units).unwrap();
    let first = compile_headers(&headers, &JavacRequest {
        jdk_home: jdk.clone(), workspace: root.join("headers-one"), classpath: vec![],
    }).unwrap();
    let second = compile_headers(&headers, &JavacRequest {
        jdk_home: jdk, workspace: root.join("headers-two"), classpath: vec![],
    }).unwrap();
    assert_eq!(first.classes, second.classes, "same bytes must still have distinct catalog nonces");
    assert!(first.source_members().lookup("scoped.Plain").is_none());
    for binary in ["scoped.Probe", "scoped.Probe$Nested", "scoped.Face"] {
        let key = first.source_members().lookup(binary).unwrap();
        key.validate_in(&first).unwrap();
        assert!(key.validate_in(&second).is_err());
        assert_eq!(key.descriptor(), crate::jvm_source_members::LOOKUP_DESCRIPTOR);
        let parsed = units.iter().map(|u| crate::parser::parse_java_source(u.source())).collect::<Vec<_>>();
        assert!(parsed.iter().any(|p| {
            fn matches(types: &[TypeDecl], key: &crate::jvm_source_members::SourceLookupKey) -> bool {
                types.iter().any(|t| key.owner().matches_type_declaration(t)
                    || t.members.iter().any(|m| match m { Member::Type(t) => matches(std::slice::from_ref(t), key), _ => false }))
            }
            matches(&p.program.types, key)
        }));
        if binary == "scoped.Probe" { assert_eq!(key.name(), "__java2rust_original_lookup_1"); }
        let class = crate::jvm_class_metadata::parse(first.class_bytes(binary).unwrap()).unwrap();
        let method = class.methods().iter().find(|m| m.name() == key.name()).unwrap();
        assert_eq!(method.flags(), 0x000a, "private static; javac does not mark a named method synthetic");
        let code = method.code().unwrap().bytes();
        let bytes = first.class_bytes(binary).unwrap();
        let occurrences = bytes.windows(code.len()).enumerate().filter(|(_, v)| *v == code)
            .map(|(i, _)| i).collect::<Vec<_>>();
        assert_eq!(occurrences.len(), 1);
        let mut corrupt = bytes.to_vec();
        corrupt[occurrences[0] + 3] = 0x00; // No ARETURN: still parseable Code, invalid recipe.
        let mut classes = first.classes.clone();
        classes.insert(binary.into(), corrupt.into());
        assert!(headers.source_members.authenticate(&classes).is_err());
    }
    // Replacing the real CP target with a same-length spelling must fail even
    // though flags, ABI, instruction shape and all original owner IDs survive.
    let mut bytes = first.class_bytes("scoped.Face").unwrap().to_vec();
    let at = bytes.windows(6).position(|v| v == b"lookup").unwrap();
    bytes[at..at + 6].copy_from_slice(b"nopexx");
    let mut classes = first.classes.clone();
    classes.insert("scoped.Face".into(), bytes.into());
    assert!(headers.source_members.authenticate(&classes).is_err());
    environment.validate_unchanged().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
