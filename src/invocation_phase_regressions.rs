//! Original javac19/javap-backed invocation regressions. The fixtures are
//! unchanged A157 inputs; the last two outcomes were measured, not guessed.
//! No private selector is reproduced: inspect the production resolved receipt.
use crate::diagnostics::Severity;
use crate::java_ir::{
    Expr, InvocationDeclaration, InvocationLayout, InvocationPhase as Phase, JavaCoercionKind,
    JavaType, Member, Param, PrimitiveType, Program, SelectedInvocation, Stmt, TypeDecl,
};

fn owner<'a>(program: &'a Program, name: &str) -> &'a TypeDecl {
    let mut owners = program.types.iter().filter(|ty| ty.name == name);
    let owner = owners.next().expect("pinned source owner");
    assert!(owners.next().is_none(), "unique original owner {name}");
    owner
}
fn returned(program: &Program) -> &Expr {
    let probe = owner(program, "Probe");
    let mut methods = probe.members.iter().filter_map(|member| match member {
        Member::Method(method) if method.name == "make" => Some(method),
        _ => None,
    });
    let method = methods.next().expect("original Probe.make");
    assert!(methods.next().is_none(), "unique Probe.make");
    let [Stmt::Return(Some(expr))] = method.body.as_ref().expect("body").statements.as_slice()
    else {
        panic!("direct returned invocation");
    };
    expr
}
// Only JVM declaration erasure is rendered here, never Java overload inference.
fn erased(ty: &JavaType, declaration: &InvocationDeclaration, depth: usize) -> String {
    assert!(depth < 8, "finite pinned erasure bounds");
    match ty {
        JavaType::Void => "V".into(),
        JavaType::String => "Ljava/lang/String;".into(),
        JavaType::Primitive(p) => match p {
            PrimitiveType::Boolean => "Z",
            PrimitiveType::Byte => "B",
            PrimitiveType::Short => "S",
            PrimitiveType::Char => "C",
            PrimitiveType::Int => "I",
            PrimitiveType::Long => "J",
            PrimitiveType::Float => "F",
            PrimitiveType::Double => "D",
        }
        .into(),
        JavaType::Array(component) => format!("[{}", erased(component, declaration, depth + 1)),
        JavaType::Named { name, args } => {
            if args.is_empty()
                && let Some(index) = declaration.type_params.iter().position(|n| n == name)
            {
                return declaration
                    .type_param_bounds
                    .get(index)
                    .and_then(Option::as_ref)
                    .map_or_else(
                        || "Ljava/lang/Object;".into(),
                        |bound| erased(bound, declaration, depth + 1),
                    );
            }
            let qualified = match name.as_str() {
                "Object" => "java.lang.Object",
                "String" => "java.lang.String",
                "Number" => "java.lang.Number",
                "Integer" => "java.lang.Integer",
                "CharSequence" => "java.lang.CharSequence",
                other => other,
            };
            format!("L{};", qualified.replace('.', "/"))
        }
        other => panic!("type outside independent descriptor fixture vocabulary: {other:?}"),
    }
}
fn descriptor(receipt: &SelectedInvocation, constructor: bool) -> String {
    let params = receipt
        .declaration
        .declared_params
        .iter()
        .map(|p| erased(&p.ty, &receipt.declaration, 0))
        .collect::<String>();
    // All original method fixtures return int; original constructors return void.
    format!("({params}){}", if constructor { "V" } else { "I" })
}
fn same_params(left: &[Param], right: &[Param]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(a, b)| {
            a.name == b.name
                && a.source_name == b.source_name
                && a.ty == b.ty
                && a.is_varargs == b.is_varargs
        })
}
fn check(source: &str, expected: Option<(&str, Phase, bool)>) {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let result = crate::resolve::resolve_program_with_source_program_and_facts(
        &parsed.program,
        parsed.diagnostics.clone(),
        &parsed.program,
        &crate::stdlib::rust_stdlib_signature_facts(),
    );
    let expr = returned(&result.program);
    let Some((expected_descriptor, phase, expanded)) = expected else {
        assert!(
            result.diagnostics.has_errors(),
            "original javac rejects ambiguous invocation"
        );
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.message().contains("ambiguous invocation")),
            "must prove ambiguity, not merely reject unsupported syntax: {:?}",
            result.diagnostics
        );
        assert!(
            matches!(
                expr,
                Expr::Call { resolved: None, .. } | Expr::New { resolved: None, .. }
            ),
            "ambiguous original declaration cannot acquire a selected winner: {expr:#?}"
        );
        return;
    };
    assert!(
        !result
            .diagnostics
            .iter()
            .any(|d| matches!(d.severity(), Severity::Error | Severity::Unsupported)),
        "original javac accepts this phase fixture: {:?}",
        result.diagnostics
    );
    let (receipt, actual_count, constructor) = match expr {
        Expr::Call {
            args,
            resolved: Some(call),
            ..
        } => {
            assert!(call.invocation_is_consistent(), "{call:#?}");
            (
                call.invocation.as_deref().expect("source method receipt"),
                args.len(),
                false,
            )
        }
        Expr::New {
            args,
            resolved: Some(call),
            ..
        } => {
            assert!(call.invocation_is_consistent(), "{call:#?}");
            (
                call.invocation
                    .as_deref()
                    .expect("source constructor receipt"),
                args.len(),
                true,
            )
        }
        _ => panic!("accepted original invocation must be selected: {expr:#?}"),
    };
    assert!(receipt.structurally_valid(), "{receipt:#?}");
    let symbols = crate::resolve::source_symbols_from_program(&result.program);
    assert_eq!(
        receipt.declaration.declaring_type,
        symbols.source_type_name("p.Target")
    );
    assert_eq!(
        receipt.declaration.java_name,
        if constructor { "<init>" } else { "f" }
    );
    let target = owner(&result.program, "Target");
    assert_eq!(
        target
            .members
            .iter()
            .filter(|member| match member {
                Member::Method(m) if !constructor =>
                    m.name == "f"
                        && m.return_type == JavaType::Primitive(PrimitiveType::Int)
                        && same_params(&m.params, &receipt.declaration.declared_params)
                        && m.type_params == receipt.declaration.type_params
                        && m.type_param_bounds == receipt.declaration.type_param_bounds,
                Member::Constructor(c) if constructor =>
                    same_params(&c.params, &receipt.declaration.declared_params)
                        && c.type_params == receipt.declaration.type_params
                        && c.type_param_bounds == receipt.declaration.type_param_bounds,
                _ => false,
            })
            .count(),
        1,
        "one actual original Target declaration"
    );
    assert_eq!(
        descriptor(receipt, constructor),
        expected_descriptor,
        "independent javap descriptor"
    );
    assert_eq!(receipt.phase, phase);
    assert_eq!(
        matches!(receipt.layout, InvocationLayout::ExpandedVarargs { .. }),
        expanded
    );
    assert_eq!(receipt.argument_targets.len(), actual_count);
    assert_eq!(receipt.argument_coercions.len(), actual_count);
    assert!(
        receipt
            .argument_coercions
            .iter()
            .all(|e| e.kind != JavaCoercionKind::GenericInference),
        "reference-binder inference cannot hide actual boxing/unboxing conversion"
    );
    if source.contains("static <T> int f(T x)")
        && actual_count == 1
        && expected_descriptor == "(Ljava/lang/Object;)I"
    {
        assert_eq!(receipt.argument_coercions[0].kind, JavaCoercionKind::Boxing);
    }
}
macro_rules! accepted {
    ($name:ident, $file:literal, $descriptor:literal, $phase:ident, $expanded:literal) => {
        #[test]
        fn $name() {
            check(
                include_str!($file),
                Some(($descriptor, Phase::$phase, $expanded)),
            );
        }
    };
}
macro_rules! ambiguous {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            check(include_str!($file), None);
        }
    };
}

accepted!(
    invocation_a157_strict_primitive_before_box_short,
    "../tests/fixtures/invocation_phases/strict_primitive_before_box_short.java",
    "(J)V",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_strict_reference_before_unbox_short,
    "../tests/fixtures/invocation_phases/strict_reference_before_unbox_short.java",
    "(Ljava/lang/Object;)V",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_strict_primitive_before_box_qualified,
    "../tests/fixtures/invocation_phases/strict_primitive_before_box_qualified.java",
    "(J)V",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_strict_reference_before_unbox_qualified,
    "../tests/fixtures/invocation_phases/strict_reference_before_unbox_qualified.java",
    "(Ljava/lang/Object;)V",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_mixed_strict_primitive_pair,
    "../tests/fixtures/invocation_phases/mixed_strict_primitive_pair.java",
    "(JJ)V",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_mixed_strict_reference_pair,
    "../tests/fixtures/invocation_phases/mixed_strict_reference_pair.java",
    "(Ljava/lang/Object;Ljava/lang/Object;)V",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_mixed_one_loose_candidate,
    "../tests/fixtures/invocation_phases/mixed_one_loose_candidate.java",
    "(JLjava/lang/Object;)V",
    StrictFixed,
    false
);
ambiguous!(
    invocation_a157_mixed_incomparable_loose_ambiguous,
    "../tests/fixtures/invocation_phases/mixed_incomparable_loose_ambiguous.java"
);
accepted!(
    invocation_a157_strict_varargs_array_before_boxing,
    "../tests/fixtures/invocation_phases/strict_varargs_array_before_boxing.java",
    "(J[Ljava/lang/Object;)V",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_fixed_boxing_before_expanded_varargs,
    "../tests/fixtures/invocation_phases/fixed_boxing_before_expanded_varargs.java",
    "(Ljava/lang/Object;)V",
    LooseFixed,
    false
);
accepted!(
    invocation_a157_zero_tail_constructor_specificity,
    "../tests/fixtures/invocation_phases/zero_tail_constructor_specificity.java",
    "([Ljava/lang/String;)V",
    VariableArity,
    true
);
ambiguous!(
    invocation_a157_same_strict_incomparable_ambiguous,
    "../tests/fixtures/invocation_phases/same_strict_incomparable_ambiguous.java"
);
accepted!(
    invocation_a157_generic_T_vs_Number_Integer,
    "../tests/fixtures/invocation_phases/generic_T_vs_Number_Integer.java",
    "(Ljava/lang/Number;)I",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_generic_primitive_boxing_inference,
    "../tests/fixtures/invocation_phases/generic_primitive_boxing_inference.java",
    "(Ljava/lang/Object;)I",
    LooseFixed,
    false
);
accepted!(
    invocation_a157_strict_widening_before_generic_box,
    "../tests/fixtures/invocation_phases/strict_widening_before_generic_box.java",
    "(J)I",
    StrictFixed,
    false
);
accepted!(
    invocation_a157_generic_primitive_vs_Number,
    "../tests/fixtures/invocation_phases/generic_primitive_vs_Number.java",
    "(Ljava/lang/Number;)I",
    LooseFixed,
    false
);
accepted!(
    invocation_a157_zero_tail_method_specificity,
    "../tests/fixtures/invocation_phases/zero_tail_method_specificity.java",
    "([Ljava/lang/String;)I",
    VariableArity,
    true
);
accepted!(
    invocation_a157_method_strict_reference_before_unbox,
    "../tests/fixtures/invocation_phases/method_strict_reference_before_unbox.java",
    "(Ljava/lang/Object;)I",
    StrictFixed,
    false
);
ambiguous!(
    invocation_a157_directional_generic_List_vs_Collection,
    "../tests/fixtures/invocation_phases/directional_generic_List_vs_Collection.java"
);
accepted!(
    invocation_a157_directional_bounded_T_vs_Integer,
    "../tests/fixtures/invocation_phases/directional_bounded_T_vs_Integer.java",
    "(Ljava/lang/Integer;)I",
    StrictFixed,
    false
);
