//! New immutable native references use the existing complete identity/Object protocols.
use super::super::native_path_original_contracts::{
    prepared_batch_method, prepared_original_batch,
};
use super::*;
const SOURCE: &str = r#"import java.nio.charset.*;
class CoderReferences {
 static boolean result(Object erased,CoderResult value){return erased==value && value==erased && value.equals(erased);}
 static boolean action(Object erased,CodingErrorAction value){return erased==value && value==erased && value.equals(erased);}
 static boolean cross(){return !CoderResult.UNDERFLOW.equals(CodingErrorAction.REPORT);}
 static CoderResult receiver(boolean fail)throws Exception {if(fail)throw new Exception("receiver");return null;}
 static Object argument(boolean fail)throws Exception {if(fail)throw new Exception("argument");return CodingErrorAction.REPORT;}
 static boolean effects(boolean fail)throws Exception {return receiver(fail).equals(argument(fail));}
 static CoderResult coderArgument(boolean fail)throws Exception {if(fail)throw new Exception("argument");return null;}
 static boolean coderEffects(boolean fail)throws Exception {return receiver(fail).equals(coderArgument(fail));}
}
"#;
#[test]
fn native_coder_reference_operators_and_equals_use_actual_retained_headers() {
    let batch = prepared_original_batch(vec![("CoderReferences.java", SOURCE)]);
    for name in ["result", "action", "cross", "effects", "coder_effects"] {
        let (ctx, _, method) = prepared_batch_method(batch, "CoderReferences", name);
        let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
        let function = super::super::lower_method(ctx.program, owner, method, ctx);
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(function)],
        });
        assert!(
            !text.contains("compile_error!"),
            "actual method {name}: {text}"
        );
        assert!(
            text.contains("java_erased_any_equals_result"),
            "Object.equals dispatch {name}: {text}"
        );
        if matches!(name, "result" | "action") {
            assert_eq!(
                text.matches("java_reference_equals(").count(),
                2,
                "both operand orders retain headers: {text}"
            );
            assert!(
                !text.contains("erased == value") && !text.contains("value == erased"),
                "no Any/typed PartialEq fallback: {text}"
            );
        }
        if name == "cross" {
            assert!(
                !text.contains("UNDERFLOW != JavaCodingErrorAction"),
                "unrelated native classes still use Object.equals: {text}"
            );
        }
        if matches!(name, "effects" | "coder_effects") {
            let argument_path = if name == "coder_effects" {
                "::coder_argument("
            } else {
                "::argument("
            };
            assert_eq!(
                text.matches("::receiver(").count(),
                1,
                "receiver once: {text}"
            );
            assert_eq!(
                text.matches(argument_path).count(),
                1,
                "argument once: {text}"
            );
            let receiver = text.find("::receiver(").unwrap();
            let argument = text.find(argument_path).unwrap();
            let null = text
                .find("NullPointerException")
                .expect("nullable receiver check");
            assert!(
                receiver < argument && argument < null,
                "evaluate both operands before invocation null check: {text}"
            );
            assert!(
                text[receiver..argument].contains('?') && text[argument..null].contains('?'),
                "checked producer completion at actual boundaries: {text}"
            );
        }
    }
    borrowed_coder_equals_arguments_are_owned_before_any();
}
#[test]
fn native_coder_reference_header_requires_current_provider_and_physical_schema() {
    let batch = prepared_original_batch(vec![("CoderReferences.java", SOURCE)]);
    let (ctx, env, _) = prepared_batch_method(batch, "CoderReferences", "result");
    for kind in crate::native_coder_value_provider::Kind::ALL {
        let shape = RustSlotShape::for_storage(kind.java_type());
        assert!(native_builtin_header(&shape, env.type_env(), ctx));
        let mut loan = shape.clone();
        loan.ownership = OwnershipShape::SharedBorrow;
        assert!(native_builtin_header(&loan, env.type_env(), ctx));
        let mut optional = shape.clone();
        optional.java_ty = crate::types::optional_java_type(optional.java_ty);
        assert!(native_builtin_header(&optional, env.type_env(), ctx));
        let mut bad = shape.clone();
        bad.view = ViewShape::Str;
        assert!(!native_builtin_header(&bad, env.type_env(), ctx));
        let mut nominal = shape.clone();
        nominal.nominal_java_ty = Some(crate::parser::parse_type("SourceCoder"));
        assert!(
            !native_builtin_header(&nominal, env.type_env(), ctx),
            "no slicing unknown SOURCE nominal owner"
        );
        let mut facts = ctx.facts.clone();
        facts.java_string_identity_representation = false;
        assert!(!native_builtin_header(
            &shape,
            env.type_env(),
            LowerCtx {
                facts: &facts,
                ..ctx
            }
        ));
        let mut facts = ctx.facts.clone();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: kind.owner().into(),
                rust_type_name: "SelectedCoder".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert!(!native_builtin_header(
            &shape,
            env.type_env(),
            LowerCtx {
                facts: &facts,
                ..ctx
            }
        ));
    }
    let source = "class CoderResult {public boolean equals(Object value){return true;}} class SourceReferences {boolean probe(CoderResult value,Object other){return value.equals(other);}}";
    let batch = prepared_original_batch(vec![("SourceReferences.java", source)]);
    let (ctx, env, method) = prepared_batch_method(batch, "SourceReferences", "probe");
    let Stmt::Return(Some(Expr::Call {
        receiver: Some(receiver),
        ..
    })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual SOURCE receiver")
    };
    let actual = physical_call_value_shape(receiver, &env, ctx);
    assert!(
        !native_builtin_header(&actual, env.type_env(), ctx),
        "same leaf cannot borrow native original protocol"
    );
}

fn find_again_equals(expr: &Expr) -> Option<(&Expr, &Expr)> {
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && name == "equals"
        && matches!(args.as_slice(),[Expr::Var(name, _)]if name=="again")
    {
        return Some((receiver, &args[0]));
    }
    match expr {
        Expr::Binary { left, right, .. } => {
            find_again_equals(left).or_else(|| find_again_equals(right))
        }
        Expr::Call { args, .. } => args.iter().find_map(find_again_equals),
        _ => None,
    }
}
fn borrowed_coder_equals_arguments_are_owned_before_any() {
    let source = include_str!("../tests/fixtures/native_coder_values/CoderValuesProbe.java");
    let batch = prepared_original_batch(vec![("CoderValuesProbe.java", source)]);
    let (ctx, env, method) = prepared_batch_method(batch, "CoderValuesProbe", "result");
    let (receiver, argument) = method
        .body
        .as_ref()
        .unwrap()
        .statements
        .iter()
        .find_map(|s| match s {
            Stmt::Expr(expr) => find_again_equals(expr),
            _ => None,
        })
        .expect("actual unchanged value.equals(again)");
    let physical = physical_call_value_shape(argument, &env, ctx);
    assert_eq!(
        emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &physical,
            ctx.facts,
            ctx.representations
        )),
        "&JavaCoderResult",
        "actual borrowed formal from native failure"
    );
    let actual = super::super::lower_erased_object_equals_call_for_op(
        BinaryOp::Eq,
        receiver,
        argument,
        &env,
        ctx,
        &ExprRefinements::default(),
    )
    .unwrap();
    let text = emit::emit_expr(&actual);
    assert!(
        !text.contains("let __java_equals_argument = &again"),
        "no Any wrapper around borrowed header: {text}"
    );
    assert!(
        text.contains("__java_string_equals_argument_owner"),
        "own complete argument before its Any loan: {text}"
    );
    // Cover the actual owning nullable shell and borrowed nullable payload.
    // A native coder loan does not render as &Option<Header>.
    for (nullable, ownership, target, expected) in [
        (
            false,
            OwnershipShape::SharedBorrow,
            crate::slot_shape::BorrowTarget::Payload,
            "&JavaCoderResult",
        ),
        (
            true,
            OwnershipShape::Owned,
            crate::slot_shape::BorrowTarget::Payload,
            "Option<JavaCoderResult>",
        ),
        (
            true,
            OwnershipShape::SharedBorrow,
            crate::slot_shape::BorrowTarget::Payload,
            "Option<&JavaCoderResult>",
        ),
    ] {
        let mut env = env.clone();
        env.insert_local_shape(
            "value",
            RustSlotShape::for_storage(crate::parser::parse_type("java.nio.charset.CoderResult")),
        );
        let mut shape =
            RustSlotShape::for_storage(crate::parser::parse_type("java.nio.charset.CoderResult"));
        if nullable {
            shape.java_ty = crate::types::optional_java_type(shape.java_ty);
        }
        shape.ownership = ownership;
        shape.borrow_target = target;
        let rendered = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &shape,
            ctx.facts,
            ctx.representations,
        ));
        assert_eq!(rendered, expected);
        env.insert_local_shape("again", shape);
        let value = super::super::lower_erased_object_equals_call_for_op(
            BinaryOp::Eq,
            receiver,
            argument,
            &env,
            ctx,
            &ExprRefinements::default(),
        )
        .expect("whole native header copy");
        let text = emit::emit_expr(&value);
        assert!(
            text.contains("__java_string_equals_argument_owner")
                && !text.contains("Java null receiver"),
            "nullable argument remains valid Java null: {text}"
        );
        typecheck_any_argument(&text, &rendered);
    }
}
/// Compile only: real Any/'static rules check the actual emitted expression.
/// The stand-in provides the owning Clone ABI; no test kernel is executed.
fn typecheck_any_argument(expression: &str, argument_type: &str) {
    let root = std::env::temp_dir().join(format!(
        "coder-any-loan-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let source = format!(
        "#![allow(dead_code,unused_variables)]\n#[derive(Clone)] struct JavaCoderResult(std::sync::Arc<()>);\ntype JavaException=();\nfn java_erased_any_equals_result(_: &dyn std::any::Any, _: Option<&dyn std::any::Any>)->Result<bool,JavaException>{{unimplemented!()}}\nfn check(value:JavaCoderResult,again:{argument_type})->Result<bool,JavaException>{{Ok({expression})}}\n"
    );
    let path = root.join("probe.rs");
    std::fs::write(&path, &source).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = std::process::Command::new(rustc)
        .arg("--edition=2024")
        .arg("--crate-type=lib")
        .arg("--emit=metadata")
        .arg(&path)
        .arg("-o")
        .arg(root.join("probe.rmeta"))
        .env("RUST_MIN_STACK", "8388608")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "actual emitted Any argument {argument_type}: {}\n{source}",
        String::from_utf8_lossy(&output.stderr)
    );
}
