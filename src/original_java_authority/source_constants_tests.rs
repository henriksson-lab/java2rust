use super::*;

fn owned(
    sources: &[(&str, &str)],
) -> (
    PathBuf,
    Arc<VerifiedOriginalEnvironment>,
    Vec<PathBuf>,
    Vec<crate::parser::ParsedProgram>,
) {
    let root = std::env::temp_dir().join(format!(
        "java2rust-source-constant-product-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let paths = sources
        .iter()
        .map(|(name, text)| {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        })
        .collect::<Vec<_>>();
    let environment = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: paths.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let parsed = sources
        .iter()
        .map(|(_, text)| crate::parser::parse_java_source(text))
        .collect();
    (root, environment, paths, parsed)
}
fn product(
    environment: Arc<VerifiedOriginalEnvironment>,
    paths: &[PathBuf],
    parsed: &[crate::parser::ParsedProgram],
    sources: &[(&str, &str)],
) -> Result<Arc<VerifiedSourceConstantCensus>, String> {
    let units = paths
        .iter()
        .zip(parsed)
        .map(|(path, parsed)| (path.clone(), OriginalTypeUnitRole::Primary, parsed))
        .collect::<Vec<_>>();
    let context = environment.type_selection_context(&units)?;
    let inputs = paths
        .iter()
        .zip(parsed)
        .zip(sources)
        .map(|((path, parsed), (_, source))| OriginalTypeSelectionInput {
            path: Some(path.as_path()),
            role: OriginalTypeUnitRole::Primary,
            source,
            program: &parsed.program,
        })
        .collect::<Vec<_>>();
    context.validate_raw_units(&inputs)?.source_constants()
}

#[test]
fn source_constant_census_keeps_unreferenced_imported_runtime_and_raw_values_separate() {
    let sources = [
        (
            "p/Constants.java",
            r#"package p; public class Constants {
        public static final int UNUSED=17, SECOND=23;
        static final int TERNARY=true?7:9;
        static final String RAW="\ud800\u0000", EMPTY="";
        static final Integer BOXED=3;
        static final String RUNTIME=String.valueOf(1);
        static final float NEGATIVE_ZERO=-0.0f;
        static final double NAN=0.0/0.0;
        final int INSTANCE=5;
        int mutable=6;
    }"#,
        ),
        (
            "p/Imported.java",
            "package p; import static p.Constants.UNUSED; class Imported {static final int COPY=UNUSED;}",
        ),
        (
            "p/Defaults.java",
            "package p; interface Defaults { int IMPLICIT=31; }",
        ),
    ];
    let (root, environment, paths, parsed) = owned(&sources);
    let census = product(environment.clone(), &paths, &parsed, &sources).unwrap();
    assert_eq!(
        census
            .units()
            .iter()
            .map(|unit| unit.fields().len())
            .sum::<usize>(),
        13
    );
    let fields = census
        .units()
        .iter()
        .flat_map(|unit| unit.fields())
        .collect::<Vec<_>>();
    let field = |name: &str| {
        *fields
            .iter()
            .find(|field| field.original().name == name)
            .unwrap()
    };
    assert_eq!(
        field("UNUSED").value(),
        &SourceConstantValue::Constant(FieldConstantValue::Int(17))
    );
    assert_eq!(
        field("COPY").value(),
        &SourceConstantValue::Constant(FieldConstantValue::Int(17))
    );
    assert_eq!(
        field("TERNARY").value(),
        &SourceConstantValue::Constant(FieldConstantValue::Int(7))
    );
    assert_eq!(
        field("RAW").value(),
        &SourceConstantValue::Constant(FieldConstantValue::String(vec![0xd800, 0]))
    );
    assert_eq!(
        field("EMPTY").value(),
        &SourceConstantValue::Constant(FieldConstantValue::String(vec![]))
    );
    assert_eq!(
        field("NEGATIVE_ZERO").value(),
        &SourceConstantValue::Constant(FieldConstantValue::FloatBits(0x80000000))
    );
    assert_eq!(
        field("NAN").value(),
        &SourceConstantValue::Constant(FieldConstantValue::DoubleBits(0xfff8000000000000))
    );
    assert_eq!(field("BOXED").value(), &SourceConstantValue::NotConstant);
    assert_eq!(field("RUNTIME").value(), &SourceConstantValue::NotConstant);
    assert_eq!(field("mutable").value(), &SourceConstantValue::NotConstant);
    assert!(!field("INSTANCE").is_static() && field("INSTANCE").is_final());
    assert!(field("IMPLICIT").is_static() && field("IMPLICIT").is_final());
    // Missing declaration metadata cannot be substituted with TYPE authority.
    let mut missing = (*environment).clone();
    missing.source_constants = None;
    assert!(
        product(Arc::new(missing), &paths, &parsed, &sources)
            .unwrap_err()
            .contains("epoch unavailable")
    );
    let mut omitted = (*environment).clone();
    let epoch = omitted.source_constants.as_mut().unwrap();
    let removed = epoch.rows.remove(0);
    *epoch.counts.get_mut(&removed.source).unwrap() -= 1;
    assert!(
        product(Arc::new(omitted), &paths, &parsed, &sources)
            .unwrap_err()
            .contains("census incomplete")
    );
    // A changed source invalidates the immutable declaration product too.
    std::fs::write(
        &paths[0],
        "package p; class Constants {static final int UNUSED=99;}",
    )
    .unwrap();
    assert!(census.validate_unchanged().is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_constant_epoch_rejects_missing_duplicate_wrong_counts_and_type_payloads() {
    let sources = [("Probe.java", "class Probe {static final int VALUE=7;}")];
    let (root, environment, _, _) = owned(&sources);
    let observations = environment.observations();
    assert_eq!(
        parse_epoch(observations, &environment.sources)
            .unwrap()
            .unwrap()
            .rows
            .len(),
        1
    );
    let declaration = observations
        .lines()
        .find(|line| line.starts_with("DECLARED_FIELD_CONSTANT_V1\t"))
        .unwrap();
    let epoch = observations
        .lines()
        .find(|line| line.starts_with("DECLARED_FIELD_CONSTANT_EPOCH_V1\t"))
        .unwrap();
    let missing = observations
        .lines()
        .filter(|line| !line.starts_with("DECLARED_FIELD_CONSTANT_EPOCH_V1\t"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(parse_epoch(&missing, &environment.sources).is_err());
    assert!(
        parse_epoch(
            &format!("{declaration}\n{declaration}\n{epoch}\n"),
            &environment.sources
        )
        .is_err()
    );
    assert!(
        parse_epoch(
            &format!("{declaration}\n{epoch}\n{epoch}\n"),
            &environment.sources
        )
        .is_err()
    );
    assert!(
        parse_epoch(epoch, &environment.sources).is_err(),
        "count cannot lend declaration evidence"
    );
    // The existing ConstantValue parser enforces exact primitive kind/range.
    assert!(field_selection::constant("J", "7", "I", true).is_err());
    assert!(field_selection::constant("I", "7", "I", false).is_err());
    assert!(field_selection::constant("B", "128", "B", true).is_err());
    assert!(field_selection::constant("NONE", "7", "I", true).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_constant_census_retains_unjoined_record_and_anonymous_scope_rows() {
    let sources = [(
        "Scopes.java",
        "record RecordScope(int component) {static final int STATIC=11;} class Scopes { int field=1; Object make(){class Local {final int local=2;}return new Object(){final int anonymous=3;};}}",
    )];
    let (root, environment, paths, parsed) = owned(&sources);
    let rows = &environment.source_constants.as_ref().unwrap().rows;
    assert!(
        rows.iter()
            .any(|row| row.source_kind == "RECORD_COMPONENT_FIELD")
    );
    assert!(rows.iter().any(|row| row.nesting == "LOCAL"));
    assert!(rows.iter().any(|row| row.nesting == "ANONYMOUS"));
    assert!(
        product(environment, &paths, &parsed, &sources).is_err(),
        "the unjoined record field must fail complete publication"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_constant_census_joins_fields_of_exact_anonymous_constructions() {
    let source = r#"import java.util.Iterator;
class Host<T> {
    private T outer;
    Iterator<T> first() {
        return new Iterator<T>() {
            private Iterator<T> keys = null;
            private T current = outer;
            private int index = 0;
            private int size = 1;
            public boolean hasNext() { return index < size; }
            public T next() { index++; return current; }
        };
    }
    Object second() {
        return new Object() {
            private final int index = 7;
        };
    }
}"#;
    let sources = [("Host.java", source)];
    let (root, environment, paths, parsed) = owned(&sources);
    let census = product(environment.clone(), &paths, &parsed, &sources).unwrap();
    let anonymous = census.units()[0].fields().iter()
        .filter(|field| field.anonymous_owner().is_some()).collect::<Vec<_>>();
    assert_eq!(anonymous.len(), 5);
    let first = &anonymous[..4];
    assert!(first.iter().all(|field| field.anonymous_owner() == first[0].anonymous_owner()
        && field.value() == &SourceConstantValue::NotConstant));
    assert_eq!(
        first.iter().map(|field| field.declared_descriptor()).collect::<Vec<_>>(),
        ["Ljava/util/Iterator;", "Ljava/lang/Object;", "I", "I"],
    );
    assert_ne!(first[0].anonymous_owner(), anonymous[4].anonymous_owner());
    assert_ne!(first[0].owner_binary(), anonymous[4].owner_binary());
    assert_eq!(anonymous[4].value(), &SourceConstantValue::Constant(FieldConstantValue::Int(7)));

    let role = OriginalTypeUnitRole::Primary;
    let context = environment.type_selection_context(&[(paths[0].clone(), role, &parsed[0])]).unwrap();
    let mut program = parsed[0].program.clone();
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut program, source)],
        Some(crate::original_string_type_binding::OriginalTypeContextBinding {
            context: &context, units: &[(Some(paths[0].as_path()), role)],
        }),
    ).unwrap();
    let current = crate::original_java_authority::current_source_constants(
        &program, receipt.source_constants().unwrap(),
    ).unwrap();
    assert_eq!(current.len(), 6, "transport retains both anonymous owners and the named field");

    let mut wrong = environment.as_ref().clone();
    let row = wrong.source_constants.as_mut().unwrap().rows.iter_mut()
        .find(|row| row.java_name == "keys").unwrap();
    row.owner_binary = anonymous[4].owner_binary().into();
    assert!(product(Arc::new(wrong), &paths, &parsed, &sources).is_err(),
        "a sibling binary owner cannot satisfy the first body's observation");

    let mut incomplete = environment.as_ref().clone();
    let epoch = incomplete.source_constants.as_mut().unwrap();
    let removed = epoch.rows.iter().position(|row| row.java_name == "keys").unwrap();
    let omitted = epoch.rows.remove(removed);
    *epoch.counts.get_mut(&omitted.source).unwrap() -= 1;
    assert!(product(Arc::new(incomplete), &paths, &parsed, &sources).is_err(),
        "the independent parser census checks for omitted anonymous fields");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_constant_census_joins_ranking_enum_shapes_as_exact_nonconstants() {
    // Semantic shape fixture. The protocol recipe independently checks the
    // untouched complete NaNStrategy/TiesStrategy sources at Ranking's pin.
    let sources = [
        (
            "org/apache/commons/statistics/ranking/NaNStrategy.java",
            "package org.apache.commons.statistics.ranking; public enum NaNStrategy { MINIMAL, MAXIMAL, REMOVED, FIXED, FAILED }",
        ),
        (
            "org/apache/commons/statistics/ranking/TiesStrategy.java",
            "package org.apache.commons.statistics.ranking; public enum TiesStrategy { SEQUENTIAL, MINIMUM, MAXIMUM, AVERAGE, RANDOM }",
        ),
    ];
    let (root, environment, paths, parsed) = owned(&sources);
    let census = product(environment, &paths, &parsed, &sources).unwrap();
    let fields = census
        .units()
        .iter()
        .flat_map(|unit| unit.fields())
        .collect::<Vec<_>>();
    assert_eq!(fields.len(), 10);
    for field in fields {
        assert_eq!(field.declaration().kind, "enum_constant");
        assert_eq!(
            field.enum_initialization_anchor(),
            Some(field.original().span)
        );
        assert!(field.is_enum_constant() && field.original().is_enum_constant());
        assert!(field.is_static() && field.is_final());
        assert_eq!(field.value(), &SourceConstantValue::NotConstant);
        assert_eq!(
            field.declared_descriptor(),
            format!("L{};", field.owner_binary().replace('.', "/"))
        );
        assert!(
            field.original().initializer.is_some(),
            "semantic construction is retained even without written initializer span"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_constant_census_distinguishes_member_enum_constants_from_alias_and_scalar_fields() {
    let sources = [(
        "Outer.java",
        "class Outer { enum Choice { A, B; static final Choice ALIAS=A; static final int LIMIT=3; } }",
    )];
    let (root, environment, paths, parsed) = owned(&sources);
    let census = product(environment, &paths, &parsed, &sources).unwrap();
    let fields = census.units()[0].fields();
    assert_eq!(fields.len(), 4);
    assert_eq!(
        fields
            .iter()
            .filter(|field| field.is_enum_constant())
            .count(),
        2
    );
    let alias = fields
        .iter()
        .find(|field| field.original().name == "ALIAS")
        .unwrap();
    assert!(!alias.is_enum_constant() && alias.enum_initialization_anchor().is_none());
    assert_eq!(alias.value(), &SourceConstantValue::NotConstant);
    assert!(alias.initializer_span().is_some());
    let scalar = fields
        .iter()
        .find(|field| field.original().name == "LIMIT")
        .unwrap();
    assert!(!scalar.is_enum_constant());
    assert_eq!(
        scalar.value(),
        &SourceConstantValue::Constant(FieldConstantValue::Int(3))
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_constant_census_joins_exact_local_class_fields_across_executable_scopes() {
    use crate::java_ir::{Expr,Member,Stmt};
    let source = r#"class LocalFields {
        int top = 1;
        { class InInit { int seen; final int CONST = 2; } }
        static { class InStatic { int seen; static final int CONST = 3; } }
        LocalFields() { class InCtor { int seen; final int CONST = 5; } }
        void first() { class Same { int seen; final int CONST = 7; int borrowed = top;
            void nested() { class Deep { int seen; final int CONST = 11; } } } }
        void second() { class Same { int seen; static final int CONST = 13; int borrowed = top; } }
        Runnable field = () -> { class InField { int seen; final int CONST = 17; } };
        void lambda() { Runnable value = () -> { class InLambda { int seen; final int CONST = 19; } }; }
        void branches(int value) {
            if (value > 0) { class InBranch { int seen; } }
            for (int i=0;i<1;i++) { class InLoop { int seen; } }
            switch (value) { case 0: { class InCase { int seen; } } break; default: break; }
            try { class InTry { int seen; } } catch (RuntimeException error) { class InCatch { int seen; } }
            finally { class InFinally { int seen; } }
        }
    }"#;
    let sources = [("LocalFields.java",source)];
    let (root,environment,paths,parsed) = owned(&sources);
    assert!(!parsed[0].diagnostics.has_errors());
    // These are actual parser/index records, not assumed local-scope lengths.
    // They pinpoint the previously rejected field/method lambda owners.
    let original_fields = raw_fields(&parsed[0].program);
    for name in ["InField","InLambda"] {
        let (owner,_,place) = original_fields.iter().find(|(owner,field,_)|owner.name == name && field.name == "seen").unwrap();
        let place = place.as_ref().unwrap();
        assert_eq!(place.lambdas.len(),1,"{name}");
        let id = owner.original_declaration.as_ref().unwrap();
        let parent = place.parent.original_declaration.as_ref().unwrap();
        match place.region {
            LocalRegion::Field(_) => assert!(!id.is_direct_type_child_of(parent),"the actual field lambda adds an authenticated ancestry frame"),
            LocalRegion::Method(method) => assert!(!id.is_callable_type_child_of(parent,(method.span.start(),method.span.end())),"the actual method lambda adds an authenticated ancestry frame"),
            _ => panic!("actual lambda region"),
        }
        let row = environment.source_constants.as_ref().unwrap().rows.iter().find(|row|row.owner_span == owner.span && row.java_name == "seen").unwrap();
        assert_eq!(local_owner(&parsed[0],row,&original_fields).unwrap(),*id);
    }
    let census = product(environment.clone(),&paths,&parsed,&sources).unwrap();
    let fields = census.units()[0].fields();
    assert_eq!(fields.len(),26,"all original local and ordinary fields remain in the census");
    let local = fields.iter().filter(|field|field.named_owner().unwrap().original_name() != "LocalFields").collect::<Vec<_>>();
    assert_eq!(local.len(),24);
    for field in &local {
        assert!(field.declaration().is_direct_field_of(field.named_owner().unwrap()));
        assert!(!field.owner_binary().is_empty());
        if matches!(field.original().name.as_str(),"seen" | "borrowed") {
            assert_eq!(field.value(),&SourceConstantValue::NotConstant);
        }
    }
    for value in [2,3,5,7,11,13,17,19] {
        assert!(local.iter().any(|field|field.original().name == "CONST"
            && field.value() == &SourceConstantValue::Constant(FieldConstantValue::Int(value))));
    }
    let same = local.iter().filter(|field|field.named_owner().unwrap().original_name() == "Same" && field.original().name == "seen").collect::<Vec<_>>();
    assert_eq!(same.len(),2);
    assert_ne!(same[0].named_owner(),same[1].named_owner());
    assert_ne!(same[0].owner_binary(),same[1].owner_binary(),"retain compiler identities without deriving local ordinals");
    for name in ["InInit","InStatic","InCtor","Deep","InField","InLambda","InBranch","InLoop","InCase","InTry","InCatch","InFinally"] {
        assert!(local.iter().any(|field|field.named_owner().unwrap().original_name() == name),"{name}");
    }
    let mut missing = environment.as_ref().clone();
    let epoch = missing.source_constants.as_mut().unwrap();
    let removed = epoch.rows.iter().position(|row|row.nesting == "LOCAL").unwrap();
    epoch.rows.remove(removed);
    assert!(product(Arc::new(missing),&paths,&parsed,&sources).is_err());
    let mut duplicate = environment.as_ref().clone();
    let epoch = duplicate.source_constants.as_mut().unwrap();
    epoch.rows.push(epoch.rows.iter().find(|row|row.nesting == "LOCAL").unwrap().clone());
    assert!(product(Arc::new(duplicate),&paths,&parsed,&sources).is_err());
    let mut transplanted = environment.as_ref().clone();
    let epoch = transplanted.source_constants.as_mut().unwrap();
    let same = epoch.rows.iter().enumerate().filter(|(_,row)|row.nesting == "LOCAL" && row.java_name == "borrowed").map(|(i,_)|i).collect::<Vec<_>>();
    let wrong = epoch.rows[same[1]].owner_span;
    epoch.rows[same[0]].owner_span = wrong;
    assert!(product(Arc::new(transplanted),&paths,&parsed,&sources).is_err(),"a genuine field cannot borrow another local owner's syntax");

    fn local_in_method<'a>(program: &'a mut Program,name:&str) -> &'a mut TypeDecl {
        let method = program.types[0].members.iter_mut().find_map(|member|match member {
            Member::Method(method) if method.name == name => Some(method),_=>None,
        }).unwrap();
        let Stmt::LocalType(owner) = &mut method.body.as_mut().unwrap().statements[0] else {panic!("local class")};
        owner
    }
    let mut forged = parsed.clone();
    let donor = local_in_method(&mut forged[0].program,"second").members.iter().find_map(|member|match member {
        Member::Field(field) if field.name == "borrowed" => field.initializer.clone(),_=>None,
    }).unwrap();
    assert!(matches!(donor,Expr::Var(..)));
    let target = local_in_method(&mut forged[0].program,"first").members.iter_mut().find_map(|member|match member {
        Member::Field(field) if field.name == "borrowed" => Some(field),_=>None,
    }).unwrap();
    target.initializer = Some(donor);
    assert_eq!(forged[0].program,parsed[0].program,"Native value equality still ignores distinct FIELD metadata");
    assert!(!exact_program_image(&forged[0].program,&parsed[0].program));
    assert!(product(environment.clone(),&paths,&forged,&sources).is_err());
    // Defense in depth: even an internally substituted census snapshot must
    // replay the exact metadata image, rather than ordinary Native ProgramEq.
    let mut context = environment.type_selection_context(&[(paths[0].clone(),OriginalTypeUnitRole::Primary,&parsed[0])]).unwrap();
    context.units[0].program = forged[0].program.clone();
    let inputs = [OriginalTypeSelectionInput {path:Some(&paths[0]),role:OriginalTypeUnitRole::Primary,source,program:&forged[0].program}];
    assert!(context.validate_raw_units(&inputs).unwrap().source_constants().is_err());
    std::fs::remove_dir_all(root).unwrap();
}
