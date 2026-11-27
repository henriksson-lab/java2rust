use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"import java.util.function.*;
public class FunctionalSelectionProbe {
 public static class Data { public String text(){return "value";} }
 static void sink(String value){}
 static final Consumer<Data> GOOD=data -> sink(data.text());
 static final Consumer<Data> TWIN=data -> sink(data.text());
 static final Consumer<Data> BLOCK=data -> {sink(data.text());};
 static final Function<String,String> REF=String::trim;
 static Supplier<String> capture(String value){return () -> String.valueOf(value);}
 Consumer<Data> receiver(){return data -> sink(this.toString());}
}
"#;
fn owned(label: &str) -> (PathBuf, VerifiedOriginalEnvironment) {
    let work = std::env::temp_dir().join(format!(
        "jvm-functional-{label}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("FunctionalSelectionProbe.java");
    std::fs::write(&source, SOURCE).unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let env = VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
        jdk_home: jdk,
        source_files: vec![source.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: work.join("owned"),
    })
    .unwrap();
    (source, env)
}
fn enc(text: &str) -> String {
    let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in text.as_bytes().chunks(3) {
        out.push(abc[(c[0] >> 2) as usize] as char);
        out.push(abc[(((c[0] & 3) << 4) | (c.get(1).copied().unwrap_or(0) >> 4)) as usize] as char);
        out.push(if c.len() > 1 {
            abc[(((c[1] & 15) << 2) | (c.get(2).copied().unwrap_or(0) >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            abc[(c[2] & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
fn record(tag: &str, fields: &[String]) -> String {
    format!(
        "{tag}\t{}\n",
        fields.iter().map(|f| enc(f)).collect::<Vec<_>>().join("\t")
    )
}
fn rows(env: &VerifiedOriginalEnvironment) -> Vec<Vec<String>> {
    env.observations
        .lines()
        .filter(|l| l.starts_with("FUNCTIONAL_SELECTION_V1\t"))
        .map(|l| {
            l.split('\t')
                .skip(1)
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .collect()
}
#[test]
fn genuine_functional_epoch_keeps_all_sites_and_static_body_parameter_identity() {
    let (source, env) = owned("inventory");
    assert!(env.has_functional_epoch());
    let observations = env.functional_observations();
    assert_eq!(
        observations.len(),
        6,
        "method references/captured bodies remain in census"
    );
    assert_eq!(observations.iter().filter(|o| o.is_supported()).count(), 3);
    let inventory = env.functional_inventory().unwrap();
    assert_eq!(inventory.len(), 3);
    let good=inventory.iter().find(|s|matches!(s.context(),OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()=="GOOD")).unwrap();
    let twin=inventory.iter().find(|s|matches!(s.context(),OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()=="TWIN")).unwrap();
    assert_ne!(
        good.original_site(),
        twin.original_site(),
        "same spelling must not collapse distinct original sites"
    );
    assert_eq!(good.body_kind(), FunctionalBodyKind::Expression);
    assert_eq!(good.sam_name(), "accept");
    assert_eq!(good.sam_declared_descriptor(), "(Ljava/lang/Object;)V");
    assert_eq!(
        good.grounded_descriptor(),
        "(LFunctionalSelectionProbe$Data;)V"
    );
    assert_eq!(good.result_descriptor(), "V");
    assert_eq!(good.parameters().len(), 1);
    let p = &good.parameters()[0];
    assert_eq!(p.index(), 0);
    assert_eq!(p.name(), "data");
    assert_eq!(p.descriptor(), "LFunctionalSelectionProbe$Data;");
    assert_eq!(
        &SOURCE[p.source_span().start()..p.source_span().end()],
        "data"
    );
    assert!(good.captures().is_empty() && !good.lexical_this());
    assert!(good.is_supported_static_body());
    assert_eq!(good.implementation().flags() & 0x100f, 0x100a);
    assert_eq!(good.factory_sites().len(), 1);
    assert_eq!(good.factory_sites()[0].owner(), "FunctionalSelectionProbe");
    assert!(
        env.functional_selection(&source, good.context(), good.original_site())
            .unwrap()
            .is_some()
    );
    assert!(
        env.functional_selection(&source, twin.context(), good.original_site())
            .unwrap()
            .is_none(),
        "context is not interchangeable"
    );
    let parsed = crate::parser::parse_java_source(SOURCE);
    let methodref = parsed
        .original_syntax
        .functional_sites()
        .iter()
        .find(|s| s.kind() == FunctionalSiteKind::MethodReference)
        .unwrap();
    let context=parsed.original_syntax.executable_contexts().iter().find(|c|matches!(c,OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()=="REF")).unwrap();
    assert!(
        env.functional_selection(&source, context, methodref)
            .is_err(),
        "unsupported query is explicit, not a positive empty capture"
    );
    let foreign = crate::parser::parse_java_source(
        &SOURCE.replace("FunctionalSelectionProbe", "OtherFunctionalProbe"),
    );
    let site = &foreign.original_syntax.functional_sites()[0];
    assert!(
        env.functional_selection(&source, good.context(), site)
            .unwrap()
            .is_none()
    );
    std::fs::write(
        &source,
        SOURCE.replace("sink(String value)", "sink(String changed)"),
    )
    .unwrap();
    assert!(
        env.functional_inventory().is_err(),
        "public inventory rechecks source epoch"
    );
}
#[test]
fn genuine_functional_packets_reject_stale_typing_body_and_class_output_joins() {
    let (_source, env) = owned("strict");
    let (_, tail) = result_use::split_observations(&env.observations).unwrap();
    let (_, epoch) = parse_epoch(tail, &env.sources, &mut BTreeMap::new()).unwrap();
    assert_eq!(epoch.rows.len(), 6);
    let packets = rows(&env);
    let positive = packets
        .iter()
        .find(|f| f[42] == "POSITIVE" && f[5] == "GOOD")
        .unwrap();
    let twin = packets
        .iter()
        .find(|f| f[42] == "POSITIVE" && f[5] == "TWIN")
        .unwrap();
    for change in [
        "target",
        "module",
        "context",
        "parameter",
        "impl",
        "count",
        "opaque",
        "sam",
        "event",
    ] {
        let mut f = positive.clone();
        match change {
            "target" => f[19] = "Ljava/lang/Object;".into(),
            "module" => {
                let mut c = f[20].split('\t').map(str::to_owned).collect::<Vec<_>>();
                c[4] = enc("foreign.module");
                f[20] = c.join("\t");
            }
            "context" => f[1..10].clone_from_slice(&twin[1..10]),
            "parameter" => {
                let mut p = f[31].split('\t').map(str::to_owned).collect::<Vec<_>>();
                p[0] = enc("1");
                f[31] = p.join("\t");
            }
            "impl" => f[38] = "(Ljava/lang/Object;)V".into(),
            "count" => f[41] = "2".into(),
            "opaque" => f[49] = "true".into(),
            "sam" => f[30] = "ABSTRACT,STATIC".into(),
            "event" => f[44] = "OtherOwner".into(),
            _ => unreachable!(),
        }
        assert!(
            parse_row(&f, &env.sources, &mut BTreeMap::new()).is_err(),
            "forged {change}"
        );
    }
    for change in [
        "raw_sam",
        "duplicate",
        "omit_site",
        "omit_class",
        "class_hash",
        "summary_error",
    ] {
        let mut omitted = false;
        let mut text = String::new();
        for line in tail.split_inclusive('\n') {
            let mut c = line.trim_end_matches('\n').split('\t');
            let tag = c.next().unwrap();
            let mut f = c.map(decode64).collect::<Result<Vec<_>, _>>().unwrap();
            if tag == "FUNCTIONAL_SELECTION_V1" && f[5] == "GOOD" {
                if change == "omit_site" {
                    omitted = true;
                    continue;
                }
                if change == "duplicate" {
                    text.push_str(line);
                }
                if change == "raw_sam" {
                    f[25] = f[26].clone();
                    text.push_str(&record(tag, &f));
                    continue;
                }
            }
            if tag == "FUNCTIONAL_CLASS_BYTES_V1" && !omitted {
                if change == "omit_class" {
                    omitted = true;
                    continue;
                }
                if change == "class_hash" {
                    f[1] = "0".repeat(64);
                    omitted = true;
                    text.push_str(&record(tag, &f));
                    continue;
                }
            }
            if tag == "FUNCTIONAL_EPOCH_V1" {
                if change == "omit_site" {
                    f[0] = (f[0].parse::<usize>().unwrap() - 1).to_string();
                }
                if change == "omit_class" {
                    f[1] = (f[1].parse::<usize>().unwrap() - 1).to_string();
                }
                if change == "summary_error" {
                    f[2] = "1".into();
                }
                text.push_str(&record(tag, &f));
            } else {
                text.push_str(line);
            }
        }
        assert!(
            parse_epoch(&text, &env.sources, &mut BTreeMap::new()).is_err(),
            "broken epoch {change}"
        );
    }
}

#[test]
fn reference_lambda_returns_keep_exact_original_operands_and_reject_forged_conversions() {
    let work=std::env::temp_dir().join(format!("jvm-functional-returns-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let source=work.join("ReturnProof.java");
    std::fs::write(&source,r#"import java.util.function.*;
public class ReturnProof {
 static final Function<String,Object> RETURNS = s -> { if(s==null) return null; return s.trim(); };
 static final Function<String,String> TRIM = s -> s.trim();
 static final Function<String,Object> THROWS = s -> { throw new IllegalArgumentException(s); };
 static final Supplier<Object> NULL_VALUE = () -> null;
 static final Function<String,String> IDENTITY = s -> s;
}"#).unwrap();
    let jdk=std::env::var_os("JAVA_HOME").map(PathBuf::from).unwrap_or_else(||"/usr/lib/jvm/java-19-openjdk-amd64".into());
    let env=VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest{jdk_home:jdk,source_files:vec![source.clone()],encoding:OriginalEncoding::Utf8,workspace:work.join("owned")}).unwrap();
    let inventory=env.functional_inventory().unwrap();
    let find=|name:&str|inventory.iter().find(|s|matches!(s.context(),OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()==name)).unwrap();
    let returns=find("RETURNS");let adaptation=returns.return_adaptation().unwrap();assert_eq!(adaptation.target_descriptor(),"Ljava/lang/Object;");assert_eq!(adaptation.sites().len(),2);
    assert_eq!(adaptation.sites()[0].conversion(),FunctionalReturnConversion::NullReference);
    assert_eq!(adaptation.sites()[1].conversion(),FunctionalReturnConversion::ReferenceWiden);
    assert!(adaptation.sites()[1].actual_graph().unwrap().is_jdk_string());assert_eq!(adaptation.sites()[1].actual_descriptor(),"Ljava/lang/String;");
    assert_eq!(find("TRIM").return_adaptation().unwrap().sites()[0].conversion(),FunctionalReturnConversion::Identity);
    assert!(find("THROWS").return_adaptation().unwrap().sites().is_empty());
    assert_eq!(find("NULL_VALUE").return_adaptation().unwrap().sites()[0].conversion(),FunctionalReturnConversion::NullReference);
    assert_eq!(find("IDENTITY").implementation().flags() & 0x100f,0x100a,"identity needs the independent field-store/LMF/Code join");
    let row=rows(&env).into_iter().find(|f|f[5]=="RETURNS").unwrap();
    for change in 0..5 {
        let mut changed=row.clone();let mut profile=changed[50].split('\t').map(decode64).collect::<Result<Vec<_>,_>>().unwrap();
        match change {
            0=>profile[2]="Ljava/lang/String;".into(),
            1=>profile[3]=profile[3].lines().skip(1).collect::<Vec<_>>().join("\n"),
            2=>{let mut sites=profile[3].lines().map(|line|line.split('\t').map(decode64).collect::<Result<Vec<_>,_>>().unwrap()).collect::<Vec<_>>();sites[1][5]="IDENTITY".into();profile[3]=sites.into_iter().map(|site|site.iter().map(|s|enc(s)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n");},
            3=>profile[4]="FORGED_RETURN".into(),
            _=>profile[3]=profile[3].lines().rev().collect::<Vec<_>>().join("\n"),
        }
        changed[50]=profile.iter().map(|s|enc(s)).collect::<Vec<_>>().join("\t");
        assert!(parse_row(&changed,&env.sources,&mut BTreeMap::new()).is_err(),"forged return axis {change}");
    }
}

#[test]
fn static_field_identity_joins_exact_parameter_store_factory_and_code() {
    let work=std::env::temp_dir().join(format!("jvm-field-identity-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let source=work.join("FieldIdentityProbe.java");
    std::fs::write(&source,r#"import java.util.function.*;
public class FieldIdentityProbe {
 static final Function<String,String> FIRST=s->s;
 static final Function<String,String> TWIN=s->s;
 static final BiFunction<String,String,String> SECOND=(left,right)->right;
 static Function<String,String> mutable=s->s;
 static Function<String,String> named(){return s->s;}
}"#).unwrap();
    let env=VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest{jdk_home:std::env::var_os("JAVA_HOME").map(PathBuf::from).unwrap_or_else(||"/usr/lib/jvm/java-19-openjdk-amd64".into()),source_files:vec![source],encoding:OriginalEncoding::Utf8,workspace:work.join("owned")}).unwrap();
    let inventory=env.functional_inventory().unwrap();assert_eq!(inventory.len(),3);
    let packets=rows(&env);let packet=packets.iter().find(|f|f[5]=="SECOND").unwrap();
    assert_eq!(packet[42],"FIELD_IDENTITY_CANDIDATE");assert_eq!(packet[41],"0");assert!(packet[37].is_empty(),"never invent a GEN method observation");
    let (_,tail)=result_use::split_observations(&env.observations).unwrap();let (_,epoch)=parse_epoch(tail,&env.sources,&mut BTreeMap::new()).unwrap();
    let second=epoch.rows.iter().find(|r|r.field_identity.as_ref().is_some_and(|a|a.name=="SECOND")).unwrap();
    assert!(second.positive);assert_eq!(second.factory_sites.len(),1);assert_eq!(second.field_identity.as_ref().unwrap().parameter,1);
    let mut forged=second.clone();forged.field_identity.as_mut().unwrap().parameter=0;
    assert!(bind_field_identity(&mut forged,&epoch.classes).is_err(),"Code must return the proved original parameter, not another same-typed argument");
    let mut forged=second.clone();forged.field_identity.as_mut().unwrap().name="mutable".into();
    assert!(bind_field_identity(&mut forged,&epoch.classes).is_err(),"mutable field is not an anchor");
    for axis in 0..7 {
        let mut changed=packet.clone();
        match axis {
            0=>{let mut a=changed[51].split('\t').map(decode64).collect::<Result<Vec<_>,_>>().unwrap();a[0]="TWIN".into();changed[51]=a.iter().map(|s|enc(s)).collect::<Vec<_>>().join("\t");},
            1=>{let mut a=changed[51].split('\t').map(decode64).collect::<Result<Vec<_>,_>>().unwrap();a[2]="0".into();changed[51]=a.iter().map(|s|enc(s)).collect::<Vec<_>>().join("\t");},
            2=>changed[41]="1".into(),
            3=>changed[37]="guessed_lambda_name".into(),
            4=>changed.truncate(51),
            5=>changed[45]="PUBLIC_JAVAC_FUNCTIONAL_BODY_IDENTITY_AND_RETURN_V2".into(),
            _=>changed[42]="POSITIVE".into(),
        }
        assert!(parse_row(&changed,&env.sources,&mut BTreeMap::new()).is_err(),"forged field anchor axis {axis}");
    }
}
#[test]
fn static_field_identity_declines_unproved_control_flow() {
    let work=std::env::temp_dir().join(format!("jvm-field-identity-branch-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let source=work.join("BranchedIdentity.java");
    std::fs::write(&source,r#"import java.util.function.*;
public class BranchedIdentity {
 static final int SEED=System.nanoTime()>0?1:2;
 static final Function<String,String> IDENTITY=s->s;
}"#).unwrap();
    let env=VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest{jdk_home:std::env::var_os("JAVA_HOME").map(PathBuf::from).unwrap_or_else(||"/usr/lib/jvm/java-19-openjdk-amd64".into()),source_files:vec![source],encoding:OriginalEncoding::Utf8,workspace:work.join("owned")}).unwrap();
    assert!(env.functional_inventory().unwrap().is_empty());
    assert!(env.functional_observations().iter().any(|s|s.frontier().starts_with("STATIC_FIELD_IDENTITY_JOIN_FRONTIER:")));
}

#[test]
fn generic_supplier_preserves_original_binders_and_actual_erased_abis() {
    let work=std::env::temp_dir().join(format!("jvm-generic-binders-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let source=work.join("GenericBinderProbe.java");
    std::fs::write(&source,r#"import java.util.function.*;
public class GenericBinderProbe {
 static <T> Supplier<T> first(){return ()->null;}
 static <T extends String> Supplier<T> bounded(){return ()->null;}
 static <T> Supplier<T> other(){return ()->null;}
 static <T> T use(Supplier<T> value){return value.get();}
 public <T> T result(){return use(()->null);}
 interface Converter<T,E extends Throwable>{T apply(String input)throws E;}
 static final Converter<Object,ReflectiveOperationException> REFLECT=s->Class.forName(s).getDeclaredConstructor().newInstance();
}"#).unwrap();
    let env=VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest{jdk_home:std::env::var_os("JAVA_HOME").map(PathBuf::from).unwrap_or_else(||"/usr/lib/jvm/java-19-openjdk-amd64".into()),source_files:vec![source],encoding:OriginalEncoding::Utf8,workspace:work.join("owned")}).unwrap();
    let inventory=env.functional_inventory().unwrap();assert_eq!(inventory.len(),5);
    let find=|name:&str|inventory.iter().find(|s|matches!(s.context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()==name)).unwrap();
    let reflected=inventory.iter().find(|s|matches!(s.context(),OriginalExecutableContext::FieldInitializer{field,..}if field.original_name()=="REFLECT")).unwrap();
    let operand=&reflected.return_adaptation().unwrap().sites()[0];
    assert_eq!(operand.actual_descriptor(),"Ljava/lang/Object;");
    assert_eq!(executable_types::graph_descriptor(operand.actual_erased_graph().unwrap()).as_deref(),Some("Ljava/lang/Object;"));
    assert!(matches!(operand.actual_graph(),Some(OriginalJavaTypeSelection::TypeVariable{identity})if identity.contains("captured wildcard")));
    let first=find("first");let bounded=find("bounded");let other=find("other");
    assert_eq!(first.grounded_descriptor(),"()Ljava/lang/Object;");assert_eq!(bounded.grounded_descriptor(),"()Ljava/lang/String;");
    assert_ne!(first.result_graph(),other.result_graph(),"equal-spelled T in different methods is not the same binder");
    assert!(matches!(first.result_graph(),OriginalJavaTypeSelection::TypeVariable{..}));
    assert!(bounded.erased_helper_type(bounded.result_graph()).unwrap().is_jdk_string());
    assert!(first.erased_helper_type(bounded.result_graph()).is_err());assert!(first.erased_helper_type(other.result_graph()).is_err());
    assert!(first.erased_helper_type(operand.actual_graph().unwrap()).is_err(),"a captured return operand must not introduce a method T");
    let (_,tail)=result_use::split_observations(&env.observations).unwrap();
    let (remaining,bindings)=method_type_parameters::parse_epoch(tail,&env.sources,&mut BTreeMap::new()).unwrap();assert_eq!(bindings.len(),5);
    assert!(!remaining.contains("METHOD_TYPE_PARAMETER_"));
    let original=tail.lines().find(|line|line.starts_with("METHOD_TYPE_PARAMETER_V1\t")).unwrap();
    let f=original.split('\t').skip(1).map(decode64).collect::<Result<Vec<_>,_>>().unwrap();
    for axis in 0..6 {
        let mut changed=f.clone();match axis {0=>changed[9]="1".into(),1=>changed[13]="U".into(),2=>changed[14]=changed[14].replace("#first(","#other("),3=>changed[16]="Ljava/lang/String;".into(),4=>changed[17]="FORGED_BINDER".into(),_=>changed[8]="Foreign".into()};
        let altered=tail.replacen(original,record("METHOD_TYPE_PARAMETER_V1",&changed).trim_end(),1);
        assert!(method_type_parameters::parse_epoch(&altered,&env.sources,&mut BTreeMap::new()).is_err(),"forged binder axis {axis}");
    }
    let omitted=tail.lines().filter(|l|!l.starts_with("METHOD_TYPE_PARAMETER_V1\t")).collect::<Vec<_>>().join("\n");
    assert!(method_type_parameters::parse_epoch(&omitted,&env.sources,&mut BTreeMap::new()).is_err());
}
