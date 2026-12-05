use super::*;

fn named<'a>(ctx: LowerCtx<'a>, name: &str) -> &'a TypeDecl {
    find_context_type_decl_by_erased_name(ctx, name).expect("current SOURCE declaration")
}

#[test]
fn inherited_throwable_text_uses_original_owner_and_logical_native_base() {
    let ctx = source_throwable::contracts::prepared(
        r#"class Fault extends Exception {
            Fault() { super("message"); }
            String getMessage(int ignored) { return "overload"; }
            String get_message() { return "ordinary Java method"; }
        }
        class Plain {}
        class P { static Fault run() { return new Fault(); } }"#,
    );
    let fault = named(ctx, "Fault");
    let body = protocol_body(fault, ctx).expect("selected inherited Throwable text");
    assert!(body.contains("Into::<JavaException>::into"), "{body}");
    assert!(
        body.contains("clone(self)")
            && body.contains(".to_string_result()")
            && body.contains(".into_java_erased_display_result()"),
        "{body}"
    );
    assert!(
        !body.contains("compile_error!")
            && !body.contains("format!")
            && !body.contains("java_hash_code"),
        "{body}"
    );
    assert!(!requires_owning_text(fault, ctx));
    let borrowed = emit::emit_expr(&inherent_expr(fault, ctx).unwrap());
    assert!(borrowed.contains(".__java_super.to_string()"), "{borrowed}");
    assert!(!borrowed.contains("to_string_lossy") && !body.contains("to_string_lossy"));
    assert!(protocol_body(named(ctx, "Plain"), ctx).is_none());
    assert!(inherent_expr(named(ctx, "Plain"), ctx).is_none());
}

#[test]
fn inherited_throwable_text_uses_checked_owning_source_virtual_getters() {
    let ctx = source_throwable::contracts::prepared(
        r#"class Parent extends Exception {
            public String getMessage() { return "virtual message"; }
        }
        class Child extends Parent {}
        class Localized extends Exception {
            public String getLocalizedMessage() { return null; }
        }
        class Base extends Exception {}
        class Derived extends Base {
            public String getMessage() { return "descendant callback"; }
        }
        class P { static Exception run() {
            if (System.nanoTime() == 0) { return new Localized(); }
            return new Child();
        } }"#,
    );
    for owner in ["Parent", "Child", "Localized", "Base", "Derived"] {
        let declaration = named(ctx, owner);
        assert!(requires_owning_text(declaration, ctx), "{owner}");
        let body = protocol_body(declaration, ctx).unwrap();
        assert!(
            body.contains("Into::<JavaException>::into")
                && body.contains("clone(self)")
                && body.contains(".to_string_result()")
                && body.contains(".into_java_erased_display_result()"),
            "{owner}: {body}"
        );
        assert!(
            !body.contains("compile_error!") && !body.contains("__java_super"),
            "{body}"
        );
        let borrowed = emit::emit_expr(&inherent_expr(declaration, ctx).unwrap());
        assert!(
            borrowed.contains("compile_error!") && borrowed.contains("canonical owning protocol"),
            "{owner}: {borrowed}"
        );
        assert!(
            !borrowed.contains(".__java_super.to_string()"),
            "{borrowed}"
        );
    }
    let mut changed = ctx.support_local_type_program.clone();
    let parent = changed
        .types
        .iter_mut()
        .find(|ty| ty.name == "Parent")
        .unwrap();
    parent
        .members
        .retain(|member| !matches!(member, Member::Method(method) if method.name == "getMessage"));
    let changed_ctx = LowerCtx {
        support_local_type_program: &changed,
        ..ctx
    };
    let output = protocol_body(named(changed_ctx, "Child"), changed_ctx).unwrap();
    assert!(
        output.contains("compile_error!") && output.contains("current"),
        "an original callback cannot disappear with a changed current method census: {output}"
    );
}

#[test]
fn inherited_throwable_text_requires_current_authority_and_audited_native_text() {
    let ctx = source_throwable::contracts::prepared(
        r#"class Fault extends Exception {}
        class InputFault extends java.io.IOException {}
        class P { static Fault run() { return new Fault(); } }"#,
    );
    let missing = LowerCtx {
        prepared_original_types: None,
        ..ctx
    };
    let output = protocol_body(named(ctx, "Fault"), missing).unwrap();
    assert!(
        output.contains("compile_error!") && output.contains("ancestry"),
        "{output}"
    );
    let output = protocol_body(named(ctx, "InputFault"), ctx).unwrap();
    assert!(
        output.contains("compile_error!") && output.contains("native superclass"),
        "{output}"
    );

    let shadow = source_throwable::contracts::prepared(
        "class Exception {} class Fault extends Exception {} class P { static Fault run() { return new Fault(); } }",
    );
    assert!(protocol_body(named(shadow, "Fault"), shadow).is_none());
    assert!(inherent_expr(named(shadow, "Fault"), shadow).is_none());
}

#[test]
fn owning_text_rejects_replaced_native_backend_and_header() {
    let ctx = source_throwable::contracts::prepared(
        "class Fault extends Exception { public String getMessage(){return \"virtual\";} } class P { static Fault run(){return new Fault();} }",
    );
    let mut facts = ctx.facts.clone();
    facts
        .external_rust_result_facts
        .push(crate::facts::ExternalRustResultFact {
            receiver_type: Some("java.lang.Throwable".into()),
            method_name: "getMessage".into(),
            arg_count: Some(0),
            returns_result: true,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let mapped = LowerCtx {
        facts: &facts,
        ..ctx
    };
    let output = protocol_body(named(ctx, "Fault"), mapped).unwrap();
    assert!(
        output.contains("compile_error!") && output.contains("backend is replaced"),
        "{output}"
    );
    let mut changed = ctx.support_local_type_program.clone();
    changed
        .types
        .iter_mut()
        .find(|ty| ty.name == "Fault")
        .unwrap()
        .extends = Some("java.lang.Error".into());
    let changed_ctx = LowerCtx {
        program: &changed,
        support_local_type_program: &changed,
        ..ctx
    };
    let output = protocol_body(named(changed_ctx, "Fault"), changed_ctx).unwrap();
    assert!(
        output.contains("compile_error!") && output.contains("ancestry"),
        "{output}"
    );
}

#[test]
fn owning_text_reconciles_exact_primary_and_namespace_declaration_copies() {
    let ctx = source_throwable::contracts::prepared(
        r#"class Parent extends Exception { public String getMessage(){return "original";} }
           class Child extends Parent {}
           class P { static Child run(){return new Child();} }"#,
    );
    let equal_namespace = ctx.support_local_type_program.clone();
    let equal = LowerCtx {
        support_local_type_program: &equal_namespace,
        ..ctx
    };
    assert!(requires_owning_text(named(equal, "Child"), equal));
    // Real per-file primary views may omit cross-file ancestors. The exact
    // published owning namespace supplies those declarations without conflict.
    let mut primary = ctx.program.clone();
    primary.types.retain(|ty| ty.name == "Child");
    let unit = LowerCtx {
        program: &primary,
        ..ctx
    };
    assert!(requires_owning_text(named(unit, "Child"), unit));
    assert!(
        !protocol_body(named(unit, "Child"), unit)
            .unwrap()
            .contains("compile_error!")
    );

    let mut changed = equal_namespace;
    let parent = changed
        .types
        .iter_mut()
        .find(|ty| ty.name == "Parent")
        .unwrap();
    let getter = parent
        .members
        .iter_mut()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "getMessage" => Some(method),
            _ => None,
        })
        .unwrap();
    // Retain every original owner/method ID and the whole declaration census.
    // Only the current body changes; old primary bodies cannot donate proof.
    getter.body.as_mut().unwrap().statements.clear();
    let changed_ctx = LowerCtx {
        support_local_type_program: &changed,
        ..ctx
    };
    let text = protocol_body(named(changed_ctx, "Child"), changed_ctx).unwrap();
    assert!(
        text.contains("compile_error!")
            && text.contains("differs between primary and owning namespace"),
        "{text}"
    );
    assert!(!requires_owning_text(
        named(changed_ctx, "Child"),
        changed_ctx
    ));
}
