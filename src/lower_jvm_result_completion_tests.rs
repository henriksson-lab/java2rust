//! Mechanical completion scheduling on the backend's actual emitted IR. These
//! tests mint no original-selection or helper-catalog authority.
use super::*;
use crate::emit;

fn original_reference_invocation() -> RustExpr {
    unwrap_value(
        checked(RustExpr::Var("original_member".into()), "invoke_static", vec![borrowed(RustExpr::ArrayLiteral(vec![]))]),
        &ValueType::Reference("Ljava/lang/Object;".into()),
    ).unwrap()
}
fn complete(helpers: &[&str]) -> RustExpr {
    let env = ShapeEnv::new();
    let mut names = CallNames::new(&env);
    let mut statements = Vec::new();
    let value = complete_reference_value(
        original_reference_invocation(),
        helpers.iter().map(|name| RustExpr::Var((*name).into())),
        &mut names,
        &mut statements,
    ).unwrap();
    block(statements, value)
}
#[test]
fn no_check_preserves_the_real_reference_value_without_a_nominal_cast() {
    let env = ShapeEnv::new();
    let mut names = CallNames::new(&env);
    let mut statements = Vec::new();
    let original = original_reference_invocation();
    let completed = complete_reference_value(original.clone(), Vec::<RustExpr>::new(), &mut names, &mut statements).unwrap();
    assert_eq!(completed, original);
    assert!(statements.is_empty());
    let text = emit::emit_expr(&completed);
    assert_eq!(text.matches("original_member.invoke_static").count(), 1);
    assert!(!text.contains("check_receiver") && !text.contains("String") && !text.contains("clone"));
}
#[test]
fn ordered_cast_tape_invokes_original_once_and_retains_each_checked_header() {
    let text = emit::emit_expr(&complete(&["first_cast", "second_cast"]));
    assert_eq!(text.matches("original_member.invoke_static").count(), 1);
    assert_eq!(text.matches("first_cast.invoke_static").count(), 1);
    assert_eq!(text.matches("second_cast.invoke_static").count(), 1);
    assert_eq!(text.matches("into_reference()?").count(), 3);
    assert!(text.find("original_member.invoke_static").unwrap() < text.find("first_cast.invoke_static").unwrap());
    assert!(text.find("first_cast.invoke_static").unwrap() < text.find("second_cast.invoke_static").unwrap());
    assert_eq!(text.matches("JavaArgument::Reference").count(), 2);
    assert_eq!(text.matches(".as_ref()").count(), 2);
    assert!(!text.contains("check_receiver") && !text.contains("clone"));
}
#[test]
fn array_store_checks_follow_completed_rhs_and_cannot_mask_a_cast_error() {
    let completed_rhs = complete(&["array_rhs_cast"]);
    let rhs = "stored_rhs".to_string();
    // The same backend checked setter performs the Java array null/bounds/store
    // checks only after its already completed RHS has been evaluated.
    let value = block(
        vec![stage(rhs.clone(), completed_rhs)],
        checked(RustExpr::Var("vm".into()), "object_array_set", vec![
            reference(RustExpr::Var("captured_array".into())),
            RustExpr::Var("captured_index".into()),
            reference(RustExpr::Var(rhs)),
        ]),
    );
    let text = emit::emit_expr(&value);
    assert_eq!(text.matches("original_member.invoke_static").count(), 1);
    assert!(text.find("array_rhs_cast.invoke_static").unwrap() < text.find("object_array_set").unwrap());
    assert!(!text.contains("check_receiver") && !text.contains("array_length"));
}
#[test]
fn next_argument_staging_follows_the_last_checked_completion() {
    let value = block(
        vec![
            stage("first_argument".into(), complete(&["first_cast", "last_cast"])),
            stage("next_argument".into(), checked(RustExpr::Var("next_member".into()), "invoke_static", vec![borrowed(RustExpr::ArrayLiteral(vec![]))])),
        ],
        RustExpr::Var("first_argument".into()),
    );
    let text = emit::emit_expr(&value);
    assert_eq!(text.matches("original_member.invoke_static").count(), 1);
    assert!(text.find("last_cast.invoke_static").unwrap() < text.find("next_member.invoke_static").unwrap());
}
