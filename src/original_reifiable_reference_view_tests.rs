use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"import java.util.*;import java.io.Serializable;
class ReifiablePass {
 static class Object {} static class String {}
 static class Outer<E>{class Inner<F>{}class Member{}}
 static void any(List<?> value){}
 static void objectUpper(List<? extends java.lang.Object> value){}
 static void collection(Collection<?> value){}
 static void typed(List<java.lang.String> value){}
 static void bounded(List<? extends Number> value){}
 static void lower(List<? super Integer> value){}
 static void shadow(List<? extends Object> value){}
 static void owner(Outer<?>.Inner<?> value){}
 static void member(Outer<?>.Member value){}
 static void ownerTyped(Outer<java.lang.String>.Inner<?> value){}
 static void memberTyped(Outer<java.lang.String>.Member value){}
 static void array(List<?>[] value){}
 static void rawAny(List raw){any(raw);}
 static void rawObject(List raw){objectUpper(raw);}
 static void rawCollection(ArrayList raw){collection(raw);}
 static void rawTyped(List raw){typed(raw);}
 static void rawBounded(List raw){bounded(raw);}
 static void rawLower(List raw){lower(raw);}
 static void rawShadow(List raw){shadow(raw);}
 static void rawOwner(Outer.Inner raw){owner(raw);}
 static void rawMember(Outer.Member raw){member(raw);}
 static void rawOwnerTyped(Outer.Inner raw){ownerTyped(raw);}
 static void rawMemberTyped(Outer.Member raw){memberTyped(raw);}
 static <T extends List & Serializable>void rawVariable(T raw){any(raw);}
 static void rawArray(List[] raw){array(raw);}
 static void checked(List<? extends Number> value){any(value);}
}"#;
struct Fixture {
    work: PathBuf,
    source: PathBuf,
    env: VerifiedOriginalEnvironment,
    parsed: crate::parser::ParsedProgram,
}
impl Fixture {
    fn new() -> Self {
        let work = std::env::temp_dir().join(format!(
            "owned-reifiable-view-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&work).unwrap();
        let source = work.join("ReifiablePass.java");
        std::fs::write(&source, SOURCE).unwrap();
        let env = VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA2RUST_JVM_JDK")
                .or_else(|| std::env::var_os("JAVA_HOME"))
                .map(PathBuf::from)
                .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
            source_files: vec![source.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap();
        let parsed = crate::parser::parse_java_source(SOURCE);
        assert!(!parsed.diagnostics.has_errors());
        Self {
            work,
            source,
            env,
            parsed,
        }
    }
    fn site(&self, body: &str) -> &OriginalCallSiteId {
        let mut sites=self.parsed.original_syntax.call_sites().iter().filter(|s|matches!(s.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()==body));
        let first = sites.next().unwrap();
        assert!(sites.next().is_none());
        first
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.work).unwrap();
    }
}
#[test]
fn genuine_reifiable_views_keep_same_header_without_granting_typed_or_bounded_raw_conversion() {
    let f = Fixture::new();
    f.env
        .with_planning_queries(|q| {
            for body in [
                "rawAny",
                "rawObject",
                "rawCollection",
                "rawOwner",
                "rawMember",
            ] {
                let site = f.site(body);
                let (_, adapt) = q
                    .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                    .unwrap();
                let adapt = adapt.unwrap();
                assert!(adapt.frontier().is_none(), "{body}");
                let c = &adapt.conversions()[0];
                assert_eq!(c.kind(), ArgumentConversionKind::ReferenceReifiableView);
                assert!(c.bridge().is_none());
                assert!(plain_declared_reference(
                    c.reifiable_view().unwrap().actual_graph()
                ));
                assert!(reifiable_declared_reference(
                    c.reifiable_view().unwrap().formal_graph()
                ));
            }
            for body in [
                "rawTyped",
                "rawBounded",
                "rawLower",
                "rawShadow",
                "rawVariable",
                "rawArray",
                "rawOwnerTyped",
                "rawMemberTyped",
            ] {
                let site = f.site(body);
                let (_, adapt) = q
                    .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                    .unwrap();
                let adapt = adapt.unwrap();
                assert_eq!(adapt.arity(), InvocationArity::Unsupported, "{body}");
                assert!(adapt.conversions().is_empty());
            }
            let site = f.site("checked");
            let (_, adapt) = q
                .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                .unwrap();
            assert_eq!(
                adapt.unwrap().conversions()[0].kind(),
                ArgumentConversionKind::ReferenceWiden
            );
            Ok(())
        })
        .unwrap();
    f.env.validate_unchanged().unwrap();
}
#[test]
fn reifiable_view_packet_rejects_unproved_graphs_descriptors_bridge_and_epoch_rebinding() {
    let f = Fixture::new();
    let row = f
        .env
        .observations()
        .lines()
        .filter(|l| l.starts_with("EXECUTABLE_ADAPTATION_V1\t"))
        .map(|l| {
            l.split('\t')
                .skip(1)
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .find(|f| f[4].contains("rawAny("))
        .unwrap();
    let frame = &row[27];
    let parsed = parse_conversion(frame, 0).unwrap();
    assert_eq!(
        parsed.kind(),
        ArgumentConversionKind::ReferenceReifiableView
    );
    let original = frame.split('\t').map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(original.len(), 12);
    for mutation in [
        "missing",
        "typed",
        "capture",
        "array",
        "sourceObject",
        "descriptor",
        "bridge",
        "proof",
    ] {
        let mut fields = original.clone();
        match mutation{
  "missing"=>{fields.truncate(9);},
  "typed"=>fields[10]="DECLARED[java.util.List;module=java.base;origin=CLASS;enclosing=<none>;args=[DECLARED[java.lang.String;module=java.base;origin=CLASS;enclosing=<none>;args=[]]]]".into(),
  "capture"=>fields[9]="TYPEVAR[foreign:captured]".into(),
  "array"=>fields[9]="ARRAY[DECLARED[java.util.List;module=java.base;origin=CLASS;enclosing=<none>;args=[]]]".into(),
  "sourceObject"=>fields[10]="DECLARED[java.util.List;module=java.base;origin=CLASS;enclosing=<none>;args=[WILDCARD[extends=DECLARED[ReifiablePass$Object;module=;origin=SOURCE;enclosing=<none>;args=[]],super=<none>]]]".into(),
  "descriptor"=>fields[3]="Ljava/lang/Object;".into(),"bridge"=>fields[4]="java.lang.Object".into(),"proof"=>fields[11]="IS_ASSIGNABLE_ONLY".into(),_=>unreachable!()};
        assert!(
            parse_conversion(&fields.join("\t"), 0).is_err(),
            "{mutation}"
        );
    }
    let site = f.site("rawAny");
    let mut missing = f.env.clone();
    let r = missing
        .invocation_adaptations
        .iter_mut()
        .find(|r| r.site == site.source_span())
        .unwrap();
    r.owner = "foreign.Owner".into();
    missing
        .with_planning_queries(|q| {
            assert!(q
                .method_selection_and_adaptation(&f.source, site.executable_context(), site)
                .is_err());
            Ok(())
        })
        .unwrap();
    f.env.validate_unchanged().unwrap();
}
