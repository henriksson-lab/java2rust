//! Original declaration, current emitting frame, provider and physical carrier joins.
use super::super::native_path_original_contracts::{
    prepared_batch_method, prepared_original_batch,
};
use super::*;
const SOURCE: &str = r#"import java.nio.charset.*;
import static java.nio.charset.CoderResult.UNDERFLOW;
class Foreign { static CoderResult malformedForLength(int n){return null;} static final CoderResult OVERFLOW=null; }
class CoderValues {
    CoderResult stored; CodingErrorAction action;
    { action=CodingErrorAction.REPORT; }
    static CoderResult under(){return CoderResult.UNDERFLOW;}
    static CoderResult imported(){return UNDERFLOW;}
    static CoderResult over(){return java.nio.charset.CoderResult.OVERFLOW;}
    static CoderResult malformed(int n){return CoderResult.malformedForLength(n);}
    static CoderResult unmappable(int n){return CoderResult.unmappableForLength(n);}
    static boolean predicate(CoderResult value){return value.isError();}
    static int length(CoderResult value){return value.length();}
    static String text(CoderResult value){return value.toString();}
    static CodingErrorAction report(){return CodingErrorAction.REPORT;}
    static CodingErrorAction replace(){return CodingErrorAction.REPLACE;}
    static CodingErrorAction ignore(){return CodingErrorAction.IGNORE;}
    static String actionText(CodingErrorAction value){return value.toString();}
    static CoderResult other(){return Foreign.OVERFLOW;}
    static CoderResult foreignMethod(){return Foreign.malformedForLength(1);}
    static CoderResult second(){return CoderResult.OVERFLOW;}
    static int checkedIndex() throws Exception {return 1;}
    static CoderResult checkedFactory() throws Exception {return CoderResult.malformedForLength(checkedIndex());}
    static CoderResult nullable(boolean fail) throws Exception {if(fail)throw new Exception("producer");return null;}
    static boolean checkedReceiver(boolean fail) throws Exception {return nullable(fail).isError();}
}"#;
fn returned(method: &MethodDecl) -> &Expr {
    let Stmt::Return(Some(e)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual return")
    };
    e
}
#[test]
fn original_coder_constants_and_factories_require_current_field_method_and_provider() {
    let batch = prepared_original_batch(vec![("CoderValues.java", SOURCE)]);
    for (name, expected) in [
        ("under", "JavaCoderResult::UNDERFLOW"),
        ("imported", "JavaCoderResult::UNDERFLOW"),
        ("over", "JavaCoderResult::OVERFLOW"),
        ("malformed", "JavaCoderResult::malformed_for_length"),
        ("unmappable", "JavaCoderResult::unmappable_for_length"),
        ("predicate", ".is_error("),
        ("length", ".length("),
        ("text", ".to_java_string("),
        ("report", "JavaCodingErrorAction::REPORT"),
        ("replace", "JavaCodingErrorAction::REPLACE"),
        ("ignore", "JavaCodingErrorAction::IGNORE"),
        ("action_text", ".to_java_string("),
    ] {
        let (ctx, env, method) = prepared_batch_method(batch, "CoderValues", name);
        let expr = returned(method);
        assert!(
            shape(expr, &env, ctx).is_some(),
            "current native operation {name}: {expr:?}"
        );
        let (value, _) =
            lower(expr, &env, ctx, &ExprRefinements::default()).expect("actual native value");
        let rust = emit::emit_expr(&value);
        assert!(
            rust.contains(expected) && !rust.contains("compile_error!"),
            "{name}: {rust}"
        );
        if matches!(name, "malformed" | "unmappable" | "length") {
            assert!(
                rust.contains('?') || rust.contains("unwrap_or_else"),
                "checked operation completes: {rust}"
            );
        }
    }
    let (ctx, env, m) = prepared_batch_method(batch, "CoderValues", "checked_factory");
    let (value, _) = lower(returned(m), &env, ctx, &ExprRefinements::default()).unwrap();
    let rust = emit::emit_expr(&value);
    assert_eq!(
        rust.matches("::checked_index(").count(),
        1,
        "checked int producer once: {rust}"
    );
    assert!(
        rust.contains("?") && !rust.contains("unwrap_or_else(|ex| panic!"),
        "preserve checked factory completion: {rust}"
    );
    let (ctx, env, m) = prepared_batch_method(batch, "CoderValues", "checked_receiver");
    let (value, _) = lower(returned(m), &env, ctx, &ExprRefinements::default()).unwrap();
    let rust = emit::emit_expr(&value);
    assert_eq!(
        rust.matches("::nullable(").count(),
        1,
        "checked nullable receiver once: {rust}"
    );
    let producer = rust.find("::nullable(").unwrap();
    let null = rust
        .find("NullPointerException")
        .expect("nullable receiver check");
    assert!(
        producer < null && rust[producer..null].contains('?'),
        "producer error precedes null projection: {rust}"
    );
    let (base, env, _) = prepared_batch_method(batch, "CoderValues", "under");
    let owner = find_context_type_decl_by_erased_name(base, "CoderValues").unwrap();
    let initializer = owner
        .members
        .iter()
        .find_map(|m| {
            if let Member::InstanceInitializer(i) = m {
                Some(i)
            } else {
                None
            }
        })
        .unwrap();
    let frame = initializer.analysis_frame();
    let proof =
        crate::original_java_authority::current_initializer_scope(base.program, owner, initializer)
            .expect("owned initializer");
    let init_ctx = LowerCtx {
        current_method_decl: Some(frame),
        current_method: Some(&frame.name),
        current_constructor_decl: None,
        current_initializer_type_scope: Some(InitializerLowerTypeScope {
            owner,
            frame,
            proof: Some(proof),
        }),
        ..base
    };
    let Stmt::Assign {
        value: constant, ..
    } = &frame.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual initializer constant")
    };
    assert!(
        shape(constant, &env, init_ctx).is_some(),
        "actual initializer FIELD proof"
    );
    let (ctx, env, method) = prepared_batch_method(batch, "CoderValues", "under");
    let expr = returned(method);
    let (_, _, other) = prepared_batch_method(batch, "CoderValues", "second");
    let wrong = LowerCtx {
        current_method_decl: Some(other),
        current_method: Some(&other.name),
        ..ctx
    };
    assert!(shape(expr, &env, wrong).is_none());
    assert!(
        emit::emit_expr(
            &lower(expr, &env, wrong, &ExprRefinements::default())
                .unwrap()
                .0
        )
        .contains("compile_error!")
    );
    let mut edited = method.clone();
    edited
        .body
        .as_mut()
        .unwrap()
        .statements
        .push(Stmt::Return(None));
    assert!(
        shape(
            expr,
            &env,
            LowerCtx {
                current_method_decl: Some(&edited),
                ..ctx
            }
        )
        .is_none()
    );
    let mut facts = ctx.facts.clone();
    facts
        .external_field_value_facts
        .push(crate::facts::ExternalFieldValueFact {
            field: crate::facts::FieldKey::named("java.nio.charset.CoderResult", "UNDERFLOW"),
            rust_value: "JavaCoderResult::UNDERFLOW".into(),
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(
        shape(
            expr,
            &env,
            LowerCtx {
                facts: &facts,
                ..ctx
            }
        )
        .is_none(),
        "same value is still a changed producer"
    );
    assert!(
        lower(
            expr,
            &env,
            LowerCtx {
                facts: &facts,
                ..ctx
            },
            &ExprRefinements::default()
        )
        .is_none(),
        "explicit field recipe delegates to the selected mapper"
    );
    for name in ["other", "foreign_method"] {
        let (ctx, env, m) = prepared_batch_method(batch, "CoderValues", name);
        assert!(
            lower(returned(m), &env, ctx, &ExprRefinements::default()).is_none(),
            "no foreign loan: {name}"
        );
    }
}
#[test]
fn native_coder_slots_and_object_inventory_keep_reference_carriers() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    for kind in Kind::ALL {
        let ty = kind.java_type();
        let shape = RustSlotShape::for_storage(ty.clone());
        let rust = emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(
            &shape, &facts,
        ));
        assert_eq!(rust, kind.physical());
        let optional = RustSlotShape::for_storage(crate::types::optional_java_type(ty.clone()));
        assert_eq!(
            emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(
                &optional, &facts
            )),
            format!("Option<{}>", kind.physical())
        );
        let nested = JavaType::Named {
            name: "List".into(),
            args: vec![ty.clone()],
        };
        assert!(
            emit::emit_type(&crate::slot_render::rust_type_for_java_type_with_facts(
                &nested, &facts
            ))
            .contains(kind.physical())
        );
        let recipe = crate::external_original_reference_provider::selected(
            &ty,
            &crate::types::TypeEnv::new(),
            &facts,
        )
        .unwrap();
        assert_eq!(recipe.physical_owner(), kind.physical());
        assert_eq!(recipe.owner(), kind.owner());
        let support = crate::external_original_reference_runtime::support_items(&facts, true)
            .into_iter()
            .filter_map(|item| match item {
                RustItem::Raw(text) => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        let identity_impl = format!("impl JavaReferenceIdentity for {}", kind.physical());
        assert!(!support.contains(&identity_impl), "runtime owns intrinsic identity");
        assert!(support.contains(&format!("impl JavaObjectEquals for {}", kind.physical())));
        assert!(support.contains(&format!("impl JavaHashCode for {}", kind.physical())));
        let intrinsic = match kind.physical() {
            "JavaCoderResult" => include_str!("java_coder_result.rs"),
            "JavaCodingErrorAction" => include_str!("java_coding_error_action.rs"),
            other => panic!("unreviewed coder runtime {other}"),
        };
        assert_eq!(intrinsic.matches(&identity_impl).count(), 1);
        assert!(
            crate::external_original_reference_runtime::inventory(&facts)
                .iter()
                .any(|r| r.owner() == kind.owner())
        );
        let mut env = crate::types::TypeEnv::new();
        env.insert_type_param_bound(
            kind.short(),
            JavaType::Named {
                name: "Object".into(),
                args: vec![],
            },
        );
        assert!(
            provider::selected_in_env(
                &JavaType::Named {
                    name: kind.short().into(),
                    args: vec![]
                },
                &env,
                &facts
            )
            .is_none()
        );
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: kind.owner().into(),
                rust_type_name: kind.physical().into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        assert!(provider::selected(kind.owner(), &replaced).is_none());
        assert!(
            emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(
                &shape, &replaced
            ))
            .contains("compile_error!")
        );
    }
}
#[test]
fn coder_original_type_projection_preserves_lexical_source_and_binder_names() {
    let batch = prepared_original_batch(vec![("CoderValues.java", SOURCE)]);
    let (ctx, _, method) = prepared_batch_method(batch, "CoderValues", "predicate");
    assert_eq!(method.params[0].ty, Kind::Result.java_type());
    let owner = find_context_type_decl_by_erased_name(ctx, "CoderValues").unwrap();
    assert!(
        owner.members.iter().any(
            |m| matches!(m,Member::Field(f)if f.name=="action"&&f.ty==Kind::Action.java_type())
        )
    );
    let shadow = prepared_original_batch(vec![(
        "Shadow.java",
        r#"class CoderResult {static final int UNDERFLOW=9; boolean isError(){return false;}} class Shadow<CodingErrorAction>{CoderResult value; CodingErrorAction action; java.nio.charset.CoderResult nativeValue; java.nio.charset.CodingErrorAction nativeAction; static int probe(){return 0;} static boolean own(){return new CoderResult().isError();} static int constant(){return CoderResult.UNDERFLOW;}}"#,
    )]);
    let (ctx, _, _) = prepared_batch_method(shadow, "Shadow", "probe");
    for name in ["own", "constant"] {
        let (ctx, env, m) = prepared_batch_method(shadow, "Shadow", name);
        assert!(
            lower(returned(m), &env, ctx, &ExprRefinements::default()).is_none(),
            "SOURCE same leaf retains its own selected field/method: {name}"
        );
    }
    let owner = find_context_type_decl_by_erased_name(ctx, "Shadow").unwrap();
    assert!(
        owner.members.iter().any(
            |m| matches!(m,Member::Field(f)if f.name=="value"&&f.ty!=Kind::Result.java_type())
        )
    );
    assert!(
        owner.members.iter().any(
            |m| matches!(m,Member::Field(f)if f.name=="action"&&f.ty!=Kind::Action.java_type())
        )
    );
    for kind in Kind::ALL {
        assert!(
            owner
                .members
                .iter()
                .any(|m| matches!(m,Member::Field(f)if f.ty==kind.java_type())),
            "explicit native TYPE survives short SOURCE/binder shadow"
        );
    }
}
