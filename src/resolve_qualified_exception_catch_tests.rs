use super::*;

fn catches(source: &str) -> Vec<Vec<JavaType>> {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let symbols = source_symbols_from_program(&parsed.program);
    let resolved = resolve_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &symbols,
        &crate::stdlib::rust_stdlib_signature_facts(),
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    fn walk(body: &Block, result: &mut Vec<Vec<JavaType>>) {
        for statement in &body.statements {
            if let Stmt::Try { body, catches, .. } = statement {
                walk(body, result);
                for catch in catches {
                    result.push(catch.types.clone());
                    walk(&catch.body, result);
                }
            }
        }
    }
    let mut result = Vec::new();
    for owner in &resolved.program.types {
        for member in &owner.members {
            if let Member::Method(method) = member {
                if let Some(body) = &method.body {
                    walk(body, &mut result);
                }
            }
        }
    }
    result
}

#[test]
fn qualified_only_exception_catches_follow_positive_import_scope() {
    let source = r#"import java.nio.charset.IllegalCharsetNameException;
import java.nio.charset.UnsupportedCharsetException;
class P { void run() {
 try {} catch (IllegalCharsetNameException e) {}
 try {} catch (UnsupportedCharsetException e) {}
}}"#;
    assert_eq!(
        catches(source),
        vec![
            vec![crate::parser::parse_type(
                "java.nio.charset.IllegalCharsetNameException"
            )],
            vec![crate::parser::parse_type(
                "java.nio.charset.UnsupportedCharsetException"
            )],
        ]
    );
}

#[test]
fn qualified_only_exception_catches_never_infer_unregistered_short_names() {
    for source in [
        "class IllegalCharsetNameException extends Exception {} class P {void run(){try{}catch(IllegalCharsetNameException e){}}}",
        "class P {void run(){try{}catch(IllegalCharsetNameException e){}}}",
        "import foreign.IllegalCharsetNameException; class P {void run(){try{}catch(IllegalCharsetNameException e){}}}",
    ] {
        assert_eq!(
            catches(source),
            vec![vec![crate::parser::parse_type(
                "IllegalCharsetNameException"
            )]],
            "{source}"
        );
    }
}
