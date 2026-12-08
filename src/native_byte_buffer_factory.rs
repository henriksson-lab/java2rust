//! One current original METHOD and default native factory contract, shared by
//! storage analysis and emission. A leaf name never selects this operation.
use crate::facts::{CallableKind, FacadeAbiFact, FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness};
use crate::java_ir::{CallKind, Expr, JavaType, PrimitiveType, Program, ResolvedCall};
use crate::original_java_authority::{InvocationMode, ReceiverRole};
use crate::original_string_type_binding::{PreparedCurrentMethodSelection, PreparedOriginalTypeReplay};

pub(crate) const OWNER: &str = "java.nio.ByteBuffer";
const RESULT: &str = "Ljava/nio/ByteBuffer;";
const CHAR_OWNER: &str = "java.nio.CharBuffer";
const CHAR_RESULT: &str = "Ljava/nio/CharBuffer;";

#[cfg(test)]
std::thread_local! {
    static IN_PROGRAM_SCOPE_ATTEMPTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
pub(crate) fn take_in_program_scope_attempts() -> usize {
    IN_PROGRAM_SCOPE_ATTEMPTS.with(|count| count.replace(0))
}

/// A negative planning filter over immutable original observations. Passing
/// this filter supplies neither current-body freshness nor executable authority.
pub(crate) fn original_method_candidate(
    selected: &crate::original_java_authority::PreparedOriginalMethodSelection,
    name: &str, arity: usize,
) -> bool {
    let owner = selected.target_binary_owner();
    let result = if owner == OWNER { RESULT } else { CHAR_RESULT };
    let (name, descriptor) = match (owner, name, arity) {
        (OWNER, "allocate", 1) => ("allocate", "(I)Ljava/nio/ByteBuffer;"),
        (OWNER, "allocateDirect" | "allocate_direct", 1) => ("allocateDirect", "(I)Ljava/nio/ByteBuffer;"),
        (OWNER, "wrap", 1) => ("wrap", "([B)Ljava/nio/ByteBuffer;"),
        (OWNER, "wrap", 3) => ("wrap", "([BII)Ljava/nio/ByteBuffer;"),
        (CHAR_OWNER, "wrap", 1) => ("wrap", "([C)Ljava/nio/CharBuffer;"),
        (CHAR_OWNER, "wrap", 3) => ("wrap", "([CII)Ljava/nio/CharBuffer;"),
        _ => return false,
    };
    selected.target_origin() == "CLASS"
        && selected.target_module() == "java.base" && selected.target_source_owner().is_none()
        && selected.target_source_declaration().is_none() && selected.java_name() == name
        && selected.invocation_mode() == InvocationMode::Static
        && selected.receiver_role() == ReceiverRole::Type
        && selected.declared_erasure_descriptor() == descriptor
        && selected.instantiated_descriptor() == descriptor
        && selected.invocation_result_descriptor() == result
        && selected.modifiers().iter().any(|flag| flag == "PUBLIC")
        && selected.modifiers().iter().any(|flag| flag == "STATIC")
}

pub(crate) struct Factory<'a> {
    abi: &'a FacadeAbiFact,
    java_name: &'static str,
    owner: &'static str,
}
impl<'a> Factory<'a> {
    pub(crate) fn abi(&self) -> &'a FacadeAbiFact { self.abi }
    pub(crate) fn java_name(&self) -> &'static str { self.java_name }
    pub(crate) fn owner(&self) -> &'static str { self.owner }
}

pub(crate) fn from_current_method<'a>(
    current: &PreparedCurrentMethodSelection<'_>, expr: &Expr,
    resolved: Option<&ResolvedCall>, facts: &'a FactSet,
) -> Option<Factory<'a>> {
    let Expr::Call {origin, receiver:Some(_), name, args, ..}=expr else{return None;};
    let selected=current.original_selection();
    if origin.original_site()!=Some(selected.original_site())
        || !original_method_candidate(selected, name, args.len()) { return None; }
    let (owner, aliases, element) = match selected.target_binary_owner() {
        OWNER => (OWNER, &["ByteBuffer", OWNER, "JavaNioByteBuffer"][..], PrimitiveType::Byte),
        CHAR_OWNER => (CHAR_OWNER, &["CharBuffer", CHAR_OWNER][..], PrimitiveType::Char),
        _ => return None,
    };
    let (java_name, path, types, slots)=match (owner,name.as_str(),args.len()) {
        (OWNER,"allocate",1)=>("allocate","JavaNioByteBuffer::allocate",
            vec![JavaType::Primitive(PrimitiveType::Int)],vec![FacadeSlot::Owned]),
        (OWNER,"allocateDirect"|"allocate_direct",1)=>("allocateDirect","JavaNioByteBuffer::allocate_direct",
            vec![JavaType::Primitive(PrimitiveType::Int)],vec![FacadeSlot::Owned]),
        (OWNER | CHAR_OWNER,"wrap",arity @ (1|3))=>{
            let mut types=vec![JavaType::Array(Box::new(JavaType::Primitive(element)))];
            types.extend((1..arity).map(|_|JavaType::Primitive(PrimitiveType::Int)));
            let mut slots=vec![FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed))];
            slots.extend((1..arity).map(|_|FacadeSlot::Owned));
            let path=match (owner,arity) {
                (OWNER,1) => "JavaNioByteBuffer::wrap",
                (OWNER,3) => "JavaNioByteBuffer::wrap_range",
                (CHAR_OWNER,1) => "CharBuffer::wrap",
                (CHAR_OWNER,3) => "CharBuffer::wrap_range",
                _ => return None,
            };
            ("wrap",path,types,slots)
        },
        _=>return None,
    };
    if !crate::native_operation_backend::default_owner(owner,facts)
        || !crate::native_operation_backend::default_member(owner,java_name,args.len(),&types,facts)
        || resolved.is_some_and(|call| !call.invocation_is_consistent()
            || call.kind!=CallKind::Static
            || (call.declaring_type!=owner && !(owner==CHAR_OWNER && call.declaring_type=="CharBuffer"))
            || !(call.rust_name==path.rsplit("::").next().unwrap()
                || (java_name=="wrap" && (call.rust_name=="wrap" || call.rust_name==format!("wrap_{}",args.len()))))
            || call.arg_target_types!=types)
    {return None;}
    let abi=facts.facade_abi_for_external_call(owner,java_name,args.len(),&types)?;
    if abi.provenance!=FactProvenance::BuiltinExternalModel
        || !aliases.contains(&abi.key.owner_type())
        || abi.key.member_name()!=java_name || abi.key.kind()!=CallableKind::Method
        || !matches!(abi.key.staticness(),Staticness::Static|Staticness::Unknown)
        || abi.rust_path!=path || abi.receiver!=ReceiverAbi::AssociatedFunction
        || abi.args!=slots || abi.return_slot!=FacadeSlot::Owned || abi.result!=ResultAbi::ResultWrapped
        || abi.borrow_source.is_some() || abi.borrowed_return_recovery.is_some()
    {return None;}
    Some(Factory {abi,java_name,owner})
}

/// Usage walks the actual current program, before capture copies are appended.
/// Require that exact owner and expression pointer as well as current-body
/// replay; this cannot authenticate a detached same-site expression.
pub(crate) fn in_program<'a>(
    expr: &Expr, owner: &str, program: &Program,
    prepared: &PreparedOriginalTypeReplay, facts: &'a FactSet,
) -> Option<Factory<'a>> {
    let Expr::Call {name,args,resolved,origin,..}=expr else{return None;};
    if !matches!((name.as_str(),args.len()),("allocate"|"allocateDirect"|"allocate_direct",1)|("wrap",1|3)){return None;}
    let original = prepared.method_selections()?.selection_for_call_snapshot(origin.original_site()?).ok()??;
    if !original_method_candidate(original, name, args.len()) { return None; }
    let mut owners=crate::original_java_authority::source_declaration_sites(program)
        .into_iter().map(|site|site.owner()).filter(|ty|ty.name==owner);
    let owner=owners.next()?;
    if owners.next().is_some(){return None;}
    let mut occurrences=0;
    crate::semantic_analysis::walk_type_exprs(owner,&mut |candidate|
        if std::ptr::eq(candidate,expr){occurrences+=1;});
    if occurrences!=1{return None;}
    #[cfg(test)] IN_PROGRAM_SCOPE_ATTEMPTS.with(|count| count.set(count.get() + 1));
    let selected=match prepared.constructor_body_scope(program).ok()? {
        Some(scope)=>scope.method_selection(owner,expr).ok().flatten()?,
        None=>prepared.capture_preserved_named_method_selection(program,owner,expr).ok().flatten()?,
    };
    from_current_method(&selected,expr,resolved.as_ref(),facts)
}
