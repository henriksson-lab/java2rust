use super::*;

const FIELD: &str = r#"
    public class PhysicalArgumentUnit {
        static Cell saved;
        static int consume(Cell value) {
            if (value == null) return -1;
            saved = value;
            value.touch();
            return value.value;
        }
        static int run(Holder holder) { return consume(holder.required); }
    }
    class Holder { final Cell required = new Cell(); Cell nullable; }
    class Cell { int value; void touch() { value++; } }
"#;

#[test]
fn source_field_argument_completes_the_current_target_once_in_both_plans() {
    let base=super::tests::planned_source_header_test_ctx(FIELD);
    let owner=&base.program.types[0];
    let method=base.current_method_decl.unwrap();
    let signature=base.signatures.required_method_signature(owner,method);
    let consume=owner.members.iter().find_map(|member|match member {
        Member::Method(method) if method.name=="consume"=>Some(method),_=>None,
    }).unwrap();
    let target=base.signatures.required_method_signature(owner,consume).params()[0].shape().clone();
    assert_eq!(target.ownership,OwnershipShape::Owned);
    assert!(target.optional_element_type().is_some());
    let statement=&method.body.as_ref().unwrap().statements[0];
    let Stmt::Return(Some(Expr::Call {args,..}))=statement else{panic!("actual source call");};
    let mut env=shape_env_for_method(owner,method,signature,base.signatures);
    let ctx=LowerCtx {current_method:Some(&method.name),current_local_shapes:signature.locals(),
        current_stmt:Some(statement),result_propagation_mode:ResultPropagationMode::Propagate,..base};
    seed_primary_type_fields(&mut env,base.program,base.signatures);
    let slot=argument_slot(target.clone());
    let current=current_source_slot_view(slot.clone(),ctx.representations,ctx.facts);
    let expected=slot_target_shape(&current).unwrap();
    for plan in [ArgumentLoweringPlan::Shaped(vec![target.clone()]),
        ArgumentLoweringPlan::Slotted(vec![slot.clone()])]
    {
        let values=lower_args_with_plan(args,&env,plan,ctx);
        assert_eq!(values.len(),1);
        assert_eq!(values[0].recorded_slot_shape(),Some(expected),
            "record the complete physical destination, not its optional element");
        let text=emit::emit_expr(&values[0]);
        assert_eq!(text.matches("Some(").count(),1,"one Java null shell: {text}");
        assert!(!text.contains("Some(Some("),"{text}");
        assert!(!text.contains("Cell::new"),"a field read copies its owner: {text}");
        assert!(!text.contains("borrow().clone()")&&!text.contains("borrow_mut().clone()"),"no payload copy: {text}");
    }
}

#[test]
fn source_field_completion_does_not_authorize_foreign_borrowed_or_replaced_slots() {
    let base=super::tests::planned_source_header_test_ctx(FIELD);
    let owner=&base.program.types[0];
    let method=base.current_method_decl.unwrap();
    let signature=base.signatures.required_method_signature(owner,method);
    let consume=owner.members.iter().find_map(|member|match member {
        Member::Method(method)if method.name=="consume"=>Some(method),_=>None,
    }).unwrap();
    let target=base.signatures.required_method_signature(owner,consume).params()[0].shape().clone();
    let Stmt::Return(Some(Expr::Call {args,..}))=&method.body.as_ref().unwrap().statements[0]
        else{panic!("actual field call");};
    let env=shape_env_for_method(owner,method,signature,base.signatures);
    let ctx=LowerCtx {current_method:Some(&method.name),current_local_shapes:signature.locals(),..base};
    let mut borrowed=target.clone();borrowed.ownership=OwnershipShape::SharedBorrow;
    assert!(lower_current_source_reference_field_argument(&args[0],&env,&argument_slot(borrowed),ctx).is_none());
    let mut foreign=target.clone();foreign.java_ty=crate::parser::parse_type("Holder");
    assert!(lower_current_source_reference_field_argument(&args[0],&env,&argument_slot(foreign),ctx).is_none());
    let mut replaced=base.facts.clone();
    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"Cell".into(),rust_type_name:"Cell".into(),reference_identity_method:None,
        provenance:crate::facts::FactProvenance::UserOverride});
    assert!(lower_current_source_reference_field_argument(&args[0],&env,&argument_slot(target),
        LowerCtx {facts:&replaced,..ctx}).is_none(),"same rendered spelling is not a source-owner lease");
}

#[test]
fn field_call_emission_preserves_one_null_shell_and_the_live_owner() {
    let translated=crate::translate_source(FIELD);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let run=super::source_frame_contracts::emitted_method(&translated.rust,"PhysicalArgumentUnit","run");
    assert!(run.contains("::consume("),"actual selected consumer: {run}");
    assert!(!run.contains("Some(Some("),"{run}");
    assert_eq!(run.matches("Some(").count(),1,"{run}");
}

const CONSTRUCTOR: &str=r#"
    public class ConstructorArgumentUnit {
        static Cell saved;
        static int consume(Cell value) {
            if (value == null) return -1;
            saved = value;
            value.touch();
            return value.value;
        }
        static int run() { return consume(new Cell()); }
    }
    class Cell {
        static int marker = initialize();
        static int initialize() { return 7; }
        int value;
        void touch() { value++; }
    }
"#;

#[test]
fn constructed_source_header_completion_survives_only_its_owned_init_wrapper() {
    let base=super::tests::planned_source_header_test_ctx(CONSTRUCTOR);
    let owner=&base.program.types[0];
    let method=base.current_method_decl.unwrap();
    let consume=owner.members.iter().find_map(|member|match member {
        Member::Method(method) if method.name=="consume"=>Some(method),_=>None,
    }).unwrap();
    let target=base.signatures.required_method_signature(owner,consume).params()[0].shape();
    let required=optional_element_slot_shape_with_facts(target,target.optional_element_type().unwrap(),base.facts);
    let Stmt::Return(Some(Expr::Call {args,..}))=&method.body.as_ref().unwrap().statements[0]
        else{panic!("actual constructor argument");};
    let raw=function_call_projection(RustExpr::path(["Cell","new"]),vec![]);
    assert!(!source_new_has_completed_required_header(&raw,&args[0],&required,base),"bare payload lacks completion");
    let header=wrap_bare_shared_constructor_for_assignment_slot(raw.clone(),&required,base);
    assert!(source_new_has_completed_required_header(&header,&args[0],&required,base),"actual allocated header: {}",emit::emit_expr(&header));
    let ordered=completed_new_initialization_block(RustExpr::Var("initialize_once".into()),header.clone());
    assert!(source_new_has_completed_required_header(&ordered,&args[0],&required,base));
    assert!(crate::coercion::expr_is_result_propagated(&ordered));
    let arbitrary=RustExpr::Block {stmts:vec![],tail:Some(Box::new(header.clone()))};
    assert!(!source_new_has_completed_required_header(&arbitrary,&args[0],&required,base),
        "an arbitrary block tail cannot publish its nested metadata");
    let variable=Expr::Var("live".into(),Default::default());
    assert!(!source_new_has_completed_required_header(&header,&variable,&required,base),
        "do not suppress live-local reference copying");
    let optional=RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(target.clone()),raw.clone());
    assert!(!source_new_has_completed_required_header(&optional,&args[0],&required,base));
    let mut borrowed=required.clone();borrowed.ownership=OwnershipShape::SharedBorrow;
    let borrowed=RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(borrowed),raw.clone());
    assert!(!source_new_has_completed_required_header(&borrowed,&args[0],&required,base));
    let plain=RustExpr::shaped_as(RustExprShape::PlainValue,Some(required.clone()),raw);
    assert!(!source_new_has_completed_required_header(&plain,&args[0],&required,base));
    let mut wrong=required.clone();
    wrong.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,!required.native_allocation.sync());
    assert_ne!(wrong,required);
    let wrong=RustExpr::shaped_as(RustExprShape::SlotAdapted,Some(wrong),header.clone());
    assert!(!source_new_has_completed_required_header(&wrong,&args[0],&required,base),"native allocation axes cannot be ignored");
}

#[test]
fn optional_source_constructor_argument_keeps_one_owner_after_class_initialization() {
    let translated=crate::translate_source(CONSTRUCTOR);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let run=super::source_frame_contracts::emitted_method(&translated.rust,"ConstructorArgumentUnit","run");
    assert_eq!(run.matches("std::sync::Arc::new(").count(),1,"one original owner: {run}");
    assert_eq!(run.matches("std::sync::Mutex::new(").count(),1,"one payload cell: {run}");
    assert_eq!(run.matches("Some(").count(),1,"one null shell: {run}");
    assert_eq!(run.matches("Cell::new(").count(),1,"one constructor call: {run}");
    assert!(run.find("Cell::__java_class_init()").unwrap()<run.find("Cell::new(").unwrap(),"class initialization precedes construction: {run}");
}
