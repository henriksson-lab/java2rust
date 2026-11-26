//! Syntax inventory tests do not fabricate the planner's body certificate.
use super::*;
use crate::java_ir::{Member, MethodDecl};
fn method<'a>(owner: &'a crate::java_ir::TypeDecl, name: &str) -> &'a MethodDecl {
    owner
        .members
        .iter()
        .find_map(|member| {
            if let Member::Method(method) = member {
                (method.name == name).then_some(method)
            } else {
                None
            }
        })
        .unwrap()
}
#[test]
fn field_boundary_keeps_actual_original_rhs_and_ast_target() {
    let parsed = crate::parser::parse_java_source(
        "class C {java.util.List<String> values=new java.util.ArrayList<>();}",
    );
    assert!(!parsed.diagnostics.has_errors());
    let Member::Field(field) = &parsed.program.types[0].members[0] else {
        panic!()
    };
    let value = field.initializer.as_ref().unwrap();
    let sites = inventory(BodyFragment::FieldRhs { field, value });
    assert_eq!(sites.len(), 1);
    assert!(sites[0].matches(value, &field.ty));
    assert!(!sites[0].matches(&value.clone(), &field.ty));
    assert!(!sites[0].matches(
        value,
        &JavaType::Named {
            name: "Other".into(),
            args: vec![]
        }
    ));
    assert!(
        matches!(&sites[0].target,JavaType::Named{name,args}if name=="java.util.List"&&args==&vec![JavaType::String])
    );
}
#[test]
fn method_return_boundaries_follow_control_but_not_deferred_bodies() {
    let parsed = crate::parser::parse_java_source(
        "class C {Object f(boolean yes){Runnable ignored=()->{return;};if(yes){return null;}while(yes){return new Object();}return this;}void g(){return;}int h(){return 1;}}",
    );
    assert!(!parsed.diagnostics.has_errors());
    let owner = &parsed.program.types[0];
    let f = method(owner, "f");
    let sites = inventory(BodyFragment::Method(f));
    let returns = sites
        .iter()
        .filter(|site| site.destination == Destination::Return)
        .collect::<Vec<_>>();
    assert_eq!(returns.len(), 3);
    for site in returns {
        assert_eq!(site.target, f.return_type);
        assert!(site.matches(site.expression, &f.return_type));
        assert!(!site.matches(&site.expression.clone(), &f.return_type));
    }
    assert!(inventory(BodyFragment::Method(method(owner, "g"))).is_empty());
    assert!(inventory(BodyFragment::Method(method(owner, "h"))).is_empty());
}
#[test]
fn nullable_storage_match_does_not_accept_other_logical_types() {
    let target = JavaType::Named {
        name: "java.util.List".into(),
        args: vec![JavaType::String],
    };
    assert!(same_target(
        &target,
        &JavaType::Nullable(Box::new(target.clone()))
    ));
    assert!(!same_target(
        &target,
        &JavaType::Named {
            name: "java.util.List".into(),
            args: vec![JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![]
            }]
        }
    ));
    assert!(!java_reference(&JavaType::Unknown(
        "not-an-attributed-reference".into()
    )));
    assert!(!java_reference(&JavaType::Primitive(
        crate::java_ir::PrimitiveType::Int
    )));
}
#[test]
fn header_domain_validation_rejects_native_payloads_and_borrowed_views() {
    let mut reference = RustSlotShape::conservative(JavaType::String);
    reference.dispatch = DispatchShape::JvmReference;
    reference.ownership = OwnershipShape::Owned;
    reference.borrow_target = BorrowTarget::Carrier;
    reference.view = ViewShape::Native;
    assert!(canonical_header(&reference));
    let mut native = reference.clone();
    native.dispatch = DispatchShape::Concrete;
    assert!(!canonical_header(&native));
    let mut borrowed = reference.clone();
    borrowed.ownership = OwnershipShape::SharedBorrow;
    assert!(!canonical_header(&borrowed));
    reference.view = ViewShape::Slice;
    assert!(!canonical_header(&reference));
}

#[test]
fn lexical_ambiguity_and_missing_identity_shadow_fields_without_authorizing_stores() {
    let mut scope = Scope::default();
    scope.enter();
    let outer =
        crate::binding_id::BindingId::new(crate::binding_id::BindingKind::Param, "value", 0);
    scope.declare("value", "value", &JavaType::String, Some(&outer));
    scope.enter();
    scope.declare("value", "value", &JavaType::String, None);
    assert!(
        matches!(scope.lookup("value"), Some(None)),
        "missing local ID cannot fall through to a field"
    );
    scope.0.pop();
    assert_eq!(scope.lookup("value").unwrap().as_ref().unwrap().0, outer);
    scope.declare("value", "value", &JavaType::String, Some(&outer));
    assert!(
        matches!(scope.lookup("value"), Some(None)),
        "duplicate same-scope declarations are ambiguous"
    );
}

#[test]
fn genuine_prepared_bodies_certify_exact_local_parameter_field_and_final_rhs_boundaries() {
    use crate::{
        jvm_component,
        jvm_operation_plan::{BodyInput, BodyPlan},
        jvm_source_scaffold::{self as scaffold, SourceUnit},
        original_java_authority::VerifiedOriginalEnvironment,
        source_input::{LoadedSourcePlan, SourceEncoding},
    };
    use std::{path::PathBuf, sync::Arc};
    let work = std::env::temp_dir().join(format!(
        "jvm-assignment-inventory-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let path = work.join("BoundaryProbe.java");
    std::fs::write(
        &path,
        r#"class BoundaryProbe {
 Object initial = null;
 Object field;
 final Object frozen;
 final Object blockFinal;
 { this.blockFinal = null; }
 { this.field = null; }
 static { Object local = null; local = null; }
 BoundaryProbe(Object p) { this.field = p; this.frozen = p; }
 Object store(Object p, Object q) {
   Object local = p;
   { Object field = q; field = p; }
   local = q;
   p = q;
   this.field = local;
   return local;
 }
 void array(Object[] values, Object p) { values[0] = p; }
}"#,
    )
    .unwrap();
    let path = path.canonicalize().unwrap();
    let inputs = LoadedSourcePlan::load_uniform(&[path.clone()], SourceEncoding::Utf8).unwrap();
    let jdk = std::env::var_os("JAVA2RUST_JVM_JDK")
        .or_else(|| std::env::var_os("JAVA_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm_inputs(
            &jdk,
            &inputs,
            &[path.clone()],
            &work.join("owned"),
        )
        .unwrap(),
    );
    let units = vec![SourceUnit::read(&path, SourceEncoding::Utf8).unwrap()];
    let headers = scaffold::plan(Arc::clone(&original), &units).unwrap();
    let expected = Arc::new(
        scaffold::compile_headers(
            &headers,
            &scaffold::JavacRequest {
                jdk_home: jdk.clone(),
                workspace: work.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap(),
    );
    let request = jvm_component::Request {
        source_files: vec![path],
        jdk_home: jdk,
        workspace: work.clone(),
        canonical_owner: String::new(),
        methods: vec![],
    };
    jvm_component::with_prepared_callbacks(&request, &original, &expected, |frame| {
        let session = crate::jvm_callback_selection::SelectorSession::new(
            &frame.context.support_program,
            &expected,
        )
        .map_err(|e| e.detail().to_owned())?;
        let selected = session.select_each();
        let mut saw_store = false;
        let mut saw_final = false;
        let mut saw_field_rhs = false;
        let mut saw_initializer_final = false;
        let mut saw_constructor = false;
        let mut saw_initializer = false;
        let mut saw_static = false;
        let mut saw_array = false;
        for selection in &selected {
            let selected = selection
                .result
                .as_ref()
                .map_err(|e| e.detail().to_owned())?;
            let plan = BodyPlan::build(BodyInput {
                unit: selected.unit,
                environment: &original,
                queries: Some(frame.queries),
                program: &frame.context.support_program,
                owner: selected.owner,
                fragment: selected.fragment,
                context: &selected.context,
                world: frame.world,
                census: frame.census,
                provenance: Some(frame.provenance),
            })
            .map_err(|e| e.detail().to_owned())?;
            assert!(plan.frontiers().is_empty(), "{:?}", plan.frontiers());
            let boundaries =
                AssignmentBoundaries::for_body(plan.certified_current_body().unwrap()).unwrap();
            match selected.fragment {
                BodyFragment::Method(method) if method.name == "store" => {
                    saw_store = true;
                    assert_eq!(boundaries.sites.len(), 7);
                    let mut stale = frame.context.support_program.clone();
                    let stale_owner = stale
                        .types
                        .iter_mut()
                        .find(|owner| owner.name == selected.owner.name)
                        .unwrap();
                    let stale_method = stale_owner
                        .members
                        .iter_mut()
                        .find_map(|member| match member {
                            Member::Method(method) if method.name == "store" => Some(method),
                            _ => None,
                        })
                        .unwrap();
                    let Stmt::VarDecl { initializer, .. } =
                        &mut stale_method.body.as_mut().unwrap().statements[0]
                    else {
                        panic!()
                    };
                    *initializer = Some(Expr::Literal(Literal::Null));
                    let stale_owner = stale
                        .types
                        .iter()
                        .find(|owner| owner.name == selected.owner.name)
                        .unwrap();
                    let stale_method = self::method(stale_owner, "store");
                    assert!(
                        BodyPlan::build(BodyInput {
                            unit: selected.unit,
                            environment: &original,
                            queries: Some(frame.queries),
                            program: &stale,
                            owner: stale_owner,
                            fragment: BodyFragment::Method(stale_method),
                            context: &selected.context,
                            world: frame.world,
                            census: frame.census,
                            provenance: Some(frame.provenance)
                        })
                        .is_err(),
                        "mutated current body must not mint any assignment certificate"
                    );
                    let binding_sites = boundaries
                        .sites
                        .iter()
                        .filter_map(|s| match &s.destination {
                            Destination::Binding(id) => Some(id),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(binding_sites.len(), 5);
                    assert!(
                        binding_sites
                            .iter()
                            .any(|id| id.kind() == crate::binding_id::BindingKind::Param)
                    );
                    let shadow = binding_sites
                        .iter()
                        .filter(|id| id.name() == "field")
                        .collect::<Vec<_>>();
                    assert_eq!(shadow.len(), 2);
                    assert_eq!(shadow[0], shadow[1]);
                    assert_eq!(
                        boundaries
                            .sites
                            .iter()
                            .filter(|s| matches!(s.destination, Destination::Field(_)))
                            .count(),
                        1
                    );
                }
                BodyFragment::Method(method) if method.name == "array" => {
                    saw_array = true;
                    assert!(boundaries.sites.is_empty());
                }
                BodyFragment::FieldRhs { .. } => {
                    saw_field_rhs = true;
                    assert_eq!(boundaries.sites.len(), 1);
                }
                BodyFragment::InitializerFinalRhs { .. } => {
                    saw_initializer_final = true;
                    assert_eq!(boundaries.sites.len(), 1);
                }
                BodyFragment::ConstructorFinalRhs { .. } => {
                    saw_final = true;
                    assert_eq!(boundaries.sites.len(), 1);
                }
                BodyFragment::ConstructorStatements { .. } => {
                    saw_constructor = true;
                    assert!(!boundaries.sites.is_empty());
                }
                BodyFragment::InitializerStatements { .. } => {
                    saw_initializer = true;
                    assert!(!boundaries.sites.is_empty());
                }
                BodyFragment::StaticBlock { .. } => {
                    saw_static = true;
                    assert_eq!(boundaries.sites.len(), 2);
                }
                _ => {}
            }
            for site in &boundaries.sites {
                let witness = boundaries
                    .assignment(site.expression, &site.target)
                    .expect("exact certified destination");
                assert!(
                    boundaries
                        .assignment(&site.expression.clone(), &site.target)
                        .is_none()
                );
                assert!(
                    boundaries
                        .assignment(
                            site.expression,
                            &JavaType::Primitive(crate::java_ir::PrimitiveType::Int)
                        )
                        .is_none()
                );
                let actual =
                    frame
                        .context
                        .representations
                        .project_world_slot(&RustSlotShape::conservative(
                            if matches!(site.expression, Expr::Literal(Literal::Null)) {
                                JavaType::Unknown("null".into())
                            } else {
                                site.target.clone()
                            },
                        ));
                let target = frame
                    .context
                    .representations
                    .project_world_slot(&RustSlotShape::conservative(site.target.clone()));
                let value = crate::rust_ir::RustExpr::shaped_as(
                    crate::rust_ir::RustExprShape::ResultPropagated,
                    Some(actual.clone()),
                    crate::rust_ir::RustExpr::Var("completed_header".into()),
                );
                assert!(
                    witness
                        .transport(site.expression, &actual, &target, value)
                        .is_ok()
                );
                let unfinished = crate::rust_ir::RustExpr::Var("unfinished_header".into());
                assert_eq!(
                    witness
                        .transport(site.expression, &actual, &target, unfinished)
                        .unwrap_err()
                        .code(),
                    "jvm_assignment_completion"
                );
                let mut native = actual.clone();
                native.dispatch = DispatchShape::Concrete;
                assert!(!witness.permits(site.expression, &native, &target));
            }
        }
        assert!(
            saw_store
                && saw_final
                && saw_initializer_final
                && saw_field_rhs
                && saw_constructor
                && saw_initializer
                && saw_static
                && saw_array
        );
        Ok(())
    })
    .unwrap();
    inputs.validate_unchanged().unwrap();
}
