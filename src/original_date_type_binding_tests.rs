use super::*;

fn field<'a>(owner: &'a TypeDecl, name: &str) -> &'a crate::java_ir::FieldDecl {
    owner
        .members
        .iter()
        .find_map(|item| match item {
            Member::Field(field) if field.name == name => Some(field),
            _ => None,
        })
        .unwrap()
}
fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a MethodDecl {
    owner
        .members
        .iter()
        .find_map(|item| match item {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        })
        .unwrap()
}
fn bound(source: &str) -> Program {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let pending = bind_raw_units(&mut [(&mut parsed.program, source)]);
    assert!(
        pending.is_empty(),
        "original Date owner selection: {pending:?}; source={source}"
    );
    parsed.program
}
fn new_owners(body: &Block) -> Vec<String> {
    let mut owners = vec![];
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if let Expr::New {
            ty: JavaType::Named { name, .. },
            ..
        } = expr
        {
            owners.push(name.clone());
        }
    });
    owners
}

#[test]
fn original_util_date_is_qualified_across_signatures_constructors_and_callback_bodies() {
    let source = r#"
import java.util.Date;
interface Box<T> { T read(); }
class Host {
    Date field;
    Box<Date[]> nested;
    static Box<Date> stored = () -> new Date(3L);
    Host(Date input) { Date local = new Date(1L); }
    Date copy(Date input) { Date local = new Date(0L); return local; }
    static Box<Date> callback() { return () -> { Date local = new Date(4L); return local; }; }
    static { Date local = new Date(2L); }
}
"#;
    let raw = crate::parser::parse_java_source(source).program;
    let program = bound(source);
    let host = &program.types[1];
    assert_eq!(field(host, "field").ty, nominal("java.util.Date".into()));
    assert_eq!(
        field(host, "nested").ty,
        JavaType::Named {
            name: "Box".into(),
            args: vec![JavaType::Array(Box::new(nominal("java.util.Date".into())))]
        }
    );
    assert_eq!(
        field(host, "stored").ty,
        JavaType::Named {
            name: "Box".into(),
            args: vec![nominal("java.util.Date".into())]
        }
    );
    let Expr::Lambda {
        body: LambdaBody::Expr(body),
        ..
    } = field(host, "stored").initializer.as_ref().unwrap()
    else {
        panic!("original lambda");
    };
    assert!(
        matches!(body.as_ref(),Expr::New { ty:JavaType::Named{name,..},.. } if name=="java.util.Date")
    );
    let copy = method(host, "copy");
    assert_eq!(copy.return_type, nominal("java.util.Date".into()));
    assert_eq!(copy.params[0].ty, copy.return_type);
    assert_eq!(new_owners(copy.body.as_ref().unwrap()), ["java.util.Date"]);
    let Stmt::VarDecl { ty, .. } = &copy.body.as_ref().unwrap().statements[0] else {
        panic!("local");
    };
    assert_eq!(*ty, nominal("java.util.Date".into()));
    let ctor = host
        .members
        .iter()
        .find_map(|item| match item {
            Member::Constructor(ctor) => Some(ctor),
            _ => None,
        })
        .unwrap();
    assert_eq!(ctor.params[0].ty, nominal("java.util.Date".into()));
    assert_eq!(
        new_owners(ctor.body.as_ref().expect("constructor body")),
        ["java.util.Date"]
    );
    assert_eq!(
        new_owners(method(host, "callback").body.as_ref().unwrap()),
        ["java.util.Date"]
    );
    assert_eq!(
        new_owners(&host.static_init_blocks[0].block),
        ["java.util.Date"]
    );
    assert_eq!(host.original_declaration, raw.types[1].original_declaration);
    assert_eq!(host.source_names, raw.types[1].source_names);
}

#[test]
fn imported_sql_and_foreign_date_keep_their_original_owners() {
    for selected in ["java.sql.Date", "foreign.Date"] {
        let source = format!(
            "import {selected}; class Host {{ Date value; Date copy(Date input) {{ return new Date(0L); }} }}"
        );
        let program = bound(&source);
        let host = &program.types[0];
        assert_eq!(field(host, "value").ty, nominal(selected.into()));
        let copy = method(host, "copy");
        assert_eq!(copy.return_type, nominal(selected.into()));
        assert_eq!(copy.params[0].ty, copy.return_type);
        assert_eq!(new_owners(copy.body.as_ref().unwrap()), [selected]);
        assert_ne!(copy.return_type, nominal("java.util.Date".into()));
    }
}

#[test]
fn source_date_and_date_binders_do_not_borrow_the_platform_representation() {
    let source = "class Date {} class Host {Date own; java.util.Date nativeValue; Date read(Date value){return value;}}";
    let program = bound(source);
    let host = &program.types[1];
    assert_eq!(field(host, "own").ty, nominal("Date".into()));
    assert_eq!(method(host, "read").return_type, nominal("Date".into()));
    assert_eq!(
        field(host, "native_value").ty,
        nominal("java.util.Date".into())
    );
    let source = "import java.util.Date; class Host<Date> {Date own; java.util.Date nativeValue; Date read(Date value){return value;} <Date> Date other(Date value){return value;}}";
    let program = bound(source);
    let host = &program.types[0];
    assert_eq!(field(host, "own").ty, nominal("Date".into()));
    assert_eq!(
        field(host, "native_value").ty,
        nominal("java.util.Date".into())
    );
    for name in ["read", "other"] {
        assert_eq!(method(host, name).return_type, nominal("Date".into()));
        assert_eq!(method(host, name).params[0].ty, nominal("Date".into()));
    }
}

#[test]
fn qualified_date_uses_the_original_java_prefix_and_keeps_value_receivers() {
    let source = "import java.util.Date; class Shadow {static class java {static class util {static class Date {}}} java.util.Date own;} class Host {Date nativeValue; Object read(Object Date){return Date.toString();}}";
    let raw = crate::parser::parse_java_source(source).program;
    let program = bound(source);
    let source_type = match &raw.types[0].members[0] {
        Member::Type(java) => match &java.members[0] {
            Member::Type(util) => match &util.members[0] {
                Member::Type(date) => date,
                _ => panic!(),
            },
            _ => panic!(),
        },
        _ => panic!(),
    };
    let source_binary = source_type.source_names.as_ref().unwrap().binary.clone();
    assert_ne!(source_binary, "java.util.Date");
    assert_eq!(field(&program.types[0], "own").ty, nominal(source_binary));
    assert_eq!(
        field(&program.types[1], "native_value").ty,
        nominal("java.util.Date".into())
    );
    let Stmt::Return(Some(Expr::Call {
        receiver: Some(receiver),
        ..
    })) = &method(&program.types[1], "read")
        .body
        .as_ref()
        .unwrap()
        .statements[0]
    else {
        panic!("value call");
    };
    assert_eq!(receiver.as_ref(), &Expr::Var("Date".into(), Default::default()));
}

#[test]
fn date_on_demand_qualification_requires_one_proved_package_owner() {
    let program = bound("import java.util.*; class Host {Date value;}");
    assert_eq!(
        field(&program.types[0], "value").ty,
        nominal("java.util.Date".into())
    );
    for source in [
        "import java.util.*; import java.sql.*; class Host {Date value;}",
        "import java.util.*; import unknown.*; class Host {Date value;}",
        "class Host<java> {java.util.Date value;}",
    ] {
        let mut program = crate::parser::parse_java_source(source).program;
        assert!(
            !bind_raw_units(&mut [(&mut program, source)]).is_empty(),
            "unproved/ambiguous namespace: {source}"
        );
        assert_ne!(
            field(&program.types[0], "value").ty,
            nominal("java.util.Date".into())
        );
    }
}
