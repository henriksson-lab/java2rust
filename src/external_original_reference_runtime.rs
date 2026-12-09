//! Complete canonical bridges for explicitly selected external original owners.
use crate::{
    external_original_reference_provider::{self, Recipe},
    facts::{ExternalOriginalOperationAbi, FactSet},
    java_ir::JavaType,
    rust_ir::RustItem,
    types::TypeEnv,
};
use std::collections::{BTreeMap, BTreeSet};

/// Preserve the selected operation's result channel at every dispatch endpoint.
fn operation_result(abi: ExternalOriginalOperationAbi, call: &str) -> String {
    match abi {
        ExternalOriginalOperationAbi::Value => format!("Ok({call})"),
        ExternalOriginalOperationAbi::JavaResult => call.to_owned(),
    }
}

/// One inventory for factories and every legacy erased dispatch registry.
/// Two logical classes cannot independently implement traits on one Rust type.
pub(crate) fn inventory(facts: &FactSet) -> Vec<Recipe<'_>> {
    let env = TypeEnv::default();
    let mut owners = BTreeMap::new();
    for fact in &facts.external_original_reference_provider_facts {
        let ty = JavaType::Named {
            name: fact.type_name.clone(),
            args: vec![],
        };
        if let Some(recipe) = external_original_reference_provider::selected(&ty, &env, facts) {
            owners.insert(recipe.owner().to_owned(), recipe);
        }
    }
    // The builtin runtime is a separate provider authority, never a pack row.
    let native = JavaType::Named {
        name: "java.io.File".into(),
        args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&native, &env, facts) {
        if recipe.is_default_native_file() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    let character = JavaType::Named {
        name: "java.lang.Character".into(),
        args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&character, &env, facts) {
        if recipe.is_default_native_character() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    let file_input = JavaType::Named {
        name: "java.io.FileInputStream".into(),
        args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&file_input, &env, facts) {
        if recipe.is_default_native_file_input_stream() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    let date = JavaType::Named {
        name: "java.util.Date".into(),
        args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&date, &env, facts) {
        if recipe.is_default_native_date() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    let url = JavaType::Named {name: "java.net.URL".into(), args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&url, &env, facts) {
        if recipe.is_default_native_url() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    let mut physical = BTreeMap::<String, BTreeSet<String>>::new();
    let path = JavaType::Named {
        name: "java.nio.file.Path".into(),
        args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&path, &env, facts) {
        if recipe.is_default_native_unix_path() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    let print_writer = JavaType::Named {
        name: "java.io.PrintWriter".into(),
        args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&print_writer, &env, facts)
    {
        if recipe.is_default_native_print_writer() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    let byte_buffer = JavaType::Named { name: "java.nio.ByteBuffer".into(), args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&byte_buffer, &env, facts) {
        if recipe.is_default_native_byte_buffer() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    let charset = JavaType::Named { name: "java.nio.charset.Charset".into(), args: vec![],
    };
    if let Some(recipe) = external_original_reference_provider::selected(&charset, &env, facts) {
        if recipe.is_default_native_charset() {
            owners.insert(recipe.owner().into(), recipe);
        }
    }
    for kind in crate::native_coder_value_provider::Kind::ALL {
        if let Some(recipe) = external_original_reference_provider::selected(&kind.java_type(), &env, facts) {
            if matches!(recipe, Recipe::DefaultNativeCoderValue(_)) {
                owners.insert(recipe.owner().into(), recipe);
            }
        }
    }
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        if let Some(recipe) =
            external_original_reference_provider::selected(&kind.java_type(), &env, facts)
        {
            if recipe.charset_coder().is_some() {
                owners.insert(recipe.owner().into(), recipe);
            }
        }
    }
    let endpoints = |recipe: Recipe<'_>| {
        if let Some(coder) = recipe.charset_coder() {
            vec![
                coder.physical(false).to_owned(),
                coder.physical(true).to_owned(),
            ]
        } else {
            vec![recipe.physical_owner()]
        }
    };
    for recipe in owners.values() {
        for endpoint in endpoints(*recipe) {
            physical
            .entry(endpoint)
            .or_default()
            .insert(recipe.owner().to_owned());
    }
    }
    owners
        .into_values()
        .filter(|recipe| {
            endpoints(*recipe)
                .iter()
                .all(|endpoint| physical[endpoint].len() == 1)
        })
        .collect()
}

/// Native facades are emitted only in their actual runtime support domain.
/// Available builtin facts do not imply a File declaration exists in this unit.
pub(crate) fn inventory_for_emission(facts: &FactSet, platform_facades: bool) -> Vec<Recipe<'_>> {
    inventory(facts)
        .into_iter()
        .filter(|recipe| {
            platform_facades
                || !(recipe.is_default_native_file()
                    || recipe.is_default_native_file_input_stream()
                    || recipe.is_default_native_unix_path()
                    || recipe.is_default_native_print_writer()
                    || recipe.is_default_native_byte_buffer()
                    || recipe.is_default_native_charset()
                    || matches!(recipe, Recipe::DefaultNativeCoderValue(_))
                    || recipe.charset_coder().is_some()
                    || recipe.is_default_native_date()
                    || recipe.is_default_native_url())
        })
        .collect()
}

fn stem(recipe: Recipe<'_>) -> String {
    format!(
        "__java_provider_{}",
        recipe
            .owner()
            .bytes()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}
pub(crate) fn factory_path(
    recipe: Recipe<'_>,
    facts: &FactSet,
    synchronized: bool,
) -> Option<String> {
    inventory(facts)
        .into_iter()
        .find(|current| {
            current.owner() == recipe.owner()
                && current.original_class_owner() == recipe.original_class_owner()
                && current.runtime_class_policy() == recipe.runtime_class_policy()
                && current.operations() == recipe.operations()
                && current.mapping() == recipe.mapping()
                && current.pack() == recipe.pack()
                && (!synchronized || current.operations().sync_original.is_some())
        })
        .map(|recipe| {
            format!(
                "{}_{}",
                stem(recipe),
                if synchronized { "sync" } else { "local" }
            )
        })
}
pub(crate) fn checked_cast_path_for_domain(recipe: Recipe<'_>, facts: &FactSet,
    synchronized: bool,
) -> Option<String> {
    factory_path(recipe, facts, synchronized).map(|_| {
        format!(
            "{}_{}",
            stem(recipe),
            if synchronized && recipe.charset_coder().is_some() {
                "cast_sync"
            } else {
                "cast"
            }
        )
    })
}
pub(crate) fn type_test_method(recipe: Recipe<'_>, facts: &FactSet) -> Option<String> {
    recipe.charset_coder()?;
    factory_path(recipe, facts, false).map(|_| format!("{}_is_instance", stem(recipe)))
}
pub(crate) fn checked_cast_path(recipe: Recipe<'_>, facts: &FactSet) -> Option<String> {
    checked_cast_path_for_domain(recipe, facts, false)
}
/// A finite base-view cast requires both the actual native base ABI and the
/// selected descriptor-backed original provider. It is not a base provider.
pub(crate) fn native_input_stream_cast_path(facts: &FactSet) -> Option<&'static str> {
    let base = JavaType::Named {
        name: "InputStream".into(),
        args: vec![],
    };
    (crate::native_stream_reference_plan::selected_base(&base, &TypeEnv::default(), facts)
        && inventory(facts)
            .iter()
            .any(|recipe| recipe.is_default_native_file_input_stream()))
    .then_some("__java_native_input_stream_cast")
}

pub(crate) fn text_path(recipe: Recipe<'_>, facts: &FactSet) -> Option<String> {
    factory_path(recipe, facts, false).map(|_| format!("{}_text", stem(recipe)))
}
pub(crate) fn class_path(recipe: Recipe<'_>, facts: &FactSet) -> Option<String> {
    factory_path(recipe, facts, false).map(|_| format!("{}_class", stem(recipe)))
}

#[derive(Default)]
pub(crate) struct Registries {
    pub local_header: String,
    pub sync_header: String,
    pub identity: String,
    pub optional_identity: String,
    pub clone: String,
    pub class: String,
    pub text: String,
    pub checked_text: String,
    pub equals: String,
    pub hash: String,
}
pub(crate) fn registries(facts: &FactSet, platform_facades: bool) -> Registries {
    let mut out = Registries::default();
    for recipe in inventory_for_emission(facts, platform_facades) {
        if let Some(coder) = recipe.charset_coder() {
            coder_registries(&mut out, recipe, coder);
            continue;
        }
        let ty = recipe.physical_owner();
        let stem = stem(recipe);
        out.local_header.push_str(&format!("\n    if let Some(value) = value.downcast_ref::<{ty}>() {{ return Some({stem}_local(value.{}())); }}", recipe.operations().original));
        if let Some(original) = &recipe.operations().sync_original {
            out.sync_header.push_str(&format!("\n    if let Some(value) = value.downcast_ref::<{ty}>() {{ return Some({stem}_sync(value.{original}())); }}"));
        }
        out.identity.push_str(&format!("\n    if let Some(value) = self.downcast_ref::<{ty}>() {{ return JavaReferenceIdentity::java_reference_identity(value); }}"));
        out.optional_identity.push_str(&format!("\n    if let Some(value) = value.downcast_ref::<{ty}>() {{ return Some(JavaReferenceIdentity::java_reference_identity(value)); }}"));
        // Legacy clones become complete canonical headers around the same owner.
        out.clone.push_str(&format!("\n    if let Some(value) = value.downcast_ref::<{ty}>() {{ return Box::new({stem}_local(value.{}())); }}", recipe.operations().original));
        out.class.push_str(&format!("\n    if let Some(value) = value.downcast_ref::<{ty}>() {{ return Some({stem}_class(value)); }}"));
        out.text.push_str(&format!("\n    if let Some(value) = value.downcast_ref::<{ty}>() {{ return {stem}_text(value); }}"));
        out.checked_text.push_str(&format!("\n    if let Some(value) = value.downcast_ref::<{ty}>() {{ return Some(Ok(Some({stem}_text(value)))); }}"));
        out.equals.push_str(&format!("\n    if let Some(value) = left.downcast_ref::<{ty}>() {{ return JavaObjectEqualsDispatch::Ready({stem}_equals(value,right)); }}"));
        out.hash.push_str(&format!("\n    if let Some(value) = value.downcast_ref::<{ty}>() {{ return JavaHashCode::java_hash_code_result(value); }}"));
        if recipe.is_default_native_file_input_stream() {
            // A finite original-owner adapter, not an InputStream provider.
            // Unrelated dispatches retain their existing fallback.
            let arm = |source: &str, body: &str| {
                format!(
                    "\n    if let Some(value) = {source}.downcast_ref::<InputStream>() {{ if let Some(original) = value.java_file_input_stream_original() {{ {body} }} }}"
                )
            };
            out.local_header.push_str(&arm(
                "value",
                &format!("return Some({stem}_local(original));"),
            ));
            out.clone.push_str(&arm(
                "value",
                &format!("return Box::new({stem}_local(original));"),
            ));
            out.class.push_str(&arm(
                "value",
                &format!("return Some({stem}_class(&original));"),
            ));
            out.text
                .push_str(&arm("value", &format!("return {stem}_text(&original);")));
            out.checked_text.push_str(&arm(
                "value",
                &format!("return Some(Ok(Some({stem}_text(&original))));"),
            ));
            out.optional_identity.push_str(&arm(
                "value",
                "return Some(original.java_reference_identity());",
            ));
            out.identity
                .push_str(&arm("self", "return original.java_reference_identity();"));
            out.equals.push_str(&arm(
                "left",
                &format!("return JavaObjectEqualsDispatch::Ready({stem}_equals(&original,right));"),
            ));
            out.hash.push_str(&arm(
                "value",
                &format!(
                    "return {};",
                    operation_result(
                        recipe.operations().hash_abi,
                        &format!("original.{}()", recipe.operations().hash)
                    )
                ),
            ));
        }
    }
    out
}

pub(crate) fn support_items(facts: &FactSet, platform_facades: bool) -> Vec<RustItem> {
    inventory_for_emission(facts, platform_facades)
        .into_iter()
        .map(|recipe| {
            let mut text = support(recipe, facts);
            if platform_facades && recipe.is_default_native_character() {
                text.push_str("\nimpl JavaPrintValue for JavaBoxedCharacter { fn java_print_value(&self)->JavaUtf16 { JavaUtf16::from_units(self.java_object_to_string_utf16()) } }\n");
            }
            if platform_facades && recipe.is_default_native_file_input_stream()
                && native_input_stream_cast_path(facts).is_some()
            {
                text.push_str(&native_input_stream_cast_support(recipe));
            }
            RustItem::Raw(text)
        })
        .collect()
}

fn native_input_stream_cast_support(recipe: Recipe<'_>) -> String {
    let checked_fis = format!("{}_cast", stem(recipe));
    format!(
        r#"
/// Recover a real native operation view; unrelated positive subtypes still
/// require their own base adapter and never become fabricated InputStreams.
pub fn __java_native_input_stream_cast<B:JavaErasedObjectBorrow+?Sized>(value:&B)->Result<InputStream,JavaException> {{
    if let Some(base)=java_erased_object_downcast_ref::<InputStream,B>(value) {{
        return Ok(base.clone());
    }}
    if java_erased_object_downcast_ref::<FileInputStream,B>(value).is_some() {{
        return {checked_fis}(value).map(std::convert::Into::<InputStream>::into);
    }}
    let actual=java_erased_any_class_known(value.java_erased_object_borrow())
        .unwrap_or_else(||panic!("unsupported native InputStream cast: original runtime Class is unknown"));
    let subtype=java_runtime_class_is_assignable("java.io.InputStream",&actual.get_name())
        .unwrap_or_else(|error|panic!("unsupported native InputStream cast: incomplete runtime Class ancestry: {{:?}}",error));
    if !subtype {{
        return Err(JavaException::new("ClassCastException",format!("cannot cast {{}} to java.io.InputStream",actual.get_name())));
    }}
    panic!("unsupported native InputStream cast: positive subtype has no original base adapter")
}}
"#
    )
}
fn support(recipe: Recipe<'_>, facts: &FactSet) -> String {
    if let Some(coder) = recipe.charset_coder() {
        return coder_support(recipe, coder);
    }
    let ty = recipe.physical_owner();
    let stem = stem(recipe);
    let op = recipe.operations();
    let owner = format!("{:?}", recipe.owner());
    let original_class_owner = format!("{:?}", recipe.original_class_owner());
    let class_check = match recipe.runtime_class_policy() {
        external_original_reference_provider::RuntimeClassPolicy::Singleton(owner) =>
            format!("assert_eq!(original.{}(),{:?},\"selected provider original Class ABI\");", op.class, owner),
        external_original_reference_provider::RuntimeClassPolicy::Finite(owners) => {
            let allowed = owners.iter().map(|name| format!("{name:?}")).collect::<Vec<_>>().join(",");
            format!("assert!([{allowed}].contains(&original.{}()),\"selected provider original Class ABI\");", op.class)
        }
    };
    let base_cast = if recipe.is_default_native_file_input_stream() {
        "if let Some(original)=java_erased_object_downcast_ref::<InputStream,B>(value).and_then(InputStream::java_file_input_stream_original) { return Ok(original); }"
    } else {
        ""
    };
    let base_equals = if recipe.is_default_native_file_input_stream() {
        format!(
            "if let Some(base)=other.downcast_ref::<InputStream>().and_then(InputStream::java_file_input_stream_original) {{ return {}; }}",
            operation_result(
                op.equals_abi,
                &format!("original.{}(Some(&base))", op.equals)
            )
        )
    } else {
        String::new()
    };
    let text = if facts.java_string_identity_representation {
        "JavaString::from_units(units)"
    } else {
        if recipe.is_default_native_character() {
            r#"String::from_utf16(&units).unwrap_or_else(|_| std::panic::panic_any(JavaException::new("UnsupportedOperationException", "Character text requires the lossless String backend for a surrogate")))"#
        } else {
            "String::from_utf16_lossy(&units)"
        }
    };
    let text_body = match op.text_kind {
        external_original_reference_provider::TextKind::Utf16Value => {
            format!("let units=original.{}(); {text}", op.text)
        }
        external_original_reference_provider::TextKind::LogicalStringHeader => {
            format!("original.{}()", op.text)
        }
    };
    // The native platform Writer::Print operation view already requires its
    // intrinsic identity impl even when no original-provider recipe is selected.
    // This recipe is emitted only alongside that actual platform runtime.
    // Coder value runtimes likewise provide identity intrinsically.
    let identity_impl = if recipe.is_default_native_print_writer() || recipe.is_default_native_byte_buffer() || recipe.is_default_native_charset()
        || matches!(recipe, Recipe::DefaultNativeCoderValue(_)) {
        String::new()
    } else {
        format!(
            "impl JavaReferenceIdentity for {ty} {{\n    fn java_reference_identity(&self)->*const () {{ self.{}() }}\n}}",
            op.identity
        )
    };
    let hash_result = operation_result(op.hash_abi, &format!("self.{}()", op.hash));
    let canonical_hash_result = operation_result(op.hash_abi, &format!("original.{}()", op.hash));
    let null_equals_result =
        operation_result(op.equals_abi, &format!("original.{}(None)", op.equals));
    let typed_equals_result = operation_result(
        op.equals_abi,
        &format!("original.{}(Some(other))", op.equals),
    );
    let charset_equals = if recipe.is_default_native_charset() && facts.java_string_identity_representation {
        "if let Some(name)=java_erased_charset_name(other) { return Ok(original.name().java_equals(&name)); }"
    } else { "" };
    let mut out = format!(
        r#"
{identity_impl}
impl JavaErasedObjectBorrow for {ty} {{
    fn java_erased_object_borrow(&self)->&dyn std::any::Any {{ self }}
}}
impl JavaHashCode for {ty} {{
    fn java_hash_code_result(&self)->Result<i32,JavaException> {{ {hash_result} }}
}}
impl JavaObjectEquals for {ty} {{
    fn java_object_equals_result(&self,other:Option<&dyn std::any::Any>)->Result<bool,JavaException>{{{stem}_equals(self,other)}}
}}
fn {stem}_class(original:&{ty})->JavaClass<()> {{
    {class_check}
    java_provider_runtime_class(original.{class}(), original.{parents}())
        .unwrap_or_else(|error| std::panic::panic_any(error))
}}
fn {stem}_text(original:&{ty})->JavaLogicalString {{
    {text_body}
}}
pub fn {stem}_cast<B:JavaErasedObjectBorrow+?Sized>(value:&B)->Result<{ty},JavaException> {{
    if let Some(original)=java_erased_object_downcast_ref::<{ty},B>(value) {{
        let _class={stem}_class(original);
        return Ok(original.{original}());
    }}
    {base_cast}
    let actual=java_erased_any_class_known(value.java_erased_object_borrow())
        .unwrap_or_else(||panic!("unsupported provider cast: original runtime Class is unknown"));
    let subtype=java_runtime_class_is_assignable({owner},&actual.get_name())
        .unwrap_or_else(|error|panic!("unsupported provider cast: incomplete runtime Class ancestry: {{:?}}",error));
    if !subtype {{
        return Err(JavaException::new("ClassCastException",format!("cannot cast {{}} to {{}}",actual.get_name(),{owner})));
    }}
    panic!("unsupported provider cast: positive subtype has no original provider base adapter")
}}
fn {stem}_equals(original:&{ty}, other:Option<&dyn std::any::Any>)->Result<bool,JavaException> {{
    let Some(mut other)=other else {{ return {null_equals_result}; }};
    {charset_equals}
    loop {{
        other=java_erased_equals_native_payload(other);
        if let Some(number)=other.downcast_ref::<JavaLocalNumber>() {{ other=number.number_original_reference_borrow(); continue; }}
        if let Some(number)=other.downcast_ref::<JavaSyncNumber>() {{ other=number.number_original_reference_borrow(); continue; }}
        break;
    }}
    if let Some(other)=other.downcast_ref::<{ty}>() {{ return {typed_equals_result}; }}
    {base_equals}
    // A failed Rust downcast is neither Java null nor a closed subtype test.
    if let Some(class)=java_erased_any_class_known(other) {{
        if !java_runtime_class_is_assignable({original_class_owner}, &class.get_name())? {{ return Ok(false); }}
    }}
    panic!("unsupported selected provider equals: missing original subtype base adapter")
}}
"#,
        class = op.class,
        parents = op.parents,
        original = op.original
    );
    if recipe.is_default_native_character() {
        out.push_str(&format!(r#"
impl JavaMapKey for {ty} {{
    fn java_map_key_eq(&self, other:&Self)->bool {{ self.java_object_equals(Some(other)) }}
    fn java_map_key_identity_eq(&self, other:&Self)->bool {{ self.java_identity_eq(other) }}
}}
impl JavaTreeKey for {ty} {{
    fn java_tree_cmp(&self, other:&Self)->std::cmp::Ordering {{ self.char_value().cmp(&other.char_value()) }}
    fn java_compare_to_result(&self, other:&Self)->Result<i32,JavaException> {{ Ok(self.java_object_hash_code()-other.java_object_hash_code()) }}
}}
impl JavaArraysHashElement for {ty} {{ fn java_arrays_hash_code(&self)->i32 {{ self.java_object_hash_code() }} }}
impl JavaArraysCompareElement for {ty} {{ fn java_arrays_compare(&self, other:&Self)->i32 {{ self.java_object_hash_code()-other.java_object_hash_code() }} }}
impl JavaArraysDeepEqualsElement for {ty} {{ fn java_arrays_deep_equals(&self, other:&Self)->bool {{ self.java_object_equals(Some(other)) }} }}
impl JavaArraysDeepHashElement for {ty} {{ fn java_arrays_deep_hash_code(&self)->i32 {{ self.java_object_hash_code() }} }}
impl JavaArraysDeepToStringElement for {ty} {{ fn java_arrays_deep_to_string(&self)->JavaLogicalString {{ {stem}_text(self) }} }}
impl JavaErasedCollectionDisplayElement for {ty} {{ fn java_erased_collection_display(&self)->JavaLogicalString {{ {stem}_text(self) }} }}
impl JavaErasedOptionalDisplayElement for {ty} {{ fn java_erased_optional_display(&self)->JavaLogicalString {{ {stem}_text(self) }} }}
impl JavaArraysToStringElement for {ty} {{
    fn java_arrays_to_string_element(&self)->String {{ String::from_utf16(&self.java_object_to_string_utf16()).expect("scalar display cannot represent a Java surrogate") }}
    fn java_arrays_to_text_element(&self)->JavaUtf16 {{ JavaUtf16::from_units(self.java_object_to_string_utf16()) }}
}}
impl JavaAppendValue for {ty} {{ fn into_java_append_string(self)->JavaUtf16 {{ JavaUtf16::from_units(self.java_object_to_string_utf16()) }} }}
impl JavaAppendValue for &{ty} {{ fn into_java_append_string(self)->JavaUtf16 {{ JavaUtf16::from_units(self.java_object_to_string_utf16()) }} }}
"#));
    }
    if let Some(number) = &op.number {
        out.push_str(&format!(
            r#"
impl JavaNumberAccess for {ty} {{
    fn int_value_result(&self)->Result<i32,JavaException>{{Ok(self.{int}())}}
    fn long_value_result(&self)->Result<i64,JavaException>{{Ok(self.{long}())}}
    fn float_value_result(&self)->Result<f32,JavaException>{{Ok(self.{float}())}}
    fn double_value_result(&self)->Result<f64,JavaException>{{Ok(self.{double}())}}
    fn number_class(&self)->JavaClass<()>{{{stem}_class(self)}}
    fn number_original_reference(&self)->Box<dyn std::any::Any>{{Box::new(self.{original}())}}
    fn number_original_reference_borrow(&self)->&dyn std::any::Any{{self}}
}}
impl From<{ty}> for JavaLocalNumber {{fn from(original:{ty})->Self{{Self::from_source(original)}}}}
"#,
            int = number.int,
            long = number.long,
            float = number.float,
            double = number.double,
            original = op.original
        ));
        if op.sync_original.is_some() {
            out.push_str(&format!("\nimpl From<{ty}> for JavaSyncNumber {{fn from(original:{ty})->Self{{Self::from_source(original)}}}}\n"));
        }
    }
    for sync in [false, true] {
        if !sync && let Some(sync_original) = &op.sync_original {
            out.push_str(&format!("\npub fn {stem}_local(original:{ty})->JavaErasedValue {{ {stem}_sync(original.{sync_original}()).local_view() }}\n"));
            continue;
        }
        let original_method = if sync {
            match &op.sync_original {
                Some(method) => method,
                None => continue,
            }
        } else {
            &op.original
        };
        let carrier = if sync {
            "JavaSyncErasedReference"
        } else {
            "JavaErasedValue"
        };
        let synchronized = sync || op.sync_original.is_some();
        let attach_prefix = if !sync && synchronized {
            "with_synchronized_java_canonical_object"
        } else {
            "with_java_canonical_object"
        };
        let number_captures = if op.number.is_none() {
            String::new()
        } else if synchronized {
            format!(
                "let number_owner=original.{original_method}();\n    let sync_facet_owner=original.{original_method}();\n    let local_number_owner=original.{original_method}();\n    let sync_number_owner=original.{original_method}();\n    "
            )
        } else {
            format!(
                "let number_owner=original.{original_method}();\n    let local_number_owner=original.{original_method}();\n    "
            )
        };
        // Class and original-header copies are the only work performed here.
        out.push_str(&format!(r#"
pub fn {stem}_{domain}(original:{ty})->{carrier} {{
    let class={stem}_class(&original);
    let equals_owner=original.{original_method}();
    let hash_owner=original.{original_method}();
    let text_owner=original.{original_method}();
    {number_captures}let header={carrier}::from_unprojected_source_reference(original)
        .with_java_runtime_class(class)
        .{attach_prefix}_equals_projection(move || {{
            let original=equals_owner.{original_method}();
            Box::new(JavaCanonicalObjectEqualsOperation::from_fn(move |other:Option<&JavaErasedValue>| {stem}_equals(&original,other.map(|header|header as &dyn std::any::Any)))) as Box<dyn JavaCanonicalObjectEquals>
        }})
        .{attach_prefix}_hash_projection(move || {{
            let original=hash_owner.{original_method}();
            Box::new(JavaCanonicalObjectHashOperation::from_fn(move || {canonical_hash_result})) as Box<dyn JavaCanonicalObjectHash>
        }})
        .{attach_prefix}_string_projection(move || {{
            let original=text_owner.{original_method}();
            Box::new(JavaCanonicalObjectStringOperation::from_fn(move || Ok(Some({stem}_text(&original))))) as Box<dyn JavaCanonicalObjectString>
        }});
"#, domain=if sync {"sync"} else {"local"}));
        if op.number.is_some() {
            if synchronized {
                let number_attach = if sync {
                    "with_number_projection"
                } else {
                    "with_synchronized_number_projection"
                };
                let map_attach = if sync {
                    "with_source_interface_projection"
                } else {
                    "with_synchronized_source_interface_projection"
                };
                out.push_str(&format!(r#"
    let header=header.{number_attach}(JavaSyncNumberProjection::<JavaLocalNumber>::from_factory({owner},move || JavaNumberProjection::Number(JavaLocalNumber::from_source(number_owner.{original_method}()))));
    let header=header.{number_attach}(JavaSyncNumberProjection::<JavaSyncNumber>::from_factory({owner},move || JavaNumberProjection::Number(JavaSyncNumber::from_source(sync_facet_owner.{original_method}()))));
    let header=header.{map_attach}::<JavaLocalNumber,_>(move || JavaLocalNumber::from_source(local_number_owner.{original_method}()));
    let header=header.{map_attach}::<JavaSyncNumber,_>(move || JavaSyncNumber::from_source(sync_number_owner.{original_method}()));
"#));
            } else {
                out.push_str(&format!(r#"
    let header=header.with_number_projection(JavaLocalNumberProjection::<JavaLocalNumber>::from_factory({owner},move || JavaNumberProjection::Number(JavaLocalNumber::from_source(number_owner.{original_method}()))));
    let header=header.with_source_interface_projection::<JavaLocalNumber,_>(move || JavaLocalNumber::from_source(local_number_owner.{original_method}()));
"#));
            }
        }
        out.push_str("    header\n}\n");
    }
    out
}

#[cfg(test)]
#[path = "external_original_reference_runtime_tests.rs"]
mod tests;

#[cfg(test)]
mod byte_buffer_contracts {
    use super::*;

    #[test]
    fn finite_buffer_provider_owns_class_checks_and_platform_registries() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let recipe = inventory(&facts).into_iter().find(|r| r.is_default_native_byte_buffer()).expect("selected native provider");
        assert!(inventory_for_emission(&facts, false).iter().all(|r| !r.is_default_native_byte_buffer()));
        assert!(factory_path(recipe, &facts, false).is_some());
        assert!(factory_path(recipe, &facts, true).is_some());
        let emitted = support(recipe, &facts);
        for name in crate::native_byte_buffer_original_provider::RUNTIME_CLASSES {
            assert!(emitted.contains(name));
        }
        assert!(emitted.contains("].contains(&original.java_original_class_name())"));
        assert!(!emitted.contains("impl JavaReferenceIdentity for JavaNioByteBuffer"));
        assert!(emitted.contains("java_runtime_class_is_assignable(\"java.nio.ByteBuffer\""));
        let emitted_registries = registries(&facts, true);
        assert!(emitted_registries.sync_header.contains("downcast_ref::<JavaNioByteBuffer>"));
        assert!(emitted_registries.optional_identity.contains("downcast_ref::<JavaNioByteBuffer>"));
        assert!(!registries(&facts, false).class.contains("JavaNioByteBuffer"));
    }
}

// A logical coder has two owning operation views. Neither the Rust local
// wrapper's current auto-traits nor its Java Class is a synchronized receipt.
fn coder_registries(
    out: &mut Registries,
    recipe: Recipe<'_>,
    coder: crate::native_charset_coder_provider::Recipe,
) {
    let stem = stem(recipe);
    for sync in [false, true] {
        let ty = coder.physical(sync);
        let suffix = if sync { "_sync" } else { "" };
        out.local_header.push_str(&format!("\n if let Some(value)=value.downcast_ref::<{ty}>() {{ return Some({stem}_local(value.java_original_reference())); }}"));
        if sync {
            out.sync_header.push_str(&format!("\n if let Some(value)=value.downcast_ref::<{ty}>() {{ return Some({stem}_sync(value.java_sync_original_reference())); }}"));
        }
        out.identity.push_str(&format!("\n if let Some(value)=self.downcast_ref::<{ty}>() {{ return JavaReferenceIdentity::java_reference_identity(value); }}"));
        out.optional_identity.push_str(&format!("\n if let Some(value)=value.downcast_ref::<{ty}>() {{ return Some(JavaReferenceIdentity::java_reference_identity(value)); }}"));
        out.clone.push_str(&format!("\n if let Some(value)=value.downcast_ref::<{ty}>() {{ return Box::new({stem}_local(value.java_original_reference())); }}"));
        out.class.push_str(&format!("\n if let Some(value)=value.downcast_ref::<{ty}>() {{ return Some({stem}_class{suffix}(value)); }}"));
        out.text.push_str(&format!("\n if let Some(value)=value.downcast_ref::<{ty}>() {{ return {stem}_text{suffix}(value); }}"));
        out.checked_text.push_str(&format!("\n if let Some(value)=value.downcast_ref::<{ty}>() {{ return Some(Ok(Some({stem}_text{suffix}(value)))); }}"));
        out.equals.push_str(&format!("\n if let Some(value)=left.downcast_ref::<{ty}>() {{ return JavaObjectEqualsDispatch::Ready({stem}_equals{suffix}(value,right)); }}"));
        out.hash.push_str(&format!("\n if let Some(value)=value.downcast_ref::<{ty}>() {{ return Ok(value.java_object_hash_code()); }}"));
    }
}
fn coder_support(
    recipe: Recipe<'_>,
    coder: crate::native_charset_coder_provider::Recipe,
) -> String {
    let stem = stem(recipe);
    let local = coder.physical(false);
    let sync = coder.physical(true);
    let owner = coder.owner();
    let allowed = match recipe.runtime_class_policy() {
        external_original_reference_provider::RuntimeClassPolicy::Finite(classes) => classes
            .iter()
            .map(|name| format!("{name:?}"))
            .collect::<Vec<_>>()
            .join(","),
        _ => unreachable!("finite builtin coder class receipt"),
    };
    let mut out = String::new();
    for synchronized in [false, true] {
        let ty = coder.physical(synchronized);
        let suffix = if synchronized { "_sync" } else { "" };
        let carrier = if synchronized {
            "JavaSyncErasedReference"
        } else {
            "JavaErasedValue"
        };
        let domain = if synchronized { "sync" } else { "local_owned" };
        out.push_str(&format!(r#"
impl JavaErasedObjectBorrow for {ty} {{ fn java_erased_object_borrow(&self)->&dyn std::any::Any {{ self }} }}
impl JavaHashCode for {ty} {{ fn java_hash_code_result(&self)->Result<i32,JavaException> {{ Ok(self.java_object_hash_code()) }} }}
impl JavaObjectEquals for {ty} {{ fn java_object_equals_result(&self,other:Option<&dyn std::any::Any>)->Result<bool,JavaException> {{ {stem}_equals{suffix}(self,other) }} }}
fn {stem}_class{suffix}(original:&{ty})->JavaClass<()> {{
 assert!([{allowed}].contains(&original.java_original_class_name()),"selected builtin coder original Class ABI");
 java_provider_runtime_class(original.java_original_class_name(),original.java_original_class_parents()).unwrap_or_else(|error|std::panic::panic_any(error))
}}
fn {stem}_text{suffix}(original:&{ty})->JavaLogicalString {{ original.java_object_to_string() }}
fn {stem}_equals{suffix}(original:&{ty},other:Option<&dyn std::any::Any>)->Result<bool,JavaException> {{
 let Some(other)=other else {{ return Ok(false); }};
 let other=java_erased_equals_native_payload(other);
 if let Some(other)=other.downcast_ref::<{local}>() {{ return Ok(original.java_reference_identity()==other.java_reference_identity()); }}
 if let Some(other)=other.downcast_ref::<{sync}>() {{ return Ok(original.java_reference_identity()==other.java_reference_identity()); }}
 if let Some(class)=java_erased_any_class_known(other) {{
  if !java_runtime_class_is_assignable({owner:?},&class.get_name())? {{ return Ok(false); }}
 }}
 panic!("unsupported builtin coder equals: missing original coder owner adapter")
}}
pub fn {stem}_{domain}(original:{ty})->{carrier} {{
 let class={stem}_class{suffix}(&original);
 let equals_owner=original.java_original_reference();
 let hash_owner=original.java_original_reference();
 let text_owner=original.java_original_reference();
 {carrier}::from_unprojected_source_reference(original).with_java_runtime_class(class)
 .with_java_canonical_object_equals_projection(move || {{ let original=equals_owner.java_original_reference(); Box::new(JavaCanonicalObjectEqualsOperation::from_fn(move |other:Option<&JavaErasedValue>| {stem}_equals{suffix}(&original,other.map(|header|header as &dyn std::any::Any)))) as Box<dyn JavaCanonicalObjectEquals> }})
 .with_java_canonical_object_hash_projection(move || {{ let original=hash_owner.java_original_reference(); Box::new(JavaCanonicalObjectHashOperation::from_fn(move || Ok(original.java_object_hash_code()))) as Box<dyn JavaCanonicalObjectHash> }})
 .with_java_canonical_object_string_projection(move || {{ let original=text_owner.java_original_reference(); Box::new(JavaCanonicalObjectStringOperation::from_fn(move || Ok(Some({stem}_text{suffix}(&original))))) as Box<dyn JavaCanonicalObjectString> }})
}}
"#));
    }
    out.push_str(&format!(r#"
/// Sealed by the two concrete owning runtime views; no arbitrary Send upgrade.
trait {stem}_InputSeal {{}}
impl {stem}_InputSeal for {local} {{}}
impl {stem}_InputSeal for {sync} {{}}
pub trait {stem}_LocalInput: {stem}_InputSeal {{ fn into_local_header(self)->JavaErasedValue; }}
impl {stem}_LocalInput for {local} {{ fn into_local_header(self)->JavaErasedValue {{ {stem}_local_owned(self) }} }}
impl {stem}_LocalInput for {sync} {{ fn into_local_header(self)->JavaErasedValue {{ {stem}_sync(self).local_view() }} }}
pub fn {stem}_local<T:{stem}_LocalInput>(original:T)->JavaErasedValue {{ original.into_local_header() }}
pub fn {stem}_cast<B:JavaErasedObjectBorrow+?Sized>(value:&B)->Result<{local},JavaException> {{
 if let Some(original)=java_erased_object_downcast_ref::<{local},B>(value) {{ let _class={stem}_class(original);return Ok(original.java_original_reference()); }}
 if let Some(original)=java_erased_object_downcast_ref::<{sync},B>(value) {{ let _class={stem}_class_sync(original);return Ok(original.java_original_reference().into()); }}
 {stem}_cast_failure(value)
}}
pub fn {stem}_cast_sync<B:JavaErasedObjectBorrow+?Sized>(value:&B)->Result<{sync},JavaException> {{
 if let Some(original)=java_erased_object_downcast_ref::<{sync},B>(value) {{ let _class={stem}_class_sync(original);return Ok(original.java_sync_original_reference()); }}
 // A positive Java member without synchronized storage is not a Java CCE.
 {stem}_cast_failure(value)
}}
fn {stem}_cast_failure<T,B:JavaErasedObjectBorrow+?Sized>(value:&B)->Result<T,JavaException> {{
 let actual=java_erased_any_class_known(value.java_erased_object_borrow()).unwrap_or_else(||panic!("unsupported coder cast: original runtime Class unknown"));
 if !java_runtime_class_is_assignable({owner:?},&actual.get_name()).unwrap_or_else(|error|panic!("unsupported coder cast: incomplete ancestry: {{:?}}",error)) {{ return Err(JavaException::new("ClassCastException",format!("cannot cast {{}} to {{}}",actual.get_name(),{owner:?}))); }}
 panic!("unsupported coder cast: original operation owner or synchronized domain proof missing")
}}
pub fn {stem}_is_instance<B:JavaErasedObjectBorrow+?Sized>(value:&B)->bool {{
 if java_erased_object_downcast_ref::<{local},B>(value).is_some() || java_erased_object_downcast_ref::<{sync},B>(value).is_some() {{ return true; }}
 let actual=java_erased_any_class_known(value.java_erased_object_borrow()).unwrap_or_else(||panic!("unsupported coder type test: original runtime Class unknown"));
 if !java_runtime_class_is_assignable({owner:?},&actual.get_name()).unwrap_or_else(|error|panic!("unsupported coder type test: incomplete ancestry: {{:?}}",error)) {{ return false; }}
 panic!("unsupported coder type test: positive member lacks original operation owner adapter")
}}
pub trait {stem}_TypeTest:JavaErasedObjectBorrow {{ fn {stem}_is_instance(&self)->bool {{ {stem}_is_instance(self) }} }}
impl<T:JavaErasedObjectBorrow+?Sized> {stem}_TypeTest for T {{}}
"#));
    out
}

#[cfg(test)]
#[path = "external_original_reference_charset_coder_contracts.rs"]
mod charset_coder_contracts;
