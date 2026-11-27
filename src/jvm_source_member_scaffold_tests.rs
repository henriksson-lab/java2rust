use super::*;

#[test]
fn original_lookup_members_are_source_owned_exact_and_catalog_local() {
    let root = std::env::temp_dir().join(format!(
        "source-lookup-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ));
    std::fs::create_dir(&root).unwrap();
    let sources = [
        (
            "Probe.java",
            r#"package scoped;
public class Probe {
 private static Object __java2rust_original_lookup_0(){ return null; }
 public static java.util.function.Supplier<String> factory(){ return String::new; }
 public static java.util.function.Function<String,String> bound(String value){ return value::concat; }
 public static class Nested {
  public static java.util.function.Supplier<String> factory(){ return String::new; }
 }
}"#,
        ),
        (
            "Face.java",
            r#"package scoped;
public interface Face {
 static java.util.function.Supplier<String> factory(){ return String::new; }
}"#,
        ),
        (
            "Plain.java",
            "package scoped; public class Plain { public static int value(){return 3;} }",
        ),
        (
            "Loader.java",
            "package scoped; public interface Loader { Class<?> apply(String name) throws ClassNotFoundException; static Loader make(){return Class::forName;} }",
        ),
    ];
    let mut paths = vec![];
    for (name, source) in sources {
        let path = root.join(name);
        std::fs::write(&path, source).unwrap();
        paths.push(path);
    }
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let environment = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(
            &crate::original_java_authority::OwnedOriginalAnalysisRequest {
                jdk_home: jdk.clone(),
                source_files: paths.clone(),
                encoding: crate::original_java_authority::OriginalEncoding::Utf8,
                workspace: root.join("original"),
            },
        )
        .unwrap(),
    );
    let units = paths
        .iter()
        .map(|p| SourceUnit::read(p, SourceEncoding::Utf8).unwrap())
        .collect::<Vec<_>>();
    let headers = plan(environment.clone(), &units).unwrap();
    let first = compile_headers(
        &headers,
        &JavacRequest {
            jdk_home: jdk.clone(),
            workspace: root.join("headers-one"),
            classpath: vec![],
        },
    )
    .unwrap();
    let second = compile_headers(
        &headers,
        &JavacRequest {
            jdk_home: jdk,
            workspace: root.join("headers-two"),
            classpath: vec![],
        },
    )
    .unwrap();
    assert_eq!(
        first.classes, second.classes,
        "same bytes must still have distinct catalog nonces"
    );
    assert!(first.source_members().lookup("scoped.Plain").is_none());
    assert_eq!(first.source_members().references().len(), 5);
    for key in first.source_members().references() {
        key.validate_in(&first).unwrap();
        assert!(key.validate_in(&second).is_err());
        let class = crate::jvm_class_metadata::parse(first.class_bytes(key.binary_name()).unwrap())
            .unwrap();
        let method = class
            .methods()
            .iter()
            .find(|m| m.name() == key.name())
            .unwrap();
        let code = method.code().unwrap().bytes();
        let original = first.class_bytes(key.binary_name()).unwrap();
        let offsets = original
            .windows(code.len())
            .enumerate()
            .filter_map(|(i, v)| (v == code).then_some(i))
            .collect::<Vec<_>>();
        // Equal zero-capture instructions can be shared by methods; corrupt
        // every identical sequence so this exact member must lose its receipt.
        let mut bytes = original.to_vec();
        for at in offsets {
            bytes[at + code.len() - 1] = 0;
        }
        let mut classes = first.classes.clone();
        classes.insert(key.binary_name().into(), bytes.into());
        assert!(headers.source_members.authenticate(&classes).is_err());
    }
    for binary in ["scoped.Probe", "scoped.Probe$Nested", "scoped.Face"] {
        let key = first.source_members().lookup(binary).unwrap();
        key.validate_in(&first).unwrap();
        assert!(key.validate_in(&second).is_err());
        assert_eq!(
            key.descriptor(),
            crate::jvm_source_members::LOOKUP_DESCRIPTOR
        );
        let parsed = units
            .iter()
            .map(|u| crate::parser::parse_java_source(u.source()))
            .collect::<Vec<_>>();
        assert!(parsed.iter().any(|p| {
            fn matches(
                types: &[TypeDecl],
                key: &crate::jvm_source_members::SourceLookupKey,
            ) -> bool {
                types.iter().any(|t| {
                    key.owner().matches_type_declaration(t)
                        || t.members.iter().any(|m| match m {
                            Member::Type(t) => matches(std::slice::from_ref(t), key),
                            _ => false,
                        })
                })
            }
            matches(&p.program.types, key)
        }));
        if binary == "scoped.Probe" {
            assert_eq!(key.name(), "__java2rust_original_lookup_1");
        }
        let class = crate::jvm_class_metadata::parse(first.class_bytes(binary).unwrap()).unwrap();
        let method = class
            .methods()
            .iter()
            .find(|m| m.name() == key.name())
            .unwrap();
        assert_eq!(
            method.flags(),
            0x000a,
            "private static; javac does not mark a named method synthetic"
        );
        let code = method.code().unwrap().bytes();
        let bytes = first.class_bytes(binary).unwrap();
        let occurrences = bytes
            .windows(code.len())
            .enumerate()
            .filter(|(_, v)| *v == code)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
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
    // Execute only generated language adapters and real JDK targets. Original
    // Source algorithms remain unbound callbacks and are never substituted.
    let harness = root.join("FactoryHarness.java");
    std::fs::write(&harness,r#"import java.net.*;import java.nio.file.*;import java.lang.reflect.*;import java.util.function.*;
public class FactoryHarness {
 public static void main(String[] args)throws Exception {
  try(URLClassLoader loader=new URLClassLoader(new URL[]{Path.of(args[0]).toUri().toURL()},ClassLoader.getPlatformClassLoader())) {
   Class<?> owner=Class.forName("scoped.Loader",false,loader);Method factory=owner.getDeclaredMethod(args[1]);factory.setAccessible(true);
   Object converter=factory.invoke(null);Method apply=owner.getMethod("apply",String.class);
   Class<?> target=(Class<?>)apply.invoke(converter,"scoped.Plain");
   if(target.getClassLoader()!=loader)throw new AssertionError("lost original lexical child loader");
   try{apply.invoke(converter,"scoped.Missing");throw new AssertionError("missing class accepted");}
   catch(InvocationTargetException e){if(!(e.getCause() instanceof ClassNotFoundException)||!"scoped.Missing".equals(e.getCause().getMessage()))throw e;}
   Class<?> probe=Class.forName("scoped.Probe",false,loader);Method bound=probe.getDeclaredMethod(args[2],String.class);bound.setAccessible(true);
   Function<String,String> join=(Function<String,String>)bound.invoke(null,"a");if(!"ab".equals(join.apply("b")))throw new AssertionError("bound receiver changed");
   try{bound.invoke(null,new Object[]{null});throw new AssertionError("null bound receiver accepted");}
   catch(InvocationTargetException e){if(!(e.getCause() instanceof NullPointerException))throw e;}
  }
  System.out.println("SOURCE_FACTORY_SCOPE_AND_CAPTURE_PASS");
 }
}"#).unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let result = std::process::Command::new(jdk.join("bin/javac"))
        .args(["-J-Xss8m", "-proc:none", "-d"])
        .arg(&root)
        .arg(&harness)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let loader = first
        .source_members()
        .references()
        .iter()
        .find(|k| k.binary_name() == "scoped.Loader")
        .unwrap();
    let bound = first
        .source_members()
        .references()
        .iter()
        .find(|k| k.selection().original_site().original_expression() == "value::concat")
        .unwrap();
    let result = std::process::Command::new(jdk.join("bin/java"))
        .args(["-Xss8m", "-cp"])
        .arg(&root)
        .arg("FactoryHarness")
        .arg(root.join("headers-one/classes"))
        .arg(loader.name())
        .arg(bound.name())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "SOURCE_FACTORY_SCOPE_AND_CAPTURE_PASS\n"
    );
    environment.validate_unchanged().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
