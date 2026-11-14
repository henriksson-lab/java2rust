use super::*;
use crate::java_ir::Literal;

fn prepared(source:&str)->(SourceSymbols,ResolvedProgram) {
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let census=crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut[(&mut parsed.program,source)],
    ).unwrap();
    crate::prepare_program_after_parse(&mut parsed.program,source);
    crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
    let catalog=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    catalog.normalize(&mut parsed.program);
    normalize_native_optional_units(&mut[&mut parsed.program]);
    let owned=census.seal_prepared(&parsed.program,&[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=source_symbols_from_prepared_original_types(&parsed.program,owned).unwrap();
    let result=resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,parsed.diagnostics,&symbols,&crate::stdlib::rust_stdlib_signature_facts());
    (symbols,result)
}

fn method<'a>(program:&'a Program,owner:&str,name:&str)->&'a MethodDecl {
    let owner=program.types.iter().find(|ty|ty.name==owner).unwrap();
    owner.members.iter().find_map(|member|match member {
        Member::Method(method) if method.name==name=>Some(method),_=>None,
    }).unwrap()
}

fn calls(method:&MethodDecl)->Vec<(ResolvedCall,Vec<Expr>)> {
    let mut out=Vec::new();
    crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(),&mut|expr| {
        if let Expr::Call{resolved:Some(call),args,..}=expr {
            out.push((call.clone(),args.clone()));
        }
    });
    out
}

const FIELD_CALLER:&str=r#"
package p;
interface Field<X> {
    X add(X a,X b); X subtract(X a,X b); X negate(X a);
    X multiply(int n,X a); X multiply(X a,X b);
    X divide(X a,X b); X reciprocal(X a);
}
class Probe {
    static <U> U add(Field<U> field,U a,U b){return field.add(a,b);}
    static <U> U subtract(Field<U> field,U a,U b){return field.subtract(a,b);}
    static <U> U negate(Field<U> field,U a){return field.negate(a);}
    static <U> U scale(Field<U> field,U a){return field.multiply(-3,a);}
    static <U> U multiply(Field<U> field,U a,U b){return field.multiply(a,b);}
    static <U> U divide(Field<U> field,U a,U b){return field.divide(a,b);}
    static <U> U reciprocal(Field<U> field,U a){return field.reciprocal(a);}
    static <T> void nullInputs(Field<T> field,T value){
        add(field,null,value); add(field,value,null);
        subtract(field,null,value); subtract(field,value,null);
        negate(field,null); scale(field,null);
        multiply(field,null,value); multiply(field,value,null);
        divide(field,null,value); divide(field,value,null); reciprocal(field,null);
    }
}
"#;

#[test]
fn null_caller_field_helpers_keep_exact_source_callee_and_instantiated_binder() {
    let (symbols,result)=prepared(FIELD_CALLER);
    assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
    let caller=method(&result.program,"Probe","nullInputs");
    let binder=caller.type_params[0].clone();
    let target=JavaType::Named{name:binder.clone(),args:vec![]};
    let field_owner=result.program.types.iter().find(|ty|ty.name=="Field").unwrap();
    let field_names=field_owner.source_names.as_ref().unwrap();
    assert_eq!(field_names.canonical,"p.Field");
    let field_original=field_names.original_declaration.as_ref().unwrap();
    let selected=calls(caller);
    let expected=[("add",1),("add",2),("subtract",1),("subtract",2),
        ("negate",1),("scale",1),("multiply",1),("multiply",2),
        ("divide",1),("divide",2),("reciprocal",1)];
    assert_eq!(selected.len(),expected.len());
    for ((call,args),(name,null_index)) in selected.iter().zip(expected) {
        assert_eq!(call.declaring_type,"Probe");
        assert!(symbols.symbols.original_declarations_by_type.contains_key(&call.declaring_type));
        assert!(call.invocation_is_consistent(),"{call:?}");
        let receipt=call.invocation.as_ref().unwrap();
        assert_eq!(receipt.declaration.java_name,name);
        assert_eq!(receipt.declaration.declaring_type,"Probe");
        assert_eq!(receipt.phase,InvocationPhase::StrictFixed);
        assert_eq!(receipt.layout,InvocationLayout::Fixed);
        assert_eq!(receipt.declaration.type_params.len(),1);
        let callee_binder=&receipt.declaration.type_params[0];
        assert_ne!(callee_binder,&binder,"different declarations are not one binder");
        assert!(receipt.substitutions.iter().any(|(name,ty)|name==callee_binder && ty==&target));
        assert!(receipt.inference_witnesses.contains(callee_binder));
        assert!(receipt.caller_type_param_bounds.iter().any(|(name,_)|name==&binder));
        assert_eq!(receipt.argument_targets[null_index],target);
        assert_eq!(receipt.argument_coercions[null_index].kind,JavaCoercionKind::NullToReference);
        assert!(matches!(&args[null_index],Expr::Literal(Literal::Null)));
        assert!(receipt.generic_argument_indices.contains(&null_index));
        assert!(matches!(&receipt.argument_targets[0],JavaType::Named{args,..}
            if args==&vec![target.clone()]));
        for (index,proof) in receipt.argument_coercions.iter().enumerate() {
            if index==0 {
                // The caller keeps its written Field<T>, while the selected
                // declaration's original-unit HEADER supplies p.Field<T>.
                // Prove this one owned source alias, not arbitrary widening.
                assert_eq!(proof.actual,caller.params[0].ty,"argument {index}: {proof:?}");
                let JavaType::Named{name:actual_name,args:actual_args}=&proof.actual else {
                    panic!("expected caller Field<T>: {proof:?}");
                };
                let JavaType::Named{name:target_name,args:target_args}=&proof.target else {
                    panic!("expected selected p.Field<T>: {proof:?}");
                };
                assert_eq!(actual_name,"Field");
                assert_eq!(target_name,"p.Field");
                assert_eq!(actual_args,&vec![target.clone()]);
                assert_eq!(target_args,actual_args);
                for name in [actual_name,target_name] {
                    assert_eq!(symbols.symbols.source_type_kind(name),Some(TypeKind::Interface));
                    let owner=symbols.symbols.source_type_name(name);
                    assert_eq!(owner,field_owner.name);
                    assert_eq!(symbols.symbols.original_declarations_by_type.get(owner),Some(field_original));
                }
                assert_eq!(proof.kind,JavaCoercionKind::ReferenceWidening,"argument {index}: {proof:?}");
            } else if index!=null_index {
                assert_eq!(proof.actual,target,"argument {index}: {proof:?}");
                assert_eq!(proof.target,target,"argument {index}: {proof:?}");
                assert_eq!(proof.kind,JavaCoercionKind::Identity,"argument {index}: {proof:?}");
            }
        }
    }
    // The helpers' field calls must still select the source interface, including
    // the int-times-value overload used by scale, rather than a native fallback.
    for (helper,source_name,arity) in [("add","add",2),("subtract","subtract",2),
        ("negate","negate",1),("scale","multiply",2),("multiply","multiply",2),
        ("divide","divide",2),("reciprocal","reciprocal",1)] {
        let inner=calls(method(&result.program,"Probe",helper));
        assert_eq!(inner.len(),1);
        let call=&inner[0].0;
        assert_eq!(call.declaring_type,"Field");
        let receipt=call.invocation.as_ref().unwrap();
        assert_eq!(receipt.declaration.java_name,source_name);
        assert_eq!(receipt.argument_targets.len(),arity);
        assert!(call.invocation_is_consistent());
        if helper=="scale" {
            assert_eq!(receipt.argument_targets[0],JavaType::Primitive(PrimitiveType::Int));
        }
    }
}

#[test]
fn null_caller_same_spelling_and_source_f_bound_preserve_reference_identity_type() {
    for source in [
        "package p;class Box<X>{}class Probe{static<T>T pick(Box<T>b,T x){return x;}static<T>T caller(Box<T>b){return pick(b,null);}}",
        "package p;interface Ops<X>{}class Box<X>{}class Probe{static<U>U pick(Box<U>b,U x){return x;}static<T extends Ops<T>>T caller(Box<T>b){return pick(b,null);}}",
        "package p;class T{}class Box<X>{}class Probe{static<U>U pick(Box<U>b,U x){return x;}static<T>T caller(Box<T>b){return pick(b,null);}}",
    ] {
        let (_,result)=prepared(source);
        assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
        let caller=method(&result.program,"Probe","caller");
        let selected=calls(caller);
        assert_eq!(selected.len(),1);
        let receipt=selected[0].0.invocation.as_ref().unwrap();
        assert_eq!(receipt.declaration.java_name,"pick");
        assert_eq!(receipt.argument_targets[1],JavaType::Named{
            name:caller.type_params[0].clone(),args:vec![]});
        assert_eq!(receipt.argument_coercions[1].kind,JavaCoercionKind::NullToReference);
        assert_eq!(receipt.phase,InvocationPhase::StrictFixed);
        assert!(selected[0].0.invocation_is_consistent());
    }
}

#[test]
fn null_caller_proof_rejects_name_guess_primitive_and_unresolved_bound() {
    let (source,_)=prepared("package p;class Nominal{}class Probe{}");
    let symbols=&source.symbols;
    let facts=FactSet::default();
    let named=|name:&str|JavaType::Named{name:name.into(),args:vec![]};
    let empty=TypeEnv::new();
    assert!(!caller_reference_binder_target(&named("T"),&empty,symbols,&facts));
    assert!(!caller_reference_binder_target(&named("MISSING"),&empty,symbols,&facts));
    assert!(!caller_reference_binder_target(&named("p.Nominal"),&empty,symbols,&facts));
    for bound in [JavaType::Primitive(PrimitiveType::Int),JavaType::Unknown("missing".into()),
        named("missing.Owner"),named("T"),named("U")] {
        let mut scope=TypeEnv::new();
        scope.insert_type_param_bound("T",bound);
        scope.insert_type_param_bound("U",named("java.lang.Object"));
        assert!(!caller_reference_binder_target(&named("T"),&scope,symbols,&facts));
    }
    let mut scope=TypeEnv::new();
    scope.insert_type_param_bound("T",named("java.lang.Object"));
    assert!(caller_reference_binder_target(&named("T"),&scope,symbols,&facts));
    assert!(!caller_reference_binder_target(&JavaType::Primitive(PrimitiveType::Int),&scope,symbols,&facts));
    assert!(!caller_reference_binder_target(&JavaType::Unknown("T".into()),&scope,symbols,&facts));
    let mut unbounded=TypeEnv::new();
    unbounded.insert_type_param_declaration("T",None);
    assert!(caller_reference_binder_target(&named("T"),&unbounded,symbols,&facts));
    let (shadow,_)=prepared("package java.lang;class Object{}class Probe{}");
    assert!(!caller_reference_binder_target(&named("T"),&unbounded,&shadow.symbols,&facts),
        "a parsed source owner must not be certified by native Object fallback");
}

#[test]
fn null_caller_does_not_relax_bounds_invariance_ambiguity_or_primitive_targets() {
    for source in [
        "package p;class Probe{static<N extends Number>N pick(N x){return x;}static<T>T caller(T x){return pick(x);}}",
        "package p;class Box<X>{}class Probe{static<U>U pick(Box<U>b,U x){return x;}static<T,V>T caller(Box<T>b,V x){return pick(b,x);}}",
        "package p;class Left{}class Right{}class Probe{static void f(Left x){}static void f(Right x){}static void caller(){f(null);}}",
        "package p;class Probe{static void f(int x){}static void caller(){f(null);}}",
        "package p;class T{}class Probe{static void f(T x){}static void caller(Object x){f(x);}}",
    ] {
        let (_,result)=prepared(source);
        assert!(result.diagnostics.has_errors(),"unexpected accepted call: {source}");
    }
}
