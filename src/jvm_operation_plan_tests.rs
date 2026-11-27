use super::*;
fn method(owner: &TypeDecl) -> &MethodDecl {
    owner
        .members
        .iter()
        .find_map(|m| {
            if let Member::Method(m) = m {
                Some(m)
            } else {
                None
            }
        })
        .unwrap()
}
#[test]
fn exact_fragment_requires_actual_member_and_original_lexical_owner() {
    let parsed = crate::parser::parse_java_source(
        "class A {int value;int get(){return value;}} class B {int value;}",
    );
    assert!(!parsed.diagnostics.has_errors());
    let owner = &parsed.program.types[0];
    let current = method(owner);
    let context=parsed.original_syntax.executable_contexts().iter().find(|c|matches!(c,OriginalExecutableContext::NamedCallable(id)if id.is_direct_method_of(owner_id(owner).unwrap()))).unwrap();
    let (result, roots) = validate_fragment(owner, BodyFragment::Method(current), context, None, None).unwrap();
    assert_eq!(result, JavaType::Primitive(PrimitiveType::Int));
    assert_eq!(roots.len(), 1);
    let copied = current.clone();
    assert!(validate_fragment(owner, BodyFragment::Method(&copied), context, None, None).is_err());
    let mut other = parsed.program.types[1].clone();
    other.members.push(Member::Method(copied));
    assert!(validate_fragment(&other, BodyFragment::Method(method(&other)), context, None, None).is_err());
}
#[test]
fn initializer_fragment_rejects_equal_but_foreign_rhs() {
    let parsed = crate::parser::parse_java_source("class A {Object value=null;}");
    let owner = &parsed.program.types[0];
    let Member::Field(field) = &owner.members[0] else {
        panic!()
    };
    let value = field.initializer.as_ref().unwrap();
    let context = parsed
        .original_syntax
        .executable_contexts()
        .iter()
        .find(|c| matches!(c, OriginalExecutableContext::FieldInitializer { .. }))
        .unwrap();
    assert!(validate_fragment(owner, BodyFragment::FieldRhs { field, value }, context, None, None).is_ok());
    let copied = value.clone();
    assert!(
        validate_fragment(
            owner,
            BodyFragment::FieldRhs {
                field,
                value: &copied
            },
            context,
            None,
            None,
        )
        .is_err()
    );
}
#[test]
fn reference_family_never_accepts_primitive_normalization() {
    assert!(!compatible_java(
        &ValueType::Reference("Ljava/lang/Integer;".into()),
        &JavaType::Primitive(PrimitiveType::Int)
    ));
    assert!(compatible_java(
        &ValueType::Reference("Ljava/lang/Integer;".into()),
        &JavaType::Named {
            name: "java.lang.Integer".into(),
            args: vec![]
        }
    ));
    assert!(!compatible_java(
        &ValueType::Primitive(PrimitiveType::Char),
        &JavaType::Primitive(PrimitiveType::Int)
    ));
}
#[test]
fn language_codec_keys_do_not_claim_original_source_call_authority() {
    let boxed = codec_member(Codec::BoxChar);
    assert_eq!(boxed.descriptor(), "(C)Ljava/lang/Character;");
    assert_eq!(boxed.owner().module(), "java.base");
    assert!(boxed.source_declaration().is_none());
    assert_eq!(
        codec_member(Codec::StringIntern).descriptor(),
        "()Ljava/lang/String;"
    );
    assert_ne!(boxed.sort_key(), codec_member(Codec::UnboxChar).sort_key());
    assert!(abi_codec(&JavaType::Primitive(PrimitiveType::Long), true).is_err());
}

#[test]
fn empty_metadata_has_no_unrequested_source_or_platform_members() {
    let census = MetadataCensus {
        classes: vec![],
        original_units: vec![],
        helpers: crate::jvm_cast_helpers::CastHelperCatalog::empty(),
        functional_helpers: crate::jvm_functional_helpers::FunctionalFactoryCatalog::empty(),
        source_members: crate::jvm_source_members::SourceMemberCatalog::default(),
    };
    let metadata = MetadataPlan::for_bodies(&census, &[]).unwrap();
    assert!(
        metadata.classes().is_empty()
            && metadata.fields().is_empty()
            && metadata.methods().is_empty()
            && metadata.constructors().is_empty()
    );
    assert!(
        metadata
            .method_index(&codec_member(Codec::StringIntern))
            .is_err()
    );
}

struct ProvenanceFixture {
    root: PathBuf,
    unit: PathBuf,
    raw: Program,
    environment: VerifiedOriginalEnvironment,
    world: WorldPlan,
    census: MetadataCensus,
}
impl Drop for ProvenanceFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
fn provenance_fixture() -> ProvenanceFixture {
    provenance_fixture_with_result_use(false)
}
fn jvm_provenance_fixture() -> ProvenanceFixture {
    provenance_fixture_with_result_use(true)
}
fn provenance_fixture_with_result_use(observe_result_use: bool) -> ProvenanceFixture {
    use crate::original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest};
    use std::time::{SystemTime, UNIX_EPOCH};
    let root = std::env::temp_dir().join(format!(
        "jvm-body-provenance-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let unit = root.join("Body.java");
    let source = r#"package proof; class Body {
 boolean flag(){return true;} int same(int someValue){return someValue;}
 static String closed(){return "The option '%s' contains an illegal " + "character : '%s'.";}
 static String surrogate(){return "A\ud800" + ("B\udfff" + "C");}
 Body(){} Body(char c,Object...rest){}
 static Object later(){return null;}
 static void take(char c,Object value){}
 static void unbox(Character c){take(c,later());}
 static String boxed(char c){return String.format("%s",c);}
 static String two(String text,char c){return String.format("%s%s",text,c);}
 static String fixed(Object[] values){return String.format("%s",values);}
 static String noTail(){return String.format("plain");}
 static Body birth(char c){return new Body(c,c);}
 static void chars(char... cs){}
 static void charTail(char c){chars(c,c);}
 static void ints(int... values){}
 static void intTail(int i){ints(i);}
 static void numbers(Number... values){}
 static void unknownComponent(Number n){numbers(n);}
 static void sources(Body... values){}
 static void sourceComponent(Body b){sources(b);}
 static <T> T identity(T value){return value;}
 static String genericResult(String s){return identity(s);}
 static void takeInt(int i){}
 static void widen(char c){takeInt(c);}
 static void unboxWiden(Character c){takeInt(c);}
}"#;
    std::fs::write(&unit, source).unwrap();
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let world = WorldPlan::for_raw_units(
        crate::execution_world::ExecutionWorld::Jvm,
        &[(&parsed.program, source)],
    )
    .unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    let request = OwnedOriginalAnalysisRequest {
        jdk_home: jdk.clone(),
        source_files: vec![unit.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: root.join("owned"),
    };
    let environment = if observe_result_use {
        VerifiedOriginalEnvironment::analyze_jvm(&request)
    } else {
        VerifiedOriginalEnvironment::analyze(&request)
    }
    .unwrap();
    let classes = root.join("classes");
    std::fs::create_dir(&classes).unwrap();
    let mut command = std::process::Command::new(jdk.join("bin/javac"));
    for key in [
        "JAVA_TOOL_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "_JAVA_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(key);
    }
    let output = command
        .args([
            "-J-Xss8m",
            "-g",
            "-proc:none",
            "-encoding",
            "UTF-8",
            "-classpath",
            "",
            "-sourcepath",
            "",
            "-d",
        ])
        .arg(&classes)
        .arg(&unit)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let owner = &parsed.program.types[0];
    let origin = owner_id(owner).unwrap().clone();
    let source_unit = crate::jvm_source_scaffold::SourceUnit::read(
        &unit,
        crate::source_input::SourceEncoding::Utf8,
    )
    .unwrap();
    let census = MetadataCensus {
        classes: vec![SourceClass {
            original_owner: owner.clone(),
            original_owner_with_value_origins: crate::parser::parse_java_source_for_jvm(source)
                .program
                .types[0]
                .clone(),
            key: ClassKey {
                descriptor: "Lproof/Body;".into(),
                module: String::new(),
                source_owner: Some(origin),
                compiler_helper: None,
                functional_helper: None,
                array_literal_lookup: None,
            },
            header: classfile::parse(&std::fs::read(classes.join("proof/Body.class")).unwrap())
                .unwrap(),
            fields: vec![],
        }],
        original_units: vec![source_unit],
        helpers: crate::jvm_cast_helpers::CastHelperCatalog::empty(),
        functional_helpers: crate::jvm_functional_helpers::FunctionalFactoryCatalog::empty(),
        source_members: crate::jvm_source_members::SourceMemberCatalog::default(),
    };
    ProvenanceFixture {
        root,
        unit,
        raw: parsed.program,
        environment,
        world,
        census,
    }
}
fn flag(program: &Program) -> (&TypeDecl, &MethodDecl, &OriginalExecutableContext) {
    let owner = &program.types[0];
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "flag" => Some(method),
            _ => None,
        })
        .unwrap();
    let context=method.original_type_context.as_ref().unwrap().executable_contexts().iter().find(|context|matches!(context,OriginalExecutableContext::NamedCallable(id)if id.matches_declaration_span(method.span))).unwrap();
    (owner, method, context)
}
fn change_flag(program: &mut Program) {
    let method = program.types[0]
        .members
        .iter_mut()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "flag" => Some(method),
            _ => None,
        })
        .unwrap();
    let Stmt::Return(Some(Expr::Literal(Literal::Bool(value)))) =
        &mut method.body.as_mut().unwrap().statements[0]
    else {
        panic!("expected unchanged source return")
    };
    *value = false;
}
fn build_flag<'a>(
    fixture: &'a ProvenanceFixture,
    program: &'a Program,
    provenance: Option<&'a CurrentBodyProvenance>,
) -> Result<BodyPlan<'a>, Frontier> {
    build_flag_with_queries(fixture, program, provenance, None)
}
fn build_flag_with_queries<'a>(
    fixture: &'a ProvenanceFixture,
    program: &'a Program,
    provenance: Option<&'a CurrentBodyProvenance>,
    queries: Option<&'a crate::original_java_authority::PlanningQueries<'a>>,
) -> Result<BodyPlan<'a>, Frontier> {
    let (owner, method, context) = flag(program);
    BodyPlan::build(BodyInput {
        unit: &fixture.unit,
        environment: &fixture.environment,
        queries,
        program,
        owner,
        fragment: BodyFragment::Method(method),
        context,
        world: &fixture.world,
        census: &fixture.census,
        provenance,
    })
}
#[test]
fn scoped_original_queries_do_not_authorize_changed_raw_body() {
    let fixture = provenance_fixture();
    fixture
        .environment
        .with_planning_queries(|queries| {
            assert!(build_flag_with_queries(&fixture, &fixture.raw, None, Some(queries)).is_ok());
            let mut changed = fixture.raw.clone();
            change_flag(&mut changed);
            assert_eq!(
                build_flag_with_queries(&fixture, &changed, None, Some(queries))
                    .unwrap_err()
                    .code(),
                "jvm_body_provenance"
            );
            Ok(())
        })
        .unwrap();
}
#[test]
fn prebuild_literal_mutation_cannot_borrow_raw_or_prepared_body() {
    let fixture = provenance_fixture();
    assert!(build_flag(&fixture, &fixture.raw, None).is_ok());
    let mut raw = fixture.raw.clone();
    change_flag(&mut raw);
    assert_eq!(
        build_flag(&fixture, &raw, None).unwrap_err().code(),
        "jvm_body_provenance"
    );
    // Bootstrap the opaque publication through the same real compiler preparation
    // as the selected callback entry; replay then validates its captured policy.
    let request = crate::jvm_component::Request {
        source_files: vec![fixture.unit.clone()],
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into()),
        workspace: fixture.unit.parent().unwrap().join("canonical-preparation"),
        canonical_owner: "proof.Body".into(),
        methods: vec![],
    };
    let (built, _) = crate::jvm_component::prepare_context(
        &request,
        &std::sync::Arc::new(fixture.environment.clone()),
        &[fixture.census.original_units[0].source().to_owned()],
        crate::execution_world::ExecutionWorld::Jvm,
    )
    .unwrap();
    let prepared = built
        .context
        .callable_context
        .prepared_original_types()
        .unwrap()
        .clone();
    let facts = built.context.external_facts.clone();
    let current = replay_resolved_body(&prepared, &facts).unwrap();
    let proof = CurrentBodyProvenance::for_prepared_program(
        &current,
        &fixture.environment,
        &fixture.world,
        &fixture.census,
        &prepared,
        &facts,
    )
    .unwrap();
    let plan = build_flag(&fixture, &current, Some(&proof)).unwrap();
    let certified = plan.certified_current_body().unwrap();
    let (_, flag, _) = flag(&current);
    let Stmt::Return(Some(value)) = &flag.body.as_ref().unwrap().statements[0] else {
        panic!("expected source return");
    };
    assert_eq!(certified.return_target(value), Some(&flag.return_type));
    assert!(
        certified.return_target(&value.clone()).is_none(),
        "a copied expression has no assignment-boundary membership"
    );
    let mut changed = current.clone();
    change_flag(&mut changed);
    assert_eq!(
        build_flag(&fixture, &changed, Some(&proof))
            .unwrap_err()
            .code(),
        "jvm_body_provenance"
    );
    assert_eq!(
        CurrentBodyProvenance::for_prepared_program(
            &changed,
            &fixture.environment,
            &fixture.world,
            &fixture.census,
            &prepared,
            &facts
        )
        .unwrap_err()
        .code(),
        "jvm_body_provenance"
    );
    // Canonical preparation/resolution has actual normalized parameter names,
    // rust names and binding IDs; this is not a raw-body-only success.
    let method = current.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "same" => Some(method),
            _ => None,
        })
        .unwrap();
    assert_eq!(method.params[0].name, "some_value");
    assert_eq!(method.params[0].source_name, "some_value");
    assert_ne!(&fixture.raw, &current);
}
#[test]
fn type_only_publication_cannot_launder_a_changed_algorithm() {
    use crate::original_string_type_binding::{
        PreparedNamespaceMerge, bind_raw_units_with_receipt,
    };
    let fixture = provenance_fixture();
    let source = fixture.census.original_units[0].source();
    let mut program = fixture.raw.clone();
    let receipt = bind_raw_units_with_receipt(&mut [(&mut program, source)]).unwrap();
    change_flag(&mut program);
    // TYPE publication checks frames/merge, not algorithms. The new body
    // certificate must independently reject this otherwise legal TYPE snapshot.
    let published = receipt
        .seal_prepared(&program, &[&program], PreparedNamespaceMerge::Empty)
        .unwrap();
    let facts =
        crate::effective_external_facts_with_stdlib(&crate::facts::FactSet::default(), None);
    assert_eq!(
        CurrentBodyProvenance::for_prepared_program(
            &program,
            &fixture.environment,
            &fixture.world,
            &fixture.census,
            &published,
            &facts
        )
        .unwrap_err()
        .code(),
        "jvm_body_preparation"
    );
}
#[test]
fn nested_try_completion_is_a_statement_frontier_before_native_catches() {
    let parsed = crate::parser::parse_java_source(
        "class A {int get(){if(true){try{return 1;}finally{}}return 2;}}",
    );
    assert!(!parsed.diagnostics.has_errors());
    let owner = &parsed.program.types[0];
    let method = method(owner);
    let context=method.original_type_context.as_ref().unwrap().executable_contexts().iter().find(|context|matches!(context,OriginalExecutableContext::NamedCallable(id)if id.matches_declaration_span(method.span))).unwrap();
    assert_eq!(
        validate_fragment(owner, BodyFragment::Method(method), context, None, None)
            .unwrap_err()
            .code(),
        "jvm_try_completion"
    );
}

fn build_named<'a>(fixture: &'a ProvenanceFixture, name: &str) -> BodyPlan<'a> {
    build_named_with_queries(fixture, name, None)
}
fn build_named_with_queries<'a>(
    fixture: &'a ProvenanceFixture,
    name: &str,
    queries: Option<&'a crate::original_java_authority::PlanningQueries<'a>>,
) -> BodyPlan<'a> {
    let owner = &fixture.raw.types[0];
    let method = owner
        .members
        .iter()
        .find_map(|m| match m {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        })
        .unwrap();
    let context=method.original_type_context.as_ref().unwrap().executable_contexts().iter().find(|context|matches!(context,OriginalExecutableContext::NamedCallable(id)if id.matches_declaration_span(method.span))).unwrap();
    BodyPlan::build(BodyInput {
        unit: &fixture.unit,
        environment: &fixture.environment,
        queries,
        program: &fixture.raw,
        owner,
        fragment: BodyFragment::Method(method),
        context,
        world: &fixture.world,
        census: &fixture.census,
        provenance: None,
    })
    .unwrap()
}
fn selected_in<'a>(body: &'a BodyPlan<'_>, name: &str) -> (&'a CallPlan, &'a [Expr]) {
    body.expressions
        .iter()
        .find_map(|entry| match (&entry.route, entry.expression) {
            (
                Route::Planned(Operation::Call(plan)),
                Expr::Call {
                    name: actual, args, ..
                },
            ) if actual == name => Some((plan, args.as_slice())),
            (Route::Planned(Operation::New(plan)), Expr::New { args, .. }) if name == "<init>" => {
                Some((plan, args.as_slice()))
            }
            _ => None,
        })
        .unwrap()
}
#[test]
fn verified_invocation_recipes_stage_actual_operands_conversions_and_expansion() {
    let fixture = jvm_provenance_fixture();
    fixture.environment.with_planning_queries(|queries| {
        let boxed = build_named_with_queries(&fixture, "boxed", Some(queries));
        assert!(boxed.frontiers().is_empty(), "{:?}", boxed.frontiers());
        let (call, args) = selected_in(&boxed, "format");
        assert_eq!(call.expanded().unwrap().fixed(), 1);
        assert_eq!(
            call.expanded().unwrap().component().unwrap().module(),
            "java.base"
        );
        assert_eq!(call.conversions()[1].kind(), ArgumentConversionKind::Box);
        let bridge = call.conversions()[1].bridge().unwrap();
        assert_eq!(
            bridge.owner().binary_name().as_deref(),
            Some("java.lang.Character")
        );
        assert_eq!(bridge.descriptor(), "(C)Ljava/lang/Character;");
        let stages = call.argument_steps(args).unwrap();
        assert!(
            matches!(&stages[0],InvocationArgumentStep::Operand{expression,tail:None,..}if std::ptr::eq(*expression,&args[0]))
        );
        assert!(matches!(
            &stages[1],
            InvocationArgumentStep::Allocate { length: 1, .. }
        ));
        assert!(
            matches!(&stages[2],InvocationArgumentStep::Operand{expression,tail:Some(0),..}if std::ptr::eq(*expression,&args[1]))
        );
        let metadata = MetadataPlan::for_bodies(&fixture.census, &[&boxed]).unwrap();
        assert!(metadata.method_index(bridge).is_ok());
        assert!(
            metadata
                .class_index(call.expanded().unwrap().component().unwrap())
                .is_ok()
        );
        assert!(BoundBodyPlan::bind(&boxed, &metadata).is_ok());
        let fixed = build_named_with_queries(&fixture, "fixed", Some(queries));
        let (call, args) = selected_in(&fixed, "format");
        assert!(call.expanded().is_none());
        assert_eq!(call.argument_steps(args).unwrap().len(), 2);
        let empty = build_named_with_queries(&fixture, "noTail", Some(queries));
        let (call, args) = selected_in(&empty, "format");
        assert!(matches!(
            call.argument_steps(args).unwrap().last(),
            Some(InvocationArgumentStep::Allocate { length: 0, .. })
        ));
        let two = build_named_with_queries(&fixture, "two", Some(queries));
        let (call, args) = selected_in(&two, "format");
        assert!(
            matches!(&call.argument_steps(args).unwrap()[3],InvocationArgumentStep::Operand{expression,tail:Some(1),..}if std::ptr::eq(*expression,&args[2]))
        );
        assert_eq!(
            call.conversions()[1].kind(),
            ArgumentConversionKind::ReferenceWiden
        );
        let unbox = build_named_with_queries(&fixture, "unbox", Some(queries));
        let (call, args) = selected_in(&unbox, "take");
        assert_eq!(call.conversions()[0].kind(), ArgumentConversionKind::Unbox);
        assert_eq!(call.conversions()[0].bridge().unwrap().descriptor(), "()C");
        assert!(
            matches!(&call.argument_steps(args).unwrap()[0],InvocationArgumentStep::Operand{expression,..}if std::ptr::eq(*expression,&args[0]))
        );
        let birth = build_named_with_queries(&fixture, "birth", Some(queries));
        let (call, args) = selected_in(&birth, "<init>");
        assert_eq!(call.member().mode(), InvocationMode::Constructor);
        assert_eq!(call.conversions()[1].kind(), ArgumentConversionKind::Box);
        assert!(matches!(
            &call.argument_steps(args).unwrap()[1],
            InvocationArgumentStep::Allocate { length: 1, .. }
        ));
        Ok(())
    }).unwrap();
}
#[test]
fn invocation_adaptation_preserves_finite_lanes_and_component_identity_frontiers() {
    let fixture = jvm_provenance_fixture();
    fixture
        .environment
        .with_planning_queries(|queries| {
            for (name, kind) in [
                ("widen", ArgumentConversionKind::PrimitiveWiden),
                ("unboxWiden", ArgumentConversionKind::UnboxWiden),
            ] {
                let body = build_named_with_queries(&fixture, name, Some(queries));
                assert!(
                    body.frontiers().is_empty(),
                    "{name}: {:?}",
                    body.frontiers()
                );
                assert_eq!(
                    selected_in(&body, "takeInt").0.conversions()[0].kind(),
                    kind
                );
            }
            let chars = build_named_with_queries(&fixture, "charTail", Some(queries));
            assert!(chars.frontiers().is_empty(), "{:?}", chars.frontiers());
            assert_eq!(
                selected_in(&chars, "chars").0.expanded().unwrap().element(),
                &ValueType::Primitive(PrimitiveType::Char)
            );
            let source = build_named_with_queries(&fixture, "sourceComponent", Some(queries));
            assert!(
                selected_in(&source, "sources")
                    .0
                    .expanded()
                    .unwrap()
                    .component()
                    .unwrap()
                    .source_owner()
                    .is_some()
            );
            assert!(
                build_named_with_queries(&fixture, "unknownComponent", Some(queries))
                    .frontiers()
                    .iter()
                    .any(|f| f.code() == "jvm_vararg_component")
            );
            assert!(
                build_named_with_queries(&fixture, "intTail", Some(queries))
                    .frontiers()
                    .iter()
                    .any(|f| f.code() == "jvm_vararg_array_lane")
            );
            assert!(
                build_named_with_queries(&fixture, "genericResult", Some(queries))
                    .frontiers()
                    .iter()
                    .any(|f| f.code() == "jvm_operation_proof"
                        && f.detail().contains(
                            "cast helper catalog belongs to another owned original execution"
                        ))
            );
            Ok(())
        })
        .unwrap();
    // Missing epochs remain a distinct rejection, even for same-erasure calls.
    let legacy = provenance_fixture();
    for name in ["boxed", "genericResult"] {
        assert!(
            build_named(&legacy, name)
                .frontiers()
                .iter()
                .any(|f| f.code() == "jvm_invocation_result_cast"),
            "{name}"
        );
    }
}

#[test]
fn closed_literal_string_add_reuses_actual_source_operation_and_utf16_interning() {
    let fixture = provenance_fixture();
    for (name, expected) in [
        (
            "closed",
            "The option '%s' contains an illegal character : '%s'."
                .encode_utf16()
                .collect::<Vec<_>>(),
        ),
        ("surrogate", vec![65, 0xd800, 66, 0xdfff, 67]),
    ] {
        let body = build_named(&fixture, name);
        assert!(body.frontiers().is_empty(), "{:?}", body.frontiers());
        let BodyFragment::Method(method) = body.fragment else {
            panic!()
        };
        let Stmt::Return(Some(expression)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!()
        };
        assert!(
            body.expressions
                .iter()
                .any(|entry| std::ptr::eq(entry.expression, expression))
        );
        assert!(
            matches!(body.operation(expression),Route::Planned(Operation::StringLiteral(units))if units==expected)
        );
        let metadata = MetadataPlan::for_bodies(&fixture.census, &[&body]).unwrap();
        assert!(
            metadata
                .method_index(&codec_member(Codec::StringIntern))
                .is_ok()
        );
        assert!(BoundBodyPlan::bind(&body, &metadata).is_ok());
    }
}
#[test]
fn literal_string_add_does_not_intern_runtime_or_dead_branch_expressions() {
    for expression in [
        "value + \"b\"",
        "\"a\" + effect()",
        "\"a\" + (true ? \"b\" : effect())",
        "\"a\" + (false ? effect() : \"b\")",
        "\"a\" + 1.0",
        "\"a\" + Other.CONSTANT",
    ] {
        let source = format!("class A {{String run(){{return {expression};}}}}");
        let parsed = crate::parser::parse_java_source(&source);
        assert!(!parsed.diagnostics.has_errors(), "{source}");
        let method = method(&parsed.program.types[0]);
        let Stmt::Return(Some(value)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!()
        };
        assert!(closed_literal_string_add(value).is_none(), "{expression}");
    }
}

#[test]
fn public_interface_receipt_cannot_be_reused_for_another_target_or_dispatch_mode() {
    let owner = ClassKey::platform("java.util.List", "java.base");
    let receipt = PublicInterfaceReceipt {
        source_declaration: None,
        owner: owner.clone(),
        name: "size".into(),
        descriptor: "()I".into(),
    };
    let key = MemberKey {
        owner,
        name: "size".into(),
        descriptor: "()I".into(),
        mode: InvocationMode::Interface,
        source_declaration: None,
        public_interface: Some(receipt),
        source_reference: None,
    };
    assert!(key.validate_interface_receipt().is_ok());
    let mut changed = key.clone();
    changed.public_interface = None;
    assert!(changed.validate_interface_receipt().is_err());
    let mut changed = key.clone();
    changed.owner.module = "foreign.module".into();
    assert!(changed.validate_interface_receipt().is_err());
    let mut changed = key.clone();
    changed.owner = ClassKey::platform("java.util.Collection", "java.base");
    assert!(changed.validate_interface_receipt().is_err());
    let mut changed = key.clone();
    changed.name = "clear".into();
    assert!(changed.validate_interface_receipt().is_err());
    let mut changed = key.clone();
    changed.descriptor = "()Z".into();
    assert!(changed.validate_interface_receipt().is_err());
    let mut changed = key.clone();
    changed.mode = InvocationMode::Virtual;
    assert!(changed.validate_interface_receipt().is_err());
}

#[test]
fn owned_public_interface_calls_plan_and_lower_without_admitting_generic_result_casts_or_source_interfaces()
 {
    use crate::jvm_component::{JvmAuditRequest, audit};
    use crate::source_input::{LoadedSourcePlan, SourceEncoding};
    use std::{path::PathBuf, sync::Arc};
    let work = std::env::temp_dir().join(format!(
        "jvm-public-interface-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = work.join("InterfaceProbe.java");
    std::fs::write(
        &source,
        r#"import java.util.List;
public class InterfaceProbe {
 public int size(List<String> values){return values.size();}
 public boolean add(List<String> values,String value){return values.add(value);}
 public void clear(List<String> values){values.clear();}
 public String get(List<String> values){return values.get(0);}
 public String explicitCast(Object value){return (String)value;}
 public int unbox(List<Integer> values){return values.get(0);}
 public interface SourceFace{int read();}
 private interface HiddenFace{int read();}
 public int source(SourceFace value){return value.read();}
 public int topSource(PublicSourceFace value){return value.read();}
 public int hidden(HiddenFace value){return value.read();}
 public Object nested(java.util.Map.Entry<Object,Object> entry){return entry.getKey();}
}"#,
    )
    .unwrap();
    let face=work.join("PublicSourceFace.java");
    std::fs::write(&face,"public interface PublicSourceFace { int read(); }").unwrap();
    let paths = vec![source.canonicalize().unwrap(),face.canonicalize().unwrap()];
    let report = audit(&JvmAuditRequest {
        source_inputs: Arc::new(
            LoadedSourcePlan::load_uniform(&paths, SourceEncoding::Utf8).unwrap(),
        ),
        source_files: paths,
        jdk_home: std::env::var_os("JAVA2RUST_JVM_JDK")
            .or_else(|| std::env::var_os("JAVA_HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
        workspace: work.join("audit"),
    });
    std::fs::write(
        work.join("report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    assert!(report.global_diagnostics.is_empty(), "{report:#?}");
    assert!(report.final_inputs_unchanged);
    let row = |name: &str| {
        let needle = format!("raw_name: {name:?}");
        let found = report
            .rows
            .iter()
            .filter(|row| {
                row.original_declaration_identity
                    .as_ref()
                    .is_some_and(|id| id.contains("method_declaration") && id.contains(&needle))
            })
            .collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "{name}: {report:#?}");
        found[0]
    };
    for name in ["size", "add", "clear", "get", "explicitCast", "topSource"] {
        assert!(
            row(name).stages.values().all(|stage| stage.status == "ok"),
            "{name}: {:#?}; {}",
            row(name),
            work.display()
        );
    }
    for (name, code) in [
        ("unbox", "jvm_operation_proof"),
        ("source", "jvm_public_interface"),
        ("hidden", "jvm_public_interface"),
        ("nested", "jvm_public_interface"),
    ] {
        let planning = &row(name).stages["planning"];
        assert_eq!(planning.status, "frontier", "{name}: {report:#?}");
        assert!(
            planning
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == code),
            "{name}: {report:#?}"
        );
    }
    assert!(!report.whole_cli_accepted);
    assert_eq!(report.rust_compilation, "not_attempted");
    std::fs::remove_dir_all(work).unwrap();
}

#[test]
fn caller_sensitive_jdk_invocations_do_not_inherit_jni_execution_authority() {
    use crate::jvm_component::{audit,JvmAuditRequest};
    use crate::source_input::{LoadedSourcePlan,SourceEncoding};
    use std::{path::PathBuf,sync::Arc};
    let work=std::env::temp_dir().join(format!("jvm-caller-sensitive-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let source=work.join("CallerProbe.java");
    std::fs::write(&source,r#"public class CallerProbe {
        public Class<?> load(String name) throws Exception { return Class.forName(name); }
        public Object construct(java.lang.reflect.Constructor<?> ctor) throws Exception { return ctor.newInstance(); }
        public Object reflect(java.lang.reflect.Method method,Object target) throws Exception { return method.invoke(target); }
        public Object source(String name) { return LocalClass.forName(name); }
    }
    class LocalClass { static Object forName(String name) { return name; } }
    "#).unwrap();
    let paths=vec![source.canonicalize().unwrap()];let report=audit(&JvmAuditRequest {
        source_inputs:Arc::new(LoadedSourcePlan::load_uniform(&paths,SourceEncoding::Utf8).unwrap()),source_files:paths,
        jdk_home:std::env::var_os("JAVA2RUST_JVM_JDK").or_else(||std::env::var_os("JAVA_HOME")).map(PathBuf::from).unwrap_or_else(||"/usr/lib/jvm/java-19-openjdk-amd64".into()),workspace:work.join("audit")});
    assert!(report.global_diagnostics.is_empty(),"{report:#?}");assert!(report.final_inputs_unchanged);
    for name in ["load","construct","reflect","source"] {
        let needle=format!("raw_name: {name:?}");let rows=report.rows.iter().filter(|row|row.original_declaration_identity.as_ref().is_some_and(|id|id.contains("method_declaration")&&id.contains(&needle))).collect::<Vec<_>>();
        assert_eq!(rows.len(),1,"{name}: {report:#?}");let stage=&rows[0].stages["planning"];
        if name=="source" {assert_eq!(stage.status,"ok","{report:#?}")}
        else {assert_eq!(stage.status,"frontier","{report:#?}");assert!(stage.diagnostics.iter().any(|d|d.code=="jvm_caller_sensitive"),"{report:#?}")}
    }
}
