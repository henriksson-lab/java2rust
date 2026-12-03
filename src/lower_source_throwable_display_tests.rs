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
        body.contains("clone(self)") && body.contains(".to_string()"),
        "{body}"
    );
    assert!(
        !body.contains("compile_error!")
            && !body.contains("format!")
            && !body.contains("java_hash_code"),
        "{body}"
    );
    let borrowed = emit::emit_expr(&inherent_expr(fault, ctx).unwrap());
    assert!(borrowed.contains(".__java_super.to_string()"), "{borrowed}");
    assert!(!borrowed.contains("to_string_lossy") && !body.contains("to_string_lossy"));
    assert!(protocol_body(named(ctx, "Plain"), ctx).is_none());
    assert!(inherent_expr(named(ctx, "Plain"), ctx).is_none());
}

#[test]
fn inherited_throwable_text_refuses_exact_source_virtual_getter_callbacks() {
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
    for (owner, getter) in [
        ("Parent", "getMessage"),
        ("Child", "getMessage"),
        ("Localized", "getLocalizedMessage"),
        ("Base", "getMessage"),
        ("Derived", "getMessage"),
    ] {
        let declaration = named(ctx, owner);
        let body = protocol_body(declaration, ctx).unwrap();
        let borrowed = emit::emit_expr(&inherent_expr(declaration, ctx).unwrap());
        for output in [body, borrowed] {
            assert!(
                output.contains("compile_error!") && output.contains("implementation repair"),
                "{owner}: {output}"
            );
            assert!(
                output.contains(getter)
                    && output.contains("owning fallible virtual text callback bridge"),
                "{owner}: {output}"
            );
            assert!(
                !output.contains(".__java_super.to_string()") && !output.contains("java_hash_code"),
                "{output}"
            );
        }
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
        output.contains("compile_error!") && output.contains("getMessage"),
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
