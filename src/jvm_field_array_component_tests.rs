//! Implicit field array births use declaration TYPE, not a synthetic literal or
//! a classfile descriptor guessed to be a platform class.
use super::*;
use crate::{
    jvm_component,
    jvm_source_scaffold::{self as scaffold, SourceUnit},
    original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest},
    source_input::SourceEncoding,
};
use std::{path::PathBuf, sync::Arc};
const SOURCE: &str = "import java.util.Date; public class FieldArrayProbe { static final java.lang.String[] EMPTY={}; static final Date[] DATES={}; static final SourceItem[] ITEMS={}; static final String[] SHADOW={}; } class SourceItem {} class String {}";
fn field<'a>(program: &'a Program, name: &str) -> (&'a TypeDecl, &'a FieldDecl) {
    let owner = program
        .types
        .iter()
        .find(|owner| {
            owner
                .source_names
                .as_ref()
                .is_some_and(|names| names.binary == "FieldArrayProbe")
        })
        .unwrap();
    let field = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field)
                if field
                    .original_type_use
                    .as_ref()
                    .is_some_and(|origin| origin.declaration().original_name() == name) =>
            {
                Some(field)
            }
            _ => None,
        })
        .unwrap();
    (owner, field)
}
#[test]
fn genuine_field_type_selects_jdk_and_same_definition_source_array_components() {
    let work = std::env::temp_dir().join(format!(
        "field-array-component-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let path = work.join("FieldArrayProbe.java");
    std::fs::write(&path, SOURCE).unwrap();
    let path = path.canonicalize().unwrap();
    let jdk = std::env::var_os("JAVA2RUST_JVM_JDK")
        .or_else(|| std::env::var_os("JAVA_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap(),
    );
    let headers = scaffold::plan(
        original.clone(),
        &[SourceUnit::read(&path, SourceEncoding::Utf8).unwrap()],
    )
    .unwrap();
    let expected = Arc::new(
        scaffold::compile_headers(
            &headers,
            &scaffold::JavacRequest {
                jdk_home: jdk.clone(),
                workspace: work.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap(),
    );
    let request = jvm_component::Request {
        source_files: vec![path.clone()],
        jdk_home: jdk,
        workspace: work.join("prepared"),
        canonical_owner: "FieldArrayProbe".into(),
        methods: vec![],
    };
    jvm_component::with_prepared_callbacks(&request,&original,&expected,|frame|{
  let program=&frame.context.support_program;
  for (name,descriptor,module,is_source) in [("EMPTY","Ljava/lang/String;","java.base",false),("DATES","Ljava/util/Date;","java.base",false),("ITEMS","LSourceItem;","",true),("SHADOW","LString;","",true)] {
   let (owner,field)=field(program,name);let value=field.initializer.as_ref().unwrap();
   assert!(matches!(value,Expr::ArrayInitializer(values)if values.is_empty()));
   let raw_unit=frame.queries.raw_unit(&path)?;
   let context=raw_unit.original_syntax.executable_contexts().iter().find(|context|matches!(context,OriginalExecutableContext::FieldInitializer{field:id,..} if id==field.original_type_use.as_ref().unwrap().declaration())).unwrap().clone();
   let plan=BodyPlan::build(BodyInput{unit:&path,environment:&original,queries:Some(frame.queries),program,owner,fragment:BodyFragment::FieldRhs{field,value},context:&context,world:frame.world,census:frame.census,provenance:Some(frame.provenance)}).unwrap();
   assert!(plan.frontiers().is_empty(),"{name}: {:?}",plan.frontiers());
   let Route::Planned(Operation::ArrayInitializer{element:ValueType::Reference(element),component:Some(component)})=plan.operation(value)else{panic!("exact implicit array component");};
   assert_eq!(element,descriptor);assert_eq!(component.descriptor(),descriptor);assert_eq!(component.module(),module);assert_eq!(component.source_owner().is_some(),is_source);
   if let Some(id)=component.source_owner(){assert!(frame.census.source(id).is_some());}
   let metadata=MetadataPlan::for_bodies(frame.census,&[&plan]).unwrap();
   assert!(metadata.class_index(&component).is_ok());
   BoundBodyPlan::bind(&plan,&metadata).unwrap();
   // Exact raw declaration is deliberately queried, while Date's current
   // declaration has been canonicalized by controlled preparation.
   let raw=frame.census.source(owner_id(owner).unwrap()).unwrap().fields.iter().find(|(_,key)|key.original.as_ref()==Some(field.original_type_use.as_ref().unwrap().declaration())).unwrap().0.clone();
   let proof=frame.queries.declared_field_type(&path,&raw)?.unwrap();
   assert_eq!(declared_array_field_descriptor(proof.selected()).as_deref(),Some(format!("[{descriptor}").as_str()));
   let mut foreign=raw.clone();foreign.name.push_str("_foreign");assert!(frame.queries.declared_field_type(&path,&foreign)?.is_none());
   let mut altered=frame.census.clone();
   let saved=altered.classes.iter_mut().find(|class|class.key.source_owner()==Some(owner_id(owner).unwrap())).unwrap();
   saved.fields.iter_mut().find(|(_,key)|key.original.as_ref()==Some(field.original_type_use.as_ref().unwrap().declaration())).unwrap().1.descriptor="[Ljava/lang/Object;".into();
   let bad=BodyPlan::build(BodyInput{unit:&path,environment:&original,queries:Some(frame.queries),program,owner,fragment:BodyFragment::FieldRhs{field,value},context:&context,world:frame.world,census:&altered,provenance:Some(frame.provenance)}).unwrap();
   assert!(bad.frontiers().iter().any(|reason|reason.code()=="jvm_array_component"),"tampered classfile descriptor must not mint an Object component: {:?}",bad.frontiers());
  }
  Ok(())
 }).unwrap();
    original.validate_unchanged().unwrap();
}
#[test]
fn implicit_field_component_descriptor_keeps_rank_and_refuses_unknown_erasure() {
    use crate::original_java_authority::{
        OriginalJavaTypeSelection as T, OriginalSelectedTypeOrigin as O,
    };
    let string = T::Declared {
        binary_name: "java.lang.String".into(),
        module: "java.base".into(),
        origin: O::Class,
        enclosing: None,
        arguments: vec![],
    };
    assert_eq!(
        declared_array_field_descriptor(&T::Array(Box::new(string.clone()))).as_deref(),
        Some("[Ljava/lang/String;")
    );
    assert_eq!(
        declared_array_field_descriptor(&T::Array(Box::new(T::Array(Box::new(string))))).as_deref(),
        Some("[[Ljava/lang/String;")
    );
    assert!(
        declared_array_field_descriptor(&T::Array(Box::new(T::TypeVariable {
            identity: "T".into()
        })))
        .is_none()
    );
}
