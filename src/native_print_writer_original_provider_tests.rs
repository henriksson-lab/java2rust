use super::*;
use crate::facts::{CallableKey,ExternalCrateTypeMappingFact};
fn facts()->FactSet {let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;facts}
fn ty(name:&str)->JavaType {crate::parser::parse_hierarchy_type(name)}
fn descriptor(formal:&str,auto:bool)->ResolvedConstructor {
    let param=|name:&str,ty|crate::java_ir::Param{name:name.into(),source_name:name.into(),ty,is_varargs:false,binding:None};
    let mut params=vec![param("out",ty(formal))];if auto{params.push(param("autoFlush",JavaType::Primitive(PrimitiveType::Boolean)));}
    ResolvedConstructor{invocation:None,declaring_type:"java.io.PrintWriter".into(),rust_name:"new".into(),
        constructed_type:ty("java.io.PrintWriter"),params,arg_coercions:vec![]}
}

#[test]
fn current_native_print_writer_requires_complete_positive_compiled_abi(){
    let current=facts();
    assert!(selected("PrintWriter",&current).is_some());assert!(selected("java.io.PrintWriter",&current).is_some());
    for owner in ["q.PrintWriter","JavaIoPrintWriter","Writer","java.io.Writer"] {assert!(selected(owner,&current).is_none(),"{owner}");}
    assert!(selected("PrintWriter",&FactSet::default()).is_none());
    for arity in [1,2] {
        let mut missing=current.clone();missing.external_constructor_rust_result_facts.retain(|r|
            !crate::facts::external_type_name_matches(&r.type_name,"java.io.PrintWriter")||r.arg_count!=arity);
        assert!(selected("PrintWriter",&missing).is_none(),"required constructor arity {arity}");
    }
    for method in ["flush","close","checkError"] {
        for axis in 0..7 {
            let mut altered=current.clone();let mut row=altered.facade_abi_for_external_call("java.io.PrintWriter",method,0,&[]).unwrap().clone();
            altered.facade_abi_facts.retain(|r|r.key!=row.key);
            match axis {
                0=>row.rust_path="Other::operation".into(),1=>row.receiver=ReceiverAbi::OwnedSelf,
                2=>row.args=vec![FacadeSlot::Owned],3=>row.return_slot=FacadeSlot::Borrowed,
                4=>row.result=ResultAbi::Plain,5=>row.provenance=FactProvenance::UserOverride,
                _=>row.key=CallableKey::method("java.io.PrintWriter",method,Staticness::Unknown,0),
            }
            altered.facade_abi_facts.push(row);assert!(selected("PrintWriter",&altered).is_none(),"{method} axis{axis}");
        }
    }
}

#[test]
fn selected_constructor_preserves_nullable_overload_identity_and_finite_native_inventory(){
    use NativePrintWriterConstructorKind::*;
    let current=facts();let owner=ty("java.io.PrintWriter");
    for (actual,kind,formal) in [("Writer",Writer,"java.io.Writer"),("StringWriter",Writer,"java.io.Writer"),
        ("OutputStreamWriter",Writer,"java.io.Writer"),("BufferedWriter",Writer,"java.io.Writer"),
        ("PrintWriter",Writer,"java.io.Writer"),("OutputStream",OutputStream,"java.io.OutputStream"),
        ("PrintStream",OutputStream,"java.io.OutputStream"),("ByteArrayOutputStream",OutputStream,"java.io.OutputStream"),
        ("FileOutputStream",OutputStream,"java.io.OutputStream")] {
        let mut env=TypeEnv::default();env.insert_local("out",crate::types::nullable_java_type(ty(actual)));
        for auto in [false,true] {
            let mut args=vec![crate::parser::parse_expr("out")];if auto{args.push(crate::parser::parse_expr("true"));}
            assert_eq!(selected_constructor(&owner,Some(&descriptor(formal,auto)),&args,&env,&current),Some(kind),"{actual},auto{auto}");
        }
    }
    let env=TypeEnv::default();
    for (input,kind,formal) in [("(java.io.Writer)null",Writer,"java.io.Writer"),
        ("(java.io.OutputStream)null",OutputStream,"java.io.OutputStream")] {
        assert_eq!(selected_constructor(&owner,Some(&descriptor(formal,false)),&[crate::parser::parse_expr(input)],&env,&current),Some(kind));
    }
    for input in ["null","\"filename\"","new Object()"] {
        assert!(selected_constructor(&owner,None,&[crate::parser::parse_expr(input)],&env,&current).is_none(),"{input}");
    }
    let mut env=TypeEnv::default();env.insert_local("out",ty("StringWriter"));let args=[crate::parser::parse_expr("out")];
    assert!(selected_constructor(&owner,Some(&descriptor("java.io.OutputStream",false)),&args,&env,&current).is_none());
    let mut foreign=descriptor("java.io.Writer",false);foreign.declaring_type="q.PrintWriter".into();
    assert!(selected_constructor(&owner,Some(&foreign),&args,&env,&current).is_none());
    let mut varargs=descriptor("java.io.Writer",false);varargs.params[0].is_varargs=true;
    assert!(selected_constructor(&owner,Some(&varargs),&args,&env,&current).is_none());
}

#[test]
fn constructor_receipt_rejects_scoped_source_and_mapped_transport_owners(){
    let current=facts();let args=[crate::parser::parse_expr("out")];
    for name in ["PrintWriter","Writer","StringWriter","OutputStream","PrintStream"] {
        let mut env=TypeEnv::default();env.insert_local("out",ty(if name=="PrintWriter" {"StringWriter"} else {name}));
        env.insert_type_param_declaration(name,None);
        assert!(selected_constructor(&ty("PrintWriter"),None,&args,&env,&current).is_none(),"binder {name}");
    }
    let mut env=TypeEnv::default();env.insert_local("out",ty("StringWriter"));env.insert_static_type_alias("PrintWriter","q.PrintWriter");
    assert!(selected_constructor(&ty("PrintWriter"),None,&args,&env,&current).is_none());
    for name in ["PrintWriter","Writer","StringWriter","OutputStream","PrintStream"] {
        let mut mapped=current.clone();mapped.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
            type_name:format!("java.io.{name}"),rust_type_name:"MappedSink".into(),reference_identity_method:None,
            provenance:FactProvenance::UserOverride,
        });
        let mut env=TypeEnv::default();env.insert_local("out",ty(if name=="PrintWriter" {"StringWriter"} else {name}));
        assert!(selected_constructor(&ty("PrintWriter"),None,&args,&env,&mapped).is_none(),"mapping {name}");
    }
    let parsed=crate::parser::parse_java_source("class StringWriter {} abstract class Foreign extends java.io.Writer {}");
    let mut source=current.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    let mut env=TypeEnv::default();env.insert_local("out",ty("StringWriter"));
    assert!(selected_constructor(&ty("PrintWriter"),None,&args,&env,&source).is_none());
    env.insert_local("out",ty("Foreign"));assert!(selected_constructor(&ty("PrintWriter"),None,&args,&env,&source).is_none());
    for owner in ["PrintWriter","java.io.PrintWriter","Writer","java.io.Writer","OutputStream","java.io.OutputStream","PrintStream","java.io.PrintStream"] {
        let mut changed=current.clone();changed.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
            receiver_type:Some(owner.into()),method_name:"println".into(),arg_count:Some(1),returns_result:false,
            provenance:FactProvenance::UserOverride,
        });assert!(selected("PrintWriter",&changed).is_none(),"member override {owner}");
    }
}

#[test]
fn unrelated_nested_output_stream_cannot_replace_java_io_provider_axes(){
    let base=facts();
    for provenance in [FactProvenance::ExternalLibraryPack,FactProvenance::UserOverride,FactProvenance::ParsedSource] {
        let mut enriched=base.clone();
        for name in ["Base64.OutputStream","net.sourceforge.iharder.base64.Base64.OutputStream"] {
            enriched.hierarchy_overrides.push(crate::facts::HierarchyOverride {
                type_name:name.into(),strategy:crate::facts::HierarchyStrategy::ErasedObject,provenance,
            });
            enriched.type_capability_overrides.push(crate::facts::TypeCapabilityOverride {
                type_name:name.into(),copy:None,clone:Some(true),string_like:None,sequence_like:None,
                implements:vec![],extends:None,final_type:Some(true),object_safe_trait:None,provenance,
            });
            enriched.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
                type_name:name.into(),rust_type_name:"Base64Sink".into(),reference_identity_method:None,provenance,
            });
        }
        assert!(current("OutputStream",&enriched));assert!(current("java.io.OutputStream",&enriched));
        assert!(selected("PrintWriter",&enriched).is_some(),"unrelated nested owner: {provenance:?}");
        enriched.hierarchy_overrides.push(crate::facts::HierarchyOverride {
            type_name:"java.io.OutputStream".into(),strategy:crate::facts::HierarchyStrategy::ErasedObject,
            provenance:FactProvenance::UserOverride,
        });
        assert!(selected("PrintWriter",&enriched).is_none(),"real current owner override still vetoes");
    }
    for owner in ["String","java.lang.String","StringBuilder","java.lang.StringBuilder","StringBuffer","java.lang.StringBuffer"] {
        assert!(current(owner,&base),"native text guard {owner}");
        let mut unrelated=base.clone();unrelated.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
            receiver_type:Some(format!("q.Container.{}",owner.rsplit('.').next().unwrap())),
            method_name:"toString".into(),arg_count:Some(0),returns_result:true,provenance:FactProvenance::UserOverride,
        });
        assert!(current(owner,&unrelated),"unrelated nested text member");
        unrelated.external_rust_result_facts.last_mut().unwrap().receiver_type=Some(owner.into());
        assert!(!current(owner,&unrelated),"real text member override");
    }
}

#[test]
fn actual_builtin_pack_enrichment_does_not_disable_native_print_writer(){
    let external=facts();
    let parsed=crate::parser::parse_java_source(include_str!("../tests/fixtures/NativePrintWriterOriginalProbe.java"));
    let resolved=crate::resolve::resolve_program_with_source_program_and_facts(
        &parsed.program,parsed.diagnostics,&parsed.program,&external);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    let analyzed=crate::semantic_analysis::analyze_program(&resolved.program,&resolved.facts,&external);
    assert!(analyzed.facts.hierarchy_overrides.iter().any(|row|
        row.type_name=="Base64.OutputStream"&&row.provenance==FactProvenance::ExternalLibraryPack),
        "real builtin pack metadata must be present for this regression");
    assert!(selected("java.io.PrintWriter",&analyzed.facts).is_some());
}
