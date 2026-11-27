//! Mechanical IR checks; these do not mint original-operator or helper authority.
use super::*;
use crate::emit;
fn operation(kind: Option<HelperOperation>) -> RustExpr {
    explicit_reference_operation(
        unwrap_value(
            checked(
                RustExpr::Var("original_operand".into()),
                "invoke_static",
                vec![borrowed(RustExpr::ArrayLiteral(vec![]))],
            ),
            &ValueType::Reference("Ljava/lang/Object;".into()),
        )
        .unwrap(),
        kind.map(|kind| (RustExpr::Var("actual_helper".into()), kind)),
        &ShapeEnv::new(),
    )
    .unwrap()
}
#[test]
fn erased_object_identity_retains_one_evaluation_without_a_check() {
    let text = emit::emit_expr(&operation(None));
    assert_eq!(text.matches("original_operand.invoke_static").count(), 1);
    assert!(!text.contains("actual_helper") && !text.contains("check_receiver"));
}
#[test]
fn cast_and_predicate_use_nullable_header_once_and_distinct_result_lanes() {
    for (kind, lane) in [
        (HelperOperation::CheckCast, "into_reference"),
        (HelperOperation::InstanceOf, "into_boolean"),
    ] {
        let text = emit::emit_expr(&operation(Some(kind)));
        assert_eq!(text.matches("original_operand.invoke_static").count(), 1);
        assert_eq!(text.matches("actual_helper.invoke_static").count(), 1);
        assert_eq!(text.matches("JavaArgument::Reference").count(), 1);
        assert!(text.contains(lane));
        assert!(
            text.find("original_operand.invoke_static").unwrap()
                < text.find("actual_helper.invoke_static").unwrap()
        );
        assert!(
            !text.contains("check_receiver")
                && !text.contains("load_class")
                && !text.contains("clone")
        );
    }
}
#[test]
fn explicit_check_completes_before_the_next_argument() {
    let value = block(
        vec![
            stage("first".into(), operation(Some(HelperOperation::CheckCast))),
            stage(
                "second".into(),
                RustExpr::Call {
                    function: Box::new(RustExpr::Var("next_argument".into())),
                    args: vec![],
                },
            ),
        ],
        RustExpr::Var("first".into()),
    );
    let text = emit::emit_expr(&value);
    assert!(
        text.find("actual_helper.invoke_static").unwrap() < text.find("next_argument()").unwrap()
    );
}
