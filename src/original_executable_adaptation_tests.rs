use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"package owned;
class Adaptations {
 static int effects;
 static char captured;
 static Object later(){effects++;return null;}
 static void consume(char c,Object value){captured=c;}
 static void unbox(Character c){consume(c,later());}
 static String boxed(char c){return String.format("%s",c);}
 static String boxedTwo(String text,char c){return String.format("%s%s",text,c);}
 static String fixed(Object[] values){return String.format("%s",values);}
 static String fixedNull(){return String.format("%s",(Object[])null);}
 static String expanded(Object value){return String.format("%s",value);}
 static String noTail(){return String.format("plain");}
 static long widen(char c){return c;}
 static void primitive(long c){}
 static void widenArg(char c){primitive(c);}
 static void unboxWiden(Character c){primitive(c);}
 static String bareNull(){return String.format("%s",null);}
 public static void main(String[] args){
  try{unbox(null);throw new AssertionError("missing NPE");}catch(NullPointerException expected){}
  if(effects!=0)throw new AssertionError("later operand executed before unboxing failure");
  unbox(Character.valueOf('\ud800'));
  if(effects!=1||captured!='\ud800')throw new AssertionError("char or operand order");
  String text=boxed('\ud800');if(text.length()!=1||text.charAt(0)!='\ud800')throw new AssertionError("boxing UTF16");
  String both=boxedTwo("x",'@');if(!both.equals("x@"))throw new AssertionError("varargs");
 }
}
"#;
fn work(label: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "invocation-adaptation-{label}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&p).unwrap();
    p
}
fn request(source: PathBuf, workspace: PathBuf) -> OwnedOriginalAnalysisRequest {
    OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
        source_files: vec![source],
        encoding: OriginalEncoding::Utf8,
        workspace,
    }
}
fn rows(env: &VerifiedOriginalEnvironment) -> Vec<Vec<String>> {
    env.observations
        .lines()
        .filter(|s| s.starts_with("EXECUTABLE_ADAPTATION_V1\t"))
        .map(|line| {
            line.split('\t')
                .skip(1)
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .collect()
}
fn site_in<'a>(index: &'a OriginalSyntaxIndex, method: &str, call: &str) -> &'a OriginalCallSiteId {
    index.call_sites().iter().find(|site|site.original_name()==call&&matches!(site.executable_context(),OriginalExecutableContext::NamedCallable(id) if id.original_name()==method)).unwrap()
}
#[test]
fn owned_invocation_adaptation_keeps_boxing_varargs_and_early_unbox_stages() {
    let w = work("owned");
    let source = w.join("Adaptations.java");
    std::fs::write(&source, SOURCE).unwrap();
    let env =
        VerifiedOriginalEnvironment::analyze(&request(source.clone(), w.join("analysis"))).unwrap();
    let parsed = crate::parser::parse_java_source(SOURCE);
    let index = &parsed.original_syntax;
    for (method, expected_tail) in [("boxed", 1usize), ("boxedTwo", 2)] {
        let site = site_in(index, method, "format");
        let a = env
            .method_invocation_adaptation(&source, site.executable_context(), site)
            .unwrap()
            .unwrap();
        assert_eq!(a.arity(), InvocationArity::Expanded);
        assert_eq!(a.fixed_argument_count(), 1);
        assert_eq!(a.vararg_array_descriptor(), Some("[Ljava/lang/Object;"));
        assert_eq!(a.vararg_component_descriptor(), Some("Ljava/lang/Object;"));
        assert_eq!(a.conversions().len(), 1 + expected_tail);
        let c = a.conversions().last().unwrap();
        assert_eq!(c.kind(), ArgumentConversionKind::Box);
        assert_eq!(c.source_descriptor(), "C");
        let bridge = c.bridge().unwrap();
        assert_eq!(bridge.binary_owner(), "java.lang.Character");
        assert_eq!(bridge.module(), "java.base");
        assert_eq!(bridge.descriptor(), "(C)Ljava/lang/Character;");
        assert!(bridge.is_static());
    }
    for method in ["fixed", "fixedNull", "bareNull"] {
        let site = site_in(index, method, "format");
        let a = env
            .method_invocation_adaptation(&source, site.executable_context(), site)
            .unwrap()
            .unwrap();
        assert_eq!(a.arity(), InvocationArity::Fixed);
        assert_eq!(a.fixed_argument_count(), 2);
        assert!(a.vararg_array_descriptor().is_none());
    }
    for method in ["expanded", "noTail"] {
        let site = site_in(index, method, "format");
        let a = env
            .method_invocation_adaptation(&source, site.executable_context(), site)
            .unwrap()
            .unwrap();
        assert_eq!(a.arity(), InvocationArity::Expanded);
        assert_eq!(a.fixed_argument_count(), 1);
    }
    for (method, kind) in [
        ("widenArg", ArgumentConversionKind::PrimitiveWiden),
        ("unboxWiden", ArgumentConversionKind::UnboxWiden),
    ] {
        let site = site_in(index, method, "primitive");
        let a = env
            .method_invocation_adaptation(&source, site.executable_context(), site)
            .unwrap()
            .unwrap();
        assert_eq!(a.conversions()[0].kind(), kind);
        assert_eq!(a.conversions()[0].target_descriptor(), "J");
    }
    let site = site_in(index, "unbox", "consume");
    let a = env
        .method_invocation_adaptation(&source, site.executable_context(), site)
        .unwrap()
        .unwrap();
    assert_eq!(a.conversions()[0].kind(), ArgumentConversionKind::Unbox);
    assert_eq!(a.conversions()[0].argument_index(), 0);
    assert_eq!(a.conversions()[0].bridge().unwrap().descriptor(), "()C");
    assert_eq!(a.conversions()[1].argument_index(), 1);
    let mut duplicate = env.clone();
    let row = duplicate
        .invocation_adaptations
        .iter()
        .find(|row| row.site == site.source_span())
        .unwrap()
        .clone();
    duplicate.invocation_adaptations.push(row);
    assert!(
        duplicate
            .method_invocation_adaptation(&source, site.executable_context(), site)
            .unwrap_err()
            .contains("ambiguous")
    );
    let all = rows(&env);
    assert!(all.iter().all(|r| r.len() == 28));
    let mut units = BTreeMap::new();
    for at in [0, 1, 2, 4, 10, 11, 13, 17, 18, 19, 20, 21, 24, 25, 27] {
        let mut malformed = all.iter().find(|r| r[20] != "UNSUPPORTED").unwrap().clone();
        malformed[at] = "broken".into();
        assert!(
            parse_observation(&malformed, &env.sources, &mut units).is_err(),
            "malformed {at}"
        );
    }
    let mut changed = env.clone();
    let row = changed
        .invocation_adaptations
        .iter_mut()
        .find(|row| row.site == site.source_span())
        .unwrap();
    row.owner = "foreign.Adaptations".into();
    assert!(
        changed
            .method_invocation_adaptation(&source, site.executable_context(), site)
            .unwrap_err()
            .contains("target/signature")
    );
    std::fs::write(&source, SOURCE.replace("effects++", "effects+=2")).unwrap();
    assert!(
        env.method_invocation_adaptation(&source, site.executable_context(), site)
            .is_err()
    );
    std::fs::remove_dir_all(w).unwrap();
}
#[test]
fn conversion_receipts_refuse_foreign_wrappers_and_narrowing() {
    assert!(parse_conversion("0\tBOX\tC\tLjava/lang/Object;\tforeign.Character\tjava.base\tvalueOf\t(C)Lforeign/Character;\tLforeign/Character;",0).is_err());
    assert!(parse_conversion("0\tPRIMITIVE_WIDEN\tI\tC\t\t\t\t\t", 0).is_err());
    assert!(parse_conversion("0\tUNBOX\tLjava/lang/Character;\tC\tjava.lang.Character\tforeign.module\tcharValue\t()C\tLjava/lang/Character;",0).is_err());
    assert!(parse_conversion("0\tUNBOX\tLjava/lang/Character;\tC\tjava.lang.Character\tjava.base\tcharValue\t()I\tLjava/lang/Character;",0).is_err());
}
#[test]
#[ignore = "requires explicit untouched Commons CLI1.9.0 source root"]
fn actual_option_validator_format_sites_have_genuine_char_boxing_receipts() {
    let pin = PathBuf::from(
        std::env::var_os("JAVA2RUST_COMMONS_CLI_SOURCE").expect("explicit corpus source root"),
    );
    let source = pin.join("src/main/java/org/apache/commons/cli/OptionValidator.java");
    let original = std::fs::read(&source).unwrap();
    let w = work("cli");
    let env =
        VerifiedOriginalEnvironment::analyze(&request(source.clone(), w.join("analysis"))).unwrap();
    let parsed = crate::parser::parse_java_source(std::str::from_utf8(&original).unwrap());
    let sites = parsed
        .original_syntax
        .call_sites()
        .iter()
        .filter(|s| s.original_name() == "format")
        .collect::<Vec<_>>();
    assert_eq!(sites.len(), 2);
    for site in sites {
        let a = env
            .method_invocation_adaptation(&source, site.executable_context(), site)
            .unwrap()
            .unwrap();
        assert_eq!(a.arity(), InvocationArity::Expanded);
        assert_eq!(a.fixed_argument_count(), 1);
        assert_eq!(
            a.conversions().last().unwrap().kind(),
            ArgumentConversionKind::Box
        );
        assert_eq!(
            a.conversions()
                .last()
                .unwrap()
                .bridge()
                .unwrap()
                .descriptor(),
            "(C)Ljava/lang/Character;"
        );
    }
    assert_eq!(std::fs::read(source).unwrap(), original);
    std::fs::remove_dir_all(w).unwrap();
}
