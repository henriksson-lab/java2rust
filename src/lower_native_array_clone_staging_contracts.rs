//! Fresh clone birth domain, distinct from converting an existing array header.
use super::*;
use super::native_path_original_contracts::{prepared_original_batch, prepared_batch_method};

const SOURCE:&str=r#"import java.nio.ByteBuffer;
class AliasClone {
    byte[] saved;
    public byte[] clone(){return saved;}
}
class CloneStage {
    static int evaluations;
    static byte[] saved;
    static byte[] maybe(boolean fail) throws Exception {
        evaluations++;
        if(fail)throw new Exception("clone receiver");
        return saved;
    }
    static boolean direct(ByteBuffer buffer,byte[] source) {
        byte[] alias=source;
        boolean identity=alias==source;
        source[0]=source[0];
        buffer.get(source.clone());
        return identity&&source.length==3;
    }
    static void checked(ByteBuffer buffer,boolean fail) throws Exception {
        buffer.get(maybe(fail).clone());
    }
    static void source(ByteBuffer buffer,AliasClone source){buffer.get(source.clone());}
}"#;

fn owner_method<'a>(text:&'a str,name:&str)->&'a str {
    let owner=text.split_once("impl CloneStage {").expect("actual SOURCE owner").1;
    let signature=format!("pub fn {name}(");
    let body=owner.split_once(&signature).expect("actual method").1;
    body.split("\n    pub fn ").next().unwrap()
}
// Follow the actual borrowed header back to its completed staging initializer.
// This does not assume the temporary's spelling, or confuse constructor token
// order with evaluation of its nested argument expression.
fn staged_bulk_array(body:&str)->(&str,usize) {
    let before_get=body.split_once(".get_array(").expect("actual bulk consumer").0;
    let borrowed=before_get.rsplit_once("Some(&").expect("borrowed array header").1;
    let header=borrowed.split_once(')').expect("completed header borrow").0;
    let binding=format!("let {header} = ");
    let start=before_get.find(&binding).expect("owned staged array binding")+binding.len();
    let end=before_get.rfind("; { let ").expect("staging completes before call operands");
    assert!(start<end,"{body}");
    (&body[start..end],end)
}
fn emitted(batch:&'static native_path_original_contracts::PreparedOriginalBatch,method:&str)->String {
    let(ctx,_,_)=prepared_batch_method(batch,"CloneStage",method);
    let owner=find_context_type_decl_by_erased_name(ctx,"CloneStage").unwrap();
    let mut file=RustFile::default();let mut diagnostics=DiagnosticBag::default();let mut equals=Vec::new();
    lower_type(ctx.program,owner,&mut file,&mut diagnostics,ctx,&HashSet::new(),&mut equals);
    assert!(!diagnostics.has_errors(),"{diagnostics:?}");emit::emit_file(&file)
}

#[test]
fn fresh_array_clone_argument_stages_new_sync_owner_before_bulk_borrow(){
    let batch=prepared_original_batch(vec![("CloneStage.java",SOURCE)]);
    let(ctx,env,_)=prepared_batch_method(batch,"CloneStage","direct");
    let source=physical_call_value_shape(&Expr::Var("source".into(),Default::default()),&env,ctx);
    assert!(source.native_allocation.shared()&&!source.native_allocation.sync(),"actual source keeps its local header: {source:?}");
    let text=emitted(batch,"direct");let body=owner_method(&text,"direct");
    assert!(!body.contains("compile_error!"),"{body}");
    let(stage,completed)=staged_bulk_array(body);
    assert!(stage.contains("std::sync::Arc::new(std::sync::Mutex::new("),
        "fresh copy must acquire its required domain before it is borrowed: {body}");
    assert!(stage.contains("java_inherit_sync_array_class")||stage.contains("java_register_sync_array_class"),"{body}");
    assert!(stage.contains(".borrow()"),"original source keeps its local RefCell payload: {body}");
    assert_eq!(stage.matches("let __java_array_clone_contents").count(),1,"one new array copy: {body}");
    assert!(completed<body.find(".get_array(").unwrap(),"new owner completes before consumer: {body}");
    assert!(body.contains("java_reference_equals"),"source aliases retain their own original header: {body}");
}

#[test]
fn fresh_array_clone_staging_preserves_checked_nullable_receiver_once(){
    let batch=prepared_original_batch(vec![("CloneStage.java",SOURCE)]);
    let text=emitted(batch,"checked");let body=owner_method(&text,"checked");
    assert!(!body.contains("compile_error!"),"{body}");
    assert_eq!(body.matches("CloneStage::maybe(").count(),1,"checked producer once: {body}");
    assert!(!body.contains("unwrap_or_else(|ex| panic!"),"keep the original Result: {body}");
    let(stage,completed)=staged_bulk_array(body);
    assert!(stage.contains("std::sync::Arc::new(std::sync::Mutex::new("),"{body}");
    assert!(stage.contains("java_inherit_sync_array_class")||stage.contains("java_register_sync_array_class"),"{body}");
    assert_eq!(stage.matches("let __java_array_clone_contents").count(),1,"one checked array copy: {body}");
    let producer=body.find("CloneStage::maybe(").unwrap();
    let after_producer=body[producer..].split_once(')').expect("completed maybe(fail) call").1;
    assert!(after_producer.trim_start().starts_with('?'),"checked producer completes before the null projection: {body}");
    let null=body.find("NullPointerException").expect("clone must null-check its source");
    let copy=body.find("let __java_array_clone_contents").unwrap();
    let get=body.find(".get_array(").unwrap();
    // Rust evaluates the checked receiver and copy inside the new owner's
    // initializer. Its Arc::new token can precede both in emitted source.
    assert!(producer<null&&producer<copy&&null<completed&&copy<completed&&completed<get,"{body}");
    assert!(stage.contains("?"),"original checked/null errors propagate from the staged initializer: {body}");

}

#[test]
fn fresh_array_clone_demand_rejects_source_clone_and_keeps_alias_and_reference_view_boundaries(){
    let batch=prepared_original_batch(vec![("CloneStage.java",SOURCE)]);
    let(ctx,mut env,method)=prepared_batch_method(batch,"CloneStage","source");
    let Stmt::Expr(Expr::Call{args,..})=&method.body.as_ref().unwrap().statements[0]else{panic!("actual get statement")};
    assert!(fresh_native_array_clone_result_shape(&args[0],&env,ctx).is_none(),"a SOURCE clone can return an existing alias");
    let mut local=RustSlotShape::for_storage(crate::parser::parse_type("byte[]"));
    local.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,false);
    let mut sync=local.clone();sync.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,true);
    let plan=crate::conversion_plan::shape_coercion_plan_with_facts(&local,&sync,ctx.facts);
    assert!(matches!(plan.native_allocation(),crate::conversion_plan::NativeAllocationCoercionPolicy::UnsupportedPlacementChange{..}),
        "an already published Rc array must not acquire an Arc identity");
    let mut reference=RustSlotShape::for_storage(crate::parser::parse_type("Object[]"));
    reference.view=ViewShape::ReferenceArray;reference.native_allocation=crate::storage_strategy::StoragePlacement::new(true,false,false);
    env.insert_local_shape("references",reference.clone());
    let expr=crate::parser::parse_expr("references.clone()");
    assert!(fresh_native_array_clone_result_shape(&expr,&env,ctx).is_none(),"a reference view keeps its own protocol");
    let mut target=reference;target.native_allocation=crate::storage_strategy::StoragePlacement::new(true,false,true);
    let Expr::Call{receiver,name,args,..}=&expr else{unreachable!()};
    let(value,_)=lower_java_array_clone_call_with_shape(receiver.as_deref(),name,args,&env,ctx,&ExprRefinements::default(),Some(&target)).unwrap();
    assert!(emit::emit_expr(&value).contains("reference-array clone destination requires a separately proved synchronized owner"));
}
