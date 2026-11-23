use super::*;

fn facts()->FactSet {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation=true;facts
}

#[test]
fn native_fis_direct_and_source_sam_constructors_pass_nullable_path_carriers(){
    let output=crate::translate_source_with_facts(r#"import java.io.File;
import java.io.FileInputStream;
interface Open<T> { FileInputStream apply(T path) throws Exception; }
class NullableFisConstructor {
 static FileInputStream directString(String path) throws Exception {return new FileInputStream(path);}
 static FileInputStream directFile(File path) throws Exception {return new FileInputStream(path);}
 static FileInputStream seedString() throws Exception {return directString(null);}
 static FileInputStream seedFile() throws Exception {return directFile(null);}
 static FileInputStream referenceString() throws Exception {Open<String> open=FileInputStream::new;return open.apply(null);}
 static FileInputStream referenceFile() throws Exception {Open<File> open=FileInputStream::new;return open.apply(null);}
}"#,&facts());
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.split_once("impl NullableFisConstructor {").expect("actual SOURCE owner").1;
    for name in ["direct_string","direct_file","reference_string","reference_file"] {
        let method=owner.split_once(&format!("pub fn {name}")).unwrap().1.split("\n    pub fn ").next().unwrap();
        assert!(method.contains("FileInputStream::new("),"{name}: {method}");
        assert!(method.contains("Option<"),"nullable actual constructor input: {name}: {method}");
        assert!(!method.contains("Java null receiver"),"runtime constructor owns null failure/detail: {name}: {method}");
        assert!(!method.contains("compile_error!"),"{name}: {method}");
    }
}

#[test]
fn nullable_fis_constructor_abi_requires_current_native_owner_and_selected_descriptor(){
    let inspect=|facts:FactSet,mut env:ShapeEnv,resolved:Option<ResolvedConstructor>| {
        env.insert_local_shape("path",RustSlotShape::for_storage(JavaType::String));
        let ctx=tests::lower_test_ctx_with_facts(facts);
        let args=[crate::parser::parse_expr("path")];
        let ArgumentLoweringPlan::Shaped(shapes)=plan_constructor_arguments_with_signature_fallback(
            resolved.as_ref(),&args,&env,ctx.signatures,&crate::parser::parse_type("FileInputStream"),"new",ctx.facts,
        ) else {return false;};
        shapes[0].optional_element_type().is_some()
    };
    assert!(inspect(facts(),ShapeEnv::new(),None));
    let mut binder=ShapeEnv::new();binder.insert_type_param_declaration("FileInputStream",None);
    assert!(!inspect(facts(),binder,None),"scoped binder cannot acquire native ABI");
    let mut mapped=facts();mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"java.io.FileInputStream".into(),rust_type_name:"OtherStream".into(),reference_identity_method:None,
        provenance:crate::facts::FactProvenance::UserOverride,
    });
    assert!(!inspect(mapped,ShapeEnv::new(),None),"mapped backend retains its own ABI");
    let parsed=crate::parser::parse_java_source("class FileInputStream {FileInputStream(String path){}}");
    let mut source=facts();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(!inspect(source,ShapeEnv::new(),None),"SOURCE declaration cannot acquire native ABI");
    let wrong=ResolvedConstructor {invocation:None,declaring_type:"java.io.FileInputStream".into(),rust_name:"new".into(),
        constructed_type:crate::parser::parse_type("java.io.FileInputStream"),
        params:vec![crate::java_ir::Param {name:"path".into(),source_name:"path".into(),
            ty:crate::parser::parse_type("java.io.File"),is_varargs:false,binding:None}],arg_coercions:vec![]};
    assert!(!inspect(facts(),ShapeEnv::new(),Some(wrong)),"selected File descriptor cannot consume String actual");
}
