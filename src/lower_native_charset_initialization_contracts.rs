//! Owned initialization ordering and refusal diagnostics. These assertions
//! inspect emitted initializer bodies, not native execution or Hex admission.
use super::*;

const SOURCE: &str = r#"import java.nio.charset.*;
class P {
    interface NeedsDefault {
        int READY = initializeInterface();
        static int initializeInterface() { return 1; }
        default int value() { return READY; }
    }
    static final class Known extends Charset implements NeedsDefault {
        static { initializeKnown(); }
        static void initializeKnown() {}
        Known() { super("custom", null); }
        public boolean contains(Charset other) { return false; }
        public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
        public CharsetDecoder newDecoder() { throw new UnsupportedOperationException(); }
    }
    static Known run() { return new Known(); }
}"#;

fn initialization_context() -> (LowerCtx<'static>, &'static TypeDecl, &'static TypeDecl) {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, _, _) = prepared_batch_method(batch, "P", "run");
    let known = find_context_type_decl_by_erased_name(
        ctx, batch.context.source_symbols.source_type_name("P.Known"),
    ).expect("actual owned SOURCE Charset subclass");
    let interface = find_context_type_decl_by_erased_name(
        ctx, batch.context.source_symbols.source_type_name("P.NeedsDefault"),
    ).expect("actual SOURCE default-method interface");
    assert!(ctx.facts.native_charset_base_layouts.lookup(known, ctx.facts).is_some());
    assert_eq!(ctx.call_graph.class_initialization_steps(&known.name), [
        crate::usage::InitializationStep::Native(crate::usage::NativeInitializationDependency::CharsetBaseBootstrap),
        crate::usage::InitializationStep::Source(interface.name.clone()),
    ]);
    assert!(ctx.call_graph.class_initialization_required(&interface.name),
        "the interface has a real nonconstant static initializer");
    assert!(crate::class_initialization::initializer(interface).is_some());
    assert!(crate::class_initialization::initializer(known).is_some());
    (ctx, known, interface)
}

fn initializer_text(owner: &TypeDecl, ctx: LowerCtx<'_>) -> String {
    let function = class_init_function_for_type(owner, LowerCtx {
        current_type: Some(&owner.name), ..ctx
    }).expect("actual required SOURCE ensure body");
    emit::emit_file(&RustFile { items: vec![RustItem::Function(function)] })
}

#[test]
fn owned_charset_bootstrap_precedes_source_default_interface_and_own_initializer() {
    let (ctx, known, interface) = initialization_context();
    let text = initializer_text(known, ctx);
    assert!(!text.contains("compile_error!"), "{text}");
    let bootstrap = "java_charset_base_ensure_initialized(";
    let interface_call = format!("{}::{CLASS_INIT_NAME}(", source_static_owner_use_name(interface, ctx));
    let raw = crate::class_initialization::initializer(known).unwrap();
    let raw_call = format!("Self::{}(", crate::java_signature::source_method_rust_name(raw));
    for call in [bootstrap, interface_call.as_str(), raw_call.as_str()] {
        assert_eq!(text.matches(call).count(), 1,
            "each exact prerequisite/body must execute once: {text}");
    }
    assert!(text.find(bootstrap).unwrap() < text.find(&interface_call).unwrap(),
        "the platform superclass initializes before SOURCE default interfaces: {text}");
    assert!(text.find(&interface_call).unwrap() < text.find(&raw_call).unwrap(),
        "SOURCE dependencies initialize before the class's own raw body: {text}");
}

#[test]
fn owned_charset_bootstrap_does_not_discharge_a_missing_raw_source_initializer() {
    let (ctx, known, _) = initialization_context();
    let mut missing = known.clone();
    missing.members.retain(|member| !matches!(member,
        Member::Method(method) if crate::class_initialization::is_initializer(method)));
    assert!(crate::class_initialization::initializer(&missing).is_none());
    assert!(!missing.static_init_blocks.is_empty(),
        "retain the genuine SOURCE block; only its derived execution body is missing");
    assert!(crate::class_initialization::requires_initialization_with_constants(
        &missing, ctx.source_constants.expect("owned constant decision frame"),
    ).expect("no field copies or fabricated ConstantValue decisions"));
    // This detached owner is used only to test refusal. Its real field/block
    // declarations and the existing native dependency cannot grant a missing
    // derived SOURCE algorithm permission to disappear.
    let text = initializer_text(&missing, ctx);
    assert!(text.contains("java_charset_base_ensure_initialized("), "{text}");
    assert!(text.contains("compile_error!"), "{text}");
    assert!(text.contains("SOURCE initialization requires its materialized raw callable"), "{text}");
}
