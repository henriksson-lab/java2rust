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
fn source_constant_census_retains_unjoined_record_local_and_anonymous_scope_rows() {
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
        "unjoined original scopes must fail complete publication, never disappear"
    );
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
