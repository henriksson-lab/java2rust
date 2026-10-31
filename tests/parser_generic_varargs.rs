#[path = "common/mod.rs"]
mod common;
use new_java2rust::{
    java_ir::{JavaType, Member},
    parser::parse_java_source,
};

#[test]
fn generic_constructor_and_method_formals_survive_varargs_and_annotations() {
    let parsed = parse_java_source(
        r#"
import java.util.Map;
import java.util.List;
import java.nio.file.Path;
class Holder {
    Holder(final Map<String, Boolean> features, final Path... fences) {}
    void configure(Map<String, List<Integer>> settings, String... names) {}
    void annotated(@Deprecated final Map<String, Boolean>... maps) {}
    void dimensions(String[]... rows) {}
}
"#,
    );
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let map = |value| JavaType::Named {
        name: "Map".into(),
        args: vec![JavaType::String, value],
    };
    let boolean = JavaType::Named {
        name: "Boolean".into(),
        args: vec![],
    };
    for member in &parsed.program.types[0].members {
        match member {
            Member::Constructor(c) => {
                assert_eq!(c.params.len(), 2);
                assert_eq!(c.params[0].ty, map(boolean.clone()));
                assert_eq!(
                    c.params[1].ty,
                    JavaType::Array(Box::new(JavaType::Named {
                        name: "Path".into(),
                        args: vec![]
                    }))
                );
                assert!(c.params[1].is_varargs);
            }
            Member::Method(m) if m.name == "configure" => {
                assert_eq!(m.params.len(), 2);
                assert_eq!(
                    m.params[0].ty,
                    map(JavaType::Named {
                        name: "List".into(),
                        args: vec![JavaType::Named {
                            name: "Integer".into(),
                            args: vec![]
                        }]
                    })
                );
                assert_eq!(m.params[1].ty, JavaType::Array(Box::new(JavaType::String)));
            }
            Member::Method(m) if m.name == "annotated" => {
                assert_eq!(m.params.len(), 1);
                assert_eq!(
                    m.params[0].ty,
                    JavaType::Array(Box::new(map(boolean.clone())))
                );
                assert!(m.params[0].is_varargs);
            }
            Member::Method(m) if m.name == "dimensions" => {
                assert_eq!(
                    m.params[0].ty,
                    JavaType::Array(Box::new(JavaType::Array(Box::new(JavaType::String))))
                );
            }
            _ => {}
        }
    }
}

#[test]
fn generic_varargs_constructor_keeps_map_and_array_aliases() {
    common::verify_java_fixture_zero_contract(
        "sweep_generic_varargs",
        "GenericVarargsProbe",
        "tests/corpus/commons-sweep/GenericVarargsProbe.java",
        include_str!("corpus/commons-sweep/GenericVarargsProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(GenericVarargsProbe::run().value(), 0); }
"#,
    );
}
