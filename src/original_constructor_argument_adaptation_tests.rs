use super::*;
use crate::original_java_authority::executable_adaptation::ArgumentConversionKind;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"import java.util.*;
class ChainBase<E> {
 <U extends Number> ChainBase(Collection<? extends E> values,U number){}
 ChainBase(Object first,int second,boolean third){}
 ChainBase(String value){}
}
class ChainProof extends ChainBase<String> {
 static int next(){return 1;}
 static <T>T id(Object value){return (T)value;}
 ChainProof(List<String> values){super(values,Integer.valueOf(1));}
 ChainProof(String name){super(name,next(),true);}
 ChainProof(String name,int number){this(name);}
 ChainProof(Object value){super(ChainProof.<String>id(value));}
}
class Owner<E> {
 Owner(Collection<? extends E> values){this(values,null);}
 Owner(Collection<? extends E> values,Object value){}
}
class Rebound {
 Rebound(int value){this(value=1,value,true);}
 Rebound(int first,int second,boolean third){}
}
class Outer { class Inner extends ChainBase<String> { Inner(String value){super(value.trim());} } }
class ArrayMutation {
 ArrayMutation(int[] values){this(values[0]=1,true);values[0]=2;}
 ArrayMutation(int first,boolean second){}
}
"#;
struct Fixture {
    work: PathBuf,
    source: PathBuf,
    env: VerifiedOriginalEnvironment,
}
impl Fixture {
    fn new() -> Self {
        let work = std::env::temp_dir().join(format!(
            "owned-chain-arguments-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&work).unwrap();
        let source = work.join("ChainProof.java");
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
        Self { work, source, env }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.work).unwrap();
    }
}
#[test]
fn genuine_chain_selection_keeps_instantiated_generic_adaptation_and_exact_readonly_frame() {
    let f = Fixture::new();
    assert!(f.env.has_constructor_argument_epoch());
    let rows = f.env.constructor_argument_adaptations.as_ref().unwrap();
    assert!(!rows.is_empty());
    f.env
        .with_planning_queries(|queries| {
            for row in rows {
                let Some(caller) = &row.caller else { continue };
                let selected = queries
                    .constructor_chain_argument(&f.source, caller, row.kind, row.index)?
                    .unwrap();
                assert_eq!(selected.argument_index(), row.index);
                assert_eq!(selected.argument_span(), row.argument);
                assert_eq!(selected.target().original_site(), Some(row.chain));
                if caller.original_name() == "Rebound" {
                    assert!(!selected.frame_readonly());
                    assert!(selected.frontier().unwrap().contains("parameter rebinding"));
                } else if caller.original_name() == "Inner" {
                    assert!(selected.frame_readonly());
                    assert!(selected
                        .frontier()
                        .unwrap()
                        .contains("hidden constructor frame"));
                } else if selected.target().target_binary_owner() == "ArrayMutation" {
                    assert!(selected.frame_readonly());
                    assert!(selected.frontier().is_none());
                } else {
                    assert!(selected.frame_readonly());
                    assert!(selected.frontier().is_none(), "{:?}", row);
                }
            }
            let generic = rows
                .iter()
                .find(|r| r.owner == "ChainBase" && r.actual == "Ljava/util/List;")
                .unwrap();
            let receipt = queries
                .constructor_chain_argument(
                    &f.source,
                    generic.caller.as_ref().unwrap(),
                    generic.kind,
                    0,
                )?
                .unwrap();
            assert_eq!(
                receipt.instantiated_descriptor(),
                "(Ljava/util/Collection;Ljava/lang/Integer;)V"
            );
            assert_eq!(
                receipt.declared_erasure_descriptor(),
                "(Ljava/util/Collection;Ljava/lang/Number;)V"
            );
            assert_eq!(
                receipt.conversion().unwrap().kind(),
                ArgumentConversionKind::ReferenceWiden
            );
            let wide = rows
                .iter()
                .find(|r| r.actual == "Ljava/lang/String;" && r.formal == "Ljava/lang/Object;")
                .unwrap();
            assert_eq!(
                wide.conversion.as_ref().unwrap().kind(),
                ArgumentConversionKind::ReferenceWiden
            );
            let parsed = queries.raw_unit(&f.source)?;
            let site = parsed
                .original_syntax
                .call_sites()
                .iter()
                .find(|s| s.original_name() == "id")
                .unwrap();
            let (selected, _) = queries
                .method_selection_and_adaptation(&f.source, site.executable_context(), site)?
                .unwrap();
            let result = queries
                .result_use_for_selected(&f.source, site.executable_context(), site, selected)?
                .unwrap();
            assert_eq!(
                result.targets().last().unwrap().descriptor(),
                "Ljava/lang/String;"
            );
            Ok(())
        })
        .unwrap();
    f.env.validate_unchanged().unwrap();
}
#[test]
fn chain_argument_receipts_reject_wrong_index_site_target_and_foreign_epoch_syntax() {
    let f = Fixture::new();
    let (_, tail) = result_use::split_observations(f.env.observations()).unwrap();
    let mut parsed = BTreeMap::new();
    parse_epoch(tail, &f.env.sources, &mut parsed).unwrap();
    let encoded = tail
        .lines()
        .find(|line| line.starts_with("CONSTRUCTOR_ARGUMENT_ADAPTATION_V1\t"))
        .unwrap();
    let fields = encoded
        .split('\t')
        .skip(1)
        .map(decode64)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    for kind in ["index", "argument", "readonly", "proof", "source"] {
        let mut fields = fields.clone();
        match kind {
            "index" => fields[12] = "99".into(),
            "argument" => {
                fields[14] = fields[9].clone();
                fields[15] = fields[10].clone();
                fields[16] = fields[11].clone();
            }
            "readonly" => fields[24] = "false".into(),
            "proof" => fields[25] = "DECLARED_ONLY".into(),
            "source" => fields[3].push(' '),
            _ => unreachable!(),
        };
        assert!(
            parse_row(&fields, &f.env.sources, &mut parsed).is_err(),
            "{kind}"
        );
    }
    let duplicate = format!("{encoded}\n{tail}");
    assert!(parse_epoch(&duplicate, &f.env.sources, &mut parsed).is_err());
    let missing = tail
        .lines()
        .filter(|line| !line.starts_with("CONSTRUCTOR_ARGUMENT_ADAPTATION_V1\t"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(parse_epoch(&missing, &f.env.sources, &mut parsed).is_err());
    let row = &f.env.constructor_argument_adaptations.as_ref().unwrap()[0];
    let caller = row.caller.as_ref().unwrap();
    let mut stale = f.env.clone();
    stale.constructor_argument_adaptations.as_mut().unwrap()[0].owner = "java.lang.Object".into();
    stale
        .with_planning_queries(|q| {
            assert!(q
                .constructor_chain_argument(&f.source, caller, row.kind, row.index)
                .is_err());
            Ok(())
        })
        .unwrap();
    let foreign = crate::parser::parse_java_source(&SOURCE.replace("ChainProof", "OtherProof"));
    let owner = &foreign.program.types[1];
    let ctor = owner
        .members
        .iter()
        .find_map(|m| match m {
            crate::java_ir::Member::Constructor(c) => Some(c),
            _ => None,
        })
        .unwrap();
    let foreign = foreign
        .original_syntax
        .named_declaration_at(ctor.span, "constructor_declaration")
        .unwrap();
    assert!(f
        .env
        .constructor_chain_argument(&f.source, foreign, row.kind, row.index)
        .unwrap()
        .is_none());
    f.env.validate_unchanged().unwrap();
}
