#[path = "common/mod.rs"]
mod common;

#[test]
fn imported_and_qualified_nested_factories_keep_their_declared_return_type() {
    let sources = [
        (
            "factory/Languages.java",
            include_str!("corpus/commons-sweep/nestedreturns/factory/Languages.java"),
        ),
        (
            "caller/NestedReturnProbe.java",
            include_str!("corpus/commons-sweep/nestedreturns/caller/NestedReturnProbe.java"),
        ),
    ];
    common::verify_java_sources_zero_contract(
        "caller.NestedReturnProbe",
        &[
            (
                "tests/corpus/commons-sweep/nestedreturns/factory/Languages.java",
                sources[0].1,
            ),
            (
                "tests/corpus/commons-sweep/nestedreturns/caller/NestedReturnProbe.java",
                sources[1].1,
            ),
        ],
    );
    let mut context = new_java2rust::parser::parse_java_source(sources[0].1).program;
    let caller = new_java2rust::parser::parse_java_source(sources[1].1);
    context.imports.extend(caller.program.imports.clone());
    context.types.extend(caller.program.types.clone());
    context.package = Some("factory".into());
    let symbols = new_java2rust::resolve::source_symbols_from_program(&context);
    let resolved = new_java2rust::resolve::resolve_program_with_source_symbols(
        &caller.program,
        caller.diagnostics,
        &symbols,
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}; IR {:#?}",
        resolved.diagnostics,
        resolved.program
    );
    let batch = sources
        .into_iter()
        .map(|(path, source)| new_java2rust::BatchSource::new(path, source))
        .collect::<Vec<_>>();
    common::cargo_run_translated_batch_sources(
        "nested_source_return_contracts",
        &batch,
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::NestedReturnProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn typed_native_and_nested_source_results_select_overloads_and_retain_views() {
    common::verify_java_fixture_zero_contract(
        "native_return_contracts",
        "NativeReturnProbe",
        "tests/corpus/commons-sweep/NativeReturnProbe.java",
        include_str!("corpus/commons-sweep/NativeReturnProbe.java"),
        r#"
#[test] fn native_result_contracts() { assert_eq!(NativeReturnProbe::run().unwrap(), 0); }
"#,
    );
}

#[test]
fn platform_declaration_results_resolve_overloads_without_claiming_runtime_support() {
    let parsed = new_java2rust::parser::parse_java_source(
        r#"
import java.io.FileInputStream;
import java.io.RandomAccessFile;
import java.nio.channels.FileChannel;
import java.nio.charset.Charset;
class PlatformReturnDeclarations {
    static int charset(Charset value) { return 1; }
    static int charset(String value) { return 2; }
    static int channel(FileChannel value) { return 3; }
    static int channel(String value) { return 4; }
    static int selectCharset(String name) { return charset(Charset.forName(name)); }
    static int selectChannel(FileInputStream input) { return channel(input.getChannel()); }
    static int selectRandomAccessChannel(RandomAccessFile input) { return channel(input.getChannel()); }
}
"#,
    );
    let resolved = new_java2rust::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    use new_java2rust::java_ir::{Expr, JavaType, Member, Stmt};
    let owner = &resolved.program.types[0];
    for (method_name, expected) in [
        ("selectCharset", "Charset"),
        ("selectChannel", "FileChannel"),
        ("selectRandomAccessChannel", "FileChannel"),
    ] {
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == method_name => Some(method),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(Expr::Call {
            resolved: Some(call),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("selected platform overload must retain its resolved source declaration");
        };
        assert!(
            matches!(call.arg_target_types.as_slice(), [JavaType::Named { name, .. }]
            if name.rsplit('.').next() == Some(expected)),
            "{call:?}"
        );
    }
}
