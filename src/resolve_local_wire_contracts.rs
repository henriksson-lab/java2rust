use super::*;

#[test]
fn local_source_wire_binding_is_lexical_and_preserves_imported_native_owner() {
    let source = r#"import java.nio.ByteBuffer;
class P {
 static ByteBuffer nativeBuffer() { return ByteBuffer.allocate(1); }
 static int local() {
  class ByteBuffer { int seen; ByteBuffer put(byte b) {seen=b;return this;} }
  ByteBuffer value = new ByteBuffer(); return value.put((byte)1).seen;
 }
 static int other() { class ByteBuffer {} ByteBuffer value = new ByteBuffer(); return 0; }
 static ByteBuffer nativeAfter() {return ByteBuffer.allocate(2);}
}"#;
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let mut program = parsed.program;
    qualify_nested_type_names(&mut program);
    let owner = &program.types[0];
    let method = |name: &str| {
        owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == name => Some(method),
                _ => None,
            })
            .unwrap()
    };
    let local = |name: &str| {
        let body = method(name).body.as_ref().unwrap();
        let Stmt::LocalType(local) = &body.statements[0] else {
            panic!("local declaration")
        };
        let Stmt::VarDecl {
            ty,
            initializer: Some(Expr::New { ty: created, .. }),
            ..
        } = &body.statements[1]
        else {
            panic!("local value")
        };
        assert_eq!(
            ty,
            &JavaType::Named {
                name: local.name.clone(),
                args: vec![]
            }
        );
        assert_eq!(created, ty);
        assert_eq!(
            local.name,
            local
                .original_declaration
                .as_ref()
                .unwrap()
                .local_wire_name()
        );
        local
    };
    let first = local("local");
    let second = local("other");
    assert_ne!(
        first.name, second.name,
        "same spelling in separate scopes is separate SOURCE identity"
    );
    let put = first
        .members
        .iter()
        .find_map(|m| match m {
            Member::Method(m) => Some(m),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        put.return_type,
        JavaType::Named {
            name: first.name.clone(),
            args: vec![]
        }
    );
    for name in ["nativeBuffer", "nativeAfter"] {
        assert_eq!(
            method(name).return_type,
            crate::parser::parse_type("ByteBuffer")
        );
        let Stmt::Return(Some(Expr::Call {
            receiver: Some(receiver),
            ..
        })) = &method(name).body.as_ref().unwrap().statements[0]
        else {
            panic!("native factory")
        };
        assert!(matches!(&**receiver,Expr::Var(name,_) if name=="ByteBuffer"));
    }
    let mut facts = FactSet::default();
    collect_type_capability_facts(&program, &mut facts);
    for local in [first, second] {
        assert!(facts.type_capability_overrides.iter().any(
            |row| row.type_name == local.name && row.provenance == FactProvenance::ParsedSource
        ));
    }
    assert!(
        !facts
            .type_capability_overrides
            .iter()
            .any(|row| row.type_name == "ByteBuffer"),
        "no global bare local capability"
    );
    let before = program.clone();
    qualify_nested_type_names(&mut program);
    assert_eq!(
        before, program,
        "controlled namespace preparation is idempotent"
    );
}
