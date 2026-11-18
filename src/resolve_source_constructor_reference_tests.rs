use super::*;

fn symbols(source: &str) -> ProgramSymbols {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    crate::prepare_program_after_parse(&mut parsed.program, source);
    (*source_symbols_from_program(&parsed.program).symbols).clone()
}
fn check(source: &str, owner: &str, functional: &str) -> Result<(), String> {
    validate_poly(
        &Expr::MethodReference { origin: Default::default(), target: owner.into(), method: "new".into(), receiver: None },
        &crate::parser::parse_hierarchy_type(functional), "Host", &symbols(source),
        &TypeEnv::new(), &FactSet::default(),
    )
}

#[test]
fn source_constructor_reference_selects_actual_constructor_overload() {
    let source = "interface Make { Value create(int n); } class Value { Value(int n) {} Value(String s) {} } class Host {}";
    check(source, "Value", "Make").expect("a constructor is selected through constructor candidates, not methods named new");
}

#[test]
fn source_constructor_reference_result_is_assignable_or_discarded() {
    let source = "interface Make { Base create(int n); } interface Sink { void make(int n); } class Base {} class Value extends Base { Value(int n) {} } class Host {}";
    check(source, "Value", "Make").expect("constructor result widens through the real source hierarchy");
    check(source, "Value", "Sink").expect("void-compatible constructor invocation discards its result");
}

#[test]
fn source_constructor_reference_rejects_wrong_inputs_and_result() {
    let source = "interface WrongInput { Value create(boolean n); } interface WrongResult { int create(int n); } interface WrongArity { Value create(int a,int b); } class Value { Value(int n) {} } class Host {}";
    for target in ["WrongInput", "WrongResult", "WrongArity"] {
        assert!(check(source, "Value", target).is_err(), "{target}");
    }
}

#[test]
fn source_constructor_reference_preserves_checked_exception_boundary() {
    let source = "class Problem extends Exception {} interface Safe { Value create(int n); } interface Allowed { Value create(int n) throws Problem; } class Value { Value(int n) throws Problem {} } class Host {}";
    assert!(check(source, "Value", "Safe").is_err(), "a checked constructor cannot implement a nonthrowing SAM");
    check(source, "Value", "Allowed").expect("the SAM may explicitly carry the constructor's checked exception");
}

#[test]
fn prepared_source_constructor_reference_reaches_existing_callback_consumer() {
    let output = crate::translate_source(r#"
        interface Make { Value create(int n); }
        class Value { int value; Value(int n) { value=n; } }
        enum FactoryKind {
            VALUE(Value::new);
            final Make factory;
            FactoryKind(Make factory) { this.factory=factory; }
            int value(int n) { return factory.create(n).value; }
        }
        class Host { static int run() { return FactoryKind.VALUE.value(7); } }
    "#);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    assert!(!output.rust.is_empty(), "constructor typing must not suppress the complete prepared unit");
}

#[test]
fn source_constructor_reference_refuses_inaccessible_abstract_and_uncaptured_targets() {
    for source in [
        "interface Make { Value create(int n); } class Value { private Value(int n) {} } class Host {}",
        "interface Make { Value create(int n); } abstract class Value { Value(int n) {} } class Host {}",
    ] { assert!(check(source,"Value","Make").is_err(), "{source}"); }
    let source="interface Make { Outer.Inner create(int n); } class Outer { class Inner { Inner(int n) {} } } class Host {}";
    assert!(check(source,"Outer.Inner","Make").is_err(), "a lexical owner string cannot prove an enclosing instance");
}

#[test]
fn source_constructor_reference_checks_throws_before_void_discard() {
    let source="class Problem extends Exception {} interface Sink { void make(int n); } class Value { Value(int n) throws Problem {} } class Host {}";
    assert!(check(source,"Value","Sink").is_err());
}

#[test]
fn source_constructor_reference_specializes_generic_sam_throws() {
    let source="class Problem extends Exception {} class Other extends Exception {} interface Make<E extends Exception> { Value create(int n) throws E; } class Value { Value(int n) throws Problem {} } class Host {}";
    check(source,"Value","Make<Problem>").expect("SAM owner substitution applies to declared throws");
    assert!(check(source,"Value","Make<Other>").is_err());
}

#[test]
fn source_constructor_reference_rejects_rust_alias_and_stale_owner_leases() {
    let source="interface Make { ValueName create(int n); } class ValueName { ValueName(int n) {} } class Host {}";
    assert!(check(source,"value_name","Make").is_err());
    check(source,"ValueName","Make").unwrap();
    for duplicate in [false,true] {
        let mut symbols=symbols(source);
        if duplicate {
            let id=symbols.original_declarations_by_type["ValueName"].clone();
            symbols.original_declarations_by_type.insert("foreign".into(),id);
        } else {
            let id=symbols.original_declarations_by_type["Host"].clone();
            symbols.original_declarations_by_type.insert("ValueName".into(),id);
        }
        assert!(validate_poly(&Expr::MethodReference{ origin: Default::default(),target:"ValueName".into(),method:"new".into(),receiver:None},&crate::parser::parse_hierarchy_type("Make"),"Host",&symbols,&TypeEnv::new(),&FactSet::default()).is_err());
    }
}

#[test]
fn source_constructor_selection_preserves_non_source_fallback() {
    let symbols=symbols("class Host {}");
    for owner in ["StringBuilder","java.lang.StringBuilder"] {
        assert!(source_constructor_reference_selection(owner,&crate::parser::parse_hierarchy_type("Supplier<StringBuilder>"),&[],"Host",&symbols,&TypeEnv::new(),&FactSet::default()).unwrap().is_none());
    }
}

#[test]
fn source_constructor_reference_requires_real_sam_throwable_targets() {
    let source="class Problem extends Exception {} interface Make { Value create(int n) throws Object; } class Value { Value(int n) throws Problem {} } class Host {}";
    assert!(check(source,"Value","Make").is_err());
}

#[test]
fn source_constructor_reference_unchecked_and_selected_overload_contracts() {
    for base in ["java.lang.RuntimeException","java.lang.Error"] {
        let source=format!("class Problem extends {base} {{}} interface Make {{ Value create(int n); }} class Value {{ Value(int n) throws Problem {{}} }} class Host {{}}");
        check(&source,"Value","Make").expect("a real source subtype of either unchecked root is legal");
    }
    let source="class RuntimeException extends Exception {} interface Make { Value create(int n); } class Value { Value(int n) throws RuntimeException {} } class Host {}";
    assert!(check(source,"Value","Make").is_err());
    let source="class Problem extends Exception {} interface Make { Value create(int n); } interface Other { Value create(boolean n); } class Value { Value(int n) throws Problem {} Value(boolean n) {} } class Host {}";
    assert!(check(source,"Value","Make").is_err());
    check(source,"Value","Other").expect("throws belongs to the actually selected overload");
}
