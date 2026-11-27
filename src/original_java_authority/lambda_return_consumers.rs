//! Original expression-lambda return consumers introduced by javac lowering.
//! A synthetic ReturnTree alone never grants invocation-result completion.
use super::*;
#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct OwnedLambdaReturnConsumer {
    child: ResultUsePrefix,
    prefix: Vec<String>,
    lambda: OriginalFunctionalSiteId,
    implementation: (String,String,String),
}
impl OwnedLambdaReturnConsumer {
    pub(super) fn same_child(&self, other:&Self)->bool{self.child.source==other.child.source&&self.child.site==other.child.site}
    fn matches_result(&self,row:&OwnedResultUse)->bool {
        self.child.source==row.source && self.child.context==row.context && self.child.site==row.site
            && self.child.span==row.span && self.child.mode==row.mode
            && self.prefix[13]==row.name && self.prefix[14]==row.declared && self.prefix[15]==row.instantiated
            && self.prefix[16]==row.logical && decode_original_type_selection(&self.prefix[17])==row.logical_graph
            && self.prefix[18]==row.expected_event_owner && self.prefix[19]==row.owner
            && self.prefix[20]==row.module && self.prefix[21]==row.origin
    }
}
pub(super) fn parse(f:&[String],sources:&BTreeMap<PathBuf,String>,parsed:&mut BTreeMap<PathBuf,crate::parser::ParsedProgram>)
    ->Result<OwnedLambdaReturnConsumer,String>{
    if f.len()!=30||f[29]!="EXACT_ORIGINAL_LAMBDA_RETURN_CALL_V1"{return Err("invalid lambda return consumer schema/proof".into())}
    let child=parse_prefix(&f[..23],sources,parsed)?;let context=child.context.as_ref().ok_or("lambda return child has no original context")?;
    let text=&sources[&child.source];let whole=span(text,f,23)?;
    if whole.start()<context.source_span().start()||whole.end()>context.source_span().end(){return Err("lambda consumer is outside its original context".into())}
    let unit=parsed.get(&child.source).ok_or("lambda return original unit absent")?;
    let matches=unit.original_syntax.functional_sites().iter().filter(|site|site.source_span()==whole&&site.kind()==FunctionalSiteKind::Lambda).collect::<Vec<_>>();
    let [lambda]=matches.as_slice()else{return Err("lambda return consumer has no unique original lambda".into())};
    if child.site.is_none()||f[26].is_empty()||f[27].is_empty()||!descriptor(&f[28],true,false){return Err("lambda return consumer lacks original call/implementation ABI".into())}
    Ok(OwnedLambdaReturnConsumer{child,prefix:f[..23].to_vec(),lambda:(*lambda).clone(),implementation:(f[26].clone(),f[27].clone(),f[28].clone())})
}
pub(super) fn validate(environment:&VerifiedOriginalEnvironment)->Result<(),String>{
    let Some(epoch)=&environment.result_uses else{return Ok(())};
    let functions=environment.functional_inventory()?;
    for sidecar in &epoch.lambda_return_consumers {
        let rows=epoch.rows.iter().filter(|row|sidecar.matches_result(row)).collect::<Vec<_>>();
        let [row]=rows.as_slice()else{return Err("lambda return sidecar lacks unique exact result-use row".into())};
        if !row.lambda_return_consumer||!row.observed_positive||row.kind.is_none()||row.observations!=1{return Err("lambda return completion is not positively represented".into())}
        let matching=functions.iter().filter(|function|function.source()==sidecar.child.source.as_path()
            && function.context()==sidecar.child.context.as_ref().unwrap()
            && function.original_site()==&sidecar.lambda).collect::<Vec<_>>();
        let [function]=matching.as_slice()else{return Err("lambda return sidecar lacks genuine original-body/GEN implementation".into())};
        let implementation=function.implementation();
        if function.body_kind()!=FunctionalBodyKind::Expression || function.body_span()!=sidecar.child.span
            || implementation.owner()!=sidecar.implementation.0||implementation.name()!=sidecar.implementation.1
            || implementation.descriptor()!=sidecar.implementation.2||implementation.owner()!=row.observed_event_owner
            || function.captures().len()!=0 || function.lexical_this() || function.factory_sites().is_empty(){
            return Err("lambda return sidecar differs from exact noncapturing implementation".into())
        }
        let adaptation=function.return_adaptation().ok_or("lambda consumer has no original return-conversion receipt")?;
        let [operand]=adaptation.sites()else{return Err("expression lambda return needs one exact original operand".into())};
        if operand.operand_span()!=sidecar.child.span||adaptation.target_descriptor()!=function.result_descriptor()
            || adaptation.target_graph()!=function.result_graph(){return Err("lambda return original operand/target differs".into())}
    }
    for row in epoch.rows.iter().filter(|row|row.lambda_return_consumer){
        if epoch.lambda_return_consumers.iter().filter(|sidecar|sidecar.matches_result(row)).count()!=1{
            return Err("lambda-tagged result lacks unique owned return consumer".into())
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_lambda_return_consumer_requires_exact_function_body_and_implementation() {
        let work=std::env::temp_dir().join(format!("jvm-lambda-consumer-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&work).unwrap();let source=work.join("LambdaConsumerProbe.java");
        std::fs::write(&source,r#"import java.util.function.Supplier;
public class LambdaConsumerProbe {
 static Supplier<String> first(){return ()->String.valueOf("first");}
 static Supplier<String> second(){return ()->String.valueOf("second");}
 static String ordinary(){return String.valueOf("ordinary");}
}"#).unwrap();
        let env=VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home:std::env::var_os("JAVA_HOME").map(PathBuf::from).unwrap_or_else(||"/usr/lib/jvm/java-19-openjdk-amd64".into()),
            source_files:vec![source],encoding:OriginalEncoding::Utf8,workspace:work.join("owned"),
        }).unwrap();
        let epoch=env.result_uses.as_ref().unwrap();assert_eq!(epoch.lambda_return_consumers.len(),2);validate(&env).unwrap();
        for axis in 0..6 {
            let mut changed=env.clone();let epoch=changed.result_uses.as_mut().unwrap();
            match axis {
                0=>epoch.lambda_return_consumers[0].implementation.1.push_str("_foreign"),
                1=>epoch.lambda_return_consumers[0].lambda=epoch.lambda_return_consumers[1].lambda.clone(),
                2=>epoch.lambda_return_consumers[0].prefix[13]="foreign".into(),
                3=>epoch.lambda_return_consumers.clear(),
                4=>epoch.lambda_return_consumers.push(epoch.lambda_return_consumers[0].clone()),
                _=>{let tagged=epoch.rows.iter_mut().find(|row|row.lambda_return_consumer).unwrap();tagged.lambda_return_consumer=false;},
            }
            assert!(validate(&changed).is_err(),"forged lambda consumer axis {axis}");
        }
    }
}
