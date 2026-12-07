//! SOURCE argument evaluation must finish before an inline payload is lent.
use super::*;
use super::native_path_original_contracts::{prepared_original_batch,prepared_batch_method};

const SOURCE:&str=r#"
class UniqueReceiver {
    int calls;
    int position(){calls++;return 1;}
    int checked(boolean fail) throws Exception {calls++;if(fail)throw new Exception("inner");return 1;}
    int get(int index){calls++;return index;}
}
class RetainedReceiver {
    RetainedReceiver alias;
    int calls;
    RetainedReceiver(){alias=this;}
    int position(){calls++;return 1;}
    int get(int index){calls++;return index;}
}
class SourceStage {
    static RetainedReceiver saved;
    static int mark() throws Exception {throw new Exception("argument first");}
    static int required(){UniqueReceiver source=new UniqueReceiver();return source.get(source.position())+source.calls;}
    static int checked(boolean fail) throws Exception {UniqueReceiver source=new UniqueReceiver();return source.get(source.checked(fail))+source.calls;}
    static int nullable() throws Exception {UniqueReceiver source=null;return source.get(mark());}
    static int retained(){RetainedReceiver source=new RetainedReceiver();RetainedReceiver alias=source;return source.get(alias.position());}
    static int field(){return saved.get(saved.position());}
    static int reassign(){RetainedReceiver first=new RetainedReceiver();RetainedReceiver next=new RetainedReceiver();RetainedReceiver current=first;return current.get((current=next).position())+first.calls;}
}
"#;
fn emitted(batch:&'static native_path_original_contracts::PreparedOriginalBatch,method:&str)->String {
    let(ctx,_,_)=prepared_batch_method(batch,"SourceStage",method);
    let owner=find_context_type_decl_by_erased_name(ctx,"SourceStage").unwrap();
    let mut file=RustFile::default();let mut diagnostics=DiagnosticBag::default();let mut equals=Vec::new();
    lower_type(ctx.program,owner,&mut file,&mut diagnostics,ctx,&HashSet::new(),&mut equals);
    assert!(!diagnostics.has_errors(),"{diagnostics:?}");emit::emit_file(&file)
}
fn method<'a>(text:&'a str,name:&str)->&'a str {
    let owner=text.split_once("impl SourceStage {").expect("SOURCE implementation").1;
    let body=owner.split_once(&format!("pub fn {name}(")).expect("SOURCE method").1;
    body.split("\n    pub fn ").next().unwrap()
}
#[test]
fn required_source_receiver_arguments_complete_before_late_payload_loan(){
    let batch=prepared_original_batch(vec![("SourceStage.java",SOURCE)]);
    let text=emitted(batch,"required");let body=method(&text,"required");
    assert!(!body.contains("compile_error!"),"{body}");
    assert!(!body.contains("source.get(source.position())"),"{body}");
    let inner=body.find("source.position()").expect("original inner call");
    let loan=body[inner..].find("&mut source").expect("late original payload loan")+inner;
    let outer=body.find(".get(").expect("outer invocation");
    assert!(inner<loan&&loan<outer,"{body}");
    assert_eq!(body.matches("source.position()").count(),1,"{body}");
    assert!(!body.contains("clone(&source)"),"inline payload must not be copied: {body}");
    assert!(body.contains("source.calls"),"original binding remains live: {body}");
}
#[test]
fn checked_source_receiver_argument_propagates_once_before_outer_invocation(){
    let batch=prepared_original_batch(vec![("SourceStage.java",SOURCE)]);
    let text=emitted(batch,"checked");let body=method(&text,"checked");
    assert!(!body.contains("compile_error!"),"{body}");
    assert_eq!(body.matches(".checked(").count(),1,"{body}");
    let inner=body.find(".checked(").unwrap();
    let loan=body[inner..].find("&mut source").expect("late outer loan")+inner;
    assert!(body[inner..loan].contains('?'),"propagate inner failure before outer loan: {body}");
    assert!(inner<loan&&loan<body.find(".get(").unwrap(),"{body}");
    assert!(!body.contains("unwrap_or_else(|ex| panic!"),"{body}");
}
#[test]
fn nullable_and_retained_source_receiver_staging_preserves_reference_protocols(){
    let batch=prepared_original_batch(vec![("SourceStage.java",SOURCE)]);
    let text=emitted(batch,"nullable");let body=method(&text,"nullable");
    assert!(!body.contains("compile_error!"),"{body}");
    let present=body.find(".is_some()").expect("raw nullable reference presence");
    let argument=body.find("::mark(").expect("effectful argument");
    let null=body.find("Java null receiver").expect("late required receiver check");
    assert!(present<argument&&argument<null,"{body}");
    for name in ["retained","field","reassign"] {
        let body=method(&text,name);
        assert!(!body.contains("compile_error!")&&!body.contains("source receiver rebinding"),"{name}: {body}");
        assert!(body.contains("clone"),"retain original canonical header: {name}: {body}");
        assert!(body.contains(".get(")||body.contains("RetainedReceiver::get_with_outer("),
            "invoke actual SOURCE method through its payload or owning companion: {name}: {body}");
    }
}
