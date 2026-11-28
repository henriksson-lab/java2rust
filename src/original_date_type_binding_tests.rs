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

struct OwnedDateFixture {
    root: std::path::PathBuf,
    path: std::path::PathBuf,
    source: String,
    parsed: crate::parser::ParsedProgram,
    environment: std::sync::Arc<crate::original_java_authority::VerifiedOriginalEnvironment>,
}
impl OwnedDateFixture {
    fn new(source: &str) -> Self {
        use crate::original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
        let root = std::env::temp_dir().join(format!("owned-date-literals-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("Host.java");
        std::fs::write(&path, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let environment = std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
        }).unwrap());
        Self { root, path, source: source.into(), parsed, environment }
    }
    fn context(&self) -> VerifiedOriginalTypeSelectionContext {
        self.environment.type_selection_context(&[(self.path.clone(), OriginalTypeUnitRole::Primary, &self.parsed)]).unwrap()
    }
    fn rows(&self) -> Vec<PreparedClassLiteralIdentity> {
        let context = self.context();
        let census = context.validate_raw_units(&[OriginalTypeSelectionInput {
            path: Some(&self.path), role: OriginalTypeUnitRole::Primary,
            source: &self.source, program: &self.parsed.program,
        }]).unwrap();
        census.class_literal_identity_rows().unwrap().into_iter().map(|(site, selected)|
            PreparedClassLiteralIdentity { site, selected, prepared_type: None }).collect()
    }
    fn bound(&self) -> Program {
        let context = self.context();
        let ids = [(Some(self.path.as_path()), OriginalTypeUnitRole::Primary)];
        let mut current = self.parsed.program.clone();
        bind_raw_units_with_receipt_and_original_type_context(&mut [(&mut current, &self.source)],
            Some(OriginalTypeContextBinding { context: &context, units: &ids })).unwrap();
        current
    }
}
impl Drop for OwnedDateFixture {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); }
}
fn copied_literal_rows(rows: &[PreparedClassLiteralIdentity]) -> Vec<PreparedClassLiteralIdentity> {
    rows.iter().map(|row| PreparedClassLiteralIdentity {
        site: row.site.clone(), selected: row.selected.clone(), prepared_type: row.prepared_type.clone(),
    }).collect()
}
fn literal_values(member: &Member) -> Vec<(JavaType, crate::original_java_authority::ClassLiteralExprOrigin)> {
    let mut member = member.clone();
    let mut values = Vec::new();
    paths::sites(callable_body_mut(&mut member).unwrap(), &mut |_, site| {
        if let paths::Site::Expression(Expr::ClassLiteral(ty, origin)) = site {
            values.push((ty.clone(), origin.clone()));
        }
    });
    values
}
const OWNED_DATE_SOURCE: &str = r#"
import java.util.*;
import java.io.*;
import java.util.function.*;
class Host {
    static Class<?> read() {
        Date value = null;
        Class<?> first = Date.class;
        return Date.class;
    }
    static Class<?> other() { return Date.class; }
}
"#;

#[test]
fn owned_platform_literals_discharge_only_exact_sites_under_competing_wildcards() {
    let fixture = OwnedDateFixture::new(OWNED_DATE_SOURCE);
    let mut without = fixture.parsed.program.clone();
    assert!(!bind_raw_units(&mut [(&mut without, OWNED_DATE_SOURCE)]).is_empty(),
        "unknown competing packages remain unresolved without owned per-site proof");
    let context = fixture.context();
    let ids = [(Some(fixture.path.as_path()), OriginalTypeUnitRole::Primary)];
    let mut current = fixture.parsed.program.clone();
    let receipt = bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut current, OWNED_DATE_SOURCE)],
        Some(OriginalTypeContextBinding { context: &context, units: &ids }),
    ).unwrap();
    let raw = method(&fixture.parsed.program.types[0], "read");
    let selected = method(&current.types[0], "read");
    let Stmt::VarDecl { ty, .. } = &selected.body.as_ref().unwrap().statements[0] else { panic!() };
    assert_eq!(*ty, nominal("java.util.Date".into()), "the local uses its own declaration receipt");
    let before = literal_values(&Member::Method(raw.clone()));
    let after = literal_values(&Member::Method(selected.clone()));
    assert_eq!(before.len(), 2);
    for ((_, old), (ty, origin)) in before.iter().zip(&after) {
        assert_eq!(origin, old, "TYPE projection preserves original literal site/context");
        assert_eq!(*ty, nominal("java.util.Date".into()));
    }
    let replay = receipt.seal_prepared(&current, &[&current], PreparedNamespaceMerge::PrimaryInput).unwrap();
    for (ty, origin) in &after {
        let own = origin.original_site().unwrap().executable_context();
        assert_eq!(replay.class_literal_identity(ty, origin, own).unwrap().unwrap().java_binary_name().unwrap(), "java.util.Date");
        assert!(replay.class_literal_identity(&nominal("Date".into()), origin, own).is_err(),
            "the raw spelling cannot impersonate the published prepared TYPE schema");
    }
    let other = literal_values(&Member::Method(method(&current.types[0], "other").clone()));
    assert!(replay.class_literal_identity(&after[0].0, &after[0].1,
        other[0].1.original_site().unwrap().executable_context()).is_err());
}

#[test]
fn owned_platform_literal_masks_reject_missing_duplicate_context_and_changed_schema() {
    let fixture = OwnedDateFixture::new(OWNED_DATE_SOURCE);
    let rows = fixture.rows();
    let original = Member::Method(method(&fixture.parsed.program.types[0], "read").clone());
    let names = original_source_type_names(&[fixture.parsed.program.clone()]);
    let first = literal_values(&original)[0].1.original_site().unwrap().clone();
    let first_index = rows.iter().position(|row| row.site == first).unwrap();
    let other = literal_values(&Member::Method(method(&fixture.parsed.program.types[0], "other").clone()))[0]
        .1.original_site().unwrap().clone();
    for mutation in ["missing", "duplicate", "wrong_context", "wrong_descriptor", "type_variable", "prepared_row"] {
        let mut changed = copied_literal_rows(&rows);
        match mutation {
            "missing" => { changed.remove(first_index); }
            "duplicate" => { changed.push(copied_literal_rows(&rows[first_index..=first_index]).remove(0)); }
            "wrong_context" => changed[first_index].site = other.clone(),
            "wrong_descriptor" => changed[first_index].selected.as_mut().unwrap().1 = "Ljava/lang/Object;".into(),
            "type_variable" => changed[first_index].selected.as_mut().unwrap().0 =
                OriginalJavaTypeSelection::TypeVariable { identity: "Host:Date".into() },
            "prepared_row" => changed[first_index].prepared_type = Some(nominal("java.util.Date".into())),
            _ => unreachable!(),
        }
        let mut current = original.clone();
        let mut coverage = original.clone();
        let (plan, aligned) = prepare_platform_literal_types(&mut current, &mut coverage, &original,
            Some(&changed), &names, "java.util.Date");
        assert!(!aligned && plan.is_empty(), "{mutation}");
        assert_eq!(current, original, "invalid selection cannot partially mask candidate: {mutation}");
        assert_eq!(coverage, original, "invalid selection cannot hide coverage demand: {mutation}");
    }
    for changed_origin in [false, true] {
        let mut current = original.clone();
        let mut first = true;
        mut_paths::sites_mut(callable_body_mut(&mut current).unwrap(), &mut |_, site| {
            if let mut_paths::SiteMut::Expression(Expr::ClassLiteral(ty, origin)) = site {
                if first {
                    first = false;
                    if changed_origin { *origin = Default::default(); }
                    else { *ty = nominal("java.util.Date".into()); }
                }
            }
        });
        let before = current.clone();
        let mut coverage = original.clone();
        let (plan, aligned) = prepare_platform_literal_types(&mut current, &mut coverage, &original,
            Some(&rows), &names, "java.util.Date");
        assert!(!aligned && plan.is_empty());
        assert_eq!(current, before, "changed current schema/site cannot consume raw TYPE authority");
        assert_eq!(coverage, original);
    }
}

#[test]
fn owned_platform_literal_restoration_is_atomic_and_separate_from_local_masks() {
    let fixture = OwnedDateFixture::new(OWNED_DATE_SOURCE);
    let rows = fixture.rows();
    let original = Member::Method(method(&fixture.parsed.program.types[0], "read").clone());
    let names = original_source_type_names(&[fixture.parsed.program.clone()]);
    let mut current = original.clone();
    let mut coverage = original.clone();
    let (plan, aligned) = prepare_platform_literal_types(&mut current, &mut coverage, &original,
        Some(&rows), &names, "java.util.Date");
    assert!(aligned && plan.len() == 2);
    let Member::Method(masked) = &current else { panic!() };
    let Stmt::VarDecl { ty, .. } = &masked.body.as_ref().unwrap().statements[0] else { panic!() };
    assert_eq!(*ty, nominal("Date".into()), "literal masking never covers declaration TYPE slots");
    let mut incomplete = current.clone();
    assert!(restore_platform_literal_types(&mut incomplete, &plan, false));
    assert!(literal_values(&incomplete).iter().all(|(ty, _)|
        *ty == crate::java_type_substitution::unproved_original_named_type()));
    let mut first = true;
    mut_paths::sites_mut(callable_body_mut(&mut current).unwrap(), &mut |_, site| {
        if let mut_paths::SiteMut::Expression(Expr::ClassLiteral(ty, _)) = site {
            if first { first = false; *ty = nominal("changed".into()); }
        }
    });
    let before = current.clone();
    assert!(!restore_platform_literal_types(&mut current, &plan, true));
    assert_eq!(current, before, "a failed restore cannot publish its successful sibling");
    taint_platform_literal_types(&mut current, &plan);
    assert!(literal_values(&current).iter().all(|(ty, _)|
        *ty == crate::java_type_substitution::unproved_original_named_type()));
}

#[test]
fn owned_platform_literal_type_identity_preserves_source_foreign_and_java_prefix_shadows() {
    for (source, selected) in [
        ("import java.util.*; import java.io.*; class Date {} class Host {static Class<?> read(){return Date.class;}}", "Date"),
        ("import java.sql.*; import java.io.*; class Host {static Class<?> read(){return Date.class;}}", "java.sql.Date"),
        ("class Host {static class java {static class util {static class Date {}}} static Class<?> read(){return java.util.Date.class;}}", "Host.java.util.Date"),
    ] {
        let fixture = OwnedDateFixture::new(source);
        let current = fixture.bound();
        let host = current.types.iter().find(|ty| ty.name == "Host").unwrap();
        let values = literal_values(&Member::Method(method(host, "read").clone()));
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].0, nominal(selected.into()));
        assert_ne!(values[0].0, nominal("java.util.Date".into()),
            "owned TYPE identity does not grant a native Date backend");
    }
}

#[test]
fn owned_platform_literals_keep_constructor_array_and_lambda_site_identity() {
    let source = r#"
import java.util.*;
import java.io.*;
import java.util.function.*;
class Host {
    Host() {
        Class<?> one = Date.class;
        Class<?> array = Date[].class;
    }
    static Supplier<Class<?>> callback() { return () -> Date.class; }
}
"#;
    let fixture = OwnedDateFixture::new(source);
    let context = fixture.context();
    let ids = [(Some(fixture.path.as_path()), OriginalTypeUnitRole::Primary)];
    let mut current = fixture.parsed.program.clone();
    let receipt = bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut current, source)],
        Some(OriginalTypeContextBinding { context: &context, units: &ids }),
    ).unwrap();
    let constructor = |owner: &TypeDecl| owner.members.iter().find_map(|member| match member {
        Member::Constructor(ctor) => Some(Member::Constructor(ctor.clone())), _ => None,
    }).unwrap();
    let raw_constructor = literal_values(&constructor(&fixture.parsed.program.types[0]));
    let selected_constructor = literal_values(&constructor(&current.types[0]));
    assert_eq!(raw_constructor.len(), 2);
    assert_eq!(selected_constructor[0].0, nominal("java.util.Date".into()));
    assert_eq!(selected_constructor[1].0, JavaType::Array(Box::new(nominal("java.util.Date".into()))));
    for ((_, raw_origin), (_, current_origin)) in raw_constructor.iter().zip(&selected_constructor) {
        assert_eq!(current_origin, raw_origin);
        assert_eq!(current_origin.original_site().unwrap().executable_context().kind(), "CONSTRUCTOR");
    }
    let raw_callback = literal_values(&Member::Method(method(&fixture.parsed.program.types[0], "callback").clone()));
    let selected_callback = literal_values(&Member::Method(method(&current.types[0], "callback").clone()));
    assert_eq!(selected_callback.len(), 1);
    assert_eq!(selected_callback[0].0, nominal("java.util.Date".into()));
    assert_eq!(selected_callback[0].1, raw_callback[0].1,
        "lambda-contained literal keeps its exact named executable site, not a synthetic callable");
    let replay = receipt.seal_prepared(&current, &[&current], PreparedNamespaceMerge::PrimaryInput).unwrap();
    let expected = ["java.util.Date", "[Ljava.util.Date;", "java.util.Date"];
    for ((ty, origin), expected) in selected_constructor.iter().chain(&selected_callback).zip(expected) {
        let own = origin.original_site().unwrap().executable_context();
        assert_eq!(replay.class_literal_identity(ty, origin, own).unwrap().unwrap().java_binary_name().unwrap(), expected);
    }
    assert!(replay.class_literal_identity(&selected_callback[0].0, &selected_callback[0].1,
        selected_constructor[0].1.original_site().unwrap().executable_context()).is_err(),
        "a lambda-contained method literal cannot borrow its owner's constructor context");
}

#[test]
fn owned_platform_literal_named_scope_does_not_cover_a_local_class_body() {
    let source = "import java.util.*; import java.io.*; class Host {static Class<?> read(){class Local {Class<?> value(){return Date.class;}} return Object.class;}}";
    let fixture = OwnedDateFixture::new(source);
    let context = fixture.context();
    let ids = [(Some(fixture.path.as_path()), OriginalTypeUnitRole::Primary)];
    let mut current = fixture.parsed.program.clone();
    assert!(bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut current, source)],
        Some(OriginalTypeContextBinding { context: &context, units: &ids }),
    ).is_err(), "a nested local class needs its own TYPE scope; outer masks cannot hide its demand");
    let mut raw_literals = Vec::new();
    crate::semantic_analysis::walk_program_exprs(&fixture.parsed.program, &mut |expr| {
        if let Expr::ClassLiteral(ty, _) = expr { raw_literals.push(ty.clone()); }
    });
    let date_position = raw_literals.iter().position(|ty| *ty == nominal("Date".into())).unwrap();
    let mut literals = Vec::new();
    crate::semantic_analysis::walk_program_exprs(&current, &mut |expr| {
        if let Expr::ClassLiteral(ty, _) = expr { literals.push(ty.clone()); }
    });
    assert_eq!(literals.len(), raw_literals.len(), "the rejected local declaration remains in the audit");
    assert_ne!(literals[date_position], nominal("java.util.Date".into()),
        "a named outer executable's receipt cannot publish local-class TYPE authority");
}
