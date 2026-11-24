use super::*;
use crate::java_ir::{ConstructorDecl, ConstructorInvocationKind as Kind, Modifier};

fn parse(source: &str) -> Program {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    parsed.program
}

fn constructors(owner: &TypeDecl) -> Vec<&ConstructorDecl> {
    owner.members.iter().filter_map(|member| match member {
        Member::Constructor(declaration) => Some(declaration),
        _ => None,
    }).collect()
}

#[test]
fn initializers_keep_textual_order_owner_final_metadata_and_native_projection() {
    let program = parse("class C { static int ignored=1; int zero; final int a=first(); { second(); } int b=third(); static { fourth(); } class Nested { int n=fifth(); } C(){} }");
    let owner = &program.types[0];
    let sites = instance_initialization_sites(owner).collect::<Vec<_>>();
    let [InstanceInitializationSite::Field { owner: a_owner, field: a, value },
        InstanceInitializationSite::Block { owner: block_owner, initializer },
        InstanceInitializationSite::Field { owner: b_owner, field: b, .. }] = sites.as_slice()
    else { panic!("wrong initializer inventory: {sites:?}") };
    assert_eq!((a.name.as_str(), b.name.as_str()), ("a", "b"));
    assert!(a.modifiers.contains(&Modifier::Final));
    for actual in [a_owner, block_owner, b_owner] { assert!(std::ptr::eq(*actual, owner)); }
    assert!(std::ptr::eq(*value, a.initializer.as_ref().unwrap()));
    let native = instance_field_initializer_statements(owner);
    assert_eq!(native.len(), 3);
    assert_eq!(native[0], instance_field_initializer_statement(owner, "a", value));
    assert!(matches!(native[1], DelegatedConstructorTrailingStmt::InstanceInitializer { owner: actual, initializer: block }
        if std::ptr::eq(actual, owner) && std::ptr::eq(block, *initializer)));
}

#[test]
fn this_frame_defers_initializers_and_keeps_original_argument_and_trailing_body() {
    let program = parse("class C { int state=initialize(); C(){this(argument()); after();} C(int n){super(); finish();} }");
    let owner = &program.types[0];
    let declarations = constructors(owner);
    let frame = constructor_phases(owner, declarations[0]).unwrap();
    assert!(frame.initializers.is_empty());
    let ConstructorChainEntry::Explicit { kind: Kind::This, args, resolved } = frame.chain else { panic!("lost this call") };
    let original = declarations[0].body.as_ref().unwrap();
    let Stmt::ConstructorInvocation { args: original_args, .. } = &original.statements[0] else { panic!() };
    assert!(resolved.is_none(), "syntax view must not fabricate resolution");
    assert!(std::ptr::eq(args.as_ptr(), original_args.as_ptr()));
    assert!(std::ptr::eq(frame.body.as_ptr(), original.statements[1..].as_ptr()));
    assert_eq!(frame.body.len(), 1);
    let terminal = constructor_phases(owner, declarations[1]).unwrap();
    assert_eq!(terminal.initializers.len(), 1);
    assert!(matches!(terminal.chain, ConstructorChainEntry::Explicit { kind: Kind::Super, .. }));
}

#[test]
fn explicit_object_super_is_not_erased_or_confused_with_implicit_super() {
    let program = parse("class C { C(){super();} C(int n){} }");
    let owner = &program.types[0];
    let declarations = constructors(owner);
    assert!(matches!(constructor_phases(owner, declarations[0]).unwrap().chain,
        ConstructorChainEntry::Explicit { kind: Kind::Super, args: [], resolved: None }));
    assert!(matches!(constructor_phases(owner, declarations[1]).unwrap().chain,
        ConstructorChainEntry::ImplicitSuper));
}

#[test]
fn phase_view_retains_exact_resolved_call_instead_of_selecting_another_overload() {
    let mut program = parse("class C { C(){this(1);} C(int n){} C(String n){} }");
    let owner = &mut program.types[0];
    let Member::Constructor(first) = &mut owner.members[0] else { panic!() };
    let Stmt::ConstructorInvocation { resolved, .. } = &mut first.body.as_mut().unwrap().statements[0] else { panic!() };
    // A deliberately unavailable selection remains unavailable. This layer is
    // not allowed to turn the sole int-shaped candidate into an executable edge.
    *resolved = Some(ResolvedConstructor {
        invocation: None, declaring_type: "C".into(), rust_name: "unavailable_selection".into(),
        constructed_type: crate::java_ir::JavaType::Named { name: "C".into(), args: vec![] },
        params: vec![], arg_coercions: vec![],
    });
    let declaration = constructors(owner)[0];
    let frame = constructor_phases(owner, declaration).unwrap();
    let ConstructorChainEntry::Explicit { resolved: Some(actual), .. } = frame.chain else { panic!() };
    let Stmt::ConstructorInvocation { resolved: Some(original), .. } = &declaration.body.as_ref().unwrap().statements[0] else { panic!() };
    assert!(std::ptr::eq(actual, original));
    assert_eq!(actual.rust_name, "unavailable_selection");
}

#[test]
fn owner_membership_is_identity_not_a_cloned_declaration_with_equal_syntax() {
    let program = parse("class C { C(){} }");
    let owner = &program.types[0];
    let declaration = constructors(owner)[0];
    let copied = declaration.clone();
    assert_eq!(constructor_phases(owner, &copied).unwrap_err(), ConstructorPhasesError::ForeignDeclaration);
    assert!(constructor_phases(owner, declaration).is_ok());
}

#[test]
fn misplaced_invocations_are_rejected_without_entering_nested_constructor_bodies() {
    let mut program = parse("class C { C(){ class Local { Local(){super();} } Runnable r=new Runnable(){public void run(){}}; } }");
    let owner = &program.types[0];
    assert!(constructor_phases(owner, constructors(owner)[0]).is_ok());
    let owner = &mut program.types[0];
    let Member::Constructor(declaration) = &mut owner.members[0] else { panic!() };
    declaration.body.as_mut().unwrap().statements.push(Stmt::Block(Block { statements: vec![
        Stmt::ConstructorInvocation { kind: Kind::Super, args: vec![], resolved: None },
    ] }));
    assert_eq!(constructor_phases(owner, constructors(owner)[0]).unwrap_err(), ConstructorPhasesError::MisplacedInvocation);
}

#[test]
fn missing_body_and_nonclass_declarations_do_not_acquire_class_construction_phases() {
    let mut program = parse("class C { C(){} }");
    let owner = &mut program.types[0];
    let Member::Constructor(declaration) = &mut owner.members[0] else { panic!() };
    declaration.body = None;
    assert_eq!(constructor_phases(owner, constructors(owner)[0]).unwrap_err(), ConstructorPhasesError::MissingBody);
    owner.kind = crate::java_ir::TypeKind::Enum;
    assert_eq!(constructor_phases(owner, constructors(owner)[0]).unwrap_err(), ConstructorPhasesError::NotClass);
}

#[test]
fn implicit_default_has_its_own_initializer_phase_without_fabricating_a_declaration() {
    let program = parse("abstract class C extends Parent { int first=one(); { two(); } class Nested{} } class Explicit { Explicit(int x){} }");
    let owner = &program.types[0];
    let frame = implicit_constructor_phases(owner).unwrap();
    assert!(std::ptr::eq(frame.owner, owner));
    assert!(frame.declaration.is_none());
    assert!(frame.body.is_empty());
    assert!(matches!(frame.chain, ConstructorChainEntry::ImplicitSuper));
    assert_eq!(frame.initializers.len(), 2);
    assert_eq!(implicit_constructor_phases(&program.types[1]).unwrap_err(), ConstructorPhasesError::DeclaredConstructorsPresent);
    let interface = parse("interface I {}");
    assert_eq!(implicit_constructor_phases(&interface.types[0]).unwrap_err(), ConstructorPhasesError::NotClass);
}

#[test]
fn receiver_phase_fixture_keeps_delegating_tail_and_terminal_initializer_boundaries() {
    let program = parse(include_str!("../tests/fixtures/ConstructorReceiverPhasesProbe.java"));
    let root = &program.types[0];
    let child = root.members.iter().find_map(|member| match member {
        Member::Type(owner) if owner.name.ends_with("Child") => Some(owner),
        _ => None,
    }).unwrap();
    let declarations = constructors(child);
    assert_eq!(declarations.len(), 2);
    let delegating = constructor_phases(child, declarations[0]).unwrap();
    assert!(delegating.initializers.is_empty());
    assert_eq!(delegating.body.len(), 1, "mark7 runs after the delegated frame returns");
    let terminal = constructor_phases(child, declarations[1]).unwrap();
    let [InstanceInitializationSite::Field { field: first, .. },
        InstanceInitializationSite::Block { .. },
        InstanceInitializationSite::Field { field: late, .. }] = terminal.initializers.as_slice()
    else { panic!("terminal frame lost ordered initializer phases") };
    assert_eq!((first.name.as_str(), late.name.as_str()), ("first", "late"));
    assert_eq!(terminal.body.len(), 4);
    assert!(matches!(terminal.body[2], Stmt::If { .. }), "early return remains inside its own frame");
}

/// Explicit corpus diagnostic, never silently skipped when selected. The
/// launcher must authenticate the untouched pin and bookend all input hashes.
/// This checks the current resolved support AST, not executable JVM authority.
#[test]
#[ignore = "requires separately authenticated Commons CLI 1.9.0 production source root"]
fn pinned_cli_resolved_constructor_phase_census() {
    let root = std::path::PathBuf::from(std::env::var("CLI_CONSTRUCTOR_PHASE_SOURCE_ROOT")
        .expect("explicit separately guarded pinned production source root"));
    let mut paths = Vec::new();
    fn walk(root: &std::path::Path, paths: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { walk(&path, paths); }
            else if path.extension().is_some_and(|extension| extension == "java") { paths.push(path); }
        }
    }
    walk(&root, &mut paths);
    paths.sort();
    assert_eq!(paths.len(), 26);
    let texts = paths.iter().map(|path| std::fs::read_to_string(path).unwrap()).collect::<Vec<_>>();
    let mut parsed = texts.iter().map(|source| crate::parser::parse_java_source(source)).collect::<Vec<_>>();
    assert!(parsed.iter().all(|unit| !unit.diagnostics.has_errors()));
    use crate::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole as Role,
        OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    let original = std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::path::PathBuf::from(std::env::var_os("JAVA_HOME").expect("explicit pinned JDK home")),
        source_files: paths.clone(), encoding: OriginalEncoding::Utf8,
        workspace: std::path::PathBuf::from(std::env::var_os("CLI_CONSTRUCTOR_PHASE_ANALYSIS_WORKSPACE")
            .expect("explicit fresh owned original-analysis workspace")),
    }).unwrap());
    let type_context = original.type_selection_context(&paths.iter().zip(&parsed)
        .map(|(path, unit)| (path.clone(), Role::Primary, unit)).collect::<Vec<_>>()).unwrap();
    let identities = paths.iter().map(|path| (Some(path.as_path()), Role::Primary)).collect::<Vec<_>>();
    let receipt = {
        let mut units = parsed.iter_mut().zip(&texts).map(|(unit, text)| (&mut unit.program, text.as_str())).collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut units,
            Some(crate::original_string_type_binding::OriginalTypeContextBinding { context: &type_context, units: &identities })).unwrap()
    };
    let scopes = crate::scoped_type_parameters::original_scopes_for_programs(
        &parsed.iter().map(|unit| &unit.program).collect::<Vec<_>>());
    let mut names = std::collections::BTreeSet::new();
    scopes.as_ref().unwrap().reserve_identifiers(&mut names);
    for (unit, text) in parsed.iter_mut().zip(&texts) {
        assert!(crate::prepare_program_after_parse_with_scopes(&mut unit.program, text, &scopes, &mut names).is_empty());
    }
    {
        let mut units = parsed.iter_mut().map(|unit| &mut unit.program).collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut units);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units { assert!(binders.normalize(unit).is_empty()); }
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let mut source = Program::default();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    for unit in &parsed { emission.add_program(&unit.program); crate::merge_program_context(&mut source, unit.program.clone()); }
    let prepared = receipt.seal_prepared(&source, &parsed.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
        crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let facts = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
    let built = crate::build_batch_translation_context(source, Program::default(), true, &facts,
        &emission, None, std::time::Instant::now(), Some(prepared));
    let mut counts = [0usize; 5]; // declared, implicit, this edges, explicit unresolved, implicit super
    fn inspect(owner: &TypeDecl, counts: &mut [usize; 5]) {
        if owner.kind == crate::java_ir::TypeKind::Class && constructors(owner).is_empty() {
            let phases = implicit_constructor_phases(owner).unwrap();
            counts[1] += 1;
            assert!(phases.declaration.is_none());
            eprintln!("IMPLICIT_CONSTRUCTOR_PHASE {} initializers={}", owner.name, phases.initializers.len());
        }
        for member in &owner.members {
            match member {
                Member::Constructor(declaration) => {
                    let phases = constructor_phases(owner, declaration).unwrap();
                    counts[0] += 1;
                    match phases.chain {
                        ConstructorChainEntry::Explicit { kind, resolved, .. } => {
                            counts[2] += usize::from(kind == Kind::This);
                            counts[3] += usize::from(resolved.is_none());
                        }
                        ConstructorChainEntry::ImplicitSuper => counts[4] += 1,
                    }
                    eprintln!("CONSTRUCTOR_PHASE {} {} {:?} initializers={} body={}",
                        owner.name, declaration.name, phases.chain, phases.initializers.len(), phases.body.len());
                }
                Member::Type(child) => inspect(child, counts),
                _ => {}
            }
        }
    }
    for owner in &built.context.support_program.types { inspect(owner, &mut counts); }
    eprintln!("CLI_CONSTRUCTOR_PHASE_COUNTS {counts:?}; context_diagnostics={:?}", built.diagnostics);
    assert_eq!(&counts[..3], &[31, 12, 10]);
    original.validate_unchanged().unwrap();
}
