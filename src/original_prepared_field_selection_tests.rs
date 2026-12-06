use super::*;

const SOURCE: &str = r#"import java.nio.charset.*;
import static java.nio.charset.StandardCharsets.UTF_8;
class Shadow { static final Object UTF_8 = null; int instance; }
class P extends Charset {
    Charset value = StandardCharsets.UTF_8;
    { Charset local = StandardCharsets.US_ASCII; }
    static { Charset local = StandardCharsets.UTF_16; }
    P() { super("x-probe", null); Charset local = StandardCharsets.UTF_16BE; }
    public boolean contains(Charset value) { return false; }
    public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
    public CharsetDecoder newDecoder() { throw new UnsupportedOperationException(); }
    static final int A = 1;
    int switchField(int value) { switch (value) { case A: return 0; default: return 1; } }
    static Charset nativeValue() { return StandardCharsets.UTF_8; }
    static Charset twin() { return StandardCharsets.UTF_8; }
    static Charset bare() { return UTF_8; }
    static Charset repeated(boolean choice) { if (choice) return StandardCharsets.UTF_8; return StandardCharsets.UTF_8; }
    static Charset another() { return StandardCharsets.ISO_8859_1; }
    static Object shadow() { return Shadow.UTF_8; }
    int instance(Shadow other) { return other.instance; }
    Charset own() { return value; }
    static int local() { int value = 3; return value; }
}
"#;

struct Case { root: PathBuf, path: PathBuf, environment: Arc<VerifiedOriginalEnvironment>, parsed: crate::parser::ParsedProgram }
impl Drop for Case { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); } }
fn owned() -> Case {
    let root = std::env::temp_dir().join(format!("prepared-field-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("P.java"); std::fs::write(&path, SOURCE).unwrap();
    let parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors());
    let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME").map(Into::into).unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
    }).unwrap());
    Case { root, path, environment, parsed }
}
fn site<'a>(case: &'a Case, method: &str, name: &str) -> &'a OriginalFieldSiteId {
    let candidates = case.parsed.original_syntax.field_sites().iter().filter(|site|
        site.original_name() == name && matches!(site.executable_context(), OriginalExecutableContext::NamedCallable(id)
            if id.original_name() == method)).collect::<Vec<_>>();
    // Member-select syntax also contains its identifier child. Select the
    // actual FIELD root; for bare NAME uses choose the terminal body read,
    // excluding a same-spelled declaration identifier in the header/body.
    candidates.iter().copied().find(|site| site.kind() == FieldSiteKind::Field)
        .or_else(|| candidates.into_iter().max_by_key(|site| site.source_span().start()))
        .expect("actual original FIELD/NAME site")
}
fn prepared(case: &Case) -> (crate::original_string_type_binding::PreparedOriginalTypeReplay, crate::java_ir::Program) {
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let context = case.environment.type_selection_context(&[(case.path.clone(), OriginalTypeUnitRole::Primary, &case.parsed)]).unwrap();
    let mut program = case.parsed.program.clone();
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut [(&mut program, SOURCE)], Some(OriginalTypeContextBinding {
            context: &context, units: &[(Some(case.path.as_path()), OriginalTypeUnitRole::Primary)],
        })).unwrap();
    assert!(crate::prepare_program_after_parse(&mut program, SOURCE).is_empty());
    let replay = receipt.seal_prepared(&program, &[&program], PreparedNamespaceMerge::PrimaryInput).unwrap();
    (replay, program)
}

#[test]
fn prepared_field_catalogue_retains_native_source_and_initializer_selections() {
    let case = owned(); let (replay, program) = prepared(&case);
    let catalogue = replay.field_selections().expect("retained FIELD authority");
    let row = catalogue.selection_for_field(&case.path, OriginalTypeUnitRole::Primary,
        site(&case, "nativeValue", "UTF_8")).unwrap().unwrap();
    assert_eq!(row.target_binary_owner(), "java.nio.charset.StandardCharsets");
    assert_eq!(row.target_canonical_owner(), "java.nio.charset.StandardCharsets");
    assert_eq!(row.target_origin(), "CLASS"); assert_eq!(row.target_module(), "java.base");
    assert_eq!(row.name(), "UTF_8"); assert_eq!(row.declared_erasure_descriptor(), "Ljava/nio/charset/Charset;");
    assert_eq!(row.use_erasure_descriptor(), "Ljava/nio/charset/Charset;");
    assert!(row.is_static() && row.is_final() && row.modifiers().iter().any(|flag| flag == "PUBLIC"));
    assert_eq!(row.receiver_role(), FieldReceiverRole::Type);
    assert!(row.receiver_span().is_some() && row.receiver_type().is_some());
    assert!(row.target_source_declaration().is_none() && row.target_source_owner().is_none());
    assert_eq!(row.path(), case.path.canonicalize().unwrap()); assert_eq!(row.role(), OriginalTypeUnitRole::Primary);
    assert!(row.constant_value().is_none(), "Charset object fields are not ConstantValue scalars");
    let shadow = catalogue.selection_for_field_snapshot(site(&case, "shadow", "UTF_8")).unwrap().unwrap();
    assert_eq!(shadow.target_binary_owner(), "Shadow"); assert_ne!(shadow.target_origin(), "CLASS");
    assert!(shadow.target_source_owner().is_some() && shadow.target_source_declaration().is_some());
    let instance = catalogue.selection_for_field_snapshot(site(&case, "instance", "instance")).unwrap().unwrap();
    assert!(!instance.is_static() && !instance.is_final()); assert_eq!(instance.receiver_role(), FieldReceiverRole::Value);
    let own = catalogue.selection_for_field_snapshot(site(&case, "own", "value")).unwrap().unwrap();
    assert_eq!(own.receiver_role(), FieldReceiverRole::Implicit);
    assert!(catalogue.selection_for_field_snapshot(site(&case, "local", "value")).unwrap().is_none(),
        "same spelling in a local binding cannot acquire a FIELD observation");
    for kind in ["FIELD_INITIALIZER", "INSTANCE_INITIALIZER", "STATIC_INITIALIZER"] {
        assert!(case.parsed.original_syntax.field_sites().iter().any(|site|
            site.executable_context().kind() == kind && catalogue.selection_for_field_snapshot(site).unwrap().is_some()),
            "missing retained actual context {kind}");
    }
    assert!(catalogue.selection_for_field(&case.path, OriginalTypeUnitRole::Context,
        site(&case, "nativeValue", "UTF_8")).unwrap().is_none());
    let foreign = crate::parser::parse_java_source("class Foreign { Object value(){return System.out;} }");
    assert!(foreign.original_syntax.field_sites().iter().all(|site|
        catalogue.selection_for_field_snapshot(site).unwrap().is_none()));
    check_current_fields(&replay, &program);
    std::fs::write(&case.path, format!("{SOURCE}\n// changed original input\n")).unwrap();
    assert!(catalogue.selection_for_field(&case.path, OriginalTypeUnitRole::Primary,
        site(&case, "nativeValue", "UTF_8")).is_err());
}

fn check_current_fields(replay: &crate::original_string_type_binding::PreparedOriginalTypeReplay, program: &crate::java_ir::Program) {
    use crate::java_ir::{Expr, Member, Stmt};
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    // Select the real static-import resolver rewrite with a precise model fact.
    // The raw bare NAME remains authenticated by the original javac FIELD row.
    facts.external_field_facts.push(crate::facts::ExternalFieldFact {
        field: crate::facts::FieldKey::named("java.nio.charset.StandardCharsets", "UTF_8"),
        field_type: Some(crate::java_ir::JavaType::Named {
            name: "java.nio.charset.Charset".into(), args: Vec::new(),
        }),
        field_kind: crate::facts::ExternalFieldKind::StaticFinal,
        provenance: crate::facts::FactProvenance::BuiltinExternalModel,
    });
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(program, replay.clone()).unwrap();
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        program, crate::diagnostics::DiagnosticBag::new(), &symbols, &facts);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let owner = resolved.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let wrong = resolved.program.types.iter().find(|ty| ty.name == "Shadow").unwrap();
    let reps = crate::representation::plan_representations(&resolved.program, &facts);
    assert_eq!(reps.type_representation(&owner.name).unwrap().provenance(),
        crate::representation::RepresentationProvenance::CorpusAnalysis,
        "native-parent SOURCE classes remain valid without a ParsedSource representation grant");
    let scope = replay.constructor_body_scope(&resolved.program).unwrap().unwrap();
    let mut expressions = Vec::new();
    crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expr| {
        let origin = match expr { Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => origin, _ => return };
        let Some(site) = origin.field_selection_site() else { return; };
        if replay.field_selections().unwrap().selection_for_field_snapshot(site).unwrap().is_some()
            && site.executable_context().original_source() == SOURCE
        { expressions.push(expr.clone()); }
    });
    assert!(!expressions.is_empty());
    for expr in &expressions {
        let origin = match expr { Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => origin, _ => unreachable!() };
        let site = origin.field_selection_site().unwrap();
        // Shadow's own field initializer is a null literal, so every retained
        // selected access in this packet belongs to P's actual body scopes.
        let selected = scope.field_selection_in_context(owner, site.executable_context(), expr).unwrap().unwrap();
        assert_eq!(selected.original_selection().original_site(), site);
        assert!(scope.field_selection(wrong, expr).unwrap().is_none());
    }
    let labels = expressions.iter().filter(|expr| matches!(expr.value_origin().unwrap().field_selection_site().unwrap().executable_context(),
        OriginalExecutableContext::NamedCallable(id) if id.original_name() == "switchField")).collect::<Vec<_>>();
    assert_eq!(labels.len(), 1, "statement switch case FIELD label is part of the current executable proof");
    assert_eq!(scope.field_selection(owner, labels[0]).unwrap().unwrap().original_selection().name(), "A");
    // A real resolver qualification rewrite keeps the original bare NAME site.
    let bare = expressions.iter().find(|expr| match expr {
        Expr::FieldAccess(_, _, origin) => matches!(origin.field_selection_site().unwrap().executable_context(),
            OriginalExecutableContext::NamedCallable(id) if id.original_name() == "bare"), _ => false,
    }).expect("resolved static import retains FIELD selection syntax");
    assert_eq!(bare.value_origin().unwrap().field_selection_site().unwrap().kind(), FieldSiteKind::Name);
    let repeated = expressions.iter().filter(|expr| matches!(expr.value_origin().unwrap().field_selection_site().unwrap().executable_context(),
        OriginalExecutableContext::NamedCallable(id) if id.original_name() == "repeated")).collect::<Vec<_>>();
    assert_eq!(repeated.len(),2);
    assert_eq!(repeated[0],repeated[1], "Native value equality ignores distinct syntax sites");
    assert!(!exact_expr_image(repeated[0],repeated[1]));
    let expr = expressions.iter().find(|expr| match expr {
        Expr::FieldAccess(_, _, origin) => matches!(origin.field_selection_site().unwrap().executable_context(),
            OriginalExecutableContext::NamedCallable(id) if id.original_name() == "nativeValue"), _ => false,
    }).unwrap();
    let twin = expressions.iter().find(|expr| matches!(expr.value_origin().unwrap().field_selection_site().unwrap().executable_context(),
        OriginalExecutableContext::NamedCallable(id) if id.original_name() == "twin")).unwrap();
    assert_eq!(expr,twin);
    assert!(!exact_expr_image(expr,twin));
    let mut swapped = resolved.program.clone();
    let changed_owner = swapped.types.iter_mut().find(|ty| ty.name == "P").unwrap();
    let method = changed_owner.members.iter_mut().find_map(|member| match member {
        Member::Method(method) if method.name == "nativeValue" => Some(method), _ => None,
    }).unwrap();
    method.body.as_mut().unwrap().statements = vec![Stmt::Return(Some(twin.clone()))];
    assert!(!scope.contains_current_type(changed_owner), "native origin swap cannot reuse current type membership");
    assert_eq!(swapped,resolved.program);
    assert!(replay.constructor_body_scope(&swapped).unwrap().is_none(), "native origin swap cannot reuse a published resolved body");
    let actual_context = expr.value_origin().unwrap().field_selection_site().unwrap().executable_context();
    assert!(scope.field_selection_in_context(owner,actual_context,twin).unwrap().is_none());
    let mut changed = expr.clone();
    if let Expr::FieldAccess(_, name, _) = &mut changed { *name = "US_ASCII".into(); }
    assert!(scope.field_selection(owner, &changed).unwrap().is_none(), "copied FIELD origin cannot bless a different name");
    let mut receiver = expr.clone();
    if let Expr::FieldAccess(target, _, _) = &mut receiver { *target = Box::new(Expr::This); }
    assert!(scope.field_selection(owner, &receiver).unwrap().is_none(), "copied FIELD origin cannot bless a different receiver");
    let other = expressions.iter().find_map(|expr| {
        let origin = match expr { Expr::Var(_, o) | Expr::FieldAccess(_, _, o) => o, _ => return None };
        origin.field_selection_site().map(|site| site.executable_context())
            .filter(|context| matches!(context, OriginalExecutableContext::NamedCallable(id) if id.original_name() == "another"))
    }).unwrap();
    assert!(scope.field_selection_in_context(owner, other, expr).unwrap().is_none(),
        "genuine field node cannot donate selection to another emitting method in same owner");
    let mut changed = resolved.program.clone();
    let target = changed.types.iter_mut().find(|ty| ty.name == "P").unwrap();
    let method = target.members.iter_mut().find_map(|member| match member {
        Member::Method(method) if method.name == "another" => Some(method), _ => None,
    }).unwrap();
    method.body.as_mut().unwrap().statements = vec![Stmt::Return(Some(expr.clone()))];
    assert!(replay.matches_current_declaration_census(&changed));
    assert!(replay.constructor_body_scope(&changed).unwrap().is_none(), "moved/copied saved field cannot certify an unpublished body");
}

#[test]
fn prepared_field_catalogue_refuses_duplicate_missing_and_raw_authority() {
    let case = owned();
    let inputs = [OriginalTypeSelectionInput { path: Some(&case.path), role: OriginalTypeUnitRole::Primary,
        source: SOURCE, program: &case.parsed.program }];
    let context = case.environment.type_selection_context(&[(case.path.clone(), OriginalTypeUnitRole::Primary, &case.parsed)]).unwrap();
    let mut forged = case.parsed.clone();
    let owner = forged.program.types.iter_mut().find(|ty| ty.name == "P").unwrap();
    let donor = owner.members.iter().find_map(|member| match member {
        crate::java_ir::Member::Method(method) if method.name == "twin" => Some(method.body.clone()), _ => None,
    }).unwrap();
    let target = owner.members.iter_mut().find_map(|member| match member {
        crate::java_ir::Member::Method(method) if method.name == "nativeValue" => Some(method), _ => None,
    }).unwrap();
    // Preserve the enclosing method and block spans; replace only the expression metadata.
    target.body.as_mut().unwrap().statements = donor.unwrap().statements;
    assert_eq!(forged.program,case.parsed.program);
    assert!(crate::parser::parse_exact_original(SOURCE,&forged.program).is_none());
    assert!(case.environment.type_selection_context(&[(case.path.clone(), OriginalTypeUnitRole::Primary, &forged)]).is_err());
    assert!(context.validate_raw_units(&[OriginalTypeSelectionInput { path: Some(&case.path),
        role: OriginalTypeUnitRole::Primary, source: SOURCE, program: &forged.program }]).is_err());
    let mut duplicate = case.environment.as_ref().clone();
    duplicate.field_selections.extend(duplicate.field_selections.clone());
    let context = Arc::new(duplicate).type_selection_context(&[(case.path.clone(), OriginalTypeUnitRole::Primary, &case.parsed)]).unwrap();
    assert!(context.validate_raw_units(&inputs).unwrap().field_selections().is_err());
    let mut missing = case.environment.as_ref().clone(); missing.field_selections.clear();
    let context = Arc::new(missing).type_selection_context(&[(case.path.clone(), OriginalTypeUnitRole::Primary, &case.parsed)]).unwrap();
    let catalogue = context.validate_raw_units(&inputs).unwrap().field_selections().unwrap();
    assert!(catalogue.selection_for_field_snapshot(site(&case, "nativeValue", "UTF_8")).unwrap().is_none(),
        "TYPE/class/member spelling cannot reconstruct missing original FIELD authority");
    let text = "class Plain {Object field; Object read(){return field;}}";
    let mut plain = crate::parser::parse_java_source(text).program;
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut plain, text)]).unwrap();
    let replay = receipt.seal_prepared(&plain, &[&plain],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    assert!(replay.field_selections().is_none());
}

#[test]
fn native_statement_switch_field_labels_require_exact_metadata_images() {
    use crate::java_ir::{Expr, Member, Stmt, SwitchLabel};
    let source = "class P {static final int A=1; int f(int x){switch(x){case A:return 0;default:return 1;}} int g(int x){switch(x){case A:return 0;default:return 1;}}}";
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let block = |index: usize| match &parsed.program.types[0].members[index] {
        Member::Method(method) => method.body.as_ref().unwrap(), _ => panic!("method"),
    };
    let label = |index: usize| {
        let Stmt::Switch { cases, .. } = &block(index).statements[0] else { panic!("switch") };
        let SwitchLabel::Expr(expr) = &cases[0].labels[0] else { panic!("field label") };
        expr
    };
    let (left,right) = (label(1),label(2));
    assert!(matches!(left,Expr::Var(name,_) if name == "A"));
    assert_eq!(left,right, "Native value equality still ignores distinct source mentions");
    assert!(left.value_origin().unwrap().field_selection_site().is_some());
    assert!(!exact_expr_image(left,right));
    let mut forged = parsed.program.clone();
    let Member::Method(method) = &mut forged.types[0].members[1] else { panic!() };
    let forged_block = method.body.as_mut().unwrap();
    let Stmt::Switch { cases, .. } = &mut forged_block.statements[0] else { panic!() };
    cases[0].labels[0] = SwitchLabel::Expr(right.clone());
    assert_eq!(forged_block,block(1));
    assert!(!exact_block_image(forged_block,block(1)));
    assert_eq!(forged,parsed.program);
    assert!(!exact_type_image(&forged.types[0],&parsed.program.types[0]));
    assert!(!exact_program_image(&forged,&parsed.program));
    assert!(crate::parser::parse_exact_original(source,&forged).is_none());
}
