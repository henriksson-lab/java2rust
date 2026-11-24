use super::*;
use crate::java_ir::Program;

fn bound(source: &str) -> Program {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
        &mut parsed.program,
        source,
    )])
    .expect("exact raw syntax census");
    parsed.program
}
fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a MethodDecl {
    owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        })
        .unwrap()
}
fn assert_declines(source: &str, name: &str) {
    let program = bound(source);
    let owner = &program.types[0];
    assert!(plan_method(owner, method(owner, name)).is_err(), "{source}");
}

#[test]
fn primitive_plan_retains_exact_fields_original_spelling_and_constant_expression() {
    let program = bound("class Sample {static final int UNLIMITED_VALUES=-2; int argCount=-1; boolean optionalArg; char valueSeparator; Object ignored; int getArgs(){return argCount;} boolean hasArg(){return argCount>0||argCount==UNLIMITED_VALUES;} void setArgs(int num){this.argCount=num;} char separator(){return valueSeparator;} boolean optional(){return optionalArg;}}");
    let owner = &program.types[0];
    let get = method(owner, "getArgs");
    let plan = plan_method(owner, get).unwrap();
    assert!(plan.matches_current(owner, get));
    assert!(std::ptr::eq(plan.owner(), owner));
    assert!(std::ptr::eq(plan.method(), get));
    assert_eq!(plan.result_kind(), Some(PrimitiveKind::Int));
    let field = plan.field_for_name("arg_count", false).unwrap();
    assert_eq!(field.original_name(), "argCount");
    assert_eq!(field.descriptor(), "I");
    assert!(std::ptr::eq(field.owner(), owner));
    assert!(field
        .original_declaration()
        .matches_declaration_span(field.declaration().span));
    assert!(field.constant().is_none());
    assert_eq!(plan.fields().len(), 1);
    assert!(plan.field_for_name("arg_count", true).is_none());
    let predicate = plan_method(owner, method(owner, "hasArg")).unwrap();
    assert_eq!(predicate.result_kind(), Some(PrimitiveKind::Boolean));
    assert_eq!(predicate.fields().len(), 2);
    let constant = predicate.field_for_name("UNLIMITED_VALUES", false).unwrap();
    assert!(std::ptr::eq(
        constant.constant().unwrap(),
        constant.declaration().initializer.as_ref().unwrap()
    ));
    assert_eq!(constant.original_name(), "UNLIMITED_VALUES");
    assert_eq!(
        plan_method(owner, method(owner, "setArgs"))
            .unwrap()
            .result_kind(),
        None
    );
    assert_eq!(
        plan_method(owner, method(owner, "separator"))
            .unwrap()
            .fields()[0]
            .descriptor(),
        "C"
    );
    assert_eq!(
        plan_method(owner, method(owner, "optional"))
            .unwrap()
            .fields()[0]
            .descriptor(),
        "Z"
    );
    assert_eq!(plan.original_owner().original_name(), "Sample");
    assert_eq!(plan.original_method().original_name(), "getArgs");
}

#[test]
fn locals_and_parameters_shadow_bare_fields_but_not_explicit_this() {
    let program = bound("class Sample {int argCount; int bare(int argCount){return argCount;} int explicit(int argCount){return this.argCount;} int local(){int argCount=3;return argCount;} int conditional(boolean flag){int v=1;if(flag){v=argCount;}else{v=2;}return v;}}");
    let owner = &program.types[0];
    assert!(plan_method(owner, method(owner, "bare"))
        .unwrap()
        .fields()
        .is_empty());
    assert!(plan_method(owner, method(owner, "local"))
        .unwrap()
        .fields()
        .is_empty());
    assert_eq!(
        plan_method(owner, method(owner, "explicit"))
            .unwrap()
            .fields()
            .len(),
        1
    );
    assert_eq!(
        plan_method(owner, method(owner, "conditional"))
            .unwrap()
            .fields()
            .len(),
        1
    );
}

#[test]
fn plan_rejects_equal_copies_missing_origins_and_stale_declarations() {
    let program = bound("class Sample {int value;int read(){return value;}}");
    let owner = &program.types[0];
    let read = method(owner, "read");
    let plan = plan_method(owner, read).unwrap();
    assert!(!plan.matches_current(&owner.clone(), read));
    assert!(!plan.matches_current(owner, &read.clone()));
    assert_eq!(
        plan_method(owner, &read.clone()).unwrap_err(),
        PlanError::ForeignMethod
    );
    let mut missing_owner = owner.clone();
    missing_owner.source_names = None;
    assert_eq!(
        plan_method(&missing_owner, method(&missing_owner, "read")).unwrap_err(),
        PlanError::MissingOriginalOwner
    );
    let mut missing_method = owner.clone();
    for member in &mut missing_method.members {
        if let Member::Method(method) = member {
            method.original_type_context = None;
        }
    }
    assert_eq!(
        plan_method(&missing_method, method(&missing_method, "read")).unwrap_err(),
        PlanError::MissingOriginalMethod
    );
    let mut missing_field = owner.clone();
    for member in &mut missing_field.members {
        if let Member::Field(field) = member {
            field.original_type_use = None;
        }
    }
    assert!(matches!(
        plan_method(&missing_field, method(&missing_field, "read")),
        Err(PlanError::MissingOriginalField(_))
    ));
}

#[test]
fn whole_method_gate_rejects_unhandled_branches_and_reference_or_receiver_escapes() {
    for source in [
        "class Sample {int f(boolean flag){if(flag){return 1;}else{return helper();}}int helper(){return 2;}}",
        "class Sample {int f(){return new Sample().f();}}",
        "class Sample {Object f(){return this;}}",
        "class Sample {int f(){synchronized(this){return 1;}}}",
        "class Sample {int n;int f(){n+=1;return n;}}",
        "class Sample {int n;int f(){return n++;}}",
        "class Sample {int n;int f(){return 1/n;}}",
        "class Sample {int f(){for(int i=0;i<2;i++){}return 1;}}",
        "class Sample {int f(Sample other){return other.n;}int n;}",
        "class Sample {static int f(){return 1;}}",
        "class Sample {synchronized int f(){return 1;}}",
        "class Sample {int f(){return 1;helper();}void helper(){}}",
    ] { assert_declines(source, "f"); }
}

#[test]
fn constant_reads_require_own_static_final_literal_or_unary_initializer() {
    for source in [
        "class Sample {static int UNLIMITED_VALUES=-2;int f(){return UNLIMITED_VALUES;}}",
        "class Sample {static final int N=helper();static int helper(){return 2;}int f(){return N;}}",
        "class Sample {static final int A=2;static final int N=A;int f(){return N;}}",
        "class Sample {final int n=2;void f(){n=3;}}",
        "class Sample {static final int N=2;void f(){N=3;}}",
        "class Sample extends Parent {int f(){return n;}}class Parent {int n;}",
        "class Sample {int fooBar;int foo_bar;int f(){return fooBar;}}",
    ] { assert_declines(source, "f"); }
}

#[test]
fn copied_sibling_method_cannot_rebind_original_this_to_hidden_field() {
    let mut program = bound("class A {int value;int read(){return value;}}class B {int value;}");
    let copied = method(&program.types[0], "read").clone();
    // Current membership is genuine, and the original syntax context shares
    // the same source bytes. Its lexical declaring class is nevertheless A.
    program.types[1].members.push(Member::Method(copied));
    let owner = &program.types[1];
    let read = method(owner, "read");
    assert!(owner.members.iter().any(|member| matches!(member,
        Member::Method(candidate) if std::ptr::eq(candidate, read))));
    assert_eq!(
        plan_method(owner, read).unwrap_err(),
        PlanError::MissingOriginalMethod
    );
    let original = &program.types[0];
    assert!(plan_method(original, method(original, "read")).is_ok());
}

#[test]
fn copied_nested_field_cannot_gain_outer_declaration_authority_from_containment() {
    let mut program = bound("class Outer {int value;int read(){return value;}class Inner {int value;int own(){return value;}}}");
    let owner = &mut program.types[0];
    let nested = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Type(nested) => Some(nested),
            _ => None,
        })
        .unwrap();
    assert!(plan_method(nested, method(nested, "own")).is_ok());
    let copied = nested
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(field) => Some(field.clone()),
            _ => None,
        })
        .unwrap();
    assert!(owner.span.start() < copied.span.start() && copied.span.end() < owner.span.end());
    let outer_index = owner
        .members
        .iter()
        .position(|member| matches!(member, Member::Field(_)))
        .unwrap();
    owner.members[outer_index] = Member::Field(copied);
    assert!(matches!(
        plan_method(owner, method(owner, "read")),
        Err(PlanError::MissingOriginalField(_))
    ));
}
