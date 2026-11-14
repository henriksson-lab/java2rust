//! Structured pending Java completion across cleanup and catch boundaries.
//!
//! The caller encodes abrupt statements before entering this module and drains
//! the result at its lexical target. No Java payload is cloned or defaulted.
use crate::exception_lowering::{
    catch_guard_pattern, result_scope_call_expr, try_resource_acquisitions_result_expr,
    CatchRenderArm, TryResourceAcquisition,
};
use crate::rust_ir::{RustExpr, RustMatchArm, RustStmt, RustType};

const FLOW: &str = "::std::ops::ControlFlow";

pub(crate) fn completion_type(return_type: RustType) -> RustType {
    RustType::Generic {
        base: FLOW.into(),
        args: vec![
            return_type,
            RustType::Generic {
                base: FLOW.into(),
                args: vec![
                    RustType::Tuple(vec![RustType::I32, RustType::Bool]),
                    RustType::Unit,
                ],
            },
        ],
    }
}

fn flow(variant: &str, value: RustExpr) -> RustExpr {
    RustExpr::Call {
        function: Box::new(RustExpr::Path(vec![
            "::std".into(),
            "ops".into(),
            "ControlFlow".into(),
            variant.into(),
        ])),
        args: vec![value],
    }
}

pub(crate) fn normal_value() -> RustExpr {
    flow("Continue", flow("Continue", RustExpr::Tuple(Vec::new())))
}

pub(crate) fn return_value(value: RustExpr) -> RustExpr {
    flow("Break", value)
}

pub(crate) fn loop_value(id: u32, is_continue: bool) -> RustExpr {
    // Preserve all u32 IDs injectively in the fixed i32 transport slot.
    let id = RustExpr::Cast {
        expr: Box::new(RustExpr::Literal(format!("{id}u32"))),
        ty: "i32".into(),
    };
    flow(
        "Continue",
        flow(
            "Break",
            RustExpr::Tuple(vec![id, RustExpr::Literal(is_continue.to_string())]),
        ),
    )
}

fn result_type(completion: RustType) -> RustType {
    RustType::Generic {
        base: "::std::result::Result".into(),
        args: vec![completion, RustType::Named("JavaException".into())],
    }
}

fn with_normal_fallthrough(mut body: Vec<RustStmt>) -> Vec<RustStmt> {
    body.push(RustStmt::Return(Some(RustExpr::Call {
        function: Box::new(RustExpr::Path(vec![
            "::std".into(),
            "result".into(),
            "Result".into(),
            "Ok".into(),
        ])),
        args: vec![normal_value()],
    })));
    body
}

/// `pending_name` is allocated hygienically by the surrounding lowering scope.
/// Every input body's abrupt return already returns a Result of Completion.
/// Resource close expressions retain the existing Result<()> contract.
pub(crate) fn region_expr(
    return_type: RustType,
    acquisitions: Vec<TryResourceAcquisition>,
    body: Vec<RustStmt>,
    catches: Vec<CatchRenderArm>,
    finally: Option<Vec<RustStmt>>,
    pending_name: String,
) -> RustExpr {
    let completion = completion_type(return_type);
    let protected = try_resource_acquisitions_result_expr(
        completion.clone(),
        acquisitions,
        with_normal_fallthrough(body),
        true,
    );
    let caught = if catches.is_empty() {
        protected
    } else {
        let mut arms = Vec::with_capacity(catches.len() + 1);
        for catch in catches {
            let pattern = catch_guard_pattern(&catch);
            arms.push(RustMatchArm {
                pattern,
                body: result_scope_call_expr(
                    result_type(completion.clone()),
                    with_normal_fallthrough(catch.into_body()),
                ),
            });
        }
        // A binding pattern forwards both uncaught Err and every successful
        // completion unchanged. Guards never consume an unmatched exception.
        arms.push(RustMatchArm {
            pattern: pending_name.clone(),
            body: RustExpr::Var(pending_name.clone()),
        });
        RustExpr::Match {
            expr: Box::new(protected),
            arms,
        }
    };
    match finally {
        None => caught,
        Some(finally_body) => RustExpr::Block {
            stmts: vec![RustStmt::Let { mutable: false, name: pending_name.clone(), ty: None, value: Some(caught) }],
            tail: Some(Box::new(RustExpr::Match {
                expr: Box::new(result_scope_call_expr(result_type(completion), with_normal_fallthrough(finally_body))),
                arms: vec![
                    RustMatchArm {
                        pattern: "::std::result::Result::Ok(::std::ops::ControlFlow::Continue(::std::ops::ControlFlow::Continue(())))".into(),
                        body: RustExpr::Var(pending_name.clone()),
                    },
                    RustMatchArm { pattern: pending_name.clone(), body: RustExpr::Var(pending_name) },
                ],
            })),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(value: RustExpr) -> RustExpr {
        RustExpr::Call {
            function: Box::new(RustExpr::path(["Ok"])),
            args: vec![value],
        }
    }
    fn returned(value: RustExpr) -> Vec<RustStmt> {
        vec![RustStmt::Return(Some(ok(value)))]
    }
    fn region(body: Vec<RustStmt>, finally: Option<Vec<RustStmt>>) -> RustExpr {
        region_expr(
            RustType::Option(Box::new(RustType::Named("probe::Token".into()))),
            Vec::new(),
            body,
            Vec::new(),
            finally,
            "__pending_probe".into(),
        )
    }

    #[test]
    fn structured_completion_rendered_rust_preserves_abrupt_cleanup_and_nonclone_payloads() {
        let exact_return = region(
            returned(return_value(RustExpr::Var("value".into()))),
            Some(Vec::new()),
        );
        let overridden = region(
            returned(return_value(RustExpr::Var("value".into()))),
            Some(returned(loop_value(7, true))),
        );
        let final_error = region(
            returned(loop_value(8, false)),
            Some(vec![RustStmt::Return(Some(RustExpr::Call {
                function: Box::new(RustExpr::path(["Err"])),
                args: vec![RustExpr::Var("probe::error(4)".into())],
            }))]),
        );
        let normal = region(Vec::new(), Some(Vec::new()));
        let final_return = region(
            returned(loop_value(8, false)),
            Some(returned(return_value(RustExpr::Literal("None".into())))),
        );
        let acquisitions = [1, 2]
            .into_iter()
            .map(|id| TryResourceAcquisition {
                initializers: vec![RustStmt::Raw(format!("trace.push({id});"))],
                close_result: RustExpr::Call {
                    function: Box::new(RustExpr::path(["probe", "close"])),
                    args: vec![
                        RustExpr::Var("&mut trace".into()),
                        RustExpr::Literal(id.to_string()),
                    ],
                },
            })
            .collect();
        let resource = region_expr(
            RustType::Unit,
            acquisitions,
            vec![RustStmt::Return(Some(RustExpr::Call {
                function: Box::new(RustExpr::path(["Err"])),
                args: vec![RustExpr::Var("probe::error(9)".into())],
            }))],
            vec![
                CatchRenderArm::new(
                    "caught".into(),
                    vec!["wrong".into()],
                    returned(return_value(RustExpr::Tuple(Vec::new()))),
                ),
                CatchRenderArm::new(
                    "caught".into(),
                    vec!["wanted".into()],
                    vec![RustStmt::Raw(
                        "assert_eq!(caught.suppressed, vec![2, 1]); trace.push(3);".into(),
                    )],
                ),
            ],
            Some(vec![RustStmt::Raw("trace.push(4);".into())]),
            "__resource_pending".into(),
        );
        let source = format!(
            r#"
mod probe {{
 pub struct Token(pub i32);
 #[derive(Debug)] pub struct JavaException {{ pub id:i32, pub suppressed:Vec<i32> }}
 impl JavaException {{
  pub fn is_instance(&self,names:&[&str])->bool {{ names.contains(&"wanted") }}
  pub fn add_suppressed(&mut self,other:Self) {{ self.suppressed.push(other.id); }}
 }}
 pub fn error(id:i32)->JavaException {{ JavaException{{id,suppressed:Vec::new()}} }}
 pub fn close(trace:&mut Vec<i32>,id:i32)->Result<(),JavaException> {{trace.push(-id);Err(error(id))}}
}}
use probe::JavaException;
fn exact(value:Option<probe::Token>)->Result<::std::ops::ControlFlow<Option<probe::Token>,::std::ops::ControlFlow<(i32,bool),()>>,JavaException> {{ {exact} }}
fn overridden(value:Option<probe::Token>)->Result<::std::ops::ControlFlow<Option<probe::Token>,::std::ops::ControlFlow<(i32,bool),()>>,JavaException> {{ {overridden} }}
fn main() {{
 use ::std::ops::ControlFlow::{{Break,Continue}};
 assert!(matches!(exact(Some(probe::Token(42))), Ok(Break(Some(probe::Token(42))))));
 assert!(matches!(overridden(Some(probe::Token(1))), Ok(Continue(Break((7,true))))));
 let error:Result<::std::ops::ControlFlow<Option<probe::Token>,::std::ops::ControlFlow<(i32,bool),()>>,JavaException>={final_error};
 assert!(matches!(error,Err(probe::JavaException{{id:4,..}})));
 let normal:Result<::std::ops::ControlFlow<Option<probe::Token>,::std::ops::ControlFlow<(i32,bool),()>>,JavaException>={normal};
 assert!(matches!(normal,Ok(Continue(Continue(())))));
 let final_return:Result<::std::ops::ControlFlow<Option<probe::Token>,::std::ops::ControlFlow<(i32,bool),()>>,JavaException>={final_return};
 assert!(matches!(final_return,Ok(Break(None))));
 let mut trace=Vec::new();
 let resource:Result<::std::ops::ControlFlow<(),::std::ops::ControlFlow<(i32,bool),()>>,JavaException>={resource};
 assert!(matches!(resource,Ok(Continue(Continue(())))));
 assert_eq!(trace,vec![1,2,-2,-1,3,4]);
}}
"#,
            exact = crate::emit::emit_expr(&exact_return),
            overridden = crate::emit::emit_expr(&overridden),
            final_error = crate::emit::emit_expr(&final_error),
            normal = crate::emit::emit_expr(&normal),
            final_return = crate::emit::emit_expr(&final_return),
            resource = crate::emit::emit_expr(&resource)
        );
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "java2rust_completion_probe_{}_{}",
            std::process::id(),
            unique
        ));
        std::fs::create_dir(&dir).unwrap();
        let source_path = dir.join("probe.rs");
        let binary = dir.join("probe");
        std::fs::write(&source_path, source).unwrap();
        let compile = std::process::Command::new("rustc")
            .args(["--edition=2021", "-Awarnings"])
            .arg(&source_path)
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap();
        assert!(
            compile.status.success(),
            "{}; retained {}",
            String::from_utf8_lossy(&compile.stderr),
            source_path.display()
        );
        let run = std::process::Command::new(&binary).output().unwrap();
        assert!(
            run.status.success(),
            "{}; retained {}",
            String::from_utf8_lossy(&run.stderr),
            source_path.display()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
