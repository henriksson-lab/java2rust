//! Genuine JVM-only checked generic transport; legacy profile is tested separately.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"import java.util.*;
public class GenericTransport {
 static final class Item {}
 class Inner { Inner(int value){} }
 Object inner(){return new Inner(1);}
 static Object local(){class Local { static class Nested { Nested(){} } } return new Local.Nested();}
 static final class GenericCtor<E> { <U extends Number> GenericCtor(Collection<? extends E> xs,U value){} }
 static void strings(Collection<String> xs){}
 static void numbers(Collection<? extends Number> xs){}
 static void nested(Map<Class<?>,Face<?,? extends Throwable>> xs){}
 interface Face<T,E extends Throwable>{T apply(String s)throws E;}
 static void widen(List<String> xs){strings(xs);}
 static void nulls(){strings(null);}
 static void raw(List xs){strings(xs);}
 static void lower(List<? super Integer> xs){} // not assignable: original javac must reject an attempted call
 static void bounded(List<? extends Number> xs){numbers(xs);}
 static void nestedMap(HashMap<Class<?>,Face<?,? extends Throwable>> xs){nested(xs);}
 static ArrayList<Item> copy(List<Item> xs){return new ArrayList<>(xs);}
 static ArrayList<?> capture(List<?> xs){return new ArrayList<>(xs);}
 static HashSet<Item> set(List<Item> xs){return new HashSet<>(xs);}
 static GenericCtor<Item> unresolved(List<Item> xs){return new GenericCtor<Item>(xs,Integer.valueOf(1));}
}"#;
struct Fixture {
    root: PathBuf,
    source: PathBuf,
    environment: VerifiedOriginalEnvironment,
    parsed: crate::parser::ParsedProgram,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "owned-generic-transport-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("GenericTransport.java");
        std::fs::write(&source, SOURCE).unwrap();
        let environment = VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA2RUST_JVM_JDK")
                .or_else(|| std::env::var_os("JAVA_HOME"))
                .map(PathBuf::from)
                .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
            source_files: vec![source.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("owned"),
        })
        .unwrap();
        let parsed = crate::parser::parse_java_source(SOURCE);
        assert!(!parsed.diagnostics.has_errors());
        Self {
            root,
            source,
            environment,
            parsed,
        }
    }
    fn call(&self, body: &str, name: &str) -> &OriginalCallSiteId {
        let mut sites=self.parsed.original_syntax.call_sites().iter().filter(|s|s.original_name()==name&&matches!(s.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()==body));
        let one = sites.next().expect("unique original call");
        assert!(sites.next().is_none());
        one
    }
    fn new_site(&self, body: &str) -> (&OriginalExecutableContext, Span) {
        let mut sites=self.parsed.original_syntax.executable_new_sites.iter().filter(|(c,_)|matches!(c,OriginalExecutableContext::NamedCallable(id)if id.original_name()==body));
        let (c, s) = sites.next().expect("original new");
        assert!(sites.next().is_none());
        (c, *s)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}
#[test]
fn checked_different_erasure_and_captured_owner_constructors_are_genuine_jvm_receipts() {
    let f = Fixture::new();
    f.environment
        .with_planning_queries(|queries| {
            for (body, name, kind) in [
                ("widen", "strings", ArgumentConversionKind::ReferenceWiden),
                ("nulls", "strings", ArgumentConversionKind::NullReference),
                ("bounded", "numbers", ArgumentConversionKind::ReferenceWiden),
                (
                    "nestedMap",
                    "nested",
                    ArgumentConversionKind::ReferenceWiden,
                ),
            ] {
                let site = f.call(body, name);
                let (_, adapt) = queries
                    .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                    .unwrap();
                let adapt = adapt.unwrap();
                assert!(adapt.frontier().is_none(), "{body}");
                assert_eq!(adapt.conversions().len(), 1);
                assert_eq!(adapt.conversions()[0].kind(), kind);
                assert!(adapt.conversions()[0].bridge().is_none());
            }
            for body in ["raw"] {
                let site = f.call(body, "strings");
                let (_, adapt) = queries
                    .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                    .unwrap();
                let adapt = adapt.unwrap();
                assert_eq!(adapt.arity(), InvocationArity::Unsupported);
                assert!(adapt.conversions().is_empty());
            }
            for body in ["copy", "capture", "set"] {
                let (context, site) = f.new_site(body);
                let (selected, adapt) = queries
                    .constructor_new_selection_and_adaptation_in_context(&f.source, context, site)?
                    .unwrap();
                assert_eq!(
                    selected.instantiation_provenance(),
                    "OWNER_MEMBER_EXECUTABLE_V1"
                );
                let adapt = adapt.unwrap();
                assert!(adapt.frontier().is_none(), "{body}");
                assert_eq!(
                    adapt.conversions()[0].kind(),
                    ArgumentConversionKind::ReferenceWiden
                );
                assert_eq!(
                    adapt.conversions()[0].source_descriptor(),
                    "Ljava/util/List;"
                );
                assert_eq!(
                    adapt.conversions()[0].target_descriptor(),
                    "Ljava/util/Collection;"
                );
            }
            let (context, site) = f.new_site("inner");
            let (selected, _) = queries
                .constructor_new_selection_and_adaptation_in_context(&f.source, context, site)?
                .expect("represented nonstatic inner constructor remains on its legacy tier");
            assert_eq!(selected.instantiation_provenance(), "DECLARED_ONLY");
            let (context, site) = f.new_site("local");
            assert!(queries
                .constructor_new_selection_and_adaptation_in_context(&f.source, context, site)?
                .is_none(), "local owner has no represented Source declaration and cannot receive an executable selection");
            let (context, site) = f.new_site("unresolved");
            let (selected, adapt) = queries
                .constructor_new_selection_and_adaptation_in_context(&f.source, context, site)?
                .unwrap();
            assert_eq!(selected.instantiation_provenance(), "DECLARED_ONLY");
            assert_eq!(adapt.unwrap().arity(), InvocationArity::Unsupported);
            Ok(())
        })
        .unwrap();
    f.environment.validate_unchanged().unwrap();
}
#[test]
fn owner_instantiation_receipt_cannot_be_swapped_or_detached_from_exact_adaptation() {
    let f = Fixture::new();
    let (context, site) = f.new_site("capture");
    let mut wrong = f.environment.clone();
    let row = wrong
        .invocation_adaptations
        .iter_mut()
        .find(|r| r.edge == "NEW" && r.site == site)
        .unwrap();
    row.instantiation_provenance = Some("DECLARED_ONLY".into());
    wrong
        .with_planning_queries(|queries| {
            assert!(queries
                .constructor_new_selection_and_adaptation_in_context(&f.source, context, site)
                .is_err());
            Ok(())
        })
        .unwrap();
    let mut absent = f.environment.clone();
    absent
        .invocation_adaptations
        .iter_mut()
        .find(|r| r.edge == "NEW" && r.site == site)
        .unwrap()
        .instantiation_provenance = None;
    absent
        .with_planning_queries(|queries| {
            assert!(queries
                .constructor_new_selection_and_adaptation_in_context(&f.source, context, site)
                .is_err());
            Ok(())
        })
        .unwrap();
    let raw = f
        .environment
        .observations()
        .lines()
        .find(|l| {
            l.starts_with("EXECUTABLE_EDGE_V1\t") && {
                let c = l
                    .split('\t')
                    .skip(1)
                    .map(decode64)
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap();
                c[10] == "METHOD"
            }
        })
        .unwrap();
    let mut fields = raw
        .split('\t')
        .skip(1)
        .map(decode64)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    fields[44] = "OWNER_MEMBER_EXECUTABLE_V1".into();
    assert!(executable_selection::parse_observation(
        &fields,
        &f.environment.sources,
        &mut BTreeMap::new()
    )
    .is_err());
    let raw = f
        .environment
        .observations()
        .lines()
        .find(|l| l.starts_with("EXECUTABLE_ADAPTATION_V1\t"))
        .unwrap();
    let mut fields = raw
        .split('\t')
        .skip(1)
        .map(decode64)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    fields[28] = "UNVERIFIED".into();
    assert!(parse_observation(&fields, &f.environment.sources, &mut BTreeMap::new()).is_err());
    let raw = f
        .environment
        .observations()
        .lines()
        .find(|line| {
            line.starts_with("EXECUTABLE_EDGE_V1\t") && {
                let row = line
                    .split('\t')
                    .skip(1)
                    .map(decode64)
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap();
                row[44] == "OWNER_MEMBER_EXECUTABLE_V1"
            }
        })
        .unwrap();
    let mut row = raw
        .split('\t')
        .skip(1)
        .map(decode64)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    row[44] = "SELECT_EXECUTABLE".into();
    assert!(executable_selection::parse_observation(
        &row,
        &f.environment.sources,
        &mut BTreeMap::new()
    )
    .is_err());
    let raw = f
        .environment
        .observations()
        .lines()
        .find(|line| {
            line.starts_with("EXECUTABLE_ADAPTATION_V1\t") && {
                let row = line
                    .split('\t')
                    .skip(1)
                    .map(decode64)
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap();
                row[28] == "OWNER_MEMBER_EXECUTABLE_V1"
            }
        })
        .unwrap();
    let mut row = raw
        .split('\t')
        .skip(1)
        .map(decode64)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    row[28] = "SELECT_EXECUTABLE".into();
    assert!(parse_observation(&row, &f.environment.sources, &mut BTreeMap::new()).is_err());
    f.environment.validate_unchanged().unwrap();
}
