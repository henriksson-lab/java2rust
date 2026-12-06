//! Complete original-reference factory for the owning SOURCE producer tier.
//! The base factory already owns checked equals/hash. Additional witnesses
//! retain the same actual header; none executes a Java operation on attachment.
use super::*;

pub(super) struct AugmentedFactory {
    pub(super) create: String,
    pub(super) captures: String,
    pub(super) items: String,
}
impl AugmentedFactory {
    fn unchanged(create: String) -> Self { Self { create, captures: String::new(), items: String::new() } }
}

/// The selected SOURCE method must really be the original public Java
/// toString slot, not an unrelated Rust/snake-case name or a replaced ABI.
fn checked_string_body(
    ty: &TypeDecl, ctx: LowerCtx<'_>,
    inventory: &crate::source_emission::SourceCallableEmissionInventory,
    binary: &str,
) -> Option<String> {
    if let Some((owner, method, _)) = source_object_to_string_contract(ty, ctx.support_local_type_program) {
        let original = method.original_type_context.as_ref()?
            .named_declaration_at(method.span, "method_declaration")?;
        if original.original_name() != "toString" || method.name != "toString"
            || !method.modifiers.contains(&Modifier::Public)
            || !ctx.source_emission.contains_declaration(owner)
        { return None; }
        let signature = ctx.signatures.method_signature(owner, method)?;
        let returned = signature.return_shape()?;
        let native_string = match crate::types::without_nullable(returned.nominal_java_type()) {
            JavaType::String => true,
            JavaType::Named { name, args } => name == "java.lang.String" && args.is_empty(),
            _ => false,
        };
        if returned.ownership != OwnershipShape::Owned || !native_string { return None; }
        let selected = source_protocol_method_call_from_emission(ty, owner, method, vec![], &[], inventory, ctx)?;
        if !selected.where_bounds.is_empty()
            || selected.source_ok_type != rust_type_for_slot_with_facts_and_representations(returned, ctx.facts, ctx.representations)
        { return None; }
        return Some(format!("({}).into_java_erased_object_string_result()", emit::emit_expr(&selected.checked_call)));
    }
    if let Some(text) = source_charset_text_protocol_body(ty, ctx) {
        // Text projection does not replace the independently required native
        // equals/hash and exact header/companion publication gates in augment.
        return Some(format!("({{ {text} }}).map(Some)"));
    }
    if !inherits_default_string_from_object(ty, ctx) { return None; }
    // Hash is the separately selected virtual operation. In particular a
    // source override may mutate/reenter/throw; it runs only on invocation.
    Some(format!("java_default_object_string_result(&JavaClass::<()>::literal({binary:?}), || <Self as JavaCanonicalObjectHash>::java_canonical_object_hash_result(self))"))
}

/// Missing SOURCE selection is not evidence that an unknown native base uses
/// Object.toString. Every superclass through the actual Object boundary must
/// be a current source declaration without its own Java toString slot.
fn inherits_default_string_from_object(ty: &TypeDecl, ctx: LowerCtx<'_>) -> bool {
    let mut current = ty;
    let mut seen = std::collections::HashSet::new();
    loop {
        if !seen.insert(current.name.clone()) || !ctx.source_emission.contains_declaration(current) { return false; }
        if current.members.iter().any(|member| matches!(member,
            Member::Method(method) if method.name == "toString" && method.params.is_empty()
                && !method.modifiers.contains(&Modifier::Static))) { return false; }
        let Some(parent) = &current.extends else {
            return native_object_erasure_uses_default_backend(&JavaType::Named { name: "java.lang.Object".into(), args: vec![] }, ctx);
        };
        let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(parent) else { return false; };
        if matches!(name.as_str(), "Object" | "java.lang.Object")
            && args.is_empty()
            && native_object_erasure_uses_default_backend(&JavaType::Named { name: name.clone(), args }, ctx)
        { return true; }
        let Some(owner) = ctx.representations.current_source_owner_in_program(&name, ctx.facts, ctx.support_local_type_program) else { return false; };
        let Some(parent) = find_context_type_decl_by_erased_name(ctx, owner) else { return false; };
        current = parent;
    }
}

pub(super) fn augment(
    ty: &TypeDecl, ctx: LowerCtx<'_>,
    inventory: &crate::source_emission::SourceCallableEmissionInventory,
    header: &crate::representation_lowering::CanonicalSourceHeaderImpl,
    create: String,
) -> Option<AugmentedFactory> {
    if !crate::source_callbacks::source_producer_original_reference_enabled(ctx.facts) {
        return Some(AugmentedFactory::unchanged(create));
    }
    let mut producers = std::collections::BTreeMap::new();
    for name in crate::representation_lowering::implemented_interfaces_for_type(ctx.support_local_type_program, ty) {
        let Some(interface) = find_context_type_decl_by_erased_name(ctx, &name) else { continue; };
        let Some(recipe) = crate::source_callbacks::source_producer_original_reference_recipe(
            interface, ctx.support_local_type_program, ctx.facts, ctx.representations, ctx.signatures,
        ) else { continue; };
        if !ctx.source_emission.contains_declaration(interface) { return None; }
        let endpoint = crate::representation_lowering::source_producer_from_endpoint(
            ty, interface, ctx.support_local_type_program, ctx.facts, ctx.representations, ctx.signatures,
        )?;
        if endpoint.source_header != header.physical_header
            || endpoint.target_header != recipe.producer.header.owned_rust_type { return None; }
        producers.insert(endpoint.target_header, ());
    }
    if producers.is_empty() { return Some(AugmentedFactory::unchanged(create)); }
    let actual = crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
        ty, ctx.support_local_type_program, ctx.source_summary_type_program, ctx.facts, ctx.representations, ctx.signatures)?;
    if &actual != header || !ctx.source_emission.contains_declaration(ty)
        || ty.kind != TypeKind::Class || !ty.type_params.is_empty()
    { return None; }
    let names = ty.source_names.as_ref()?;
    if names.original_declaration.as_ref().is_none_or(|origin| !origin.matches_type_declaration(ty)) { return None; }
    // The caller also emits source_java_object_hash_erasure_factory from this
    // same inventory. Requiring its body here makes completeness explicit.
    source_java_canonical_hash_body(ty, ctx, inventory)?;
    let string = checked_string_body(ty, ctx, inventory, &names.binary)?;
    let mut captures = "let __java_string_original = std::clone::Clone::clone(&original); ".to_string();
    let mut value = create.replace("::from_native_reference(", "::from_unprojected_source_reference(");
    if header.placement.sync() { value = value.strip_suffix(".local_view()")?.to_owned(); }
    let constructor = if header.placement.sync() { "JavaSyncErasedReference" } else { "JavaErasedValue" };
    if !value.starts_with(&format!("{constructor}::from_unprojected_source_reference(original)")) { return None; }
    value.push_str(&format!(".with_java_runtime_class(JavaClass::<()>::literal({:?})).with_java_canonical_object_string_projection(move || Box::new(std::clone::Clone::clone(&__java_string_original)) as Box<dyn JavaCanonicalObjectString>)", names.binary));
    for (index, (target, ())) in producers.into_iter().enumerate() {
        let capture = format!("__java_producer_original_{index}");
        captures.push_str(&format!("let {capture} = std::clone::Clone::clone(&original); "));
        value.push_str(&format!(".with_source_interface_projection::<{target}, _>(move || std::convert::Into::<{target}>::into(std::clone::Clone::clone(&{capture})))"));
    }
    if header.placement.sync() { value.push_str(".local_view()"); }
    let items = format!("impl JavaCanonicalObjectString for {} {{ fn java_canonical_object_string_result(&self) -> Result<Option<JavaLogicalString>,JavaException> {{ {string} }} }}", header.physical_header);
    Some(AugmentedFactory { create: value, captures, items })
}

#[cfg(test)]
mod tests {
    const SOURCE: &str = r#"
interface FactoryProducer<T,E extends Throwable> { T apply(String text) throws E; }
class FactoryHashOnly implements FactoryProducer<Object,RuntimeException> {
 int calls;
 public Object apply(String text) { return text; }
 public int hashCode() { calls++; return -1; }
 static Object expose(FactoryHashOnly value) { return value; }
}
class FactoryStringOverride implements FactoryProducer<Object,RuntimeException> {
 int calls;
 public Object apply(String text) { return text; }
 public String toString() { calls++; return null; }
 static Object expose(FactoryStringOverride value) { return value; }
}
"#;
    fn factory<'a>(rust: &'a str, owner: &str) -> &'a str {
        let marker = format!("impl {owner} {{\n    pub fn __java_erased_reference_with_object_equals(");
        let tail = rust.split_once(&marker).expect("actual named SOURCE complete factory").1;
        let open = tail.find('{').unwrap();
        let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
        for (offset, ch) in tail[open..].char_indices() {
            if quoted {
                if escaped { escaped = false; } else if ch == '\\' { escaped = true; }
                else if ch == '"' { quoted = false; }
            } else if ch == '"' { quoted = true; }
            else if ch == '{' { depth += 1; }
            else if ch == '}' { depth -= 1; if depth == 0 { return &tail[..open+offset+1]; } }
        }
        panic!("balanced emitted source factory")
    }
    #[test]
    fn named_factory_retains_current_header_class_and_checked_deferred_object_operations() {
        let directory = std::env::temp_dir().join(format!("java2rust-producer-object-factory-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&directory).unwrap();
        let file = directory.join("FactoryProbe.java");std::fs::write(&file, SOURCE).unwrap();
        let parsed = crate::parser::parse_java_source(SOURCE);
        let environment = std::sync::Arc::new(crate::original_java_authority::VerifiedOriginalEnvironment::analyze(
            &crate::original_java_authority::OwnedOriginalAnalysisRequest {
                jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(), source_files: vec![file.clone()],
                encoding: crate::original_java_authority::OriginalEncoding::Utf8, workspace: directory.join("owned"),
            }).unwrap());
        let mut facts = crate::facts::FactSet::default();facts.java_string_identity_representation = true;
        facts.original_object_equals_context = Some(environment.object_equals_context(&[(file.clone(), &parsed)]).unwrap());
        facts.original_object_hash_context = Some(environment.object_hash_context(&[(file, &parsed)]).unwrap());
        let translated = crate::translate_source_with_facts(SOURCE, &facts);
        assert!(!translated.diagnostics.has_errors(), "{:?}; retained {}", translated.diagnostics, directory.display());
        assert!(!translated.rust.contains("}impl JavaCanonicalObjectString"), "support extraction requires a separate declaration header");
        for owner in ["FactoryHashOnly", "FactoryStringOverride"] {
            let method = factory(&translated.rust, owner);
            assert!(method.contains("::from_unprojected_source_reference(original)"), "{method}");
            assert!(!method.contains("::from_native_reference(original)"), "{method}");
            assert!(method.contains(&format!(".with_java_runtime_class(JavaClass::<()>::literal({owner:?}))")), "{method}");
            assert!(method.contains(".with_java_canonical_object_string_projection("), "{method}");
            assert!(method.contains(".with_source_interface_projection::<Box<dyn FactoryProducer<"), "{method}");
            assert!(method.contains("std::convert::Into::<Box<dyn FactoryProducer<"), "{method}");
            assert!(!method.contains("java_canonical_object_hash_result(") && !method.contains(".apply(")
                && !method.contains("::apply("), "header projection cannot execute Java methods: {method}");
        }
        assert!(translated.rust.contains("java_default_object_string_result(&JavaClass::<()>::literal(\"FactoryHashOnly\"), || <Self as JavaCanonicalObjectHash>::java_canonical_object_hash_result(self))"),
            "Object default must invoke the selected virtual checked hash only at toString");
        assert!(translated.rust.contains("FactoryStringOverride::to_string_with_outer"), "exact emitted SOURCE override companion required");
        assert!(translated.rust.contains(".into_java_erased_object_string_result()"), "checked nullable result is preserved");
        std::fs::remove_dir_all(directory).unwrap();
    }
}
