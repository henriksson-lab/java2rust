//! One producer-owned URL owner and explicit refusal of legacy fabricated births.
use crate::rust_ir::RustItem;

pub(super) fn support_item() -> RustItem {
    RustItem::Raw(format!(
        "// java2rust-runtime-bundle: java-net-url\n// java2rust-runtime-bundle: java-text-case\n// java2rust-runtime-component: native-url\nmod java_net_url_bridge {{\nuse super::{{JavaString, JavaUtf16, java_case_insensitive_string_difference}};\n{}\n}}\n{}\n{}",
        include_str!("java_net_url_native.rs"),
        include_str!("java_net_url_facade.rs"),
        include_str!("java_net_url_classloader.rs")
    ))
}

// These inputs are compiler-owned templates, never pinned Java or generated
// SOURCE bodies. The boundaries are fixed top-level declarations in those
// templates; missing boundaries are producer bugs rather than silent fallback.
fn declaration_end(text: &str, start: usize) -> usize {
    text[start..]
        .find("\n}\n")
        .map(|end| start + end + 3)
        .or_else(|| text[start..].ends_with("\n}").then_some(text.len()))
        .expect("runtime declaration end")
}
fn remove_legacy_owner(text: &mut String, name: &str, last_impl: &str, replacement: &str) {
    let needle = format!("pub struct {name} {{");
    if let Some(owner) = text.find(&needle) {
        let start = text[..owner]
            .rfind("#[derive(")
            .expect("runtime owner derives");
        let implementation = text[owner..]
            .find(last_impl)
            .map(|offset| owner + offset)
            .expect("runtime owner final implementation");
        let end = declaration_end(text, implementation);
        text.replace_range(start..end, replacement);
    }
}
fn refuse_body(text: &mut String, signature: &str, reason: &str) {
    let mut offset = 0;
    while let Some(found) = text[offset..].find(signature) {
        let start = offset + found;
        let body = text[start..]
            .find("{\n")
            .map(|found| start + found)
            .expect("runtime body start");
        let end = text[body..]
            .find("\n    }")
            .map(|found| body + found)
            .expect("runtime body end");
        let replacement = format!("{{\n        panic!({reason:?});");
        text.replace_range(body..end, &replacement);
        offset = body + replacement.len() + 6;
    }
}
pub(super) fn rewrite(mut text: String) -> String {
    let native = match support_item() {
        RustItem::Raw(text) => text,
        _ => unreachable!(),
    };
    remove_legacy_owner(
        &mut text,
        "JavaNetURL",
        "impl std::fmt::Display for JavaNetURL",
        &native,
    );
    // The URL component owns this declaration too; no shell or class shim
    // may retain a second ClassLoader that fabricates native URL values.
    let loader = "#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]\npub struct ClassLoader;";
    if let Some(start) = text.find(loader) {
        let implementation = text[start..]
            .find("impl ClassLoader {")
            .map(|offset| start + offset)
            .expect("ClassLoader impl");
        let end = declaration_end(&text, implementation);
        // Do not remove the producer-owned version just inserted above.
        if !text[implementation..end].contains("native classpath resource catalogue required") {
            text.replace_range(start..end, "");
        } else if let Some(second) = text[end..].find(loader) {
            let start = end + second;
            let implementation = text[start..]
                .find("impl ClassLoader {")
                .map(|offset| start + offset)
                .unwrap();
            let end = declaration_end(&text, implementation);
            text.replace_range(start..end, "");
        }
    }
    refuse_body(
        &mut text,
        "fn for_runtime_class(_class_name: &str) -> ProtectionDomain",
        "unsupported native protection-domain origin: declared CodeSource catalogue required",
    );
    text = text.replace(
        "#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]\npub struct ProtectionDomain",
        "#[derive(Debug, Clone, Default)]\npub struct ProtectionDomain",
    );
    text = text.replace(
        "#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]\npub struct CodeSource",
        "#[derive(Debug, Clone)]\npub struct CodeSource",
    );
    text
}
