use crate::{
    java_ir::{Expr, Program},
    original_java_authority::{CallExprOrigin, OriginalExecutableContext},
};

fn calls(program: &Program) -> Vec<CallExprOrigin> {
    let mut out = Vec::new();
    crate::semantic_analysis::walk_program_exprs(program, &mut |expr| {
        if let Expr::Call { origin, .. } = expr {
            out.push(origin.clone());
        }
    });
    out
}

#[test]
fn nested_calls_keep_exact_original_ranges_across_literal_normalization() {
    let source = r#"class P {String run(){return outer("\uu0041",inner());}}"#;
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let origins = calls(&parsed.program);
    assert_eq!(origins.len(), 2);
    let mut slices = origins
        .iter()
        .map(|origin| {
            let site = origin.original_site().expect("genuine parser site");
            assert_eq!(site.original_source(), source);
            assert_eq!(origin.source_span(), Some(site.source_span()));
            assert!(matches!(
                site.executable_context(),
                OriginalExecutableContext::NamedCallable(_)
            ));
            &source[site.source_span().start()..site.source_span().end()]
        })
        .collect::<Vec<_>>();
    slices.sort();
    assert_eq!(slices, ["inner()", r#"outer("\uu0041",inner())"#]);
}

#[test]
fn field_and_both_initializer_contexts_remain_distinct_from_method_bodies() {
    let source =
        "class P {Object f=create(); static{touch();}{touch();} P(){touch();} void m(){touch();}}";
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let origins = calls(&parsed.program);
    assert_eq!(origins.len(), 5);
    let mut kinds = origins
        .iter()
        .map(|origin| origin.original_site().unwrap().executable_context().kind())
        .collect::<Vec<_>>();
    kinds.sort();
    assert_eq!(
        kinds,
        [
            "CONSTRUCTOR",
            "FIELD_INITIALIZER",
            "INSTANCE_INITIALIZER",
            "METHOD",
            "STATIC_INITIALIZER"
        ]
    );
    let spans = origins
        .iter()
        .map(|origin| origin.source_span().unwrap())
        .collect::<Vec<_>>();
    for (index, span) in spans.iter().enumerate() {
        assert!(
            !spans[..index].contains(span),
            "equal names do not merge distinct source calls"
        );
    }
}

#[test]
fn synthetic_calls_and_rebound_sites_do_not_gain_name_or_arity_authority() {
    let parsed = crate::parser::parse_java_source("class P {int m(){return tick();}}");
    let mut synthetic = Expr::Call {
        origin: CallExprOrigin::default(),
        receiver: None,
        name: "tick".into(),
        type_args: vec![],
        args: vec![],
        resolved: None,
    };
    parsed
        .original_syntax
        .attach_original_expression(&mut synthetic);
    let Expr::Call { origin, .. } = synthetic else {
        unreachable!()
    };
    assert!(origin.source_span().is_none() && origin.original_site().is_none());
    let mut origin = calls(&parsed.program).remove(0);
    assert!(origin.original_site().is_some());
    let foreign = crate::parser::parse_java_source("class Q {int m(){return tick();}}");
    origin.attach(&foreign.original_syntax);
    assert!(origin.original_site().is_none());
    origin.attach(&parsed.original_syntax);
    assert!(
        origin.original_site().is_none(),
        "a failed rebind cannot resurrect a source site"
    );
}

#[test]
fn ordinary_preparation_and_resolution_preserve_original_call_identity() {
    let source = "class P {static int tick(){return 1;} int run(){return tick();}}";
    let parsed = crate::parser::parse_java_source(source);
    let before = calls(&parsed.program);
    let mut program = parsed.program;
    assert!(crate::prepare_program_after_parse(&mut program, source).is_empty());
    let resolved =
        crate::resolve::resolve_program(&program, crate::diagnostics::DiagnosticBag::new());
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    assert_eq!(calls(&resolved.program), before);
}
