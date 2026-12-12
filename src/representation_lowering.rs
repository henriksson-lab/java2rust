#[path = "representation_phantom_interface_views.rs"]
mod phantom_interface_views;
#[path = "representation_parent_interface_forwarding.rs"]
mod parent_interface_forwarding;
pub(crate) use phantom_interface_views::{PhantomInterfaceViewPlan, phantom_interface_view_plan, phantom_interface_view_is_emittable};

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::emit::emit_type;
use crate::exception_lowering::exception_result_type;
use crate::exception_plan::{MethodExceptionPlan, ProgramExceptionPlan};
use crate::facts::FactSet;
use crate::java_ir::{
    Block, ConstructorDecl, Expr, FieldDecl, JavaType, Literal, Member, MethodDecl, Modifier,
    PrimitiveType, Program, Stmt, TypeDecl, TypeKind,
};
use crate::java_naming::rust_name_for_java_named_type;
use crate::representation::{ObjectRepresentation, RepresentationPlan};
use crate::rust_ir::{RustExpr, RustStmt, RustType};
use crate::signature::{ReceiverPlan, SignaturePlan};
use crate::slot_render::{
    rust_type_for_java_type_with_facts, rust_type_for_java_type_with_facts_and_representations,
    rust_type_for_slot_with_facts, rust_type_for_slot_with_facts_and_representations,
};
use crate::slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape};

/// Render an internal value cell for an already-proved Sync primitive state.
/// The caller owns Java/native/domain admission and the generated Rust name.
/// This helper exports no Java API and copies no anonymous object/header.
pub(crate) fn anonymous_sync_primitive_cell_support(rust_name: &str) -> String {
    format!(r#"struct {rust_name}<T: Copy> {{
    value: std::sync::Mutex<T>,
}}
impl<T: Copy> {rust_name}<T> {{
    fn new(value: T) -> Self {{ Self {{ value: std::sync::Mutex::new(value) }} }}
    fn get(&self) -> T {{
        let value = {{
            let guard = self.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard
        }};
        value
    }}
    fn set(&self, value: T) {{
        let mut guard = self.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = value;
    }}
}}
"#)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RepresentationTypeEmission {
    LowerAsConcreteStruct,
    RawRustItem(String),
}

/// Run representation lowering with memoized source-type declaration lookup.
///
/// Representation emission asks the same context-sensitive type questions
/// from many independently reusable helpers.  A lookup used to recursively
/// scan the entire support program every time, including rebuilding emitted
/// aliases for every declaration.  Keep the existing resolver as the single
/// source of truth, but remember its answer as an owned structural path for
/// the duration of one lowering operation.  Paths avoid retaining AST
/// references in thread-local state, and the scoped session prevents a reused
/// allocation address from confusing two different programs.
pub(crate) fn with_type_decl_lookup_session<R>(f: impl FnOnce() -> R) -> R {
    TYPE_DECL_LOOKUP_SESSION.with(|slot| {
        let previous = slot.replace(Some(TypeDeclLookupSession::default()));
        struct Restore<'a> {
            slot: &'a RefCell<Option<TypeDeclLookupSession>>,
            previous: Option<TypeDeclLookupSession>,
        }
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.slot.replace(self.previous.take());
            }
        }
        let _restore = Restore { slot, previous };
        f()
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TypeDeclPath {
    top_level: usize,
    nested_members: Vec<usize>,
}

#[derive(Debug, Default)]
struct ProgramTypeDeclLookupCache {
    unqualified: HashMap<String, Option<TypeDeclPath>>,
    owner_qualified: HashMap<String, HashMap<String, Option<TypeDeclPath>>>,
}

#[derive(Debug, Default)]
struct TypeDeclLookupSession {
    by_program_address: HashMap<usize, ProgramTypeDeclLookupCache>,
}

thread_local! {
    static TYPE_DECL_LOOKUP_SESSION: RefCell<Option<TypeDeclLookupSession>> = const {
        RefCell::new(None)
    };
}

#[cfg(test)]
thread_local! {
    static TYPE_DECL_LOOKUP_MISS_COUNT: std::cell::Cell<usize> = const {
        std::cell::Cell::new(0)
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TraitImplMethodFallbackPolicy {
    MissingImplementation,
    IncompatibleImplementation {
        error: TraitImplMethodCompatibilityError,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TraitImplMethodCompatibilityError {
    ReturnTypeMismatch,
    ParameterCountMismatch,
    ParameterTypeMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TraitImplMethodMessagePolicy {
    message: String,
}

pub(crate) fn source_class_bound_trait_name(type_name: &str) -> String {
    format!("{}Bound", rust_name_for_java_named_type(type_name))
}

impl TraitImplMethodMessagePolicy {
    fn compile_error_body(&self, signature: &str) -> String {
        format!(
            "{} {{ panic!({:?}); }}",
            signature.trim_end_matches(';'),
            self.message
        )
    }
}

#[cfg(test)]
pub(crate) fn type_emission_for_with_facts(
    representations: &RepresentationPlan,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
) -> RepresentationTypeEmission {
    type_emission_for_with_facts_and_exceptions(
        representations,
        ty,
        signatures,
        facts,
        &ProgramExceptionPlan::default(),
     &mut crate::runtime_support::FragmentBuilder::new(None))
}

fn type_emission_for_with_facts_and_exceptions(
    representations: &RepresentationPlan,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> RepresentationTypeEmission {
    runtime_fragments.transaction_value(|runtime_fragments| {

    let Some(representation) = representations.type_representation(&ty.name) else {
        return RepresentationTypeEmission::LowerAsConcreteStruct;
    };
    match representation.representation() {
        ObjectRepresentation::JvmReference => RepresentationTypeEmission::RawRustItem("compile_error!(\"JVM owner payload emission requires the JVM operation backend\");".into()),
        ObjectRepresentation::ConcreteStruct => RepresentationTypeEmission::LowerAsConcreteStruct,
        ObjectRepresentation::DynTrait { trait_name } => {
            RepresentationTypeEmission::RawRustItem(trait_item_for_type(
                ty,
                trait_name,
                signatures,
                facts,
                exceptions,
                representations,
                representations.storage_placement_for(&ty.name).sync(),
            ))
        }
        ObjectRepresentation::JavaEnum {
            enum_name,
            variants,
        } => {
            // Enum entry points are rendered directly as raw SOURCE items,
            // so the later typed-function guard pass cannot see them. Render
            // a typed guard here to preserve its runtime support dependency.
            let bootstrap_prefix = if facts.native_process_launch_profile.is_some() {
                let guard = RustStmt::Expr(crate::runtime_support::RuntimeNeeds::one(
                    crate::runtime_support::RuntimeNeed::NativeProcess).preserve(
                        crate::coercion::function_call_projection(
                            RustExpr::path(["java_native_process_bootstrap"]), Vec::new())));
                runtime_fragments.render_statements(&[guard], 0)
            } else { String::new() };
            let java_enum_name = ty
                .source_names
                .as_ref()
                .map(|names| names.canonical.as_str())
                .unwrap_or(enum_name);
            let labels = crate::constructor_plan::enum_constant_fields(ty)
                .map(|field| field.name.as_str())
                .collect::<Vec<_>>();
            let rust_enum_name = rust_name_for_java_named_type(enum_name);
            let variant_items = variants
                .iter()
                .map(|variant| format!("    {variant},"))
                .collect::<Vec<_>>()
                .join("\n");
            let values = variants
                .iter()
                .map(|variant| format!("Self::{variant}"))
                .collect::<Vec<_>>()
                .join(", ");
            let value_of_arms = variants
                .iter()
                .zip(&labels)
                .map(|(variant, label)| format!("            {label:?} => Ok(Self::{variant}),"))
                .collect::<Vec<_>>()
                .join("\n");
            let runtime_initialized =
                crate::constructor_plan::enum_requires_instance_initialization(ty);
            let values_body = if runtime_initialized {
                format!(
                    "{bootstrap_prefix}Self::__java_class_init(); if !Self::__java_values_ready() {{ std::panic::panic_any(JavaException::new(\"NullPointerException\", \"enum values not initialized\".to_string())); }} vec![{values}]"
                )
            } else {
                format!("{bootstrap_prefix}vec![{values}]")
            };
            let class_init_prefix = format!("{bootstrap_prefix}{}", if runtime_initialized {
                "        Self::__java_class_init();\n"
            } else { "" });
            let name_arms = variants
                .iter()
                .zip(&labels)
                .map(|(variant, label)| format!("            Self::{variant} => {label:?},"))
                .collect::<Vec<_>>()
                .join("\n");
            let ordinal_arms = variants
                .iter()
                .enumerate()
                .map(|(index, variant)| format!("            Self::{variant} => {index},"))
                .collect::<Vec<_>>()
                .join("\n");
            let default_impl = variants.first().map_or_else(String::new, |variant| {
                format!(
                    "\n\nimpl Default for {rust_enum_name} {{\n    fn default() -> Self {{ {bootstrap_prefix}Self::{variant} }}\n}}"
                )
            });
            let payload_accessors = java_enum_payload_accessor_methods(
                ty,
                variants,
                signatures,
                facts,
                representations,
             runtime_fragments);
            let checked_value_of = crate::java_naming::ENUM_VALUE_OF_RESULT_METHOD;
            // The source String ABI is unit-based. Keep native scalar callers
            // usable through JavaTextView without projecting Java input to UTF-8.
            let enum_name_lookup = if facts.java_string_identity_representation {
                let choices = variants
                    .iter()
                    .zip(&labels)
                    .map(|(variant, label)| {
                        format!(
                            "        if name.units() == {:?} {{ return Ok(Self::{variant}); }}",
                            label.encode_utf16().collect::<Vec<_>>()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    r#"    pub fn {checked_value_of}<T: JavaTextView>(name: T) -> Result<Self, JavaException> {{
{class_init_prefix}        let name = name.java_text_view();
{choices}
        let mut message = JavaUtf16::from_scalar({prefix:?});
        message.push_text(&name);
        Err(JavaException::new("IllegalArgumentException", JavaString::from_payload(message)))
    }}

    pub fn value_of<T: JavaTextView>(name: T) -> Self {{ {bootstrap_prefix}Self::{checked_value_of}(name).unwrap_or_else(|error| std::panic::panic_any(error)) }}

    pub fn __java_value_of_nullable_result(name: Option<&JavaString>) -> Result<Self, JavaException> {{
{class_init_prefix}        let name = name.ok_or_else(|| JavaException::new("NullPointerException", "Name is null".to_string()))?;
        Self::{checked_value_of}(name)
    }}

    #[allow(non_snake_case)]
    pub fn valueOf<T: JavaTextView>(name: T) -> Self {{ {bootstrap_prefix}Self::value_of(name) }}

"#,
                    prefix = format!("No enum constant {java_enum_name}.")
                )
            } else {
                format!(
                    "    pub fn {checked_value_of}<T: AsRef<str>>(name: T) -> Result<Self, JavaException> {{\n{class_init_prefix}        match name.as_ref() {{\n{value_of_arms}\n            other => Err(JavaException::new(\"IllegalArgumentException\", format!(\"No enum constant {{}}.{{}}\", {java_enum_name:?}, other))),\n        }}\n    }}\n\n    pub fn value_of<T: AsRef<str>>(name: T) -> Self {{ {bootstrap_prefix}Self::{checked_value_of}(name).unwrap_or_else(|error| std::panic::panic_any(error)) }}\n\n    pub fn __java_value_of_nullable_result(name: Option<&str>) -> Result<Self, JavaException> {{\n{class_init_prefix}        let name = name.ok_or_else(|| JavaException::new(\"NullPointerException\", \"Name is null\".to_string()))?;\n        Self::{checked_value_of}(name)\n    }}\n\n    #[allow(non_snake_case)]\n    pub fn valueOf<T: AsRef<str>>(name: T) -> Self {{ {bootstrap_prefix}Self::value_of(name) }}\n\n"
                )
            };
            let enum_compare_to = crate::stdlib::java_enum_compare_to_method();
            let binary_name = crate::java_naming::source_binary_class_name(ty, None);
            let identity_count = variants.len();
            let mut anonymous_index = 0;
            let runtime_classes = variants
                .iter()
                .zip(crate::constructor_plan::enum_constant_fields(ty))
                .map(|(variant, field)| {
                    let class_name =
                        if matches!(&field.initializer, Some(Expr::New { body: Some(_), .. })) {
                            anonymous_index += 1;
                            format!("{binary_name}${anonymous_index}")
                        } else {
                            binary_name.clone()
                        };
                    (variant, class_name)
                })
                .collect::<Vec<_>>();
            let runtime_class_arms = runtime_classes
                .iter()
                .map(|(variant, class_name)| {
                    let factory = if class_name == &binary_name {
                        ".with_enum_metadata::<Self>()"
                    } else {
                        ""
                    };
                    format!("Self::{variant} => JavaClass::literal({class_name:?}){factory},")
                })
                .collect::<Vec<_>>()
                .join("\n");
            let reference_class_arms = runtime_classes
                .iter()
                .map(|(variant, class_name)| format!("Self::{variant} => {class_name:?},"))
                .collect::<Vec<_>>()
                .join("\n");
            let has_constant_display_override = crate::constructor_plan::enum_constant_fields(ty).any(|field| {
                matches!(&field.initializer, Some(Expr::New { body: Some(members), .. })
                    if members.iter().any(|member| matches!(member, Member::Method(method)
                        if crate::java_signature::source_method_rust_name(method) == "to_string" && method.params.is_empty())))
            });
            let enum_display = if has_constant_display_override {
                "Err(JavaException::new(\"UnsupportedOperationException\", \"Source enum constant-specific toString dispatch requires a selected override\"))".to_string()
            } else if let Some(method) = ty.members.iter().find_map(|member| match member {
                Member::Method(method)
                    if !method.modifiers.contains(&Modifier::Static)
                        && method.params.is_empty()
                        && crate::java_signature::source_method_rust_name(method)
                            == "to_string" =>
                {
                    Some(method)
                }
                _ => None,
            }) {
                let mut call = format!("{rust_enum_name}::to_string(self)");
                if exceptions.method_plan(ty, method).wrap_returns_in_result() {
                    call.push('?');
                }
                if signatures
                    .method_signature(ty, method)
                    .and_then(|signature| signature.return_shape())
                    .is_some_and(|shape| shape.optional_element_type().is_some())
                {
                    format!("Ok({call})")
                } else {
                    format!("Ok(Some({call}))")
                }
            } else {
                "Ok(Some(java_enum_name_string(self.name())))".to_string()
            };
            let reflection_values = format!(
                "{bootstrap_prefix}{}{}Some(vec![{values}])",
                if crate::class_initialization::requires_initialization(ty) {
                    "Self::__java_class_init(); "
                } else {
                    ""
                },
                if runtime_initialized {
                    "if !Self::__java_values_ready() { return None; } "
                } else {
                    ""
                }
            );
            let source_enum_reference_impl = format!(
                r#"
impl JavaSourceEnum for {rust_enum_name} {{
    fn java_enum_declaring_class_name() -> &'static str {{ {binary_name:?} }}
    fn java_enum_runtime_class_name(&self) -> &'static str {{ match self {{ {reference_class_arms} }} }}
    fn java_enum_from_ordinal(ordinal: i32) -> Self {{ {bootstrap_prefix}match ordinal {{ {reference_ordinal_arms} _ => panic!("invalid canonical source enum ordinal"), }} }}
    fn java_enum_reflection_values() -> Option<Vec<Self>> {{ {reflection_values} }}
    fn java_enum_to_string_result(&self) -> Result<Option<JavaLogicalString>, JavaException> {{ {enum_display} }}
}}
"#,
                reference_ordinal_arms = variants
                    .iter()
                    .enumerate()
                    .map(|(ordinal, variant)| format!("{ordinal} => Self::{variant},"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            let enum_object_methods = format!(
                r#"
    pub fn get_declaring_class(&self) -> JavaClass<Self> {{ {bootstrap_prefix}JavaClass::literal({binary_name:?}).with_enum_metadata::<Self>() }}
    pub fn get_class(&self) -> JavaClass<Self> {{ {bootstrap_prefix}match self {{ {runtime_class_arms} }} }}
    pub fn hash_code(&self) -> i32 {{ {bootstrap_prefix}JavaReferenceIdentity::java_reference_identity(self) as usize as i32 }}
"#
            );
            let enum_object_protocols = format!(
                r#"
impl JavaReferenceIdentity for {rust_enum_name} {{
    fn java_reference_identity(&self) -> *const () {{
        // Addressable, non-mergeable singleton tokens survive copies/erasure.
        static IDENTITIES: [std::sync::atomic::AtomicU8; {identity_count}] =
            [const {{ std::sync::atomic::AtomicU8::new(0) }}; {identity_count}];
        &IDENTITIES[self.ordinal() as usize] as *const _ as *const ()
    }}
}}
impl JavaMapKey for {rust_enum_name} {{
    fn java_map_key_eq(&self, other: &Self) -> bool {{ self == other }}
    fn java_map_key_identity_eq(&self, other: &Self) -> bool {{ self == other }}
}}
impl JavaHashCode for {rust_enum_name} {{
    fn java_hash_code_result(&self) -> Result<i32, JavaException> {{
        Ok(self.hash_code())
    }}
}}
impl JavaObjectEquals for {rust_enum_name} {{
    fn java_object_equals_result(&self, other: Option<&dyn std::any::Any>) -> Result<bool, JavaException> {{
        Ok(other.and_then(|value| value.downcast_ref::<Self>()).is_some_and(|value| self == value))
    }}
}}
"#
            );
            let enum_item = format!(
                "#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]\npub enum {rust_enum_name} {{\n{variant_items}\n}}\n{default_impl}\n\nimpl {rust_enum_name} {{\n    pub fn values() -> Vec<Self> {{ {values_body} }}\n\n{enum_name_lookup}    pub fn name(&self) -> &'static str {{\n{bootstrap_prefix}        match self {{\n{name_arms}\n        }}\n    }}\n\n    pub fn ordinal(&self) -> i32 {{\n{bootstrap_prefix}        match self {{\n{ordinal_arms}\n        }}\n    }}\n\n{enum_compare_to}{payload_accessors}\n}}\n\nimpl std::fmt::Display for {rust_enum_name} {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        write!(f, \"{{}}\", self.name())\n    }}\n}}"
            );
            let enum_item = format!(
                "{enum_item}\nimpl {rust_enum_name} {{\n{enum_object_methods}\n}}\n{enum_object_protocols}\n{source_enum_reference_impl}"
            );
            RepresentationTypeEmission::RawRustItem(format!(
                "{enum_item}\n\nimpl JavaAppendValue for {rust_enum_name} {{\n    fn into_java_append_string(self) -> JavaUtf16 {{ self.name().to_string().into() }}\n}}\n\nimpl JavaAppendValue for &{rust_enum_name} {{\n    fn into_java_append_string(self) -> JavaUtf16 {{ self.name().to_string().into() }}\n}}\n\nimpl JavaEnum for {rust_enum_name} {{\n    fn values() -> Vec<Self> {{ {rust_enum_name}::values() }}\n    fn ordinal(&self) -> i32 {{ {rust_enum_name}::ordinal(self) }}\n    fn name(&self) -> &'static str {{ {rust_enum_name}::name(self) }}\n}}"
            ))
        }
        ObjectRepresentation::ClosedEnum {
            enum_name,
            variants,
        } => RepresentationTypeEmission::RawRustItem(closed_enum_carrier_item(
            enum_name, variants, facts,
        )),
        ObjectRepresentation::SourceHierarchyCarrier { .. } => {
            RepresentationTypeEmission::LowerAsConcreteStruct
        }
        ObjectRepresentation::ErasedObject => RepresentationTypeEmission::RawRustItem(format!(
            "pub type {} = Box<dyn std::any::Any>;",
            rust_name_for_java_named_type(&ty.name)
        )),
    }

    })
}

pub(crate) fn source_hierarchy_carrier_item_for_type(
    representations: &RepresentationPlan,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    support_program: &Program,
    analysis: Option<crate::callable_analysis::CallableAnalysis<'_>>,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    let representation = representations.type_representation(&ty.name)?;
    let ObjectRepresentation::SourceHierarchyCarrier {
        carrier_name,
        variants,
    } = representation.representation()
    else {
        return None;
    };
    let virtual_dispatch_trait = representations
        .anonymous_class_base_requires_virtual_carrier(&ty.name)
        .then(|| source_hierarchy_virtual_dispatch_trait_name(&ty.name));
    Some(source_hierarchy_carrier_item(
        carrier_name,
        variants,
        representations,
        facts,
        signatures,
        exceptions,
        ty,
        support_program,
        virtual_dispatch_trait.as_deref(),
        analysis,
     runtime_fragments))

    })
}

/// The object-safe surface an anonymous subclass uses when it occupies a
/// source-class carrier.  It is emitted independently of the carrier enum so
/// the eventual anonymous payload and ordinary named variants have one ABI.
pub(crate) fn source_hierarchy_virtual_dispatch_trait_item_for_type(
    representations: &RepresentationPlan,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    support_program: &Program,
    analysis: Option<crate::callable_analysis::CallableAnalysis<'_>>,
) -> Option<String> {
    if ty.kind != TypeKind::Class
        || !representations.anonymous_class_base_requires_virtual_carrier(&ty.name)
    {
        return None;
    }
    let trait_name = source_hierarchy_virtual_dispatch_trait_name(&ty.name);
    let carrier_variants = representations
        .type_representation(&ty.name)
        .and_then(|representation| match representation.representation() {
            ObjectRepresentation::SourceHierarchyCarrier { variants, .. } => {
                Some(variants.as_slice())
            }
            _ => None,
        })
        .unwrap_or(&[]);
    let methods = ty
        .members
        .iter()
        .filter_map(|member| {
            let Member::Method(method) = member else {
                return None;
            };
            source_hierarchy_virtual_dispatch_method_signature(
                ty,
                method,
                carrier_variants,
                support_program,
                signatures,
                facts,
                representations,
                exceptions.method_plan(ty, method),
                analysis,
            )
        })
        .chain(
            crate::inherited_members::inherited_instance_method_refs_for_type(ty, support_program)
                .into_iter()
                .filter_map(|inherited| {
                    source_hierarchy_virtual_dispatch_method_signature(
                        ty,
                        inherited.method(),
                        carrier_variants,
                        support_program,
                        signatures,
                        facts,
                        representations,
                        exceptions.method_plan(inherited.declaring_ty(), inherited.method()),
                        analysis,
                    )
                }),
        )
        .collect::<Vec<_>>();
    let field_getters = ty
        .members
        .iter()
        .filter_map(|member| {
            let Member::Field(field) = member else {
                return None;
            };
            (!field.modifiers.contains(&Modifier::Static)).then(|| {
                let getter = source_hierarchy_virtual_dispatch_field_getter_name(ty, &field.name, support_program);
                let return_ty = emit_type(&source_hierarchy_virtual_dispatch_field_type(
                    ty, field, signatures, facts, representations,
                ));
                format!("    fn {getter}(&self) -> {return_ty};")
            })
        })
        .collect::<Vec<_>>();
    let clone_trait_name = format!("{trait_name}Clone");
    let mut items = methods;
    items.extend(field_getters);
    Some(format!(
        "pub trait {clone_trait_name} {{\n    fn clone_box(&self) -> Box<dyn {trait_name}>;\n}}\n\nimpl<T> {clone_trait_name} for T\nwhere\n    T: {trait_name} + Clone + 'static,\n{{\n    fn clone_box(&self) -> Box<dyn {trait_name}> {{ Box::new(std::clone::Clone::clone(self)) }}\n}}\n\nimpl Clone for Box<dyn {trait_name}> {{\n    fn clone(&self) -> Self {{ self.clone_box() }}\n}}\n\npub trait {trait_name}: {clone_trait_name} + std::fmt::Display {{\n{}\n}}",
        items.join("\n"),
    ))
}

pub(crate) fn source_hierarchy_virtual_dispatch_trait_name(type_name: &str) -> String {
    format!(
        "{}AnonymousDispatch",
        rust_name_for_java_named_type(type_name)
    )
}

/// Field accessors share Rust's method namespace with real Java methods.
/// Allocate the whole visible field surface together, using emitted source
/// method names as reservations; Java's separate field namespace stays intact.
fn source_hierarchy_field_getter_names(
    ty: &TypeDecl, program: &Program, virtual_dispatch: bool,
) -> HashMap<String, String> {
    let mut occupied = HashSet::new();
    let mut pending = vec![ty];
    let mut seen_owners = HashSet::new();
    while let Some(owner) = pending.pop() {
        if !seen_owners.insert(owner.name.clone()) { continue; }
        for method in owner.members.iter().filter_map(|member| match member {
            Member::Method(method) => Some(method), _ => None,
        }) {
            occupied.insert(method.name.clone());
            occupied.insert(method.rust_name.as_deref().unwrap_or(&method.name).to_string());
        }
        // Static-only ancestors must participate too: instance-method
        // inventories alone omit exactly those owners.
        for parent in owner.extends.iter().chain(owner.implements.iter()) {
            if let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(parent)
                && let Some(parent) = find_type_decl_for_owner_context(program, &owner.name, &name)
            { pending.push(parent); }
        }
    }
    let mut fields = ty.members.iter().filter_map(|member| match member {
        Member::Field(field) if !field.modifiers.contains(&Modifier::Static) =>
            Some(crate::java_naming::source_instance_field_rust_name(ty, &field.name)),
        _ => None,
    }).collect::<Vec<_>>();
    fields.extend(crate::inherited_members::inherited_instance_field_refs_for_type(ty, program)
        .into_iter().map(|entry|
            crate::inherited_members::inherited_instance_field_rust_name_for_type_in_programs(
                ty, &entry, &[program])));
    fields.sort();
    fields.dedup();
    // Existing setters are a separate generated method surface. Reserving
    // them also prevents one field's getter from occupying another's setter.
    for name in &fields {
        occupied.insert(source_hierarchy_carrier_field_setter_name(name));
    }
    occupied.extend(["__java_clone_to_any", "java_identity_eq", "get_class",
        "__java_reference_identity", "clone_box", "clone_any", "as_any"]
        .into_iter().map(str::to_string));
    let source_methods = occupied.clone();
    // A compatibility getter cannot steal another field's original public
    // name, even when that field is visited later in sorted order.
    occupied.extend(fields.iter().cloned());
    let mut public = HashMap::new();
    for storage in &fields {
        let getter = if !source_methods.contains(storage) {
            storage.clone()
        } else {
            let mut getter = format!("__java_field_{}", storage.trim_start_matches("r#"));
            while occupied.contains(&getter) { getter.push('_'); }
            getter
        };
        occupied.insert(getter.clone());
        public.insert(storage.clone(), getter);
    }
    if !virtual_dispatch { return public; }
    let mut names = HashMap::new();
    for storage in fields {
        let mut getter = format!("__java_field_{}", storage.trim_start_matches("r#"));
        while occupied.contains(&getter) { getter.push('_'); }
        occupied.insert(getter.clone());
        names.insert(storage, getter);
    }
    names
}

pub(crate) fn source_hierarchy_virtual_dispatch_field_getter_name(
    owner: &TypeDecl, field_name: &str, program: &Program,
) -> String {
    let storage = source_hierarchy_carrier_field_storage_name(
        owner, SourceCarrierFieldName::Java(field_name), program,
    ).expect("virtual field getter requires a current source field");
    source_hierarchy_field_getter_names(owner, program, true).remove(&storage)
        .expect("visible field must have one allocated getter")
}

/// The virtual getter copies a genuine named declaration's solved storage
/// value. Syntax alone does not retain its nullable/interface/header ABI.
/// Anonymous own fields have a separate adapter contract, not this owner key.
pub(crate) fn source_hierarchy_virtual_dispatch_field_type(
    owner: &TypeDecl,
    field: &FieldDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> RustType {
    rust_type_for_slot_with_facts_and_representations(
        &signatures.required_declared_field_shape(owner, field), facts, representations,
    )
}

pub(crate) fn source_hierarchy_carrier_field_setter_name(field_name: &str) -> String {
    format!(
        "__java_set_field_{}",
        crate::parser::to_snake_case(field_name)
    )
}

/// One authority for setter existence and its receiver mode. Value payloads
/// need an exclusive carrier borrow; shared mutable payloads use their guard.
/// A shared immutable/unsupported payload cannot expose a write operation.
pub(crate) fn source_hierarchy_carrier_field_setter_mutable(
    representations: &RepresentationPlan,
    variants: &[String],
) -> Option<bool> {
    let mut needs_mutable_carrier = false;
    for variant in variants {
        let placement = storage_placement_for_emitted_type_name(representations, variant);
        if placement.shared() {
            if !placement.interior_mutable() || !placement.is_implemented() {
                return None;
            }
        } else {
            needs_mutable_carrier = true;
        }
    }
    Some(needs_mutable_carrier)
}

fn source_hierarchy_virtual_dispatch_method_signature(
    owner: &TypeDecl,
    method: &MethodDecl,
    variants: &[String],
    support_program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
    exceptions: MethodExceptionPlan,
    analysis: Option<crate::callable_analysis::CallableAnalysis<'_>>,
) -> Option<String> {
    if method.modifiers.contains(&Modifier::Static) || !method.type_params.is_empty() {
        return None;
    }
    let rust_name = rust_identifier_token(&crate::java_signature::source_method_rust_name(method));
    let params = method
        .params
        .iter()
        .enumerate()
        .map(|(index, param)| {
            let name = rust_identifier_token(&crate::parser::to_snake_case(&param.name));
            let ty = source_hierarchy_virtual_param_type(
                owner,
                method,
                index,
                variants,
                support_program,
                signatures,
                facts,
                representations,
                analysis,
            );
            format!(", {name}: {ty}")
        })
        .collect::<String>();
    let return_ty = source_hierarchy_virtual_return_type(
        owner,
        method,
        signatures,
        facts,
        representations,
        exceptions,
    );
    Some(format!("    fn {rust_name}(&self{params}) -> {return_ty};"))
}

/// Borrowed source parameters must use the solved source-method ABI at the
/// virtual carrier boundary. Primitive arrays may be `&[T]` or `&mut [T]`,
/// while ordinary Java strings are often `&str` rather than owned `String`.
pub(crate) fn source_hierarchy_virtual_param_type(
    owner: &TypeDecl,
    method: &MethodDecl,
    index: usize,
    variants: &[String],
    support_program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
    analysis: Option<crate::callable_analysis::CallableAnalysis<'_>>,
) -> String {
    let shape = source_hierarchy_virtual_param_shape(
        owner,
        method,
        index,
        variants,
        support_program,
        signatures,
        representations,
    );
    let callback_shape = shape
        .clone()
        .unwrap_or_else(|| RustSlotShape::for_storage(method.params[index].ty.clone()));
    if let Some(ty) = crate::item_assembly::source_method_callback_param_type(
        owner,
        method,
        index,
        &callback_shape,
        signatures,
        facts,
        Some(representations),
        false,
        analysis,
    ) {
        return emit_type(&ty);
    }
    if let Some(shape) = shape {
        return emit_type(
            &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                &shape,
                facts,
                representations,
            ),
        );
    }
    let ty = &method.params[index].ty;
    if let JavaType::Array(element) = ty
        && matches!(element.as_ref(), JavaType::Primitive(_))
    {
        return format!(
            "&[{}]",
            emit_type(&rust_type_for_java_type_with_facts(element, facts))
        );
    }
    emit_type(&rust_type_for_java_type_with_facts(ty, facts))
}

fn source_hierarchy_virtual_param_shape(
    owner: &TypeDecl,
    method: &MethodDecl,
    index: usize,
    variants: &[String],
    support_program: &Program,
    signatures: &SignaturePlan,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    if let Some(shape) = source_hierarchy_anonymous_varargs_param_shape(
        owner,
        method,
        index,
        signatures,
        representations,
    ) {
        return Some(shape);
    }
    // The carrier is the virtual-call boundary for every concrete payload.
    // Prefer the payload ABI when all implementations agree. This is more
    // authoritative than a separately solved declaration ABI (which can be
    // more nullable or borrowed for an abstract/inherited declaration), and
    // avoids impossible conversions such as `Option<&T>` -> `Rc<T>` in a
    // dispatch arm. If implementations disagree, retain the declaration ABI.
    // A package summary can contain a qualified copy of the current source
    // declaration. The carrier may be discovered through that copy, while
    // its payload is the declaration actually emitted in this module. Derive
    // the boundary from that payload contract first so both sides consult the
    // same signature-plan entry.
    if let Some((payload_owner, payload_method)) = variants.first().and_then(|variant| {
        emitted_carrier_payload_type(support_program, variant).and_then(|payload_owner| {
            implementing_method_candidates_in_hierarchy(payload_owner, method, support_program)
                .into_iter()
                .find(|(_, candidate)| {
                    candidate.name == method.name
                        && crate::java_signature::erased_param_types(&candidate.params)
                            == crate::java_signature::erased_param_types(&method.params)
                })
        })
    }) {
        let forwarding_owner = trait_impl_forwarding_owner_for_inherited_source_method(
            emitted_carrier_payload_type(support_program, &variants[0])
                .expect("carrier payload resolved above"),
            payload_owner,
            payload_method,
        );
        if let Some(param) = signatures
            .method_signature(forwarding_owner, payload_method)
            .or_else(|| signatures.method_signature(payload_owner, payload_method))
            .and_then(|signature| signature.params().get(index))
        {
            let shape = crate::lower::emitted_source_method_param_shape(
                payload_method,
                &payload_method.params[index],
                &forwarding_owner.name,
                param.shape(),
                representations,
            );
            return Some(shape);
        }
    }

    let implementation_shapes = variants
        .iter()
        .filter_map(|variant| {
            let variant_ty =
                find_type_decl_for_owner_context(support_program, &owner.name, variant)?;
            let (implementation_owner, implementation_method) =
                implementing_method_candidates_in_hierarchy(variant_ty, method, support_program)
                    .into_iter()
                    .find(|(_, candidate)| {
                        trait_impl_method_compatibility_error(method, candidate).is_none()
                    })?;
            // Inherited concrete methods are emitted on the payload type, so
            // query the same forwarding owner used by trait emission. Looking
            // only at the declaring owner can select its independently solved
            // ABI rather than the ABI the match arm actually invokes.
            let forwarding_owner = trait_impl_forwarding_owner_for_inherited_source_method(
                variant_ty,
                implementation_owner,
                implementation_method,
            );
            let signature = signatures
                .method_signature(forwarding_owner, implementation_method)
                .or_else(|| {
                    signatures.method_signature(implementation_owner, implementation_method)
                })?;
            signature.params().get(index).map(|param| {
                crate::lower::emitted_source_method_param_shape(
                    implementation_method,
                    &implementation_method.params[index],
                    &forwarding_owner.name,
                    param.shape(),
                    representations,
                )
            })
        })
        .collect::<Vec<_>>();
    if let Some(first) = implementation_shapes.first()
        && implementation_shapes.iter().all(|shape| shape == first)
    {
        return Some(first.clone());
    }
    if let Some(plan) = signatures.method_param_plans(owner, method)
        && let Some(param) = plan.get(index)
    {
        return Some(param.shape().clone());
    }
    None
}

/// A shared primitive varargs array already owns a Java reference carrier.
/// The virtual boundary uses the declaration's array slot and passes its
/// handle by value. Concrete payloads may borrow that handle for the call.
pub(crate) fn source_hierarchy_anonymous_varargs_param_shape(
    owner: &TypeDecl,
    method: &MethodDecl,
    index: usize,
    signatures: &SignaturePlan,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    let parameter = method.params.get(index)?;
    if !parameter.is_varargs()
        || !matches!(&parameter.ty, JavaType::Array(element) if matches!(element.as_ref(), JavaType::Primitive(_)))
        || !representations.anonymous_class_base_requires_virtual_carrier(&owner.name)
    {
        return None;
    }
    let slot = signatures.method_param_plans(owner, method)?.get(index)?.shape();
    if !slot.native_allocation.shared()
        || !slot.native_allocation.is_implemented()
        || slot.view != ViewShape::Native
        || slot.dispatch != DispatchShape::Concrete
    {
        return None;
    }
    let mut slot = slot.clone();
    slot.ownership = OwnershipShape::Owned;
    Some(slot)
}

/// Locate the declaration whose Rust name is the carrier payload name.
///
/// When both the active compilation unit and a package-qualified summary copy
/// are present they intentionally erase to the same Rust identifier. The
/// active declaration has the shortest source identity (`Outer.Inner` rather
/// than `pkg.Outer.Inner`), which is also the identity used by ordinary item
/// emission in the focused-package pipeline.
fn emitted_carrier_payload_type<'a>(program: &'a Program, variant: &str) -> Option<&'a TypeDecl> {
    emitted_carrier_payload_types(program, variant)
        .into_iter()
        .min_by_key(|ty| {
            (
                ty.name.matches('.').count(),
                ty.name.len(),
                ty.name.as_str(),
            )
        })
}

/// All source declarations that erase to one carrier payload.
///
/// Focused-package translation intentionally carries both the declaration
/// being emitted and package-qualified analysis copies.  Representation and
/// field layout use the emitted declaration selected above, but callable
/// contracts must be allowed to consult every copy: a compact emitted summary
/// can omit a generic bound that is retained by the package declaration.
fn emitted_carrier_payload_types<'a>(program: &'a Program, variant: &str) -> Vec<&'a TypeDecl> {
    fn collect<'a>(ty: &'a TypeDecl, variant: &str, matches: &mut Vec<&'a TypeDecl>) {
        if crate::item_assembly::rust_use_name_for_source_type(ty) == variant
            || rust_name_for_java_named_type(&ty.name) == variant
        {
            matches.push(ty);
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                collect(nested, variant, matches);
            }
        }
    }

    let mut matches = Vec::new();
    for ty in &program.types {
        collect(ty, variant, &mut matches);
    }
    matches
}

pub(crate) fn source_hierarchy_virtual_return_type(
    owner: &TypeDecl,
    method: &MethodDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
    exceptions: MethodExceptionPlan,
) -> String {
    let ty = signatures
        .method_return_shape(owner, method)
        .map(|shape| {
            rust_type_for_slot_with_facts_and_representations(&shape, facts, representations)
        })
        .unwrap_or_else(|| {
            rust_type_for_java_type_with_facts_and_representations(
                &method.return_type,
                facts,
                representations,
            )
        });
    emit_type(&if exceptions.wrap_returns_in_result() {
        exception_result_type(ty)
    } else {
        ty
    })
}

fn closed_enum_carrier_item(enum_name: &str, variants: &[String], facts: &FactSet) -> String {
    carrier_enum_item("#[derive(Clone, PartialEq)]", enum_name, variants, facts)
}

fn closed_enum_carrier_item_for_program(
    enum_name: &str,
    variants: &[String],
    facts: &FactSet,
    program: &Program,
    owner: &TypeDecl,
) -> String {
    let variants = variants
        .iter()
        .map(|variant| {
            let emitted_name = emitted_carrier_variant_payload_name(program, &owner.name, variant);
            let placement = facts.storage_placement_for(variant);
            let payload = if placement.shared() && placement.is_implemented() {
                placement.wrap(emitted_name)
            } else {
                emitted_name
            };
            format!("    {variant}({payload}),")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let factories = variants
        .lines()
        .filter_map(|line| {
            let line = line.trim().trim_end_matches(',');
            let (variant, payload) = line.split_once('(')?;
            let payload = payload.strip_suffix(')')?;
            let constructor = closed_enum_payload_constructor_name(variant);
            Some(format!(
                "pub fn {constructor}(value: {payload}) -> Self {{ Self::{variant}(value) }}"
            ))
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "#[derive(Clone, PartialEq)]\npub enum {enum_name} {{\n{variants}\n}}\nimpl {enum_name} {{ {factories} }}"
    )
}

fn source_hierarchy_carrier_item(
    enum_name: &str,
    variants: &[String],
    representations: &RepresentationPlan,
    facts: &FactSet,
    signatures: &SignaturePlan,
    exceptions: &ProgramExceptionPlan,
    ty: &TypeDecl,
    support_program: &Program,
    virtual_dispatch_trait: Option<&str>,
    analysis: Option<crate::callable_analysis::CallableAnalysis<'_>>,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> String {
    runtime_fragments.transaction_value(|runtime_fragments| {

    let anonymous_sync =
        virtual_dispatch_trait.is_some() && representations.storage_placement_for(&ty.name).sync();
    let mut item = source_hierarchy_carrier_enum_item(
        enum_name,
        variants,
        representations,
        ty,
        support_program,
        virtual_dispatch_trait,
        anonymous_sync,
        facts,
    );
    if let Some(default_impl) = source_hierarchy_carrier_placeholder_default_impl(
        enum_name,
        variants,
        representations,
        ty,
        support_program,
     runtime_fragments) {
        item.push_str("\n\n");
        item.push_str(&default_impl);
    }
    item.push_str("\n\n");
    item.push_str(&source_hierarchy_carrier_display_impl(
        enum_name,
        variants,
        representations,
        ty,
        support_program,
        virtual_dispatch_trait.is_some(),
        anonymous_sync,
    ));
    if virtual_dispatch_trait.is_none() {
        // An anonymous dispatch trait currently has only its infallible fmt
        // surface. Do not pretend that proves a checked Java Object slot.
        let mut arms = Vec::new();
        let mut bounds = Vec::new();
        for variant in variants {
            let payload = emitted_carrier_variant_payload_name(support_program, &ty.name, variant);
            let physical =
                source_hierarchy_carrier_variant_payload_type(variant, &payload, representations);
            bounds.push(format!("{physical}: JavaObjectDisplay"));
            arms.push(format!(
                "Self::{variant}(value, ..) => JavaObjectDisplay::java_object_display_result(value),"
            ));
        }
        arms.extend(source_hierarchy_type_marker_arm(
            variants,
            !ty.type_params.is_empty(),
        ));
        let clause = if bounds.is_empty() {
            String::new()
        } else {
            format!(" where {}", bounds.join(", "))
        };
        item.push_str(&format!("\n{} JavaArraysDeepToStringElement for {}{clause} {{\n    fn java_arrays_deep_to_string(&self) -> JavaLogicalString {{ JavaArraysDeepToStringElement::java_object_display_result(self).unwrap_or_else(|error| panic!(\"uncaught Java exception: {{:?}}\", error)) }}\n    fn java_object_display_result(&self) -> Result<JavaLogicalString, JavaException> {{ match self {{ {} }} }}\n}}",
            source_hierarchy_carrier_impl_prefix(ty, support_program, representations),
            source_hierarchy_carrier_use_name(enum_name, ty), arms.join("\n")));
    }
    let mut impl_members = Vec::new();
    let erased_reference = source_hierarchy_erased_reference_expression(
        variants,
        virtual_dispatch_trait.is_some(),
        "self",
        true,
        !ty.type_params.is_empty(),
    );
    impl_members.push(format!("    pub fn __java_clone_to_any(&self) -> Box<dyn std::any::Any> where Self: 'static {{\n        {erased_reference}\n    }}"));
    impl_members.extend(source_hierarchy_carrier_field_accessors(
        variants,
        representations,
        facts,
        signatures,
        ty,
        support_program,
        virtual_dispatch_trait.is_some(),
        anonymous_sync,
    ));
    impl_members.extend(source_hierarchy_carrier_forwarding_methods(
        enum_name,
        variants,
        representations,
        facts,
        signatures,
        exceptions,
        ty,
        support_program,
        virtual_dispatch_trait,
        anonymous_sync,
        analysis,
     runtime_fragments));
    impl_members.push(source_hierarchy_carrier_identity_method(
        variants,
        representations,
        virtual_dispatch_trait.is_some(),
        anonymous_sync,
    ));
    if virtual_dispatch_trait.is_none() {
        impl_members.push(source_hierarchy_carrier_runtime_class_method(
            variants,
            support_program,
            !ty.type_params.is_empty(),
        ));
    }
    if !impl_members.is_empty() {
        item.push_str("\n\n");
        let impl_target =
            source_hierarchy_carrier_impl_target(enum_name, ty, support_program, representations);
        item.push_str(&format!(
            "{impl_target} {{\n{}\n}}",
            impl_members.join("\n\n")
        ));
    }
    item.push_str("\n\n");
    if virtual_dispatch_trait.is_none() {
        item.push_str(&source_hierarchy_carrier_reference_conversions(
            enum_name, variants, ty, support_program, facts, representations,
        ));
    }
    let identity_arms = variants
        .iter()
        .map(|variant| {
            let placement = storage_placement_for_emitted_type_name(representations, variant);
            let identity = if placement.shared() && placement.is_implemented() {
                let handle = if placement.sync() {
                    "std::sync::Arc"
                } else {
                    "std::rc::Rc"
                };
                format!("{handle}::as_ptr(value) as *const ()")
            } else {
                "std::ptr::from_ref(value) as *const ()".to_string()
            };
            format!("            Self::{variant}(value, ..) => {identity},")
        })
        .chain(virtual_dispatch_trait.is_some().then(|| {
            let handle = if anonymous_sync {
                "std::sync::Arc"
            } else {
                "std::rc::Rc"
            };
            format!("            Self::Anonymous(value) => {handle}::as_ptr(value) as *const (),")
        }))
        .chain(source_hierarchy_type_marker_arm(
            variants,
            !ty.type_params.is_empty(),
        ))
        .collect::<Vec<_>>()
        .join("\n");
    item.push_str(&format!(
        "{} JavaReferenceIdentity for {} {{\n    fn java_reference_identity(&self) -> *const () {{\n        match self {{\n{identity_arms}\n        }}\n    }}\n}}\n\n",
        source_hierarchy_carrier_impl_prefix(ty, support_program, representations),
        source_hierarchy_carrier_use_name(enum_name, ty),
    ));
    item.push_str(&source_hierarchy_carrier_java_map_key_impl(
        enum_name,
        variants,
        facts,
        exceptions,
        signatures,
        ty,
        support_program,
        representations,
        virtual_dispatch_trait.is_some(),
    ));
    if source_hierarchy_hash_protocol_is_supported(
        variants,
        support_program,
        facts,
        representations,
        signatures,
        virtual_dispatch_trait.is_some(),
    ) {
        item.push_str(&source_hierarchy_carrier_java_hash_impl(
            enum_name,
            variants,
            ty,
            support_program,
            facts,
            representations,
            signatures,
        ));
    }
    if let Some(tree_key_impl) = source_hierarchy_carrier_java_tree_key_impl(
        enum_name,
        variants,
        facts,
        exceptions,
        signatures,
        ty,
        support_program,
        representations,
        virtual_dispatch_trait.is_some(),
    ) {
        item.push_str("\n\n");
        item.push_str(&tree_key_impl);
    }
    item.push_str("\n\n");
    item.push_str(&source_hierarchy_carrier_java_append_value_impls(
        enum_name,
        ty,
        support_program,
        representations,
    ));
    for bound_impl in source_hierarchy_carrier_class_bound_trait_impls(
        enum_name,
        ty,
        support_program,
        signatures,
        facts,
        exceptions,
        representations,
    ) {
        item.push_str("\n\n");
        item.push_str(&bound_impl);
    }
    item

    })
}

fn source_hierarchy_carrier_java_append_value_impls(
    enum_name: &str,
    owner: &TypeDecl,
    program: &Program,
    representations: &RepresentationPlan,
) -> String {
    let impl_prefix = source_hierarchy_carrier_impl_prefix(owner, program, representations);
    let use_name = source_hierarchy_carrier_use_name(enum_name, owner);
    format!(
        "{impl_prefix} JavaAppendValue for {use_name} where {use_name}: std::fmt::Display {{\n    fn into_java_append_string(self) -> JavaUtf16 {{ format!(\"{{}}\", self).into() }}\n}}\n\n{impl_prefix} JavaAppendValue for &{use_name} where {use_name}: std::fmt::Display {{\n    fn into_java_append_string(self) -> JavaUtf16 {{ format!(\"{{}}\", self).into() }}\n}}"
    )
}

/// A source hierarchy carrier is the canonical value representation of its
/// Java root, so it must satisfy the same generated class-bound traits as the
/// concrete payload handles it contains. Generic source methods such as
/// `<T extends Base> void add(Map<K, T>, T)` otherwise reject a `BaseValue`
/// even though every variant is a valid `Base` and the carrier already owns
/// the hierarchy-wide dispatch surface.
fn source_hierarchy_carrier_reference_conversions(
    enum_name: &str,
    variants: &[String],
    owner: &TypeDecl,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> String {
    if owner.type_params.is_empty()
        || !variants.iter().any(|name| find_type_decl_for_owner_context(program, &owner.name, name)
            .is_some_and(|ty| ty.name == owner.name))
    {
        return String::new();
    }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let prefix = source_hierarchy_carrier_impl_prefix(owner, program, representations);
    let carrier = source_hierarchy_carrier_use_name(enum_name, owner);
    let mut output = String::new();
    let mut emitted = HashSet::new();
    for name in implemented_interfaces_for_type(program, owner) {
        let Some(interface) = find_type_decl_for_owner_context(program, &owner.name, &name) else { continue; };
        let Some(trait_name) = dyn_trait_name_for(representations, &interface.name) else { continue; };
        if interface.type_params.is_empty()
            || representations.source_interface_reference_sync(&interface.name).is_none()
            || !emitted.insert(interface.name.clone())
        {
            continue;
        }
        let wrapper = |implementation: &TypeDecl| {
            let args = interface_type_arguments_in_target(program, implementation, interface)?;
            let named = JavaType::Named { name: interface.name.clone(), args };
            let path = crate::slot_render::parameterized_dyn_trait_path(
                &rust_name_for_java_named_type(&trait_name), &named, &effective, representations,
            );
            Some(crate::slot_render::reference_trait_type_name(&path))
        };
        let Some(target) = wrapper(owner) else { continue; };
        let mut arms = Vec::with_capacity(variants.len() + 1);
        let mut receipts = Vec::with_capacity(variants.len());
        for variant in variants {
            let Some(payload) = find_type_decl_for_owner_context(program, &owner.name, variant)
                else { break; };
            let storage = storage_placement_for_emitted_type_name(representations, variant);
            if !storage.shared() || !storage.is_implemented()
                || representations.abstract_owner_has_no_runtime_instances(&payload.name)
                || (payload.name != owner.name && !payload.type_params.is_empty())
            {
                break;
            }
            let Some(view) = wrapper(payload) else { break; };
            let bare = emitted_carrier_variant_payload_name(program, &owner.name, variant);
            let header = source_hierarchy_carrier_variant_payload_type(variant, &bare, representations);
            // The bound is the actual generated From endpoint for this stored
            // reference. A class name or inferred method list is insufficient.
            receipts.push(format!("{view}: From<{header}>"));
            let forward = format!("<{view} as From<{header}>>::from(value)");
            let result = if view == target {
                forward
            } else {
                // Concrete variants only inhabit the carrier instantiation
                // for their selected Java type arguments.
                recover_generic_hierarchy_value(&forward, "Self")
            };
            arms.push(format!("{enum_name}::{variant}(value, ..) => {result},"));
        }
        if arms.len() != variants.len() {
            continue;
        }
        let marker = source_hierarchy_type_marker_name(variants);
        arms.push(format!("{enum_name}::{marker}(never, _) => match never {{}},"));
        output.push_str(&format!(
            "\n{prefix} From<{carrier}> for {target} where {} {{\n    fn from(value: {carrier}) -> Self {{ match value {{ {} }} }}\n}}\n",
            receipts.join(", "), arms.join(" "),
        ));
    }
    output
}

fn source_hierarchy_carrier_class_bound_trait_impls(
    enum_name: &str,
    owner: &TypeDecl,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
) -> Vec<String> {
    source_class_bounds_for_type(program, owner)
        .into_iter()
        .map(|bound| {
            let trait_name = source_class_bound_trait_name(&bound.name);
            let trait_path = parameterized_interface_trait_path(&trait_name, &bound.type_params);
            let impl_prefix = source_hierarchy_carrier_impl_prefix(owner, program, representations);
            let use_name = source_hierarchy_carrier_use_name(enum_name, owner);
            let call_owner = trait_value_path(&use_name);
            let mut methods = bound
                .members
                .iter()
                .filter_map(|member| {
                    let Member::Method(method) = member else {
                        return None;
                    };
                    if method.modifiers.contains(&Modifier::Static)
                        || method.modifiers.contains(&Modifier::Private)
                    {
                        return None;
                    }
                    let candidates = source_class_bound_trait_method_implementation_candidates(
                        program, bound, method,
                    );
                    let return_shape = source_class_bound_trait_method_return_shape_plan(
                        bound,
                        method,
                        candidates.as_slice(),
                        signatures,
                    );
                    let signature = source_class_bound_trait_method_signature_with_return_shape(
                        bound,
                        method,
                        program,
                        signatures,
                        facts,
                        exceptions.method_plan(bound, method),
                        return_shape.clone(),
                        representations,
                    );
                    let rust_name = rust_identifier_token(
                        &crate::java_signature::source_method_rust_name(method),
                    );
                    let args = signatures
                        .required_method_signature(bound, method)
                        .params()
                        .iter()
                        .map(|param| rust_identifier_token(param.name()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let call = if args.is_empty() {
                        format!("{call_owner}::{rust_name}(self)")
                    } else {
                        format!("{call_owner}::{rust_name}(self, {args})")
                    };
                    let body = if source_class_bound_trait_method_return_type_with_shape(
                        method,
                        facts,
                        exceptions.method_plan(bound, method),
                        return_shape.as_ref(),
                        representations,
                    )
                    .is_some()
                    {
                        call
                    } else {
                        format!("{call};")
                    };
                    Some(format!("{} {{ {body} }}", signature.trim_end_matches(';')))
                })
                .collect::<Vec<_>>();
            let contracts = source_class_bound_field_contracts(
                bound,
                program,
                signatures,
                facts,
                representations,
            );
            for contract in contracts {
                let field_name = source_hierarchy_carrier_variant_field_storage_name(
                    &owner.name,
                    contract.declaring,
                    contract.field,
                    program,
                );
                methods.push(format!(
                    "{} {{ {call_owner}::{field_name}(self) }}",
                    contract.getter_signature
                ));
                if let Some(signature) = contract.setter_signature {
                    methods.push(format!(
                        "{signature} {{ {call_owner}::{}(self, __java_value); }}",
                        contract.setter
                    ));
                }
            }
            format!(
                "{impl_prefix} {trait_path} for {use_name} {{\n{}\n}}",
                methods.join("\n")
            )
        })
        .collect()
}

/// Java hash/set equality belongs to the represented Java object, not to the
/// Rust enum discriminant or payload struct.  Give hierarchy carriers the
/// same `JavaMapKey` contract used by semantic maps and sets.  Identity-only
/// hierarchies can use the carrier's pointer comparison directly; a hierarchy
/// whose root overrides `equals(Object)` dispatches that generated method and
/// presents the other carrier's concrete payload as the erased Java object.
fn source_hierarchy_erased_reference_expression(
    variants: &[String],
    has_anonymous_variant: bool,
    receiver: &str,
    retain_anonymous_carrier: bool,
    has_type_marker: bool,
) -> String {
    let mut arms = variants.iter().map(|variant| format!(
        "            Self::{variant}(value, ..) => Box::new(std::clone::Clone::clone(value)) as Box<dyn std::any::Any>,"
    )).collect::<Vec<_>>();
    if has_anonymous_variant {
        let value = if retain_anonymous_carrier {
            "Self::Anonymous(std::clone::Clone::clone(value))"
        } else {
            "std::clone::Clone::clone(value)"
        };
        arms.push(format!(
            "            Self::Anonymous(value) => Box::new({value}) as Box<dyn std::any::Any>,"
        ));
    }
    arms.extend(source_hierarchy_type_marker_arm(variants, has_type_marker));
    format!("match {receiver} {{\n{}\n        }}", arms.join("\n"))
}

fn source_hierarchy_carrier_java_map_key_impl(
    enum_name: &str,
    variants: &[String],
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    signatures: &SignaturePlan,
    owner: &TypeDecl,
    support_program: &Program,
    representations: &RepresentationPlan,
    has_anonymous_variant: bool,
) -> String {
    let impl_prefix = source_hierarchy_carrier_impl_prefix(owner, support_program, representations);
    let use_name = source_hierarchy_carrier_use_name(enum_name, owner);
    let custom_equals = source_hierarchy_equals_method(owner, support_program, facts);
    let (body, checked_body) = if let Some((declaring_ty, equals_method)) = custom_equals {
        let rust_name = rust_identifier_token(&crate::java_signature::source_method_rust_name(
            equals_method,
        ));
        let erased_other = source_hierarchy_erased_reference_expression(
            variants,
            has_anonymous_variant,
            "other",
            false,
            !owner.type_params.is_empty(),
        );
        let accepts_nullable_object = signatures
            .method_signature(declaring_ty, equals_method)
            .and_then(|signature| signature.params().first())
            .is_some_and(|param| {
                crate::types::optional_element_type(&param.shape().java_ty).is_some()
            });
        let argument = if accepts_nullable_object {
            format!("Some({erased_other})")
        } else {
            erased_other
        };
        let call = format!("self.{rust_name}({argument})");
        if exceptions
            .method_plan(declaring_ty, equals_method)
            .wrap_returns_in_result()
        {
            (
                format!("{call}.expect(\"Java equals threw while evaluating a hash/set key\")"),
                call,
            )
        } else {
            (call.clone(), format!("Ok({call})"))
        }
    } else {
        (
            "self.java_identity_eq(other)".to_string(),
            "Ok(self.java_identity_eq(other))".to_string(),
        )
    };
    let bounds = custom_equals
        .map(|(_, method)| {
            source_hierarchy_selected_method_bounds(
                owner,
                method,
                variants,
                support_program,
                facts,
                representations,
                signatures,
            )
        })
        .unwrap_or_default();
    let where_clause = if bounds.is_empty() {
        String::new()
    } else {
        format!(" where {}", bounds.join(", "))
    };
    format!(
        "{impl_prefix} JavaMapKey for {use_name}{where_clause} {{\n    fn java_map_key_eq(&self, other: &Self) -> bool {{\n        {body}\n    }}\n    fn java_map_key_identity_eq(&self, other: &Self) -> bool {{ self.java_identity_eq(other) }}\n    fn java_map_key_eq_result(&self, other: &Self) -> Result<bool, JavaException> {{\n        {checked_body}\n    }}\n}}"
    )
}

pub(crate) fn source_hierarchy_equals_method<'a>(
    owner: &'a TypeDecl,
    program: &'a Program,
    facts: &FactSet,
) -> Option<(&'a TypeDecl, &'a MethodDecl)> {
    // Override facts record declaring owners, not every inheriting subclass.
    // The exact source declaration remains authoritative for both carriers
    // and concrete handles; a missing child fact is not identity evidence.
    owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method)
                if crate::semantic_analysis::method_overrides_object_equals(
                    owner, method, program, facts,
                ) =>
            {
                Some((owner, method))
            }
            _ => None,
        })
        .or_else(|| {
            crate::inherited_members::inherited_instance_method_refs_for_type(owner, program)
                .into_iter()
                .find(|inherited| {
                    crate::semantic_analysis::method_overrides_object_equals(
                        inherited.declaring_ty(),
                        inherited.method(),
                        program,
                        facts,
                    )
                })
                .map(|inherited| (inherited.declaring_ty(), inherited.method()))
        })
}

/// The same proof governs emitted forwarding and erased runtime registration.
pub(crate) fn source_hierarchy_hash_protocol_is_supported(
    variants: &[String],
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
    virtual_dispatch: bool,
) -> bool {
    !virtual_dispatch
        && variants.iter().all(|variant| {
            let payloads = emitted_carrier_payload_types(program, variant);
            !payloads.is_empty()
                && payloads.iter().all(|payload| {
                    crate::stdlib::source_java_hash_protocol_is_supported(
                        payload,
                        program,
                        facts,
                        representations,
                        signatures,
                    )
                })
        })
}

fn source_hierarchy_carrier_java_hash_impl(
    enum_name: &str,
    variants: &[String],
    owner: &TypeDecl,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
) -> String {
    let prototype = std::iter::once(owner)
        .chain(
            variants
                .iter()
                .flat_map(|variant| emitted_carrier_payload_types(program, variant)),
        )
        .find_map(|ty| {
            ty.members.iter().find_map(|member| match member {
                Member::Method(method)
                    if method.params.is_empty()
                        && !method.modifiers.contains(&Modifier::Static)
                        && matches!(method.name.as_str(), "hashCode" | "hash_code") =>
                {
                    Some(method)
                }
                _ => None,
            })
        });
    let bounds = prototype
        .map(|method| {
            source_hierarchy_selected_method_bounds(
                owner,
                method,
                variants,
                program,
                facts,
                representations,
                signatures,
            )
        })
        .unwrap_or_default();
    let clause = if bounds.is_empty() {
        String::new()
    } else {
        format!(" where {}", bounds.join(", "))
    };
    let arms = variants
        .iter()
        .map(|variant| {
            format!(
                "            Self::{variant}(value, ..) => JavaHashCode::java_hash_code_result(value),"
            )
        })
        .chain(source_hierarchy_type_marker_arm(
            variants,
            !owner.type_params.is_empty(),
        ))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "\n{} JavaHashCode for {}{clause} {{\n    fn java_hash_code_result(&self) -> Result<i32, JavaException> {{\n        match self {{\n{arms}\n        }}\n    }}\n}}\n",
        source_hierarchy_carrier_impl_prefix(owner, program, representations),
        source_hierarchy_carrier_use_name(enum_name, owner)
    )
}

/// The public carrier must discharge every actual forwarding arm's method
/// requirements, rebased into the carrier root's binders. Do not impose these
/// capabilities on unrelated methods or on the whole carrier declaration.
pub(crate) fn source_hierarchy_selected_method_bounds(
    owner: &TypeDecl,
    method: &MethodDecl,
    variants: &[String],
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
) -> Vec<String> {
    let cache = crate::item_assembly::CloneRequirementCache::with_storage_context(
        facts,
        representations,
        signatures,
        program,
    );
    let mut bounds = crate::item_assembly::source_method_class_type_param_where_bounds_with_cache(
        owner,
        method,
        Some(representations),
        &[program],
        &cache,
    );
    for (declaring, selected, bindings) in
        source_hierarchy_selected_method_frames(owner, method, variants, program)
    {
        for (parameter, capabilities) in
            crate::item_assembly::source_method_class_type_param_capabilities_with_cache(
                declaring,
                selected,
                Some(representations),
                &[program],
                &cache,
            )
        {
            let actual = bindings
                .get(&parameter)
                .cloned()
                .unwrap_or(JavaType::Named {
                    name: parameter,
                    args: Vec::new(),
                });
            let actual = emit_type(&rust_type_for_java_type_with_facts_and_representations(
                &actual,
                facts,
                representations,
            ));
            let bound = format!("{actual}: {}", capabilities.join(" + "));
            if !bounds.contains(&bound) {
                bounds.push(bound);
            }
        }
    }
    bounds
}

/// Selected payload implementations and their declaring binders expressed in
/// the carrier root's frame. Emission and callers must use the same selection
/// and substitutions, rather than independently reconstructing trait bounds.
pub(crate) fn source_hierarchy_selected_method_frames<'a>(
    owner: &TypeDecl,
    method: &MethodDecl,
    variants: &[String],
    program: &'a Program,
) -> Vec<(&'a TypeDecl, &'a MethodDecl, HashMap<String, JavaType>)> {
    let mut frames = Vec::new();
    for payload in variants
        .iter()
        .flat_map(|variant| emitted_carrier_payload_types(program, variant))
    {
        let Some(root_bindings) = source_hierarchy_variant_root_bindings(program, owner, payload)
        else {
            continue;
        };
        let selected = implementing_method_candidates_in_hierarchy(payload, method, program)
            .into_iter()
            .find(|(declaring, candidate)| {
                candidate.name == method.name
                    && candidate.type_params.len() == method.type_params.len()
                    && (crate::java_signature::erased_param_types(&candidate.params)
                        == crate::java_signature::erased_param_types(&method.params)
                        || source_hierarchy_methods_share_specialized_slot(
                            program, payload, owner, method, declaring, candidate,
                        ))
            });
        let Some((declaring, selected)) = selected else {
            continue;
        };
        let declared_bindings =
            crate::inherited_members::source_ancestor_type_arguments(program, payload, declaring)
                .unwrap_or_default();
        let bindings = declaring
            .type_params
            .iter()
            .map(|name| {
                let actual = declared_bindings
                    .get(name)
                    .cloned()
                    .unwrap_or(JavaType::Named {
                        name: name.clone(),
                        args: Vec::new(),
                    });
                (
                    name.clone(),
                    crate::resolve::substitute_method_type_variables(&actual, &root_bindings),
                )
            })
            .collect();
        frames.push((declaring, selected, bindings));
    }
    frames
}

/// Natural-order sorted collections must dispatch the Java hierarchy's
/// `compareTo`, rather than deriving Rust `Ord` from the carrier discriminant
/// and payload layout.  The other carrier is re-erased to the same Java
/// object boundary that an ordinary translated compareTo call receives.
fn source_hierarchy_carrier_java_tree_key_impl(
    enum_name: &str,
    variants: &[String],
    _facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    signatures: &SignaturePlan,
    owner: &TypeDecl,
    support_program: &Program,
    representations: &RepresentationPlan,
    has_anonymous_variant: bool,
) -> Option<String> {
    let direct_compare = owner.members.iter().find_map(|member| match member {
        Member::Method(method)
            if method.name == "compareTo"
                && method.params.len() == 1
                && method.return_type
                    == JavaType::Primitive(crate::java_ir::PrimitiveType::Int) =>
        {
            Some((owner, method))
        }
        _ => None,
    });
    // Most hierarchy carriers are not natural-order keys.  Walking inherited
    // members for every carrier is both unnecessary and very expensive in a
    // focused batch, where the same support program is emitted once per
    // source file.  Only inspect inherited methods when the declared Java
    // hierarchy actually implements Comparable. A directly declared
    // compareTo remains authoritative even for imperfect/partial source.
    let inherits_comparable = direct_compare.is_none()
        && implemented_interfaces_for_type(support_program, owner)
            .iter()
            .any(|interface| {
                crate::facts::external_type_name_matches(interface, "Comparable")
                    || crate::facts::external_type_name_matches(interface, "java.lang.Comparable")
            });
    if direct_compare.is_none() && !inherits_comparable {
        return None;
    }
    let (declaring_ty, compare_method) = direct_compare.or_else(|| {
        crate::inherited_members::inherited_instance_method_refs_for_type(owner, support_program)
            .into_iter()
            .find(|inherited| {
                let method = inherited.method();
                method.name == "compareTo"
                    && method.params.len() == 1
                    && method.return_type == JavaType::Primitive(crate::java_ir::PrimitiveType::Int)
            })
            .map(|inherited| (inherited.declaring_ty(), inherited.method()))
    })?;

    let erased_other = source_hierarchy_erased_reference_expression(
        variants,
        has_anonymous_variant,
        "other",
        false,
        !owner.type_params.is_empty(),
    );
    let parameter_shape = signatures
        .method_signature(declaring_ty, compare_method)
        .and_then(|signature| signature.params().first())
        .map(|param| param.shape());
    let accepts_hierarchy_carrier = parameter_shape.is_some_and(|shape| {
        matches!(
            shape.dispatch,
            crate::slot_shape::DispatchShape::ClosedEnum { .. }
        ) || matches!(
            representations.representation_for(&shape.java_ty),
            ObjectRepresentation::SourceHierarchyCarrier { .. }
        )
    });
    let parameter_is_optional = parameter_shape
        .is_some_and(|shape| crate::types::optional_element_type(&shape.java_ty).is_some());
    let value = if accepts_hierarchy_carrier {
        "std::clone::Clone::clone(other)".to_string()
    } else {
        erased_other
    };
    let argument = if parameter_is_optional {
        format!("Some({value})")
    } else {
        value
    };
    let rust_name = rust_identifier_token(&crate::java_signature::source_method_rust_name(
        compare_method,
    ));
    let call = format!("self.{rust_name}({argument})");
    let comparison = if exceptions
        .method_plan(declaring_ty, compare_method)
        .wrap_returns_in_result()
    {
        format!("{call}?")
    } else {
        call
    };
    let impl_prefix = source_hierarchy_carrier_impl_prefix(owner, support_program, representations);
    let use_name = source_hierarchy_carrier_use_name(enum_name, owner);
    Some(format!(
        "{impl_prefix} JavaTreeKey for {use_name} {{\n    fn java_tree_cmp(&self, other: &Self) -> std::cmp::Ordering {{\n        self.java_tree_cmp_result(other).expect(\"Java compareTo threw while ordering a TreeSet key\")\n    }}\n    fn java_tree_cmp_result(&self, other: &Self) -> Result<std::cmp::Ordering, JavaException> {{\n        Ok(self.java_compare_to_result(other)?.cmp(&0))\n    }}\n    fn java_compare_to_result(&self, other: &Self) -> Result<i32, JavaException> {{\n        Ok({comparison})\n    }}\n}}"
    ))
}

fn source_hierarchy_carrier_display_impl(
    enum_name: &str,
    variants: &[String],
    representations: &RepresentationPlan,
    owner: &TypeDecl,
    support_program: &Program,
    has_anonymous_variant: bool,
    anonymous_sync: bool,
) -> String {
    let mut display_bounds = Vec::new();
    let mut arms = variants
        .iter()
        .map(|variant| {
            if has_anonymous_variant {
                // This carrier's anonymous dispatch contract still exposes
                // only fmt, not the checked Java Object text protocol.
                let placement = storage_placement_for_emitted_type_name(representations, variant);
                let value = if placement.shared() && placement.interior_mutable() {
                    if placement.sync() { "&*value.lock().unwrap()" } else { "&*value.borrow()" }
                } else if placement.shared() { "&**value" } else { "value" };
                return format!("            Self::{variant}(value, ..) => std::fmt::Display::fmt({value}, f),");
            }
            let payload = emitted_carrier_variant_payload_name(support_program, &owner.name, variant);
            let physical =
                source_hierarchy_carrier_variant_payload_type(variant, &payload, representations);
            display_bounds.push(format!("{physical}: JavaObjectDisplay"));
            // A carrier retains the original Java reference. Formatting its
            // payload can lose the owning receiver, or hold a mutable payload
            // loan while virtual toString/hashCode re-enters that receiver.
            // Consume exactly the same checked header protocol as Java text.
            format!("            Self::{variant}(value, ..) => java_native_format_text(f, &java_erased_display_unwrap(JavaObjectDisplay::java_object_display_result(value))),")
        })
        .collect::<Vec<_>>();
    if has_anonymous_variant {
        let value = if anonymous_sync {
            "&*value.lock().unwrap()"
        } else {
            "&**value"
        };
        arms.push(format!(
            "            Self::Anonymous(value) => std::fmt::Display::fmt({value}, f),"
        ));
    }
    arms.extend(source_hierarchy_type_marker_arm(
        variants,
        !owner.type_params.is_empty(),
    ));
    let mut params = crate::item_assembly::rust_impl_params_for_source_type(
        owner,
        support_program,
        Some(representations),
    );
    for (index, _type_param) in owner.type_params.iter().enumerate() {
        if let Some(param) = params.get_mut(index)
            && !param.split('+').any(|bound| bound.trim() == "Clone")
        {
            param.push_str(" + Clone");
        }
    }
    let impl_prefix = if params.is_empty() {
        "impl".to_string()
    } else {
        format!("impl<{}>", params.join(", "))
    };
    let use_name = source_hierarchy_carrier_use_name(enum_name, owner);
    let clause = if display_bounds.is_empty() {
        String::new()
    } else {
        format!(" where {}", display_bounds.join(", "))
    };
    format!(
        "{impl_prefix} std::fmt::Display for {use_name}{clause} {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        match self {{\n{}\n        }}\n    }}\n}}",
        arms.join("\n")
    )
}

fn source_hierarchy_carrier_placeholder_default_impl(
    enum_name: &str,
    variants: &[String],
    representations: &RepresentationPlan,
    ty: &TypeDecl,
    support_program: &Program,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    if !crate::item_assembly::program_needs_constructor_placeholder_default_for_type(
        support_program,
        ty,
    ) {
        return None;
    }
    let owner_variant = rust_name_for_java_named_type(&ty.name);
    if !variants.iter().any(|variant| variant == &owner_variant) {
        return None;
    }
    let placement = representations.storage_placement_for(&ty.name);
    let payload = if placement.shared() && placement.is_implemented() {
        runtime_fragments.render_expr(&crate::slot_render::storage_placement_construction_expr(
            placement,
            RustExpr::raw_leaf("Default::default()"),
        ))
    } else {
        "Default::default()".to_string()
    };
    let impl_prefix = source_hierarchy_carrier_impl_prefix(ty, support_program, representations);
    // A generic payload can have a conditional Default implementation. The
    // carrier must require that same capability instead of type-checking an
    // unconditional call which fabricates a default for retained storage.
    let default_bound = if ty.type_params.is_empty() {
        String::new()
    } else {
        format!(
            " where {}: Default",
            crate::item_assembly::rust_use_name_for_source_type(ty)
        )
    };
    Some(format!(
        "{impl_prefix} Default for {}{default_bound} {{\n    fn default() -> Self {{ Self::{owner_variant}({payload}) }}\n}}",
        source_hierarchy_carrier_use_name(enum_name, ty),
    ))

    })
}

fn source_hierarchy_carrier_use_name(enum_name: &str, owner: &TypeDecl) -> String {
    if owner.type_params.is_empty() {
        enum_name.to_string()
    } else {
        format!("{enum_name}<{}>", owner.type_params.join(", "))
    }
}

fn source_hierarchy_carrier_impl_target(
    enum_name: &str,
    owner: &TypeDecl,
    support_program: &Program,
    representations: &RepresentationPlan,
) -> String {
    let use_name = source_hierarchy_carrier_use_name(enum_name, owner);
    format!(
        "{} {use_name}",
        source_hierarchy_carrier_impl_prefix(owner, support_program, representations)
    )
}

fn source_hierarchy_carrier_impl_prefix(
    owner: &TypeDecl,
    support_program: &Program,
    representations: &RepresentationPlan,
) -> String {
    let params = crate::item_assembly::rust_impl_params_for_source_type(
        owner,
        support_program,
        Some(representations),
    );
    if params.is_empty() {
        "impl".to_string()
    } else {
        format!("impl<{}>", params.join(", "))
    }
}

fn java_type_contains_named_type(ty: &JavaType, type_name: &str) -> bool {
    match ty {
        JavaType::Named { name, args } => {
            name == type_name
                || args
                    .iter()
                    .any(|arg| java_type_contains_named_type(arg, type_name))
        }
        JavaType::Array(element) | JavaType::Nullable(element) => java_type_contains_named_type(element, type_name),
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound)))
        | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) => {
            java_type_contains_named_type(bound, type_name)
        }
        JavaType::Unknown(name) => name == type_name,
        _ => false,
    }
}

fn source_hierarchy_carrier_identity_method(
    variants: &[String],
    representations: &RepresentationPlan,
    has_anonymous_variant: bool,
    anonymous_sync: bool,
) -> String {
    let mut arms = variants
        .iter()
        .map(|variant| {
            let placement = storage_placement_for_emitted_type_name(representations, variant);
            let comparison = if placement.shared() && placement.is_implemented() {
                let handle = if placement.sync() {
                    "std::sync::Arc"
                } else {
                    "std::rc::Rc"
                };
                format!("{handle}::ptr_eq(left, right)")
            } else {
                "std::ptr::eq(left, right)".to_string()
            };
            format!("            (Self::{variant}(left, ..), Self::{variant}(right, ..)) => {comparison},")
        })
        .collect::<Vec<_>>();
    if has_anonymous_variant {
        let handle = if anonymous_sync {
            "std::sync::Arc"
        } else {
            "std::rc::Rc"
        };
        arms.push(format!(
            "            (Self::Anonymous(left), Self::Anonymous(right)) => {handle}::ptr_eq(left, right),"
        ));
    }
    let arms = arms.join("\n");
    format!(
        "    pub fn java_identity_eq(&self, other: &Self) -> bool {{\n        match (self, other) {{\n{arms}\n            _ => false,\n        }}\n    }}"
    )
}

fn source_hierarchy_carrier_runtime_class_method(
    variants: &[String],
    support_program: &Program,
    has_type_marker: bool,
) -> String {
    let arms = variants
        .iter()
        .map(|variant| {
            let java_name = emitted_carrier_payload_types(support_program, variant)
                .first()
                .map(|ty| {
                    crate::java_naming::source_binary_class_name(
                        ty,
                        support_program.package.as_deref(),
                    )
                })
                .unwrap_or_else(|| variant.clone());
            format!(
                "            Self::{variant}(_, ..) => JavaClass::<()>::literal({java_name:?}),"
            )
        })
        .chain(source_hierarchy_type_marker_arm(variants, has_type_marker))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "    pub fn get_class(&self) -> JavaClass<()> {{\n        match self {{\n{arms}\n        }}\n    }}"
    )
}

#[test]
fn carrier_runtime_class_names_use_original_binary_metadata() {
    let parsed = crate::parser::parse_java_source(
        "package identity.nested; class Outer { static class Child {} }",
    );
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let rendered = source_hierarchy_carrier_runtime_class_method(
        &["Outer_Child".to_string()],
        &resolved.program,
        false,
    );
    assert!(
        rendered.contains("JavaClass::<()>::literal(\"identity.nested.Outer$Child\")"),
        "{rendered}"
    );
    assert!(!rendered.contains("literal(\"Outer.Child\")"));
}

/// Retain the logical generic frame even when every payload is a fixed
/// specialization, e.g. Reader<O> with only IntegerReader and RealReader.
/// Infallible keeps this marker uninhabited; fn() -> T avoids imposing T's
/// auto-traits or Clone capability on a carrier which does not store a T.
pub(crate) fn source_hierarchy_type_marker_name(variants: &[String]) -> String {
    let mut name = "__JavaTypeMarker".to_string();
    let mut suffix = 0;
    while variants.contains(&name) {
        suffix += 1;
        name = format!("__JavaTypeMarker{suffix}");
    }
    name
}

fn source_hierarchy_type_marker_arm(variants: &[String], present: bool) -> Option<String> {
    present.then(|| {
        format!(
            "            Self::{}(__java_never, _) => match *__java_never {{}},",
            source_hierarchy_type_marker_name(variants),
        )
    })
}

pub(crate) fn closed_enum_payload_constructor_name(variant: &str) -> String {
    format!("__java_from_payload_{}", variant.trim_start_matches("r#"))
}

fn source_hierarchy_carrier_enum_item(
    enum_name: &str,
    variants: &[String],
    representations: &RepresentationPlan,
    owner: &TypeDecl,
    support_program: &Program,
    virtual_dispatch_trait: Option<&str>,
    anonymous_sync: bool,
    facts: &FactSet,
) -> String {
    let product = representations.hierarchy_product_root(&owner.name);
    let marker_arm = source_hierarchy_type_marker_arm(variants, !owner.type_params.is_empty());
    let marker = if owner.type_params.is_empty() {
        String::new()
    } else {
        format!(
            "\n    {}(std::convert::Infallible, std::marker::PhantomData<fn() -> ({},)>),",
            source_hierarchy_type_marker_name(variants),
            owner.type_params.join(", ")
        )
    };
    let mut payloads = variants
        .iter()
        .map(|variant| {
            let payload =
                emitted_carrier_variant_payload_name(support_program, &owner.name, variant);
            (
                variant.clone(),
                source_hierarchy_carrier_variant_payload_type(variant, &payload, representations),
            )
        })
        .collect::<Vec<_>>();
    if let Some(trait_name) = virtual_dispatch_trait {
        payloads.push((
            "Anonymous".into(),
            if anonymous_sync {
                format!("std::sync::Arc<std::sync::Mutex<dyn {trait_name} + ::std::marker::Send>>")
            } else {
                format!("std::rc::Rc<dyn {trait_name}>")
            },
        ));
    }
    let declarations = if owner.type_params.is_empty() {
        String::new()
    } else {
        format!("<{}>", owner.type_params.join(", "))
    };
    let mut fields = Vec::new();
    let mut constructors = Vec::new();
    let mut clones = Vec::new();
    for (variant, payload) in &payloads {
        let actuals = product
            .and_then(|root| root.variants.get(variant))
            .map(|shapes| {
                shapes
                    .iter()
                    .map(|shape| {
                        emit_type(
                            &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                                shape,
                                facts,
                                representations,
                            ),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let converters = actuals
            .iter()
            .map(|actual| format!("fn({actual}) -> {}", product.unwrap().parameter))
            .collect::<Vec<_>>();
        let suffix = if converters.is_empty() {
            String::new()
        } else {
            format!(", {}", converters.join(", "))
        };
        fields.push(format!("    {variant}({payload}{suffix}),"));
        let where_clause = if actuals.is_empty() {
            String::new()
        } else {
            format!(
                " where {}",
                actuals
                    .iter()
                    .map(|actual| format!(
                        "{}: std::convert::From<{actual}>",
                        product.unwrap().parameter
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let values = actuals
            .iter()
            .map(|actual| {
                format!(
                    "<{} as std::convert::From<{actual}>>::from",
                    product.unwrap().parameter
                )
            })
            .collect::<Vec<_>>();
        let conversion = if values.is_empty() {
            String::new()
        } else {
            format!(", {}", values.join(", "))
        };
        let constructor = closed_enum_payload_constructor_name(variant);
        constructors.push(format!("    pub fn {constructor}(value: {payload}) -> Self{where_clause} {{ Self::{variant}(value{conversion}) }}"));
        let bindings = (0..actuals.len())
            .map(|i| format!("__java_product_{i}"))
            .collect::<Vec<_>>();
        let pattern = if bindings.is_empty() {
            String::new()
        } else {
            format!(", {}", bindings.join(", "))
        };
        let copies = if bindings.is_empty() {
            String::new()
        } else {
            format!(
                ", {}",
                bindings
                    .iter()
                    .map(|b| format!("*{b}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        clones.push(format!("            Self::{variant}(value{pattern}, ..) => Self::{variant}(std::clone::Clone::clone(value){copies}),"));
    }
    clones.extend(marker_arm);
    let enum_item = format!(
        "pub enum {enum_name}{declarations} {{\n{}{marker}\n}}",
        fields.join("\n")
    );
    let factories = format!(
        "impl{declarations} {enum_name}{declarations} {{\n{}\n}}",
        constructors.join("\n")
    );
    if owner.type_params.is_empty() {
        return format!("#[derive(Clone)]\n{enum_item}\n{factories}");
    }
    let bounds = crate::item_assembly::clone_where_clause_for_emitted_types(
        payloads.iter().map(|(_, p)| p.clone()),
    );
    format!(
        "{enum_item}\n{factories}\nimpl{declarations} Clone for {enum_name}{declarations}{bounds} {{\n    fn clone(&self) -> Self {{ match self {{\n{}\n    }} }}\n}}",
        clones.join("\n")
    )
}

fn carrier_enum_item(
    derive: &str,
    enum_name: &str,
    variants: &[String],
    facts: &FactSet,
) -> String {
    let variants = variants
        .iter()
        .map(|variant| {
            format!(
                "    {variant}({}),",
                carrier_variant_payload_type(variant, facts)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{derive}\npub enum {enum_name} {{\n{variants}\n}}")
}

fn source_hierarchy_carrier_forwarding_methods(
    enum_name: &str,
    variants: &[String],
    representations: &RepresentationPlan,
    facts: &FactSet,
    signatures: &SignaturePlan,
    exceptions: &ProgramExceptionPlan,
    ty: &TypeDecl,
    support_program: &Program,
    virtual_dispatch_trait: Option<&str>,
    anonymous_sync: bool,
    analysis: Option<crate::callable_analysis::CallableAnalysis<'_>>,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Vec<String> {
    runtime_fragments.transaction_value(|runtime_fragments| {

    // Signature solving already includes every declaration in the support
    // program (see `build_signature_plan_from_constraints`).  Re-solving the
    // entire support program here once per emitted carrier made batch emission
    // quadratic in the number of hierarchy roots and, with parallel emission,
    // ran several identical whole-program fixpoints at once.  Reuse the
    // authoritative plan for both primary and support lookups.
    let support_signatures = signatures;
    let mut methods = ty.members
        .iter()
        .filter_map(|member| {
            let Member::Method(method) = member else {
                return None;
            };
            source_hierarchy_carrier_forwarding_method_with_analysis(
                enum_name,
                variants,
                representations,
                facts,
                signatures,
                exceptions.method_plan(ty, method),
                ty,
                method,
                support_program,
                &support_signatures,
                virtual_dispatch_trait,
                anonymous_sync,
                analysis,
             runtime_fragments)
        })
        .chain(
            crate::inherited_members::inherited_instance_method_refs_for_type(ty, support_program)
                .into_iter()
                .filter_map(|inherited| {
                    let mut method =
                        crate::inherited_members::specialized_inherited_method_for_type(
                            support_program,
                            ty,
                            &inherited,
                        );
                    method.rust_name = Some(inherited.rust_name().to_string());
                    source_hierarchy_carrier_forwarding_method_with_analysis(
                        enum_name,
                        variants,
                        representations,
                        facts,
                        signatures,
                        exceptions.method_plan(inherited.declaring_ty(), inherited.method()),
                        ty,
                        &method,
                        support_program,
                        &support_signatures,
                        virtual_dispatch_trait,
                        anonymous_sync,
                        analysis,
                     runtime_fragments)
                }),
        )
        .collect::<Vec<_>>();
    methods.extend(parent_interface_forwarding::forwarding_methods(
        enum_name, variants, representations, facts, signatures, exceptions,
        ty, support_program, virtual_dispatch_trait, anonymous_sync, analysis,
        runtime_fragments,
    ));
    methods

    })
}

#[cfg(test)]
fn source_hierarchy_carrier_forwarding_method(
    enum_name: &str,
    variants: &[String],
    representations: &RepresentationPlan,
    facts: &FactSet,
    signatures: &SignaturePlan,
    exceptions: MethodExceptionPlan,
    owner: &TypeDecl,
    method: &MethodDecl,
    support_program: &Program,
    support_signatures: &SignaturePlan,
    virtual_dispatch_trait: Option<&str>,
    anonymous_sync: bool,
) -> Option<String> {
    source_hierarchy_carrier_forwarding_method_with_analysis(
        enum_name,
        variants,
        representations,
        facts,
        signatures,
        exceptions,
        owner,
        method,
        support_program,
        support_signatures,
        virtual_dispatch_trait,
        anonymous_sync,
        None,
     &mut crate::runtime_support::FragmentBuilder::new(None))
}

fn source_hierarchy_carrier_forwarding_method_with_analysis(
    enum_name: &str,
    variants: &[String],
    representations: &RepresentationPlan,
    facts: &FactSet,
    signatures: &SignaturePlan,
    exceptions: MethodExceptionPlan,
    owner: &TypeDecl,
    method: &MethodDecl,
    support_program: &Program,
    support_signatures: &SignaturePlan,
    virtual_dispatch_trait: Option<&str>,
    anonymous_sync: bool,
    analysis: Option<crate::callable_analysis::CallableAnalysis<'_>>,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    if method.modifiers.contains(&Modifier::Static) || method.modifiers.contains(&Modifier::Private)
    {
        return None;
    }
    // A package summary can carry a bodyless/erased copy of this method while
    // the emitted payload declaration retains its source generic bound. The
    // carrier forwards to the payload, so derive its callable bounds from the
    // most informative matching payload declaration and render them through
    // the same function used by ordinary source methods.
    let same_callable = |candidate: &MethodDecl| {
        candidate.name == method.name
            && candidate.type_params.len() == method.type_params.len()
            && crate::java_signature::erased_param_types(&candidate.params)
                == crate::java_signature::erased_param_types(&method.params)
    };
    let mut carrier_methods = vec![method];
    for payload_owner in variants
        .iter()
        .flat_map(|variant| emitted_carrier_payload_types(support_program, variant))
    {
        carrier_methods.extend(
            payload_owner
                .members
                .iter()
                .filter_map(|member| match member {
                    Member::Method(candidate) if same_callable(candidate) => Some(candidate),
                    _ => None,
                }),
        );
        carrier_methods.extend(
            crate::inherited_members::inherited_instance_method_refs_for_type(
                payload_owner,
                support_program,
            )
            .into_iter()
            .map(|inherited| inherited.method())
            .filter(|candidate| same_callable(candidate)),
        );
    }
    let required_clone_bounds = (0..method.type_params.len())
        .map(|index| {
            carrier_methods.iter().any(|candidate| {
                candidate.type_params.get(index).is_some_and(|type_param| {
                    crate::item_assembly::callable_type_param_needs_clone_bound_with_support_contexts(
                        type_param,
                        &candidate.params,
                        candidate.body.as_ref(),
                        &[support_program],
                    )
                })
            })
        })
        .collect::<Vec<_>>();
    let carrier_method = carrier_methods
        .iter()
        .copied()
        .max_by_key(|candidate| {
            candidate.type_param_bounds.iter().flatten().count()
                + usize::from(candidate.body.is_some())
        })
        .unwrap_or(method);
    // A bodyless/root summary can retain the Java base name while emitted
    // payload declarations carry the overload-qualified solved Rust name.
    // The forwarder invokes payload methods, so its name and every arm must
    // reuse the most informative payload callable identity rather than
    // independently falling back to the root Java spelling.
    let rust_name = rust_identifier_token(&crate::java_signature::source_method_rust_name(
        carrier_method,
    ));
    let type_params =
        crate::item_assembly::function_type_params_with_required_clone_bounds_and_support_contexts(
            Some(&carrier_method.name),
            &carrier_method.type_params,
            &carrier_method.type_param_bounds,
            false,
            &[support_program],
            &carrier_method.params,
            carrier_method.body.as_ref(),
            &required_clone_bounds,
            Some(owner),
            Some(&carrier_method.return_type),
        );
    let type_params = if type_params.is_empty() {
        String::new()
    } else {
        format!("<{}>", type_params.join(", "))
    };
    let return_ty = source_hierarchy_virtual_return_type(
        owner,
        method,
        signatures,
        facts,
        representations,
        exceptions,
    );
    let params = method
        .params
        .iter()
        .enumerate()
        .map(|(index, param)| {
            let name = rust_identifier_token(&crate::parser::to_snake_case(&param.name));
            let ty = source_hierarchy_virtual_param_type(
                owner,
                method,
                index,
                variants,
                support_program,
                signatures,
                facts,
                representations,
                analysis,
            );
            (name, ty)
        })
        .collect::<Vec<_>>();
    let parameter_declarations = params
        .iter()
        .map(|(name, ty)| format!(", {name}: {ty}"))
        .collect::<String>();
    let arguments = params
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let carrier_param_shapes = method
        .params
        .iter()
        .enumerate()
        .map(|(index, _)| {
            source_hierarchy_virtual_param_shape(
                owner,
                method,
                index,
                variants,
                support_program,
                signatures,
                representations,
            )
        })
        .collect::<Vec<_>>();
    // The enum payload binding shares the method body scope with Java
    // parameters. A user parameter named `value` used to shadow it and made
    // every forwarding arm pass the payload to itself.
    let mut carrier_binding = "__java_carrier_payload".to_string();
    let mut suffix = 0usize;
    while params.iter().any(|(name, _)| name == &carrier_binding) {
        suffix += 1;
        carrier_binding = format!("__java_carrier_payload_{suffix}");
    }
    let receiver_plan = source_hierarchy_carrier_receiver_plan(
        variants,
        owner,
        method,
        representations,
        support_program,
        signatures,
        support_signatures,
    );
    let mut materialized_param_types = Vec::new();
    let mut arms = variants
        .iter()
        .map(|variant| {
            let variant_ty =
                find_type_decl_for_owner_context(support_program, &owner.name, variant);
            let payload_method = variant_ty.and_then(|variant_ty| {
                implementing_method_candidates_in_hierarchy(variant_ty, method, support_program)
                    .into_iter()
                    // Java override identity excludes the return type. A
                    // concrete payload may therefore override this carrier
                    // slot covariantly; selecting only exact return matches
                    // skips that override and dispatches to the inherited
                    // base implementation.
                    .find(|(candidate_owner, candidate)| {
                        same_callable(candidate)
                            || source_hierarchy_methods_share_specialized_slot(
                                support_program,
                                variant_ty,
                                owner,
                                method,
                                candidate_owner,
                                candidate,
                            )
                    })
            });
            let payload_rust_name = payload_method
                .map(|(_, candidate)| {
                    rust_identifier_token(&crate::java_signature::source_method_rust_name(
                        candidate,
                    ))
                })
                .unwrap_or_else(|| rust_name.clone());
            // A carrier exposes one hierarchy-wide ABI, while an individual
            // payload can legitimately use another solved ownership/view
            // shape. Reuse the same shape adapter as trait forwarding so a
            // slice can be materialized for an owned Vec payload (and owned
            // strings/arrays can be borrowed in the opposite direction).
            let arm_arguments = params
                .iter()
                .enumerate()
                .map(|(index, (name, _))| {
                    let payload_shape = variant_ty.zip(payload_method).and_then(
                        |(variant_ty, (implementation_owner, implementation_method))| {
                            let forwarding_owner =
                                trait_impl_forwarding_owner_for_inherited_source_method(
                                    variant_ty,
                                    implementation_owner,
                                    implementation_method,
                                );
                            signatures
                                .method_signature(forwarding_owner, implementation_method)
                                .or_else(|| {
                                    support_signatures
                                        .method_signature(forwarding_owner, implementation_method)
                                })
                                .or_else(|| {
                                    signatures.method_signature(
                                        implementation_owner,
                                        implementation_method,
                                    )
                                })
                                .or_else(|| {
                                    support_signatures.method_signature(
                                        implementation_owner,
                                        implementation_method,
                                    )
                                })
                                .and_then(|signature| signature.params().get(index))
                                .map(|param| {
                                    crate::lower::emitted_source_method_param_shape(
                                        implementation_method,
                                        &implementation_method.params[index],
                                        &forwarding_owner.name,
                                        param.shape(),
                                        representations,
                                    )
                                })
                        },
                    );
                    carrier_param_shapes[index].as_ref().map_or_else(
                        || name.clone(),
                        |carrier_shape| {
                            if let Some(payload_shape) = payload_shape.as_ref()
                                && let Some(adapted) =
                                    source_hierarchy_specialized_type_param_forwarded_arg(
                                        name,
                                        &method.params[index].ty,
                                        owner,
                                        carrier_shape,
                                        payload_shape,
                                        support_program,
                                        facts,
                                        representations,
                                        signatures,
                                    )
                            {
                                return adapted;
                            }
                            if payload_shape.as_ref().is_some_and(|payload_shape| {
                                forwarded_arg_requires_owned_view_materialization(
                                    carrier_shape,
                                    payload_shape,
                                )
                            }) {
                                materialized_param_types.push(method.params[index].ty.clone());
                            }
                            trait_impl_forwarded_arg_with_facts(
                                name,
                                carrier_shape,
                                payload_shape.as_ref(),
                                facts,
                             runtime_fragments)
                        },
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            let placement = storage_placement_for_emitted_type_name(representations, variant);
            // Every implemented shared payload has a canonical-handle entry,
            // including immutable Rc/Arc storage. A borrowed entry can be
            // deliberately absent when the Java method returns/captures this.
            let call = if placement.shared() && placement.is_implemented() {
                let companion = format!("{payload_rust_name}_with_outer");
                let forwarded_arguments = if arm_arguments.is_empty() {
                    format!("std::clone::Clone::clone({carrier_binding})")
                } else {
                    format!("std::clone::Clone::clone({carrier_binding}), {arm_arguments}")
                };
                format!("{variant}::{companion}({forwarded_arguments})")
            } else {
                let receiver = source_hierarchy_carrier_payload_receiver(
                    &carrier_binding,
                    variant,
                    representations,
                    receiver_plan == ReceiverPlan::Mutable,
                );
                if payload_rust_name == "to_string" {
                    // A shared payload such as `Arc<T>` implements Rust's
                    // blanket `ToString`, and hierarchy-bound traits can
                    // expose another method with the same spelling. Java
                    // dispatch has already selected the source method, so
                    // preserve that identity with an inherent UFCS call.
                    // Match the representation actually stored in this
                    // source-hierarchy carrier variant. Its declaration
                    // uses `storage_placement_for_emitted_type_name`, so
                    // forwarding must use the same already-computed
                    // placement rather than a separate facts lookup.
                    let receiver = if placement.shared() && placement.is_implemented() {
                        format!("&**{carrier_binding}")
                    } else {
                        receiver
                    };
                    let arguments = if arm_arguments.is_empty() {
                        receiver
                    } else {
                        format!("{receiver}, {arm_arguments}")
                    };
                    format!("{variant}::{payload_rust_name}({arguments})")
                } else {
                    format!("{receiver}.{payload_rust_name}({arm_arguments})")
                }
            };
            let specialized_payload_method =
                variant_ty
                    .zip(payload_method)
                    .and_then(|(variant_ty, (declaring, method))| {
                        let bindings = crate::inherited_members::source_ancestor_type_arguments(
                            support_program,
                            variant_ty,
                            declaring,
                        )?;
                        Some(crate::java_type_substitution::specialized_method(
                            method, &bindings,
                        ))
                    });
            let product = representations.hierarchy_product_root(&owner.name);
            let product_index = product.and_then(|root| {
                root.methods.iter().position(|name| {
                    name == &crate::java_signature::source_method_rust_name(method)
                })
            });
            if let Some(index) = product_index {
                let root = product.unwrap();
                let bindings = (0..root.methods.len())
                    .map(|i| format!("__java_product_{i}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let call = if exceptions.wrap_returns_in_result() {
                    format!("{call}.map(|__java_value| __java_product_{index}(__java_value))")
                } else {
                    format!("__java_product_{index}({call})")
                };
                return format!(
                    "            Self::{variant}({carrier_binding}, {bindings}) => {call},"
                );
            }
            let call = adapt_source_hierarchy_carrier_covariant_return(
                call,
                enum_name,
                owner,
                method,
                specialized_payload_method.as_ref(),
                variant_ty,
                support_program,
                facts,
                representations,
                exceptions,
                signatures,
             runtime_fragments);
            format!("            Self::{variant}({carrier_binding}, ..) => {call},")
        })
        .collect::<Vec<_>>();
    if virtual_dispatch_trait.is_some() {
        let receiver = if anonymous_sync {
            format!("{carrier_binding}.lock().unwrap()")
        } else {
            carrier_binding.clone()
        };
        arms.push(format!(
            "            Self::Anonymous({carrier_binding}) => {receiver}.{rust_name}({arguments}),"
        ));
    }
    arms.extend(source_hierarchy_type_marker_arm(
        variants,
        !owner.type_params.is_empty(),
    ));
    let arms = arms.join("\n");
    let self_receiver = if receiver_plan == ReceiverPlan::Mutable {
        "&mut self"
    } else {
        "&self"
    };
    let mut where_bounds = source_hierarchy_selected_method_bounds(
        owner,
        method,
        variants,
        support_program,
        facts,
        representations,
        signatures,
    );
    for type_param in owner.type_params.iter().chain(method.type_params.iter()) {
        if materialized_param_types
            .iter()
            .any(|ty| java_type_mentions_type_param(ty, type_param))
        {
            let bound = format!("{type_param}: Clone");
            if !where_bounds.contains(&bound) {
                where_bounds.push(bound);
            }
        }
    }
    let where_clause = if where_bounds.is_empty() {
        String::new()
    } else {
        format!(" where {}", where_bounds.join(", "))
    };
    Some(format!(
        "    pub fn {rust_name}{type_params}({self_receiver}{parameter_declarations}) -> {return_ty}{where_clause} {{\n        match self {{\n{arms}\n        }}\n    }}"
    ))

    })
}

/// Recover a concrete override argument from a generic hierarchy-carrier
/// slot.
///
/// Rust enums cannot express the Java invariant that a particular variant of
/// `BaseValue<T>` fixes `T` to that subclass's superclass instantiation.  The
/// generated `From<Child> for BaseValue<Concrete>` impl establishes it at the
/// construction boundary; dispatch reifies the same invariant with an `Any`
/// downcast before invoking the concrete override.
fn source_hierarchy_specialized_type_param_forwarded_arg(
    arg_name: &str,
    declared_ty: &JavaType,
    owner: &TypeDecl,
    carrier_shape: &RustSlotShape,
    payload_shape: &RustSlotShape,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
) -> Option<String> {
    let borrowed_native_handle = carrier_shape.ownership == OwnershipShape::SharedBorrow
        && carrier_shape.native_allocation.shared()
        && carrier_shape.optional_element_type().is_none();
    if !owner
        .type_params
        .iter()
        .any(|type_param| java_type_mentions_type_param(declared_ty, type_param))
        || carrier_shape.java_ty == payload_shape.java_ty
        || !(carrier_shape.ownership == OwnershipShape::Owned || borrowed_native_handle)
    {
        return None;
    }
    let mut storage_shape = crate::shape_projection::storage_shape_for_java_type(
        representations,
        payload_shape.java_ty.clone(),
    );
    // Reifying a generic argument recovers its physical value, including
    // solved allocation identity below optional/container boundaries.
    storage_shape.native_allocation = payload_shape.native_allocation;
    storage_shape.nested_native_allocations = payload_shape.nested_native_allocations.clone();
    storage_shape.nested_collection_views = payload_shape.nested_collection_views.clone();
    if storage_shape.java_ty == payload_shape.java_ty {
        storage_shape.retain_nominal_java_type(payload_shape.nominal_java_type());
    }
    if matches!(
        payload_shape.view,
        ViewShape::ListInterface | ViewShape::JavaSemanticHash
    ) {
        storage_shape.view = payload_shape.view.clone();
    }
    let storage_ty = emit_type(
        &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &storage_shape,
            facts,
            representations,
        ),
    );
    let arg_name = rust_identifier_token(arg_name);
    if matches!(
        payload_shape.ownership,
        OwnershipShape::Owned | OwnershipShape::CopyValue
    ) && let Some(type_param) = owner
        .type_params
        .iter()
        .find(|type_param| java_type_mentions_type_param(declared_ty, type_param))
        && let Some((_adapter, source_arg, trait_path, payload_type)) =
            erased_interface_retarget_for_hierarchy_return(
                owner,
                type_param,
                &payload_shape.java_ty,
                program,
                facts,
                representations,
                signatures,
            )
    {
        debug_assert_eq!(payload_type, storage_ty);
        let source_trait = trait_path.replace("JavaErasedValue", &source_arg);
        return Some(format!(
            "{{ let __java_erased_argument = Box::new({arg_name}) as Box<dyn std::any::Any>; match __java_erased_argument.downcast::<{storage_ty}>() {{ Ok(__java_direct_argument) => *__java_direct_argument, Err(__java_erased_argument) => {{ let __java_interface_argument = *__java_erased_argument.downcast::<Box<dyn {source_trait}>>().expect(\"invalid Java boxed generic hierarchy argument carrier\"); std::clone::Clone::clone(__java_interface_argument.as_ref().as_any().downcast_ref::<{storage_ty}>().expect(\"invalid Java generic hierarchy argument\")) }} }} }}"
        ));
    }
    // Reify an owned copy of the reference, never a loan to a container
    // payload. The temporary handle lives through the override call.
    let value = if borrowed_native_handle {
        format!("std::clone::Clone::clone({arg_name})")
    } else {
        arg_name
    };
    let downcast = format!(
        "(Box::new({value}) as Box<dyn std::any::Any>).downcast::<{storage_ty}>().expect(\"invalid Java generic hierarchy argument\")"
    );
    if let RustType::Option(stored) = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        &storage_shape, facts, representations,
    )
        && let RustType::Option(target) = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            payload_shape, facts, representations,
        )
        && let RustType::Ref { mutable, inner, .. } = target.as_ref()
        && inner == &stored
    {
        let view = if *mutable { "as_mut" } else { "as_ref" };
        return Some(format!("{downcast}.{view}().{view}()"));
    }
    Some(match payload_shape.ownership {
        OwnershipShape::Owned | OwnershipShape::CopyValue => format!("*{downcast}"),
        OwnershipShape::SharedBorrow => format!("&*{downcast}"),
        OwnershipShape::MutableBorrow => format!("&mut *{downcast}"),
    })
}

/// Compare two hierarchy methods after viewing both declarations through the
/// concrete payload type.
///
/// Java override identity applies superclass substitutions before erasure. A
/// carrier rooted at `Base<T>::write(T)` must therefore dispatch a
/// `Child extends Base<String>` payload to `Child::write(String)`, including
/// the overload-qualified Rust name selected for that concrete declaration.
fn source_hierarchy_methods_share_specialized_slot(
    program: &Program,
    target: &TypeDecl,
    root_owner: &TypeDecl,
    root_method: &MethodDecl,
    candidate_owner: &TypeDecl,
    candidate_method: &MethodDecl,
) -> bool {
    if root_method.name != candidate_method.name
        || root_method.type_params.len() != candidate_method.type_params.len()
    {
        return false;
    }
    let specialized_slot = |owner: &TypeDecl, method: &MethodDecl| {
        let substitutions =
            crate::inherited_members::source_class_ancestor_type_arguments(program, target, owner)
                .unwrap_or_default()
                .into_iter()
                .filter(|(name, _)| !method.type_params.contains(name))
                .collect::<HashMap<_, _>>();
        let mut specialized = method.clone();
        for param in &mut specialized.params {
            param.ty = crate::resolve::substitute_method_type_variables(&param.ty, &substitutions);
        }
        crate::java_signature::JavaCallableSlotKey::source_method(&specialized)
    };
    specialized_slot(root_owner, root_method) == specialized_slot(candidate_owner, candidate_method)
}

fn fixed_source_self_iterator_carrier_return(
    call: &str,
    carrier_owner: &TypeDecl,
    carrier_method: &MethodDecl,
    payload_owner: &TypeDecl,
    payload_method: &MethodDecl,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    exceptions: MethodExceptionPlan,
    signatures: &SignaturePlan,
) -> Option<String> {
    if carrier_owner.type_params.is_empty()
        || !payload_owner.type_params.is_empty()
        || !signatures.source_self_iterator(carrier_owner, carrier_method)
        || carrier_method.span != payload_method.span
        || carrier_method.original_type_context.is_none()
        || carrier_method.original_type_context != payload_method.original_type_context
    {
        return None;
    }
    let substitutions = crate::inherited_members::source_ancestor_type_arguments(
        program, payload_owner, carrier_owner,
    )?;
    if crate::resolve::substitute_method_type_variables(&carrier_method.return_type, &substitutions)
        != payload_method.return_type
    {
        return None;
    }
    let signature = signatures.method_signature(carrier_owner, carrier_method)?;
    let specialized = crate::shape_projection::specialize_source_method_signature(
        signature, carrier_method, &substitutions, representations,
    );
    let render = |shape| crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        shape, facts, representations,
    );
    let target = render(signature.return_shape()?);
    let actual = render(specialized.return_shape()?);
    if target == actual || [&target, &actual].iter().any(|ty| {
        !matches!(ty, RustType::Generic { base, .. } if base == "JavaIterator")
    }) {
        return None;
    }
    // The variant constructor fixes the instantiation through its original
    // superclass edge. Forward the whole owning cursor without rewrapping
    // items or changing the receiver identity.
    let target = emit_type(&target);
    Some(if exceptions.wrap_returns_in_result() {
        format!("{call}.map(|__java_cursor| {})", recover_generic_hierarchy_value("__java_cursor", &target))
    } else {
        recover_generic_hierarchy_value(call, &target)
    })
}

fn adapt_source_hierarchy_carrier_covariant_return(
    call: String,
    enum_name: &str,
    carrier_owner: &TypeDecl,
    carrier_method: &MethodDecl,
    payload_method: Option<&MethodDecl>,
    payload_owner: Option<&TypeDecl>,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    exceptions: MethodExceptionPlan,
    signatures: &SignaturePlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> String {
    runtime_fragments.transaction_value(|runtime_fragments| {

    let Some(payload_method) = payload_method else {
        return call;
    };
    if let Some(payload_owner) = payload_owner
        && let Some(cursor) = fixed_source_self_iterator_carrier_return(
            &call, carrier_owner, carrier_method, payload_owner, payload_method,
            program, facts, representations, exceptions, signatures,
        )
    {
        return cursor;
    }
    if let Some(type_param) = nominal_java_type_name(&carrier_method.return_type)
        && carrier_owner
            .type_params
            .iter()
            .any(|name| name == type_param)
        && !java_type_mentions_type_param(&payload_method.return_type, type_param)
    {
        // A concrete hierarchy variant can fix the root class's generic
        // return (`Reader<O>::read`) to a concrete type
        // (`RealReader::read -> ObservationReal`).  The carrier variant is
        // only constructible at that matching instantiation, but Rust cannot
        // express the relationship in the enum definition. Reify the same
        // construction invariant at dispatch through `Any`, just as the
        // argument-side carrier adapter does for specialized parameters.
        let erased_interface_retarget = erased_interface_retarget_for_hierarchy_return(
            carrier_owner,
            type_param,
            &payload_method.return_type,
            program,
            facts,
            representations,
            signatures,
        );
        let type_param = rust_identifier_token(type_param);
        let recover = |value: &str| {
            if let Some((adapter, source_arg, trait_path, payload_type)) =
                erased_interface_retarget.as_ref()
            {
                return format!(
                    "{{ let __java_erased_value = Box::new({value}) as Box<dyn std::any::Any>; match __java_erased_value.downcast::<{type_param}>() {{ Ok(__java_direct_value) => *__java_direct_value, Err(__java_erased_value) => {{ let __java_value = *__java_erased_value.downcast::<{payload_type}>().expect(\"invalid Java generic hierarchy payload return\"); *(Box::new(Box::new({adapter}::<{source_arg}, JavaErasedValue>::new(Box::new(__java_value) as Box<dyn {source_trait}>)) as Box<dyn {trait_path}>) as Box<dyn std::any::Any>).downcast::<{type_param}>().expect(\"invalid Java generic hierarchy return\") }} }} }}",
                    source_trait = trait_path.replace("JavaErasedValue", source_arg),
                );
            }
            recover_generic_hierarchy_value(value, &type_param)
        };
        let optional_payload = signatures.method_return_shape(carrier_owner, carrier_method)
            .is_some_and(|shape| shape.optional_element_type().is_some())
            && payload_owner.and_then(|owner| signatures.method_return_shape(owner, payload_method))
                .is_some_and(|shape| shape.optional_element_type().is_some());
        let recover_carrier = |value: &str| {
            if optional_payload {
                format!("({value}).map(|__java_present| {})", recover("__java_present"))
            } else {
                recover(value)
            }
        };
        return if exceptions.wrap_returns_in_result() {
            format!("{call}.map(|__java_value| {})", recover_carrier("__java_value"))
        } else {
            recover_carrier(&call)
        };
    }
    // Covariance can cross more than one carrier root. Adapt the solved
    // success payload exactly as other forwarding impls do; choosing a single
    // carrier merely from the concrete class name loses intermediate views.
    if let Some(payload_owner) = payload_owner
        && let Some(target) = signatures.method_return_shape(carrier_owner, carrier_method)
        && let Some(actual) = signatures.method_return_shape_by_rust_name(
            &payload_owner.name,
            &crate::java_signature::source_method_rust_name(payload_method),
        )
        && target.java_ty != actual.java_ty
        && facts
            .hierarchy_subtype_policy(
                &actual
                    .optional_element_type()
                    .unwrap_or_else(|| actual.java_ty.clone()),
                &target
                    .optional_element_type()
                    .unwrap_or_else(|| target.java_ty.clone()),
            )
            .reaches()
    {
        // A fixed payload variant (Leaf extends Root<String>) is valid only
        // in Root<String>. Reify that same construction invariant for a
        // returned Root<String> viewed by this generic Root<B> forwarder,
        // just as for the scalar B return above. This moves the existing
        // carrier, including its canonical handles; it does not copy objects.
        if matches!(target.dispatch, DispatchShape::ClosedEnum { .. })
            && target.dispatch == actual.dispatch
            && target.ownership == OwnershipShape::Owned
            && actual.ownership == OwnershipShape::Owned
            && carrier_owner
                .type_params
                .iter()
                .any(|param| java_type_mentions_type_param(&target.java_ty, param))
            && let Some(bindings) = crate::inherited_members::source_ancestor_type_arguments(
                program,
                payload_owner,
                carrier_owner,
            )
            && crate::resolve::substitute_method_type_variables(&target.java_ty, &bindings)
                == actual.java_ty
        {
            let rust_target = emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    &target,
                    facts,
                    representations,
                ),
            );
            return if exceptions.wrap_returns_in_result() {
                format!(
                    "{call}.map(|__java_value| {})",
                    recover_generic_hierarchy_value("__java_value", &rust_target)
                )
            } else {
                recover_generic_hierarchy_value(&call, &rust_target)
            };
        }
        return adapt_trait_impl_forwarded_return(
            call,
            Some(&target),
            &Some(actual),
            exceptions,
            facts,
         runtime_fragments);
    }
    let Some(carrier_return_name) = nominal_java_type_name(&carrier_method.return_type) else {
        return call;
    };
    let Some(payload_return_name) = nominal_java_type_name(&payload_method.return_type) else {
        return call;
    };
    if crate::stdlib::canonical_external_receiver_type_key(carrier_return_name)
        == crate::stdlib::canonical_external_receiver_type_key(payload_return_name)
    {
        return call;
    }
    let Some((return_carrier, _)) =
        representations.source_hierarchy_carrier_constructor_parts(carrier_return_name)
    else {
        return call;
    };
    let Some((payload_carrier, payload_variant)) =
        representations.source_hierarchy_carrier_parts_for_variant(payload_return_name)
    else {
        return call;
    };
    if return_carrier != enum_name || payload_carrier != enum_name {
        return call;
    }
    let constructor = format!(
        "{enum_name}::{}",
        closed_enum_payload_constructor_name(&payload_variant)
    );
    if exceptions.wrap_returns_in_result() {
        format!("{call}.map({constructor})")
    } else {
        format!("{constructor}({call})")
    }

    })
}

fn recover_generic_hierarchy_value(value: &str, target: &str) -> String {
    format!(
        "*(Box::new({value}) as Box<dyn std::any::Any>).downcast::<{target}>().expect(\"invalid Java generic hierarchy return\")"
    )
}

pub(crate) fn erased_interface_retarget_for_hierarchy_return(
    carrier_owner: &TypeDecl,
    carrier_type_param: &str,
    payload_return: &JavaType,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
) -> Option<(String, String, String, String)> {
    let index = carrier_owner
        .type_params
        .iter()
        .position(|name| name == carrier_type_param)?;
    let bound = carrier_owner.type_param_bounds.get(index)?.as_ref()?;
    let JavaType::Named {
        name: interface_name,
        args: bound_args,
    } = bound
    else {
        return None;
    };
    if bound_args.len() != 1
        || !matches!(bound_args[0], JavaType::Wildcard(None))
        || representations
            .erased_wildcard_bound_carrier_for(interface_name, 0)
            .is_none()
    {
        return None;
    }
    let payload_name = nominal_java_type_name(payload_return)?;
    let payload_decl =
        find_type_decl_for_owner_context(program, &carrier_owner.name, payload_name)?;
    let interface = find_type_decl_for_owner_context(program, &carrier_owner.name, interface_name)?;
    if interface.kind != TypeKind::Interface
        || !generic_interface_supports_retarget_adapter(program, interface, signatures)
    {
        return None;
    }
    let declared_args = interface_type_arguments_in_target(program, payload_decl, interface)?;
    let actual_args = match payload_return {
        JavaType::Named { args, .. } => args.as_slice(),
        _ => &[],
    };
    let substitutions = payload_decl
        .type_params
        .iter()
        .cloned()
        .zip(actual_args.iter().cloned())
        .collect();
    let source_args = declared_args
        .iter()
        .map(|arg| crate::resolve::substitute_method_type_variables(arg, &substitutions))
        .collect::<Vec<_>>();
    let [source_arg] = source_args.as_slice() else {
        return None;
    };
    let source_arg = emit_type(
        &crate::slot_render::rust_type_for_java_generic_arg_with_representations(
            source_arg,
            &crate::effective_facts::EffectiveFacts::new(facts),
            representations,
        ),
    );
    let payload_shape = crate::shape_projection::storage_shape_for_java_type(
        representations,
        payload_return.clone(),
    );
    let payload_type = emit_type(
        &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &payload_shape,
            facts,
            representations,
        ),
    );
    let trait_name = rust_name_for_java_named_type(interface_name);
    Some((
        generic_interface_retarget_adapter_name(interface_name),
        source_arg,
        format!("{trait_name}<JavaErasedValue>"),
        payload_type,
    ))
}

fn nominal_java_type_name(ty: &JavaType) -> Option<&str> {
    match ty {
        JavaType::Nullable(inner) => nominal_java_type_name(inner),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name.as_str()),
        _ => None,
    }
}

fn java_type_mentions_type_param(ty: &JavaType, type_param: &str) -> bool {
    match ty {
        JavaType::Nullable(inner) => java_type_mentions_type_param(inner, type_param),
        JavaType::Unknown(name) => name == type_param,
        JavaType::Named { name, args } => {
            name == type_param
                || args
                    .iter()
                    .any(|arg| java_type_mentions_type_param(arg, type_param))
        }
        JavaType::Array(element)
        | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(element)))
        | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(element))) => {
            java_type_mentions_type_param(element, type_param)
        }
        _ => false,
    }
}

fn source_hierarchy_carrier_receiver_plan(
    variants: &[String],
    owner: &TypeDecl,
    method: &MethodDecl,
    representations: &RepresentationPlan,
    support_program: &Program,
    signatures: &SignaturePlan,
    support_signatures: &SignaturePlan,
) -> ReceiverPlan {
    if source_hierarchy_carrier_uses_only_interior_mutable_handles(
        &JavaType::Named {
            name: owner.name.clone(),
            args: owner
                .type_params
                .iter()
                .cloned()
                .map(JavaType::Unknown)
                .collect(),
        },
        representations,
    ) {
        // The enum is the Java reference value and every payload already
        // carries interior mutability.  Forwarding through `_with_outer`
        // mutates the referenced object, not the enum binding, so requiring
        // `&mut self` would incorrectly turn Java reference mutation into
        // Rust variable mutation.
        return ReceiverPlan::Shared;
    }
    let mut receiver = signatures
        .method_receiver(owner, method)
        .unwrap_or(ReceiverPlan::Shared);
    for variant in variants {
        let Some(variant_ty) =
            find_type_decl_for_owner_context(support_program, &owner.name, variant)
        else {
            continue;
        };
        // A hierarchy lookup can return both the inherited declaration and a
        // concrete override.  Receiver capability is a join across every
        // compatible implementation: selecting the first candidate can keep
        // the carrier at `&self` even though a derived payload needs `&mut
        // self`.
        let variant_needs_mutable =
            implementing_method_candidates_in_hierarchy(variant_ty, method, support_program)
                .into_iter()
                .filter(|(_, candidate)| {
                    trait_impl_method_compatibility_error(method, candidate).is_none()
                })
                .any(|(implementation_owner, implementation_method)| {
                    signatures
                        .method_receiver(implementation_owner, implementation_method)
                        .or_else(|| {
                            support_signatures
                                .method_receiver(implementation_owner, implementation_method)
                        })
                        .is_some_and(|receiver| receiver == ReceiverPlan::Mutable)
                });
        if variant_needs_mutable {
            receiver = ReceiverPlan::Mutable;
            break;
        }
    }
    receiver
}

/// Whether a closed source-hierarchy carrier is entirely made of shared,
/// interior-mutable payload handles.
///
/// Such a carrier is itself a cheap Java-reference value.  Cloning it keeps
/// object identity, and mutating a payload does not require mutable access to
/// the enum binding.  Keep this query canonical so method forwarding and
/// emitted call ABIs cannot make opposite ownership decisions.
pub(crate) fn source_hierarchy_carrier_uses_only_interior_mutable_handles(
    java_ty: &JavaType,
    representations: &RepresentationPlan,
) -> bool {
    let java_ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
    let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = &java_ty else {
        return false;
    };
    let Some(entry) = representations.type_representation(name) else {
        return false;
    };
    let ObjectRepresentation::SourceHierarchyCarrier { variants, .. } = entry.representation()
    else {
        return false;
    };
    !variants.is_empty()
        && !representations.anonymous_class_base_requires_virtual_carrier(name)
        && variants.iter().all(|variant| {
            let placement = storage_placement_for_emitted_type_name(representations, variant);
            placement.shared() && placement.interior_mutable() && placement.is_implemented()
        })
}

/// Keep Java member lookup distinct from a preselected emitted accessor name.
/// Both use the same field storage naming as carrier accessor emission below.
pub(crate) enum SourceCarrierFieldName<'a> {
    Java(&'a str),
    Rust(&'a str),
}

pub(crate) fn source_hierarchy_carrier_field_access_name(
    ty: &TypeDecl,
    query: SourceCarrierFieldName<'_>,
    program: &Program,
) -> Option<String> {
    let storage = source_hierarchy_carrier_field_storage_name(ty, query, program)?;
    source_hierarchy_field_getter_names(ty, program, false).remove(&storage)
}

fn source_hierarchy_carrier_field_storage_name(
    ty: &TypeDecl,
    query: SourceCarrierFieldName<'_>,
    program: &Program,
) -> Option<String> {
    if let SourceCarrierFieldName::Java(name) = query
        && let Some(field) = crate::java_naming::source_instance_field_decl(ty, name)
    {
        return Some(crate::java_naming::source_instance_field_rust_name(
            ty,
            &field.name,
        ));
    }
    for member in &ty.members {
        if let Member::Field(field) = member
            && !field.modifiers.contains(&Modifier::Static)
        {
            let rust_name = crate::java_naming::source_instance_field_rust_name(ty, &field.name);
            if matches!(query, SourceCarrierFieldName::Rust(name) if name == rust_name) {
                return Some(rust_name);
            }
        }
    }
    for inherited in crate::inherited_members::inherited_instance_field_refs_for_type(ty, program) {
        let rust_name =
            crate::inherited_members::inherited_instance_field_rust_name_for_type_in_programs(
                ty,
                &inherited,
                &[program],
            );
        let selected = match query {
            SourceCarrierFieldName::Rust(name) => name == rust_name,
            SourceCarrierFieldName::Java(name) => {
                find_type_decl_for_owner_context(program, &ty.name, inherited.declaring_type())
                    .and_then(|owner| crate::java_naming::source_instance_field_decl(owner, name))
                    .is_some_and(|field| field.name == inherited.field().name)
            }
        };
        if selected {
            return Some(rust_name);
        }
    }
    None
}

fn source_hierarchy_carrier_field_accessors(
    variants: &[String],
    representations: &RepresentationPlan,
    facts: &FactSet,
    signatures: &SignaturePlan,
    ty: &TypeDecl,
    support_program: &Program,
    has_anonymous_variant: bool,
    anonymous_sync: bool,
) -> Vec<String> {
    let mut accessors = Vec::new();
    let mut emitted_names = HashSet::new();
    for member in &ty.members {
        let Member::Field(field) = member else {
            continue;
        };
        let rust_name = crate::java_naming::source_instance_field_rust_name(ty, &field.name);
        if emitted_names.insert(rust_name.clone())
            && let Some(accessor) = source_hierarchy_carrier_field_accessor(
                variants,
                representations,
                facts,
                signatures,
                ty,
                ty,
                field,
                &rust_name,
                support_program,
                has_anonymous_variant,
                anonymous_sync,
                !ty.type_params.is_empty(),
            )
        {
            accessors.push(accessor);
        }
    }

    // Carrier payload structs flatten inherited instance storage, so the
    // carrier must expose that same field surface.  Otherwise an inherited
    // method body lowered on a concrete child can cast another Java reference
    // to the hierarchy carrier but then has no way to read the declaring
    // superclass's field.  Use the shared inherited-field naming plan so
    // hidden fields and the struct layout keep one canonical identity.
    for inherited in
        crate::inherited_members::inherited_instance_field_refs_for_type(ty, support_program)
    {
        let rust_name =
            crate::inherited_members::inherited_instance_field_rust_name_for_type_in_programs(
                ty,
                &inherited,
                &[support_program],
            );
        if !emitted_names.insert(rust_name.clone()) {
            continue;
        }
        let Some(declaring_ty) =
            find_type_decl_for_owner_context(support_program, &ty.name, inherited.declaring_type())
        else {
            continue;
        };
        if let Some(accessor) = source_hierarchy_carrier_field_accessor(
            variants,
            representations,
            facts,
            signatures,
            ty,
            declaring_ty,
            inherited.field(),
            &rust_name,
            support_program,
            has_anonymous_variant,
            anonymous_sync,
            !ty.type_params.is_empty(),
        ) {
            accessors.push(accessor);
        }
    }
    accessors
}

fn source_hierarchy_carrier_field_accessor(
    variants: &[String],
    representations: &RepresentationPlan,
    facts: &FactSet,
    signatures: &SignaturePlan,
    carrier_owner: &TypeDecl,
    ty: &TypeDecl,
    field: &FieldDecl,
    rust_name: &str,
    support_program: &Program,
    has_anonymous_variant: bool,
    anonymous_sync: bool,
    has_type_marker: bool,
) -> Option<String> {
    if field.modifiers.contains(&Modifier::Static) {
        return None;
    }
    let getter_name = source_hierarchy_field_getter_names(carrier_owner, support_program, false)
        .remove(rust_name).expect("emitted carrier field must have one allocated getter");
    let rust_name = rust_identifier_token(&getter_name);
    let field_shape = signatures.required_declared_field_shape(ty, field);
    let return_ty = emit_type(&source_hierarchy_virtual_dispatch_field_type(
        ty, field, signatures, facts, representations,
    ));
    // A concrete subclass fixes the ancestor binder independently of
    // the enum's Rust type parameter. A variant built with that Java
    // substitution can project the original field through a checked
    // borrow instead of coercing or copying the whole payload.
    let specialized_storage = |variant: &str| {
        let JavaType::Named { name: binder, args } = &field.ty else { return false; };
        if !args.is_empty() || !ty.type_params.contains(binder)
            || field_shape.optional_element_type().is_none()
        {
            return false;
        }
        let Some(child) = find_type_decl_for_owner_context(support_program, &ty.name, variant)
            else { return false; };
        if child.name == ty.name || !child.type_params.is_empty() {
            return false;
        }
        crate::inherited_members::source_class_ancestor_type_arguments(support_program, child, ty)
            .and_then(|substitution| substitution.get(binder).cloned())
            .is_some_and(|actual| !matches!(actual, JavaType::Wildcard(_) | JavaType::Unknown(_)))
    };
    let checked_reference = |slot: &str| {
        format!("(&{slot} as &dyn std::any::Any).downcast_ref::<{return_ty}>().expect(\"invalid Java hierarchy field carrier\")")
    };
    let checked_mutable_reference = |slot: &str| {
        format!("(&mut {slot} as &mut dyn std::any::Any).downcast_mut::<{return_ty}>().expect(\"invalid Java hierarchy field carrier\")")
    };
    let mut arms = variants
        .iter()
        .map(|variant| {
            let receiver =
                source_hierarchy_carrier_payload_receiver("value", variant, representations, false);
            let storage_name =
                rust_identifier_token(&source_hierarchy_carrier_variant_field_storage_name(
                    variant,
                    ty,
                    field,
                    support_program,
                ));
            let storage = format!("{receiver}.{storage_name}");
            let projection = if specialized_storage(variant) {
                format!("std::clone::Clone::clone({})", checked_reference(&storage))
            } else {
                source_class_bound_field_read_from_shape(&field_shape, &storage)
            };
            format!("            Self::{variant}(value, ..) => {projection},")
        })
        .collect::<Vec<_>>();
    if has_anonymous_variant {
        let getter = source_hierarchy_virtual_dispatch_field_getter_name(ty, &field.name, support_program);
        let receiver = if anonymous_sync {
            "value.lock().unwrap()"
        } else {
            "value"
        };
        arms.push(format!(
            "            Self::Anonymous(value) => {receiver}.{getter}(),"
        ));
    }
    arms.extend(source_hierarchy_type_marker_arm(variants, has_type_marker));
    let arms = arms.join("\n");
    let clone_bounds = (!source_hierarchy_carrier_field_accessor_returns_copy(&field.ty))
        .then(|| {
            ty.type_params
                .iter()
                .filter(|type_param| java_type_contains_named_type(&field.ty, type_param))
                .map(|type_param| format!("{type_param}: Clone"))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let where_clause = if clone_bounds.is_empty() {
        String::new()
    } else {
        format!(" where {}", clone_bounds.join(", "))
    };
    let getter = format!(
        "    pub fn {rust_name}(&self) -> {return_ty}{where_clause} {{\n        match self {{\n{arms}\n        }}\n    }}"
    );
    if has_anonymous_variant {
        return Some(getter);
    }
    let Some(setter_mutable) =
        source_hierarchy_carrier_field_setter_mutable(representations, variants)
    else {
        return Some(getter);
    };
    let all_variants_have_mutable_storage = !setter_mutable;
    let setter_name = source_hierarchy_carrier_field_setter_name(&field.name);
    let setter_arms = variants
        .iter()
        .map(|variant| {
            let receiver =
                source_hierarchy_carrier_payload_receiver("value", variant, representations, true);
            let storage_name =
                rust_identifier_token(&source_hierarchy_carrier_variant_field_storage_name(
                    variant,
                    ty,
                    field,
                    support_program,
                ));
            let storage = format!("{receiver}.{storage_name}");
            let target = if specialized_storage(variant) {
                format!("*{}", checked_mutable_reference(&storage))
            } else {
                storage
            };
            format!("            Self::{variant}(value, ..) => {target} = __java_value,")
        })
        .chain(source_hierarchy_type_marker_arm(variants, has_type_marker))
        .collect::<Vec<_>>()
        .join("\n");
    let setter_receiver = if all_variants_have_mutable_storage {
        "&self"
    } else {
        "&mut self"
    };
    let setter = format!(
        "    pub fn {setter_name}({setter_receiver}, __java_value: {return_ty}) {{\n        match self {{\n{setter_arms}\n        }}\n    }}"
    );
    if !all_variants_have_mutable_storage
        || variants
            .iter()
            .any(|variant| storage_placement_for_emitted_type_name(representations, variant).sync())
    {
        return Some(format!("{getter}\n\n{setter}"));
    }
    let mutable_arms = variants
        .iter()
        .map(|variant| {
            let storage_name = rust_identifier_token(
                &source_hierarchy_carrier_variant_field_storage_name(
                    variant,
                    ty,
                    field,
                    support_program,
                ),
            );
            let storage = format!("value.{storage_name}");
            let projection = if specialized_storage(variant) {
                checked_mutable_reference(&storage)
            } else {
                format!("&mut {storage}")
            };
            format!(
                "            Self::{variant}(value, ..) => std::cell::RefMut::map(value.borrow_mut(), |value| {projection}),"
            )
        })
        .chain(source_hierarchy_type_marker_arm(variants, has_type_marker))
        .collect::<Vec<_>>()
        .join("\n");
    Some(format!(
        "{getter}\n\n{setter}\n\n    pub fn {rust_name}_mut(&self) -> std::cell::RefMut<'_, {return_ty}> {{\n        match self {{\n{mutable_arms}\n        }}\n    }}"
    ))
}

fn source_hierarchy_carrier_field_accessor_returns_copy(java_ty: &JavaType) -> bool {
    matches!(java_ty, JavaType::Primitive(_))
}

fn source_hierarchy_carrier_payload_receiver(
    binding: &str,
    variant: &str,
    representations: &RepresentationPlan,
    mutable: bool,
) -> String {
    let placement = storage_placement_for_emitted_type_name(representations, variant);
    if !placement.shared() || !placement.interior_mutable() {
        return binding.to_string();
    }
    if placement.sync() {
        format!("{binding}.lock().unwrap()")
    } else if mutable {
        format!("{binding}.borrow_mut()")
    } else {
        format!("{binding}.borrow()")
    }
}

fn source_hierarchy_carrier_variant_field_storage_name(
    variant: &str,
    declaring_ty: &TypeDecl,
    field: &FieldDecl,
    support_program: &Program,
) -> String {
    let Some(variant_ty) =
        find_type_decl_for_owner_context(support_program, &declaring_ty.name, variant)
    else {
        return rust_identifier_token(&crate::parser::to_snake_case(&field.name));
    };
    if variant_ty.name == declaring_ty.name {
        return crate::java_naming::source_instance_field_rust_name(variant_ty, &field.name);
    }
    let inherited_fields = crate::inherited_members::inherited_instance_field_refs_for_type(
        variant_ty,
        support_program,
    );
    let Some(inherited) = inherited_fields.iter().find(|inherited| {
        crate::facts::external_type_name_matches(inherited.declaring_type(), &declaring_ty.name)
            && inherited.field().name == field.name
    }) else {
        return rust_identifier_token(&crate::parser::to_snake_case(&field.name));
    };
    crate::inherited_members::inherited_instance_field_rust_name_for_type_in_programs(
        variant_ty,
        inherited,
        &[support_program],
    )
}

/// The payload a carrier variant stores.
///
/// A variant payload is a *slot* of its type like any other, so a shared type
/// sits behind its handle here too. Storing it bare made extraction hand back a
/// bare value regardless of the consumer --
/// `match line { HeaderLineValue::FormatLine(v) => v }` typed `FormatLine` into
/// a slot expecting `Rc<FormatLine>` -- and no wrapping at consumers fixes that
/// in general. Construction uses the same placement, so the two agree.
/// See [0002b](../claude_audits/0002b-shared-representation-design.md).
fn carrier_variant_payload_type(variant: &str, facts: &FactSet) -> String {
    let placement = facts.storage_placement_for(variant);
    if placement.shared() && placement.is_implemented() {
        placement.wrap(variant.to_string())
    } else {
        variant.to_string()
    }
}

fn source_hierarchy_carrier_variant_payload_type(
    representation_name: &str,
    emitted_name: &str,
    representations: &RepresentationPlan,
) -> String {
    // Nested source types can reach this boundary under their flattened Rust
    // representation name.  Use the same emitted-name-aware lookup as the
    // carrier's forwarding and identity methods so the declared payload and
    // every operation on it agree about whether it is handle-backed.
    let placement = storage_placement_for_emitted_type_name(representations, representation_name);
    if placement.shared() && placement.is_implemented() {
        placement.wrap(emitted_name.to_string())
    } else {
        emitted_name.to_string()
    }
}

fn emitted_carrier_variant_payload_name(
    program: &Program,
    owner_name: &str,
    representation_name: &str,
) -> String {
    let Some(payload) = find_type_decl_for_owner_context(program, owner_name, representation_name)
    else {
        return representation_name.to_string();
    };
    let Some(owner) = find_type_decl_for_owner_context(program, owner_name, owner_name) else {
        return crate::item_assembly::rust_use_name_for_source_type(payload);
    };
    let Some(bindings) = source_hierarchy_variant_root_bindings(program, owner, payload) else {
        return crate::item_assembly::rust_use_name_for_source_type(payload);
    };
    let base = rust_name_for_java_named_type(&payload.name);
    if payload.type_params.is_empty() {
        return base;
    }
    format!(
        "{base}<{}>",
        payload
            .type_params
            .iter()
            .map(|param| {
                let ty = &bindings[param];
                emit_type(&crate::slot_render::rust_type_for_java_type(ty))
            })
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Re-express a payload's class binders in the root carrier's declaration
/// frame. Only an invertible direct-parameter ancestor mapping proves this;
/// structured/existential cases keep their existing explicit gap.
fn source_hierarchy_variant_root_bindings(
    program: &Program,
    owner: &TypeDecl,
    payload: &TypeDecl,
) -> Option<HashMap<String, JavaType>> {
    if owner.name == payload.name {
        return Some(
            owner
                .type_params
                .iter()
                .map(|name| {
                    (
                        name.clone(),
                        JavaType::Named {
                            name: name.clone(),
                            args: Vec::new(),
                        },
                    )
                })
                .collect(),
        );
    }
    let ancestor =
        crate::inherited_members::source_ancestor_type_arguments(program, payload, owner)?;
    let mut bindings = HashMap::new();
    for root in &owner.type_params {
        let actual = ancestor.get(root)?;
        let name = match actual {
            JavaType::Named { name, args } if args.is_empty() => name,
            JavaType::Unknown(name) => name,
            _ => return None,
        };
        if !payload.type_params.contains(name) || bindings.contains_key(name) {
            return None;
        }
        bindings.insert(
            name.clone(),
            JavaType::Named {
                name: root.clone(),
                args: Vec::new(),
            },
        );
    }
    payload
        .type_params
        .iter()
        .all(|param| bindings.contains_key(param))
        .then_some(bindings)
}

fn storage_placement_for_emitted_type_name(
    representations: &RepresentationPlan,
    emitted_name: &str,
) -> crate::storage_strategy::StoragePlacement {
    representations
        .type_representations()
        .find(|entry| rust_name_for_java_named_type(entry.java_name()) == emitted_name)
        .map(|entry| representations.storage_placement_for(entry.java_name()))
        .unwrap_or_else(|| representations.storage_placement_for(emitted_name))
}

fn java_enum_payload_accessor_methods(
    ty: &TypeDecl,
    variants: &[String],
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> String {
    runtime_fragments.transaction_value(|runtime_fragments| {

    if crate::constructor_plan::enum_requires_instance_initialization(ty) {
        return String::new();
    }
    let constructor = ty.members.iter().find_map(|member| match member {
        Member::Constructor(constructor) => Some(constructor),
        _ => None,
    });
    let field_initializers = constructor
        .map(java_enum_constructor_field_initializers)
        .unwrap_or_default();
    let field_types = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => {
                Some((field.name.clone(), field.ty.clone()))
            }
            _ => None,
        })
        .collect::<HashMap<_, _>>();
    let constants = java_enum_constant_args(ty);
    let immutable_accessors = field_initializers
        .into_iter()
        .filter(|(field_name, _)| !source_java_enum_field_uses_state(ty, field_name))
        .filter_map(|(field_name, initializer)| {
            let field_ty = field_types.get(&field_name)?;
            let rust_return_ty = java_enum_payload_accessor_return_type_with_representations(
                field_ty,
                facts,
                representations,
            )?;
            let accessor_name = rust_identifier_token(&crate::java_naming::source_enum_field_accessor_name(ty, &field_name));
            let arms = variants
                .iter()
                .map(|variant| {
                    let rendered = constants
                        .get(variant)
                        .and_then(|args| {
                            java_enum_payload_initializer_value(
                                &initializer,
                                args,
                                field_ty,
                                facts,
                             runtime_fragments)
                        });
                    // Source-object payloads represent Java reference identity;
                    // silently substituting `Default::default()` would create a
                    // different object. Emit this accessor only when every
                    // enum constant has a statically representable initializer.
                    let value = if java_enum_payload_is_general_named_source_reference(field_ty) {
                        rendered?
                    } else {
                        rendered.unwrap_or_else(|| java_enum_payload_default_value(field_ty))
                    };
                    Some(format!("            Self::{variant} => {value},"))
                })
                .collect::<Option<Vec<_>>>()?
                .join("\n");
            Some(format!(
                "\n\n    pub fn {accessor_name}(&self) -> {rust_return_ty} {{\n        match self {{\n{arms}\n        }}\n    }}"
            ))
        })
        .collect::<Vec<_>>()
        .join("");
    let directly_initialized_fields = constructor
        .map(java_enum_constructor_field_initializers)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, _)| name)
        .collect::<HashSet<_>>();
    let evaluated_fields = constructor
        .map(|constructor| java_enum_constructor_constant_field_values(ty, constructor))
        .unwrap_or_default();
    let evaluated_accessors = ty
        .members
        .iter()
        .filter_map(|member| {
            let Member::Field(field) = member else {
                return None;
            };
            let field_name = crate::parser::to_snake_case(&field.name);
            if field.modifiers.contains(&Modifier::Static)
                || source_java_enum_field_uses_state(ty, &field_name)
                || directly_initialized_fields.contains(&field_name)
            {
                return None;
            }
            let values = variants
                .iter()
                .map(|variant| evaluated_fields.get(variant)?.get(&field_name).cloned())
                .collect::<Option<Vec<_>>>()?;
            let (rust_return_ty, rendered_values) =
                java_enum_constant_accessor_values(&field.ty, &values)?;
            let accessor_name = rust_identifier_token(&crate::java_naming::source_enum_field_accessor_name(ty, &field_name));
            let arms = variants
                .iter()
                .zip(rendered_values)
                .map(|(variant, value)| format!("            Self::{variant} => {value},"))
                .collect::<Vec<_>>()
                .join("\n");
            Some(format!(
                "\n\n    pub fn {accessor_name}(&self) -> {rust_return_ty} {{\n        match self {{\n{arms}\n        }}\n    }}"
            ))
        })
        .collect::<Vec<_>>()
        .join("");
    let state_accessors = ty
        .members
        .iter()
        .filter_map(|member| {
            let Member::Field(field) = member else {
                return None;
            };
            let field_name = crate::parser::to_snake_case(&field.name);
            if field.modifiers.contains(&Modifier::Static)
                || !source_java_enum_field_uses_state(ty, &field_name)
                || java_enum_payload_accessor_return_type(&field.ty, facts).is_none()
            {
                return None;
            }
            let shape = signatures.required_field_shape(&ty.name, &field.name);
            let rust_ty = crate::emit::emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    &shape,
                    facts,
                    representations,
                ),
            );
            let accessor_name = rust_identifier_token(&crate::java_naming::source_enum_field_accessor_name(ty, &field_name));
            let state_name = format!("__java_{}_state", field_name);
            let setter_name = format!("__java_set_{}", field_name);
            Some(format!(
                "\n\n    fn {state_name}() -> &'static std::sync::Mutex<Vec<{rust_ty}>> {{\n        static STATE: std::sync::OnceLock<std::sync::Mutex<Vec<{rust_ty}>>> = std::sync::OnceLock::new();\n        STATE.get_or_init(|| std::sync::Mutex::new(std::iter::repeat_with(Default::default).take({}).collect()))\n    }}\n\n    pub fn {accessor_name}(&self) -> {rust_ty} {{\n        Self::{state_name}().lock().expect(\"Java enum state mutex poisoned\")[self.ordinal() as usize].clone()\n    }}\n\n    pub fn {setter_name}(&self, value: {rust_ty}) {{\n        Self::{state_name}().lock().expect(\"Java enum state mutex poisoned\")[self.ordinal() as usize] = value;\n    }}",
                variants.len()
            ))
        })
        .collect::<Vec<_>>()
        .join("");
    immutable_accessors + &evaluated_accessors + &state_accessors

    })
}

pub(crate) fn source_java_enum_payload_field_emits_accessor(
    ty: &TypeDecl,
    field_name: &str,
) -> bool {
    let runtime_builder = crate::runtime_support::FragmentBuilder::new(None);
    let runtime_fragments = &runtime_builder;
    let runtime_value = (|| {

    if ty.kind != TypeKind::Enum {
        return false;
    }
    if crate::constructor_plan::enum_requires_instance_initialization(ty) {
        return ty.members.iter().any(|member| {
            matches!(member,
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static)
                && crate::parser::to_snake_case(&field.name) == field_name)
        });
    }
    if source_java_enum_field_uses_state(ty, field_name) {
        return ty.members.iter().any(|member| {
            matches!(member, Member::Field(field)
                if !field.modifiers.contains(&Modifier::Static)
                    && crate::parser::to_snake_case(&field.name) == field_name
                    && java_enum_payload_accessor_return_type(&field.ty, &FactSet::default()).is_some())
        });
    }
    let Some(constructor) = ty.members.iter().find_map(|member| match member {
        Member::Constructor(constructor) => Some(constructor),
        _ => None,
    }) else {
        return false;
    };
    let field_initializers = java_enum_constructor_field_initializers(constructor);
    let initializer = field_initializers
        .iter()
        .find_map(|(name, initializer)| (name == field_name).then_some(initializer));
    let has_initializer = initializer.is_some();
    let constants = java_enum_constant_args(ty);
    let evaluated = java_enum_constructor_constant_field_values(ty, constructor);
    let has_evaluated_initializer = !constants.is_empty()
        && evaluated.len() == constants.len()
        && evaluated
            .values()
            .all(|fields| fields.contains_key(field_name));
    (has_initializer || has_evaluated_initializer)
        && ty.members.iter().any(|member| {
            let Member::Field(field) = member else {
                return false;
            };
            if field.modifiers.contains(&Modifier::Static)
                || crate::parser::to_snake_case(&field.name) != field_name
                || java_enum_payload_accessor_return_type(&field.ty, &FactSet::default()).is_none()
            {
                return false;
            }
            !java_enum_payload_is_general_named_source_reference(&field.ty)
                || initializer.is_some_and(|initializer| {
                    !constants.is_empty()
                        && constants.values().all(|args| {
                            java_enum_payload_initializer_value(
                                initializer,
                                args,
                                &field.ty,
                                &FactSet::default(),
                             runtime_fragments)
                            .is_some()
                        })
                })
        })

    })();
    runtime_value
}

pub(crate) fn source_java_enum_field_uses_state(ty: &TypeDecl, field_name: &str) -> bool {
    if crate::constructor_plan::enum_requires_instance_initialization(ty) {
        return ty.members.iter().any(|member| {
            matches!(member,
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static)
                && crate::parser::to_snake_case(&field.name) == field_name)
        });
    }
    ty.kind == TypeKind::Enum
        && ty.members.iter().any(|member| {
            let Member::Method(method) = member else {
                return false;
            };
            method
                .body
                .as_ref()
                .is_some_and(|body| block_assigns_source_enum_field(body, field_name))
        })
}

pub(crate) fn source_java_enum_payload_accessor_is_nullable(
    ty: &TypeDecl,
    field_name: &str,
) -> bool {
    let Some(constructor) = ty.members.iter().find_map(|member| match member {
        Member::Constructor(constructor) => Some(constructor),
        _ => None,
    }) else {
        return false;
    };
    let values = java_enum_constructor_constant_field_values(ty, constructor);
    !values.is_empty()
        && values
            .values()
            .all(|fields| fields.contains_key(field_name))
        && values
            .values()
            .any(|fields| matches!(fields.get(field_name), Some(JavaEnumConstantValue::Null)))
}

fn block_assigns_source_enum_field(block: &Block, field_name: &str) -> bool {
    block
        .statements
        .iter()
        .any(|stmt| stmt_assigns_source_enum_field(stmt, field_name))
}

fn stmt_assigns_source_enum_field(stmt: &Stmt, field_name: &str) -> bool {
    match stmt {
        Stmt::Assign { target, .. } => match target {
            Expr::Var(name, _) => {
                crate::parser::to_snake_case(name.strip_prefix("this.").unwrap_or(name))
                    == field_name
            }
            Expr::FieldAccess(receiver, name, _) if matches!(receiver.as_ref(), Expr::This) => {
                crate::parser::to_snake_case(name) == field_name
            }
            _ => false,
        },
        Stmt::If {
            then_block,
            else_block,
            ..
        } => {
            block_assigns_source_enum_field(then_block, field_name)
                || else_block
                    .as_ref()
                    .is_some_and(|block| block_assigns_source_enum_field(block, field_name))
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::EnhancedFor { body, .. }
        | Stmt::Block(body)
        | Stmt::LabeledBlock { body, .. } => block_assigns_source_enum_field(body, field_name),
        Stmt::For { init, body, .. } => {
            init.iter()
                .any(|stmt| stmt_assigns_source_enum_field(stmt, field_name))
                || block_assigns_source_enum_field(body, field_name)
        }
        Stmt::Switch { cases, .. } => cases.iter().any(|case| {
            case.statements
                .iter()
                .any(|stmt| stmt_assigns_source_enum_field(stmt, field_name))
        }),
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources
                .iter()
                .any(|stmt| stmt_assigns_source_enum_field(stmt, field_name))
                || block_assigns_source_enum_field(body, field_name)
                || catches
                    .iter()
                    .any(|catch| block_assigns_source_enum_field(&catch.body, field_name))
                || finally_block
                    .as_ref()
                    .is_some_and(|block| block_assigns_source_enum_field(block, field_name))
        }
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JavaEnumPayloadInitializer {
    DirectParam(usize),
    DirectVarargsParam(usize),
    PatternCompileParam(usize),
}

#[derive(Debug, Clone, PartialEq)]
enum JavaEnumConstantValue {
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    Char(char),
    Array(Vec<JavaEnumConstantValue>),
}

fn java_enum_constructor_constant_field_values(
    ty: &TypeDecl,
    constructor: &ConstructorDecl,
) -> HashMap<String, HashMap<String, JavaEnumConstantValue>> {
    java_enum_constant_args(ty)
        .into_iter()
        .filter_map(|(variant, args)| {
            let mut values = HashMap::new();
            let mut arg_index = 0;
            for param in &constructor.params {
                if param.is_varargs {
                    let varargs = args[arg_index..]
                        .iter()
                        .map(|arg| java_enum_constant_expr_value(arg, &values, &HashMap::new()))
                        .collect::<Option<Vec<_>>>()?;
                    values.insert(
                        param.source_name.clone(),
                        JavaEnumConstantValue::Array(varargs),
                    );
                    arg_index = args.len();
                } else {
                    let value = java_enum_constant_expr_value(
                        args.get(arg_index)?,
                        &values,
                        &HashMap::new(),
                    )?;
                    values.insert(param.source_name.clone(), value);
                    arg_index += 1;
                }
            }
            let mut fields = HashMap::new();
            let body = constructor.body.as_ref()?;
            java_enum_evaluate_constructor_block(body, &values, &mut fields)?;
            Some((variant, fields))
        })
        .collect()
}

fn java_enum_evaluate_constructor_block(
    block: &Block,
    params: &HashMap<String, JavaEnumConstantValue>,
    fields: &mut HashMap<String, JavaEnumConstantValue>,
) -> Option<()> {
    for stmt in &block.statements {
        match stmt {
            Stmt::Assign { target, value } => {
                let field_name = match target {
                    Expr::Var(name, _) => name.strip_prefix("this.").map(str::to_string),
                    Expr::FieldAccess(receiver, name, _)
                        if matches!(receiver.as_ref(), Expr::This) =>
                    {
                        Some(name.clone())
                    }
                    _ => None,
                };
                let Some(field_name) = field_name else {
                    continue;
                };
                let value = java_enum_constant_expr_value(value, params, fields)?;
                fields.insert(crate::parser::to_snake_case(&field_name), value);
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
            } => {
                let JavaEnumConstantValue::Bool(condition) =
                    java_enum_constant_expr_value(condition, params, fields)?
                else {
                    return None;
                };
                if condition {
                    java_enum_evaluate_constructor_block(then_block, params, fields)?;
                } else if let Some(else_block) = else_block {
                    java_enum_evaluate_constructor_block(else_block, params, fields)?;
                }
            }
            Stmt::Block(block) => {
                java_enum_evaluate_constructor_block(block, params, fields)?;
            }
            _ => {}
        }
    }
    Some(())
}

fn java_enum_constant_expr_value(
    expr: &Expr,
    params: &HashMap<String, JavaEnumConstantValue>,
    fields: &HashMap<String, JavaEnumConstantValue>,
) -> Option<JavaEnumConstantValue> {
    match expr {
        Expr::Literal(Literal::Null) => Some(JavaEnumConstantValue::Null),
        Expr::Literal(Literal::Bool(value)) => Some(JavaEnumConstantValue::Bool(*value)),
        Expr::Literal(Literal::Int(value)) => Some(JavaEnumConstantValue::Int(*value)),
        Expr::Literal(Literal::Long(value)) => Some(JavaEnumConstantValue::Long(*value)),
        Expr::Literal(Literal::Float(value)) => Some(JavaEnumConstantValue::Float(*value)),
        Expr::Literal(Literal::Double(value)) => Some(JavaEnumConstantValue::Double(*value)),
        Expr::Literal(Literal::String(value)) => Some(JavaEnumConstantValue::String(value.clone())),
        Expr::Literal(Literal::Char(value)) => Some(JavaEnumConstantValue::Char(*value)),
        Expr::Var(name, _) => params
            .get(name)
            .or_else(|| fields.get(&crate::parser::to_snake_case(name)))
            .cloned(),
        Expr::FieldAccess(receiver, field, _) if field == "length" => {
            let JavaEnumConstantValue::Array(values) =
                java_enum_constant_expr_value(receiver, params, fields)?
            else {
                return None;
            };
            Some(JavaEnumConstantValue::Int(values.len() as i32))
        }
        Expr::FieldAccess(receiver, field, _) if matches!(receiver.as_ref(), Expr::This) => {
            fields.get(&crate::parser::to_snake_case(field)).cloned()
        }
        Expr::ArrayAccess(array, index) => {
            let JavaEnumConstantValue::Array(values) =
                java_enum_constant_expr_value(array, params, fields)?
            else {
                return None;
            };
            let JavaEnumConstantValue::Int(index) =
                java_enum_constant_expr_value(index, params, fields)?
            else {
                return None;
            };
            values.get(usize::try_from(index).ok()?).cloned()
        }
        Expr::ArrayCreation {
            initializer: Some(values),
            ..
        }
        | Expr::ArrayInitializer(values) => Some(JavaEnumConstantValue::Array(
            values
                .iter()
                .map(|value| java_enum_constant_expr_value(value, params, fields))
                .collect::<Option<Vec<_>>>()?,
        )),
        Expr::Unary {
            op: crate::java_ir::UnaryOp::Not,
            expr,
        } => {
            let JavaEnumConstantValue::Bool(value) =
                java_enum_constant_expr_value(expr, params, fields)?
            else {
                return None;
            };
            Some(JavaEnumConstantValue::Bool(!value))
        }
        Expr::Binary { op, left, right }
            if matches!(
                op,
                crate::java_ir::BinaryOp::And
                    | crate::java_ir::BinaryOp::Or
                    | crate::java_ir::BinaryOp::Eq
                    | crate::java_ir::BinaryOp::Ne
            ) =>
        {
            let left = java_enum_constant_expr_value(left, params, fields)?;
            let right = java_enum_constant_expr_value(right, params, fields)?;
            let value = match op {
                crate::java_ir::BinaryOp::And => {
                    matches!(left, JavaEnumConstantValue::Bool(true))
                        && matches!(right, JavaEnumConstantValue::Bool(true))
                }
                crate::java_ir::BinaryOp::Or => {
                    matches!(left, JavaEnumConstantValue::Bool(true))
                        || matches!(right, JavaEnumConstantValue::Bool(true))
                }
                crate::java_ir::BinaryOp::Eq => left == right,
                crate::java_ir::BinaryOp::Ne => left != right,
                _ => unreachable!(),
            };
            Some(JavaEnumConstantValue::Bool(value))
        }
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if matches!(name.as_str(), "equals") && args.len() == 1 => {
            Some(JavaEnumConstantValue::Bool(
                java_enum_constant_expr_value(receiver, params, fields)?
                    == java_enum_constant_expr_value(&args[0], params, fields)?,
            ))
        }
        _ => None,
    }
}

fn java_enum_constant_accessor_values(
    field_ty: &JavaType,
    values: &[JavaEnumConstantValue],
) -> Option<(String, Vec<String>)> {
    match field_ty {
        JavaType::String => {
            let nullable = values
                .iter()
                .any(|value| matches!(value, JavaEnumConstantValue::Null));
            let rendered = values
                .iter()
                .map(|value| match value {
                    JavaEnumConstantValue::String(value) if nullable => {
                        Some(format!("Some({value:?}.to_string())"))
                    }
                    JavaEnumConstantValue::String(value) => Some(format!("{value:?}.to_string()")),
                    JavaEnumConstantValue::Null if nullable => Some("None".to_string()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            Some((
                if nullable {
                    "Option<String>".to_string()
                } else {
                    "String".to_string()
                },
                rendered,
            ))
        }
        JavaType::Array(element) if matches!(element.as_ref(), JavaType::String) => {
            let rendered = values
                .iter()
                .map(|value| {
                    let JavaEnumConstantValue::Array(values) = value else {
                        return None;
                    };
                    let values = values
                        .iter()
                        .map(|value| match value {
                            JavaEnumConstantValue::String(value) => {
                                Some(format!("Some({value:?}.to_string())"))
                            }
                            JavaEnumConstantValue::Null => Some("None".to_string()),
                            _ => None,
                        })
                        .collect::<Option<Vec<_>>>()?;
                    Some(format!("vec![{}]", values.join(", ")))
                })
                .collect::<Option<Vec<_>>>()?;
            Some(("Vec<Option<String>>".to_string(), rendered))
        }
        JavaType::Primitive(primitive) => {
            let rust_ty = emit_type(&rust_type_for_primitive(*primitive));
            let rendered = values
                .iter()
                .map(|value| match value {
                    JavaEnumConstantValue::Bool(value) => Some(value.to_string()),
                    JavaEnumConstantValue::Int(value) => Some(value.to_string()),
                    JavaEnumConstantValue::Long(value) => Some(format!("{value}i64")),
                    JavaEnumConstantValue::Float(value) => Some(format!("{value}f32")),
                    JavaEnumConstantValue::Double(value) => Some(format!("{value}f64")),
                    JavaEnumConstantValue::Char(value) => Some(format!("{value:?}")),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?;
            Some((rust_ty, rendered))
        }
        _ => None,
    }
}

fn java_enum_constructor_field_initializers(
    constructor: &ConstructorDecl,
) -> Vec<(String, JavaEnumPayloadInitializer)> {
    let Some(body) = constructor.body.as_ref() else {
        return Vec::new();
    };
    let param_indices = constructor
        .params
        .iter()
        .enumerate()
        .map(|(index, param)| (param.source_name.clone(), (index, param.is_varargs)))
        .collect::<HashMap<_, _>>();
    body.statements
        .iter()
        .filter_map(|stmt| {
            let Stmt::Assign { target, value } = stmt else {
                return None;
            };
            let field_name = match target {
                Expr::FieldAccess(receiver, field, _) if matches!(receiver.as_ref(), Expr::This) => {
                    crate::parser::to_snake_case(field)
                }
                Expr::Var(name, _) => crate::parser::to_snake_case(name.strip_prefix("this.")?),
                _ => return None,
            };
            java_enum_payload_initializer(value, &param_indices)
                .map(|initializer| (field_name, initializer))
        })
        .collect()
}

fn java_enum_payload_initializer(
    value: &Expr,
    param_indices: &HashMap<String, (usize, bool)>,
) -> Option<JavaEnumPayloadInitializer> {
    if let Expr::Var(param_name, _) = value {
        return param_indices
            .get(param_name)
            .copied()
            .map(|(index, is_varargs)| {
                if is_varargs {
                    JavaEnumPayloadInitializer::DirectVarargsParam(index)
                } else {
                    JavaEnumPayloadInitializer::DirectParam(index)
                }
            });
    }
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = value
    else {
        return None;
    };
    let Expr::Var(owner, _) = receiver.as_ref() else {
        return None;
    };
    let [Expr::Var(param_name, _)] = args.as_slice() else {
        return None;
    };
    (crate::stdlib::canonical_external_receiver_type_key(owner) == "Pattern"
        && matches!(name.as_str(), "compile"))
    .then(|| {
        param_indices
            .get(param_name)
            .map(|(index, _)| JavaEnumPayloadInitializer::PatternCompileParam(*index))
    })
    .flatten()
}

pub(crate) fn rust_identifier_token(name: &str) -> String {
    if crate::java_naming::rust_keyword_is_rawable_identifier(name) {
        format!("r#{name}")
    } else {
        name.to_string()
    }
}

fn java_enum_constant_args(ty: &TypeDecl) -> HashMap<String, Vec<Expr>> {
    ty.members
        .iter()
        .filter_map(|member| {
            let Member::Field(field) = member else {
                return None;
            };
            if !java_enum_constant_field_matches_type(field, &ty.name) {
                return None;
            }
            let Expr::New { args, .. } = field.initializer.as_ref()? else {
                return None;
            };
            Some((field.name.clone(), args.clone()))
        })
        .collect()
}

fn java_enum_constant_field_matches_type(field: &FieldDecl, enum_name: &str) -> bool {
    field.is_enum_constant()
        && field.modifiers.contains(&Modifier::Static)
        && field.modifiers.contains(&Modifier::Final)
        && matches!(&field.ty, JavaType::Named { name, .. } if name == enum_name)
}

fn java_enum_payload_accessor_return_type(field_ty: &JavaType, facts: &FactSet) -> Option<String> {
    match field_ty {
        JavaType::String => Some("String".to_string()),
        JavaType::Array(element) if matches!(element.as_ref(), JavaType::String) => {
            Some("Vec<Option<String>>".to_string())
        }
        JavaType::Primitive(primitive) => Some(emit_type(&rust_type_for_primitive(*primitive))),
        JavaType::Named { name, args }
            if args.is_empty()
                && crate::stdlib::canonical_external_receiver_type_key(name) == "Pattern" =>
        {
            Some("Pattern".to_string())
        }
        JavaType::Named { name, .. }
            if crate::stdlib::canonical_external_receiver_type_key(name) == "Class" =>
        {
            Some(crate::emit::emit_type(
                &crate::slot_render::rust_type_for_java_type_with_facts(field_ty, facts),
            ))
        }
        // A Java enum commonly stores one of a source class's singleton
        // instances (for example `Mode(CONFIG_A)`).  The source object's
        // storage placement is already authoritative in the fact set, so use
        // that same carrier for the match-backed payload accessor.
        JavaType::Named { .. } => Some(crate::emit::emit_type(
            &crate::slot_render::rust_type_for_java_type_with_facts(field_ty, facts),
        )),
        _ => None,
    }
}

fn java_enum_payload_is_general_named_source_reference(field_ty: &JavaType) -> bool {
    matches!(
        field_ty,
        JavaType::Named { name, .. }
            if !matches!(
                crate::stdlib::canonical_external_receiver_type_key(name).as_str(),
                "Pattern" | "Class"
            )
    )
}

fn java_enum_payload_accessor_return_type_with_representations(
    field_ty: &JavaType,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<String> {
    if java_enum_payload_is_general_named_source_reference(field_ty) {
        let shape =
            crate::shape_projection::value_shape_for_java_type(representations, field_ty.clone());
        return Some(crate::emit::emit_type(
            &rust_type_for_slot_with_facts_and_representations(&shape, facts, representations),
        ));
    }
    java_enum_payload_accessor_return_type(field_ty, facts)
}

fn java_enum_payload_initializer_value(
    initializer: &JavaEnumPayloadInitializer,
    args: &[Expr],
    field_ty: &JavaType,
    facts: &FactSet,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    match initializer {
        JavaEnumPayloadInitializer::DirectParam(index) => {
            java_enum_payload_arg_value(args.get(*index)?, field_ty, facts, runtime_fragments)
        }
        JavaEnumPayloadInitializer::DirectVarargsParam(index) => {
            java_enum_payload_varargs_value(&args[*index..], field_ty)
        }
        JavaEnumPayloadInitializer::PatternCompileParam(index) => {
            let Expr::Literal(Literal::String(pattern)) = args.get(*index)? else {
                return None;
            };
            Some(format!("Pattern::compile_static({pattern:?})"))
        }
    }

    })
}

fn java_enum_payload_varargs_value(args: &[Expr], field_ty: &JavaType) -> Option<String> {
    let JavaType::Array(element) = field_ty else {
        return None;
    };
    if !matches!(element.as_ref(), JavaType::String) {
        return None;
    }
    let values = args
        .iter()
        .map(|arg| match arg {
            Expr::Literal(Literal::String(value)) => Some(format!("Some({value:?}.to_string())")),
            Expr::Literal(Literal::Null) => Some("None".to_string()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(format!("vec![{}]", values.join(", ")))
}

fn rust_type_for_primitive(primitive: PrimitiveType) -> RustType {
    crate::operator_lowering::rust_type_for_java_primitive(primitive)
}

fn java_enum_payload_arg_value(arg: &Expr, field_ty: &JavaType, facts: &FactSet, runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    match (field_ty, arg) {
        (JavaType::String, Expr::Literal(Literal::String(value))) => {
            Some(format!("{value:?}.to_string()"))
        }
        (_, Expr::Literal(Literal::Bool(value))) => Some(value.to_string()),
        (_, Expr::Literal(Literal::Int(value))) => Some(value.to_string()),
        (_, Expr::Literal(Literal::Long(value))) => Some(format!("{value}i64")),
        (_, Expr::Literal(Literal::Float(value))) => Some(format!("{value}f32")),
        (_, Expr::Literal(Literal::Double(value))) => Some(format!("{value}f64")),
        (_, Expr::Literal(Literal::Char(value))) => Some(format!("{value:?}")),
        (JavaType::Named { name, .. }, Expr::ClassLiteral(class_ty, _))
            if crate::stdlib::canonical_external_receiver_type_key(name) == "Class" =>
        {
            let token_ty = java_enum_class_payload_token_type(field_ty, facts);
            Some(runtime_fragments.render_expr(
                &crate::call_lowering::apply_class_literal_token_with_rust_type(class_ty, token_ty),
            ))
        }
        (JavaType::Named { .. }, Expr::FieldAccess(receiver, field, _))
            if matches!(receiver.as_ref(), Expr::Var(_, _)) =>
        {
            let Expr::Var(owner, _) = receiver.as_ref() else {
                unreachable!("guarded source static owner")
            };
            Some(format!(
                "{}::__static_{}()",
                rust_name_for_java_named_type(owner),
                rust_identifier_token(field)
            ))
        }
        _ => None,
    }

    })
}

fn java_enum_class_payload_token_type(field_ty: &JavaType, facts: &FactSet) -> RustType {
    let JavaType::Named { args, .. } = field_ty else {
        return RustType::Unit;
    };
    let Some(arg) = args.first() else {
        return RustType::Unit;
    };
    let effective = match arg {
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound)))
        | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) => bound.as_ref(),
        JavaType::Wildcard(None) => return RustType::Unit,
        other => other,
    };
    match effective {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            RustType::Named(rust_name_for_java_named_type(name))
        }
        other => crate::slot_render::rust_type_for_java_type_with_facts(other, facts),
    }
}

fn java_enum_payload_default_value(field_ty: &JavaType) -> String {
    match field_ty {
        JavaType::String => "String::new()".to_string(),
        JavaType::Array(element) if matches!(element.as_ref(), JavaType::String) => {
            "Vec::new()".to_string()
        }
        JavaType::Primitive(crate::java_ir::PrimitiveType::Boolean) => "false".to_string(),
        JavaType::Primitive(crate::java_ir::PrimitiveType::Byte)
        | JavaType::Primitive(crate::java_ir::PrimitiveType::Short)
        | JavaType::Primitive(crate::java_ir::PrimitiveType::Int)
        | JavaType::Primitive(crate::java_ir::PrimitiveType::Long) => "0".to_string(),
        JavaType::Primitive(crate::java_ir::PrimitiveType::Float) => "0.0f32".to_string(),
        JavaType::Primitive(crate::java_ir::PrimitiveType::Double) => "0.0f64".to_string(),
        JavaType::Primitive(crate::java_ir::PrimitiveType::Char) => "'\\0'".to_string(),
        JavaType::Named { name, args }
            if args.is_empty()
                && crate::stdlib::canonical_external_receiver_type_key(name) == "Pattern" =>
        {
            "Pattern::default()".to_string()
        }
        _ => "Default::default()".to_string(),
    }
}

pub(crate) fn type_emission_for_program_with_facts_and_exceptions(
    representations: &RepresentationPlan,
    program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> RepresentationTypeEmission {
    runtime_fragments.transaction_value(|runtime_fragments| {

    let Some(representation) = representations.type_representation(&ty.name) else {
        return RepresentationTypeEmission::LowerAsConcreteStruct;
    };
    match representation.representation() {
        ObjectRepresentation::ClosedEnum {
            enum_name,
            variants,
        } => RepresentationTypeEmission::RawRustItem(closed_enum_carrier_item_for_program(
            enum_name, variants, facts, program, ty,
        )),
        ObjectRepresentation::DynTrait { trait_name } => {
            let trait_item = trait_item_for_type_with_program(
                ty,
                trait_name,
                program,
                signatures,
                facts,
                exceptions,
                representations,
                source_interface_requires_send(program, ty, representations, facts),
            );
            let existential_carrier =
                existential_interface_carrier_item(ty, facts, representations, runtime_fragments)
                    .map(|carrier| format!("\n\n{carrier}"))
                    .unwrap_or_default();
            RepresentationTypeEmission::RawRustItem(format!("{trait_item}{existential_carrier}"))
        }
        _ => type_emission_for_with_facts_and_exceptions(
            representations,
            ty,
            signatures,
            facts,
            exceptions,
         runtime_fragments),
    }

    })
}

fn existential_interface_carrier_item(
    interface: &TypeDecl,
    facts: &FactSet,
    representations: &RepresentationPlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    let carrier = representations.existential_interface_carrier_for_interface(&interface.name)?;
    let mut variants = Vec::new();
    let mut conversions = Vec::new();
    let mut identity_arms = Vec::new();
    let mut shared_identity = true;
    for variant in &carrier.variants {
        let bare = rust_name_for_java_named_type(&variant.implementor_name);
        let shape = crate::shape_projection::storage_shape_for_java_type(
            representations,
            JavaType::Named {
                name: variant.implementor_name.clone(),
                args: Vec::new(),
            },
        );
        let payload = crate::emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &shape,
            facts,
            representations,
        ));
        variants.push(format!("    {bare}({payload}),"));
        conversions.push(format!(
            "impl From<{payload}> for {target} {{ fn from(value: {payload}) -> Self {{ Self::{bare}(value) }} }}",
            target = carrier.enum_name,
        ));
        let placement = crate::storage_strategy::effective_storage_placement(
            facts.storage_placement_for(&variant.implementor_name),
            representations.storage_placement_for(&variant.implementor_name),
        );
        if payload != bare && payload == placement.wrap(bare.clone()) {
            let wrapped =
                runtime_fragments.render_expr(&crate::slot_render::storage_placement_construction_expr(
                    placement,
                    RustExpr::Var("value".into()),
                ));
            conversions.push(format!(
                "impl From<{bare}> for {target} {{ fn from(value: {bare}) -> Self {{ Self::{bare}({wrapped}) }} }}",
                target = carrier.enum_name,
            ));
        }
        shared_identity &= placement.shared()
            && placement.is_implemented()
            && payload == placement.wrap(bare.clone());
        identity_arms.push(format!(
            "Self::{bare}(value) => JavaReferenceIdentity::java_reference_identity(value),"
        ));
    }
    let identity = if shared_identity {
        format!(
            "impl JavaReferenceIdentity for {target} {{ fn java_reference_identity(&self) -> *const () {{ match self {{ {arms} }} }} }}\nimpl PartialEq for {target} {{ fn eq(&self, other: &Self) -> bool {{ JavaReferenceIdentity::java_reference_identity(self) == JavaReferenceIdentity::java_reference_identity(other) }} }}\nimpl Eq for {target} {{}}",
            target = carrier.enum_name,
            arms = identity_arms.join("\n")
        )
    } else {
        String::new()
    };
    Some(format!(
        "#[derive(Clone)]\npub enum {target} {{\n{variants}\n}}\n{conversions}\n{identity}",
        target = carrier.enum_name,
        variants = variants.join("\n"),
        conversions = conversions.join("\n"),
    ))

    })
}

/// Interface objects are normally local `Box<dyn Trait>` values. Any interface
/// reachable from a process-wide static, including through class fields,
/// needs its trait object to be `Send`.
pub(crate) fn source_interface_requires_send(
    program: &Program,
    interface: &TypeDecl,
    representations: &RepresentationPlan,
    facts: &FactSet,
) -> bool {
    if source_interface_requires_sync(program, interface, facts) {
        return true;
    }
    let reachable = crate::storage_strategy::statically_reachable_source_type_names(program);
    // The generated ancestor adapter owns a child trait object. If an
    // ancestor requires Send, the child and its implementations must satisfy
    // that capability too. Reuse the instantiated Java ancestry inventory.
    std::iter::once(interface)
        .chain(
            interface_ancestor_instantiations(program, interface)
                .into_iter()
                .map(|ancestor| ancestor.interface),
        )
        .any(|interface| {
            representations
                .storage_placement_for(&interface.name)
                .sync()
                || reachable.contains(&interface.name)
        })
}

/// A synchronized native functional view retains its source object in a
/// Send + Sync closure. Keep that capability on source interface objects
/// which can produce the view; static source reachability alone only needs
/// Send and must not impose Sync on unrelated interfaces.
pub(crate) fn source_interface_requires_sync(
    program: &Program,
    interface: &TypeDecl,
    facts: &FactSet,
) -> bool {
    if facts.storage_strategies.source_callback_requires_sync(&interface.name) { return true; }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    std::iter::once(interface)
        .chain(
            interface_ancestor_instantiations(program, interface)
                .into_iter()
                .map(|ancestor| ancestor.interface),
        )
        .any(|owner| {
            owner
                .extends
                .iter()
                .chain(owner.implements.iter())
                .any(|edge| {
                    let ty = crate::parser::parse_hierarchy_type(edge);
                    effective.native_functional_carrier(&ty).is_some()
                        && match &ty {
                            JavaType::Named { name, .. } => {
                                facts.storage_strategies.native_callback_requires_sync(name)
                            }
                            _ => false,
                        }
                })
        })
}

#[cfg(test)]
fn raw_type_item_for_with_facts(
    representations: &RepresentationPlan,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
) -> Option<String> {
    raw_type_item_for_with_facts_and_exceptions(
        representations,
        ty,
        signatures,
        facts,
        &ProgramExceptionPlan::default(),
    )
}

#[cfg(test)]
fn raw_type_item_for_with_facts_and_exceptions(
    representations: &RepresentationPlan,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
) -> Option<String> {
    match type_emission_for_with_facts_and_exceptions(
        representations,
        ty,
        signatures,
        facts,
        exceptions,
     &mut crate::runtime_support::FragmentBuilder::new(None)) {
        RepresentationTypeEmission::RawRustItem(item) => Some(item),
        RepresentationTypeEmission::LowerAsConcreteStruct => None,
    }
}

pub(crate) fn raw_type_item_for_program_with_facts_and_exceptions(
    representations: &RepresentationPlan,
    program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    match type_emission_for_program_with_facts_and_exceptions(
        representations,
        program,
        ty,
        signatures,
        facts,
        exceptions,
     runtime_fragments) {
        RepresentationTypeEmission::RawRustItem(item) => Some(item),
        RepresentationTypeEmission::LowerAsConcreteStruct => None,
    }

    })
}

#[cfg(test)]
pub(crate) fn trait_impl_emissions_for_type_with_facts(
    representations: &RepresentationPlan,
    program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
) -> Vec<String> {
    trait_impl_emissions_for_type_with_facts_and_exceptions(
        representations,
        program,
        ty,
        signatures,
        facts,
        &ProgramExceptionPlan::default(),
     &mut crate::runtime_support::FragmentBuilder::new(None))
}

pub(crate) fn trait_impl_emissions_for_type_with_facts_and_exceptions(
    representations: &RepresentationPlan,
    program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Vec<String> {
    runtime_fragments.transaction_value(|runtime_fragments| {

    trait_impl_emissions_with_emitted_methods(
        representations,
        program,
        ty,
        signatures,
        facts,
        exceptions,
        None,
     runtime_fragments)

    })
}

pub(crate) fn trait_impl_emissions_with_emitted_methods(
    representations: &RepresentationPlan,
    program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    emitted_methods: Option<&HashSet<String>>,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Vec<String> {
    trait_impl_emissions_with_emitted_methods_and_canonical_results(
        representations, program, ty, signatures, facts, exceptions, emitted_methods,
        None, runtime_fragments,
    )
}

type SourceCanonicalFactory<'a> = dyn Fn(
    &RustSlotShape,
    &RustSlotShape,
    Option<(&TypeDecl, &MethodDecl)>,
) -> Option<String> + 'a;

pub(crate) fn trait_impl_emissions_with_emitted_methods_and_canonical_results(
    representations: &RepresentationPlan,
    program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    emitted_methods: Option<&HashSet<String>>,
    canonical_factory: Option<&SourceCanonicalFactory<'_>>,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Vec<String> {
    trait_impl_emissions_with_source_program_and_canonical_results(
        representations, program, program, ty, signatures, facts, exceptions,
        emitted_methods, canonical_factory, runtime_fragments,
    )
}

/// The emitted declaration belongs to `owning_source_program`, while interface
/// and inherited method selection can require the separate merged inventory.
/// Keep exact original-declaration authority tied to its actual owning tree.
pub(crate) fn trait_impl_emissions_with_source_program_and_canonical_results(
    representations: &RepresentationPlan,
    program: &Program,
    owning_source_program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    emitted_methods: Option<&HashSet<String>>,
    canonical_factory: Option<&SourceCanonicalFactory<'_>>,
    runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>,
) -> Vec<String> {
    runtime_fragments.transaction_value(|runtime_fragments| {

    if representations.abstract_owner_has_no_runtime_instances(&ty.name)
        || representations.abstract_source_payload_is_not_reference(ty, owning_source_program)
    {
        return Vec::new();
    }
    if !matches!(ty.kind, TypeKind::Class | TypeKind::Enum) {
        return Vec::new();
    }
    implemented_interfaces_for_type(program, ty)
        .into_iter()
        .filter_map(|interface_name| {
            let interface = find_type_decl_for_owner_context(program, &ty.name, &interface_name)?;
            let trait_name = rust_name_for_java_named_type(&dyn_trait_name_for(
                representations,
                &interface.name,
            )?);
            // Resolve every implemented slot through the existing ancestor
            // substitution machinery. Comparing lexical edge spellings to
            // canonical owners lost nested-interface arguments and emitted a
            // second, unparameterized impl for the same Java interface.
            let args = interface_type_arguments_in_target(program, ty, interface)?;
            let trait_path = crate::slot_render::parameterized_dyn_trait_path(
                &trait_name,
                &JavaType::Named {
                    name: interface.name.clone(),
                    args: args.clone(),
                },
                &crate::effective_facts::EffectiveFacts::new(facts),
                representations,
            );
            let substitutions = interface
                .type_params
                .iter()
                .cloned()
                .zip(args.iter().cloned())
                .collect::<HashMap<_, _>>();
            trait_impl_for_type(
                ty,
                interface,
                &substitutions,
                program,
                &trait_path,
                signatures,
                facts,
                exceptions,
                representations,
                emitted_methods,
                canonical_factory,
             runtime_fragments)
        })
        .collect()

    })
}

pub(crate) fn source_class_bound_trait_item_for_type(
    program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
) -> Option<String> {
    if !source_class_is_used_as_type_param_bound(program, &ty.name) {
        return None;
    }
    if !matches!(ty.kind, TypeKind::Class) {
        return None;
    }
    let trait_name = source_class_bound_trait_name(&ty.name);
    let trait_path = parameterized_interface_trait_path(&trait_name, &ty.type_params);
    let declared_method_keys = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method)
                if !method.modifiers.contains(&Modifier::Static)
                    && !method.modifiers.contains(&Modifier::Private) =>
            {
                Some((
                    crate::java_signature::source_method_rust_name(method),
                    method.params.len(),
                ))
            }
            _ => None,
        })
        .collect::<HashSet<_>>();
    let mut methods = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method)
                if !method.modifiers.contains(&Modifier::Static)
                    && !method.modifiers.contains(&Modifier::Private) =>
            {
                let candidates =
                    source_class_bound_trait_method_implementation_candidates(program, ty, method);
                let return_shape = source_class_bound_trait_method_return_shape_plan(
                    ty,
                    method,
                    candidates.as_slice(),
                    signatures,
                );
                Some(source_class_bound_trait_method_signature_with_return_shape(
                    ty,
                    method,
                    program,
                    signatures,
                    facts,
                    exceptions.method_plan(ty, method),
                    return_shape,
                    representations,
                ))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    methods.extend(source_class_bound_trait_external_fact_methods(
        ty,
        facts,
        &declared_method_keys,
    ));
    let field_contracts =
        source_class_bound_field_contracts(ty, program, signatures, facts, representations);
    for contract in &field_contracts {
        methods.push(format!("{};", contract.getter_signature));
        if let Some(signature) = &contract.setter_signature {
            methods.push(format!("{signature};"));
        }
    }
    let mut erased_methods = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method)
                if !method.modifiers.contains(&Modifier::Static)
                    && !method.modifiers.contains(&Modifier::Private) =>
            {
                source_class_bound_erased_value_impl_method(
                    program,
                    ty,
                    method,
                    signatures,
                    facts,
                    exceptions.method_plan(ty, method),
                    representations,
                )
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    erased_methods.extend(source_class_bound_erased_field_methods(
        ty,
        program,
        &field_contracts,
        facts,
        representations,
    ));
    let erased_impl = (!erased_methods.is_empty())
        .then(|| {
            format!(
                "\n\nimpl {trait_path} for JavaErasedValue {{\n{}\n}}",
                erased_methods.join("\n")
            )
        })
        .unwrap_or_default();
    // Implementors are emitted for each subtype's canonical storage below.
    // A blanket `Rc<RefCell<T>> where T: Bound` bridge has to borrow `T` and
    // therefore loses the owning handle.  It cannot implement methods whose
    // Java body passes `this` across an identity-sensitive boundary.  Concrete
    // canonical-storage impls can call the subtype's `_with_outer` ABI and
    // preserve that identity.
    Some(format!(
        "pub trait {trait_path}: std::any::Any {{\n{}\n}}{erased_impl}",
        methods.join("\n")
    ))
}

/// One field ABI for the bound declaration, concrete storage, enum carrier and
/// erased forwarding impl. A Java upper bound grants field access as well as
/// method calls; Rust needs an explicit capability for those accesses.
struct SourceClassBoundFieldContract<'a> {
    declaring: &'a TypeDecl,
    field: &'a FieldDecl,
    shape: RustSlotShape,
    getter: String,
    setter: String,
    getter_signature: String,
    setter_signature: Option<String>,
}

pub(crate) fn source_class_bound_has_instance_field(
    bound: &TypeDecl,
    field_name: &str,
    program: &Program,
) -> bool {
    let eligible = |field: &FieldDecl| {
        field.name == field_name
            && !field.modifiers.contains(&Modifier::Static)
            && !field.modifiers.contains(&Modifier::Private)
    };
    if let Some(field) = bound.members.iter().find_map(|member| match member {
        Member::Field(field) if field.name == field_name => Some(field),
        _ => None,
    }) {
        return eligible(field);
    }
    crate::inherited_members::inherited_instance_field_refs_for_type(bound, program)
        .iter()
        .find(|inherited| inherited.field().name == field_name)
        .is_some_and(|inherited| eligible(inherited.field()))
}

fn source_class_bound_supports_field_setters(
    bound: &TypeDecl,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> bool {
    let mut types = Vec::new();
    for ty in &program.types {
        collect_type_decls_for_trait_receiver(ty, &mut types);
    }
    !representations.anonymous_class_base_requires_virtual_carrier(&bound.name)
        && types
            .into_iter()
            .filter(|ty| ty.name == bound.name || source_type_extends(program, ty, &bound.name))
            .all(|ty| {
                let placement = crate::storage_strategy::effective_storage_placement(
                    facts.storage_placement_for(&ty.name),
                    representations.storage_placement_for(&ty.name),
                );
                !placement.shared() || placement.interior_mutable()
            })
}

pub(crate) fn source_class_bound_field_setter_available(
    bound: &TypeDecl,
    field_name: &str,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> bool {
    if !source_class_bound_has_instance_field(bound, field_name, program)
        || !source_class_bound_supports_field_setters(bound, program, facts, representations)
    {
        return false;
    }
    if let Some(field) = bound.members.iter().find_map(|member| match member {
        Member::Field(field) if field.name == field_name => Some(field),
        _ => None,
    }) {
        return !field.modifiers.contains(&Modifier::Final);
    }
    crate::inherited_members::inherited_instance_field_refs_for_type(bound, program)
        .iter()
        .find(|inherited| inherited.field().name == field_name)
        .is_some_and(|inherited| !inherited.field().modifiers.contains(&Modifier::Final))
}

fn source_class_bound_field_contracts<'a>(
    bound: &'a TypeDecl,
    program: &'a Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Vec<SourceClassBoundFieldContract<'a>> {
    source_class_bound_field_contracts_in_frame(
        bound,
        program,
        signatures,
        facts,
        representations,
        &HashMap::new(),
    )
}

/// Instantiate a source generic contract without discarding the solved
/// nullability/native views. A direct generic reference borrows its carrier,
/// not the payload of the concrete class substituted for that parameter.
fn source_bound_contract_shape_in_frame(
    shape: &RustSlotShape,
    bindings: &HashMap<String, JavaType>,
    representations: &RepresentationPlan,
) -> RustSlotShape {
    crate::shape_projection::specialize_source_contract_shape(shape, bindings, representations)
}

fn source_class_bound_field_contracts_in_frame<'a>(
    bound: &'a TypeDecl,
    program: &'a Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
    owner_bindings: &HashMap<String, JavaType>,
) -> Vec<SourceClassBoundFieldContract<'a>> {
    let supports_setters =
        source_class_bound_supports_field_setters(bound, program, facts, representations);
    let mut fields = bound
        .members
        .iter()
        .filter_map(|member| {
            if let Member::Field(field) = member {
                Some((bound, field))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    fields.extend(
        crate::inherited_members::inherited_instance_field_refs_for_type(bound, program)
            .into_iter()
            .filter_map(|inherited| {
                let declaring = find_type_decl_for_owner_context(
                    program,
                    &bound.name,
                    inherited.declaring_type(),
                )?;
                Some((declaring, inherited.field()))
            }),
    );
    let mut seen = HashSet::new();
    fields
        .into_iter()
        .filter_map(|(declaring, field)| {
            if !seen.insert(field.name.clone())
                || field.modifiers.contains(&Modifier::Static)
                || field.modifiers.contains(&Modifier::Private)
            {
                return None;
            }
            let shape = signatures.required_declared_field_shape(declaring, field);
            let substitutions =
                crate::inherited_members::source_ancestor_type_arguments(program, bound, declaring)
                    .unwrap_or_default();
            let java_ty =
                crate::resolve::substitute_method_type_variables(&shape.java_ty, &substitutions);
            let declared_shape =
                crate::shape_projection::specialize_slot_shape_java_type(&shape, &java_ty);
            let shape = source_bound_contract_shape_in_frame(
                &declared_shape,
                owner_bindings,
                representations,
            );
            let return_ty = emit_type(&rust_type_for_slot_with_facts_and_representations(
                &shape,
                facts,
                representations,
            ));
            let getter = source_hierarchy_virtual_dispatch_field_getter_name(bound, &field.name, program);
            let setter = source_hierarchy_carrier_field_setter_name(&field.name);
            // Generic value fields need the same copy capability as an owned
            // field projection. Reference-handle fields do not require the object
            // payload itself to be Clone.
            let generic_clone_bounds = bound
                .type_params
                .iter()
                .filter(|param| java_type_contains_named_type(&declared_shape.java_ty, param))
                .map(|param| {
                    let name = owner_bindings
                        .get(param)
                        .map(|actual| {
                            emit_type(&crate::slot_render::rust_type_for_java_generic_arg_with_representations(
                                actual,
                                &crate::effective_facts::EffectiveFacts::new(facts),
                                representations,
                            ))
                        })
                        .unwrap_or_else(|| param.clone());
                    format!("{name}: Clone")
                })
                .collect::<Vec<_>>();
            let where_clause = if !generic_clone_bounds.is_empty() {
                format!(" where {}", generic_clone_bounds.join(", "))
            } else {
                String::new()
            };
            Some(SourceClassBoundFieldContract {
                declaring,
                field,
                shape,
                getter: getter.clone(),
                setter: setter.clone(),
                getter_signature: format!("    fn {getter}(&self) -> {return_ty}{where_clause}"),
                setter_signature: (supports_setters && !field.modifiers.contains(&Modifier::Final))
                    .then(|| format!("    fn {setter}(&mut self, __java_value: {return_ty})")),
            })
        })
        .collect()
}

pub(crate) fn source_class_bound_field_read_from_shape(shape: &RustSlotShape, place: &str) -> String {
    if source_hierarchy_carrier_field_accessor_returns_copy(&shape.java_ty) {
        place.to_string()
    } else if crate::shape_projection::shape_is_erased_object_boundary(shape) {
        if shape.optional_element_type().is_some() {
            format!("{place}.as_ref().map(java_clone_erased_object_ref)")
        } else {
            format!("java_clone_erased_object_ref(&{place})")
        }
    } else {
        format!("std::clone::Clone::clone(&{place})")
    }
}

fn source_class_bound_concrete_field_methods(
    ty: &TypeDecl,
    contracts: &[SourceClassBoundFieldContract<'_>],
    program: &Program,
    placement: crate::storage_strategy::StoragePlacement,
) -> Vec<String> {
    let mut methods = Vec::new();
    for contract in contracts {
        let storage = source_hierarchy_carrier_variant_field_storage_name(
            &ty.name,
            contract.declaring,
            contract.field,
            program,
        );
        let receiver = if !placement.shared() || !placement.interior_mutable() {
            if placement.shared() {
                "(**self)"
            } else {
                "self"
            }
        } else if placement.sync() {
            "self.lock().unwrap()"
        } else {
            "self.borrow()"
        };
        let value = source_class_bound_field_read_from_shape(
            &contract.shape,
            &format!("{receiver}.{storage}"),
        );
        methods.push(format!("{} {{ {value} }}", contract.getter_signature));
        if let Some(signature) = &contract.setter_signature {
            let receiver = if !placement.shared() {
                "self"
            } else if placement.interior_mutable() {
                if placement.sync() {
                    "self.lock().unwrap()"
                } else {
                    "self.borrow_mut()"
                }
            } else {
                // A field write through a bound must be present in the
                // representation facts before immutable sharing is chosen.
                // Do not implement it using Rc::make_mut (object copying).
                methods.push(format!("{signature} {{ compile_error!(\"mutable Java bound field requires mutable shared storage\"); }}"));
                continue;
            };
            methods.push(format!(
                "{signature} {{ {receiver}.{storage} = __java_value; }}"
            ));
        }
    }
    methods
}

fn source_class_bound_erased_field_methods(
    bound: &TypeDecl,
    program: &Program,
    contracts: &[SourceClassBoundFieldContract<'_>],
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Vec<String> {
    // The wildcard forwarding protocol currently enumerates monomorphic
    // payloads. Do not manufacture an impl containing unbound class generics.
    if !bound.type_params.is_empty() {
        return Vec::new();
    }
    let candidates = program
        .types
        .iter()
        .filter(|ty| {
            ty.type_params.is_empty()
                && matches!(ty.kind, TypeKind::Class | TypeKind::Enum)
                && (ty.name == bound.name || source_type_extends(program, ty, &bound.name))
        })
        .collect::<Vec<_>>();
    let trait_name = source_class_bound_trait_name(&bound.name);
    let mut methods = Vec::new();
    for contract in contracts {
        for (signature, method, mutable, args) in [
            (
                Some(&contract.getter_signature),
                &contract.getter,
                false,
                "",
            ),
            (
                contract.setter_signature.as_ref(),
                &contract.setter,
                true,
                ", __java_value",
            ),
        ] {
            let Some(signature) = signature else {
                continue;
            };
            let mut arms = Vec::new();
            for ty in &candidates {
                let placement = crate::storage_strategy::effective_storage_placement(
                    facts.storage_placement_for(&ty.name),
                    representations.storage_placement_for(&ty.name),
                );
                let rust_ty = crate::item_assembly::rust_use_name_for_source_type(ty);
                let rust_ty = if placement.shared() && placement.is_implemented() {
                    placement.wrap(rust_ty)
                } else {
                    rust_ty
                };
                // A retained handle mutates its payload, not the erased wrapper.
                // Cloned erased wrappers need not be uniquely owned to write.
                let (receiver, downcast) = if mutable && !placement.shared() {
                    ("self.as_any_mut()", "downcast_mut")
                } else {
                    ("self.as_any()", "downcast_ref")
                };
                let (binding, arg) = if mutable && placement.shared() {
                    (
                        "let mut __java_handle = std::clone::Clone::clone(__java_payload); ",
                        "&mut __java_handle",
                    )
                } else {
                    ("", "__java_payload")
                };
                arms.push(format!("        if let Some(__java_payload) = {receiver}.{downcast}::<{rust_ty}>() {{ {binding}return {trait_name}::{method}({arg}{args}); }}"));
            }
            methods.push(format!("{signature} {{\n{}\n        panic!(\"invalid Java erased upper-bound value\")\n    }}", arms.join("\n")));
        }
    }
    methods
}

fn source_class_bound_erased_value_impl_method(
    program: &Program,
    bound: &TypeDecl,
    method: &MethodDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    representations: &RepresentationPlan,
) -> Option<String> {
    let candidates =
        source_class_bound_trait_method_implementation_candidates(program, bound, method)
            .into_iter()
            .filter(|(ty, _)| ty.type_params.is_empty())
            .collect::<Vec<_>>();
    if candidates.is_empty() {
        return None;
    }
    let return_shape = source_class_bound_trait_method_return_shape_plan(
        bound,
        method,
        candidates.as_slice(),
        signatures,
    );
    let signature = source_class_bound_trait_method_signature_with_return_shape(
        bound,
        method,
        program,
        signatures,
        facts,
        exceptions,
        return_shape,
        representations,
    );
    let bound_signature = signatures.required_method_signature(bound, method);
    let args = bound_signature
        .params()
        .iter()
        .map(|param| rust_identifier_token(param.name()))
        .collect::<Vec<_>>()
        .join(", ");
    let rust_name = method
        .rust_name
        .clone()
        .unwrap_or_else(|| crate::parser::to_snake_case(&method.name));
    let trait_name = source_class_bound_trait_name(&bound.name);
    let mutable = bound_signature.receiver() == ReceiverPlan::Mutable;
    let receiver = if mutable {
        "self.as_any_mut()"
    } else {
        "self.as_any()"
    };
    let arms = candidates
        .into_iter()
        .map(|(ty, _)| {
            let placement = crate::storage_strategy::effective_storage_placement(
                facts.storage_placement_for(&ty.name),
                representations.storage_placement_for(&ty.name),
            );
            let rust_ty = crate::item_assembly::rust_use_name_for_source_type(ty);
            let rust_ty = if placement.shared() && placement.is_implemented() {
                placement.wrap(rust_ty)
            } else {
                rust_ty
            };
            let downcast = if mutable { "downcast_mut" } else { "downcast_ref" };
            let comma = if args.is_empty() { "" } else { ", " };
            format!(
                "        if let Some(__java_value) = {receiver}.{downcast}::<{rust_ty}>() {{ return {trait_name}::{rust_name}(__java_value{comma}{args}); }}"
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(format!(
        "{} {{\n{arms}\n        panic!(\"invalid Java erased upper-bound value\")\n    }}",
        signature.trim_end_matches(';')
    ))
}

fn source_class_bound_trait_external_fact_methods(
    ty: &TypeDecl,
    facts: &FactSet,
    declared_method_keys: &HashSet<(String, usize)>,
) -> Vec<String> {
    let mut emitted_method_keys = declared_method_keys.clone();
    facts
        .external_api_effect_facts
        .iter()
        .filter_map(|fact| {
            let receiver = fact.receiver_type.as_deref()?;
            if !crate::facts::external_type_name_matches(&ty.name, receiver) {
                return None;
            }
            let arg_count = fact.arg_count.unwrap_or(0);
            let rust_name = crate::call_plan::external_method_rust_name(
                receiver,
                &fact.method_name,
                arg_count,
                facts,
            );
            // Qualified and simple external-pack aliases describe the same
            // facade surface. A source class can match both facts, but a Rust
            // trait may declare each method signature only once.
            if !emitted_method_keys.insert((rust_name.clone(), arg_count)) {
                return None;
            }
            Some(source_class_bound_trait_external_fact_method(
                fact, &rust_name, arg_count, facts,
            ))
        })
        .collect()
}

fn source_class_bound_trait_external_fact_method(
    fact: &crate::facts::ExternalApiEffectFact,
    rust_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> String {
    let receiver = match fact.receiver_mutability {
        crate::facts::ReceiverMutabilityFact::MutatesReceiver => "&mut self",
        _ => "&self",
    };
    let args = (0..arg_count)
        .map(|index| format!("_arg{index}: T{index}"))
        .collect::<Vec<_>>();
    let type_params = if arg_count == 0 {
        String::new()
    } else {
        format!(
            "<{}>",
            (0..arg_count)
                .map(|index| format!("T{index}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let params = std::iter::once(receiver.to_string())
        .chain(args)
        .collect::<Vec<_>>()
        .join(", ");
    let rust_name = raw_ident_if_needed(rust_name);
    let return_type = source_class_bound_trait_external_fact_return_type(fact, facts);
    let return_sig = return_type
        .as_ref()
        .map(|return_type| format!(" -> {}", emit_type(return_type)))
        .unwrap_or_default();
    let body = source_class_bound_trait_external_fact_body(return_type.as_ref());
    format!("    fn {rust_name}{type_params}({params}){return_sig} {{ {body} }}")
}

fn raw_ident_if_needed(name: &str) -> String {
    if name.starts_with("r#")
        || name.contains("::")
        || name.contains('<')
        || name.contains('>')
        || name.contains(' ')
        || name.is_empty()
    {
        return name.to_string();
    }
    if crate::java_naming::rust_keyword_is_rawable_identifier(name) {
        format!("r#{name}")
    } else {
        name.to_string()
    }
}

fn source_class_bound_trait_external_fact_return_type(
    fact: &crate::facts::ExternalApiEffectFact,
    facts: &FactSet,
) -> Option<RustType> {
    let base = fact
        .return_type
        .as_ref()
        .map(|return_type| rust_type_for_java_type_with_facts(return_type, facts));
    if fact.thrown.is_empty() {
        return base;
    }
    Some(exception_result_type(base.unwrap_or(RustType::Unit)))
}

fn source_class_bound_trait_external_fact_body(return_type: Option<&RustType>) -> String {
    match return_type {
        Some(RustType::String) => "String::new()".to_string(),
        Some(RustType::Generic { base, .. }) if base == "Result" => {
            "Err(JavaException::new(\"UnsupportedOperationException\", \"external type-parameter bound method is not modelled\".to_string()))".to_string()
        }
        Some(_) => "Default::default()".to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod source_class_bound_external_fact_tests {
    use super::*;

    #[test]
    fn carrier_append_adapters_require_the_display_contract_they_invoke() {
        let parsed =
            crate::parser::parse_java_source("class Base<T> {} class Child<T> extends Base<T> {}");
        let emitted = source_hierarchy_carrier_java_append_value_impls(
            "BaseValue",
            &parsed.program.types[0],
            &parsed.program,
            &RepresentationPlan::default(),
        );
        assert!(
            emitted
                .contains("JavaAppendValue for BaseValue<T> where BaseValue<T>: std::fmt::Display")
        );
        assert!(
            emitted.contains(
                "JavaAppendValue for &BaseValue<T> where BaseValue<T>: std::fmt::Display"
            )
        );
    }

    #[test]
    fn qualified_and_simple_pack_aliases_emit_one_bound_method() {
        let parsed = crate::parser::parse_java_source(
            r#"
class VCFHeaderLine {}
class UsesHeaderLine<T extends VCFHeaderLine> {}
"#,
        );
        let ty = parsed
            .program
            .types
            .iter()
            .find(|ty| ty.name == "VCFHeaderLine")
            .expect("bound type");
        let facts = crate::external_packs::htsjdk_vcf_pack_facts();
        let rendered = source_class_bound_trait_item_for_type(
            &parsed.program,
            ty,
            &SignaturePlan::default(),
            &facts,
            &ProgramExceptionPlan::default(),
            &RepresentationPlan::default(),
        )
        .expect("class-bound trait");

        assert_eq!(rendered.matches("fn get_i_d(").count(), 1, "{rendered}");
        assert_eq!(
            rendered.matches("fn get_description(").count(),
            1,
            "{rendered}"
        );
    }
}

pub(crate) fn source_class_bound_trait_impl_emissions_for_type(
    program: &Program,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Vec<String> {
    runtime_fragments.transaction_value(|runtime_fragments| {

    if !matches!(ty.kind, TypeKind::Class | TypeKind::Enum) {
        return Vec::new();
    }
    source_class_bounds_for_type(program, ty)
        .into_iter()
        .filter_map(|bound| {
            let trait_name = source_class_bound_trait_name(&bound.name);
            let owner_bindings =
                crate::inherited_members::source_ancestor_type_arguments(program, ty, bound)
                    .unwrap_or_default();
            let trait_args = bound
                .type_params
                .iter()
                .map(|param| {
                    owner_bindings
                        .get(param)
                        .map(|actual| {
                            emit_type(&crate::slot_render::rust_type_for_java_generic_arg_with_representations(
                                actual,
                                &crate::effective_facts::EffectiveFacts::new(facts),
                                representations,
                            ))
                        })
                        .unwrap_or_else(|| param.clone())
                })
                .collect::<Vec<_>>();
            let trait_path = parameterized_interface_trait_path(&trait_name, &trait_args);
            let impl_type_name = crate::item_assembly::rust_use_name_for_source_type(ty);
            let placement = crate::storage_strategy::effective_storage_placement(
                facts.storage_placement_for(&ty.name),
                representations.storage_placement_for(&ty.name),
            );
            let impl_type = if placement.shared() && placement.is_implemented() {
                placement.wrap(impl_type_name)
            } else {
                impl_type_name
            };
            let impl_params =
                crate::item_assembly::rust_impl_params_for_source_type(ty, program, Some(representations));
            let impl_prefix = if impl_params.is_empty() {
                "impl".to_string()
            } else {
                format!("impl<{}>", impl_params.join(", "))
            };
            let mut methods = bound
                .members
                .iter()
                .filter_map(|member| match member {
                    Member::Method(method)
                        if !method.modifiers.contains(&Modifier::Static)
                            && !method.modifiers.contains(&Modifier::Private) =>
                    {
                        Some(source_class_bound_trait_impl_method(
                            ty,
                            bound,
                            method,
                            program,
                            signatures,
                            facts,
                            exceptions.method_plan(bound, method),
                            representations,
                            placement,
                         runtime_fragments))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let contracts = source_class_bound_field_contracts_in_frame(
                bound,
                program,
                signatures,
                facts,
                representations,
                &owner_bindings,
            );
            methods.extend(source_class_bound_concrete_field_methods(
                ty, &contracts, program, placement,
            ));
            Some(format!(
                "{impl_prefix} {trait_path} for {impl_type} {{\n{}\n}}",
                methods.join("\n")
            ))
        })
        .collect()

    })
}

fn source_class_bound_trait_method_signature_with_return_shape(
    ty: &TypeDecl,
    method: &MethodDecl,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    return_shape_override: Option<RustSlotShape>,
    representations: &RepresentationPlan,
) -> String {
    source_class_bound_trait_method_signature_in_frame(
        ty,
        method,
        program,
        signatures,
        facts,
        exceptions,
        return_shape_override,
        representations,
        &HashMap::new(),
    )
}

fn source_class_bound_trait_method_signature_in_frame(
    ty: &TypeDecl,
    method: &MethodDecl,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    return_shape_override: Option<RustSlotShape>,
    representations: &RepresentationPlan,
    owner_bindings: &HashMap<String, JavaType>,
) -> String {
    // Signature planning reifies source wildcard inputs as callable generics.
    // The class-bound declaration and every forwarding impl must bind those
    // same generics, not render only the original Java method parameters.
    let effective_method = crate::inherited_members::method_with_synthesized_source_wildcard_params(
        method,
        ty,
        &[program],
    );
    let method = &effective_method;
    let owner_bindings = crate::java_type_substitution::without_shadowed_binders(
        owner_bindings,
        &method.type_params,
    );
    let emitted_method = crate::java_type_substitution::specialized_method(method, &owner_bindings);
    let signature = signatures.required_method_signature(ty, method);
    let mut params = Vec::new();
    params.push(match signature.receiver() {
        ReceiverPlan::Mutable => "&mut self".to_string(),
        ReceiverPlan::Shared | ReceiverPlan::None => "&self".to_string(),
    });
    let param_shapes = trait_method_param_shape_plan(ty, method, program, signatures);
    params.extend(signature.params().iter().enumerate().map(|(index, param)| {
        let shape = param_shapes.get(index).unwrap_or(&param.shape());
        let shape = source_bound_contract_shape_in_frame(shape, &owner_bindings, representations);
        format!(
            "{}: {}",
            rust_identifier_token(param.name()),
            emit_type(&rust_type_for_slot_with_facts_and_representations(
                &shape,
                facts,
                representations,
            ))
        )
    }));
    let return_type = source_class_bound_trait_method_return_type_with_shape(
        &emitted_method,
        facts,
        exceptions,
        return_shape_override.as_ref(),
        representations,
    )
    .map(|ty| format!(" -> {}", emit_type(&ty)))
    .unwrap_or_default();
    let rust_name = method
        .rust_name
        .clone()
        .unwrap_or_else(|| crate::parser::to_snake_case(&method.name));
    let type_params =
        crate::item_assembly::function_type_params_with_optional_lifetime_and_support_contexts(
            Some(&method.name),
            &method.type_params,
            &emitted_method.type_param_bounds,
            false,
            &[program],
            &emitted_method.params,
            method.body.as_ref(),
            Some(ty),
            Some(&emitted_method.return_type),
        );
    let type_params = if type_params.is_empty() {
        String::new()
    } else {
        format!("<{}>", type_params.join(", "))
    };
    let where_clause = source_trait_method_where_clause(
        ty,
        method,
        program,
        signatures,
        facts,
        representations,
        Some(&owner_bindings),
    );
    format!(
        "    fn {rust_name}{type_params}({}){return_type}{where_clause};",
        params.join(", ")
    )
}

fn source_trait_method_where_clause(
    owner: &TypeDecl,
    method: &MethodDecl,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
    owner_substitutions: Option<&HashMap<String, JavaType>>,
) -> String {
    let mut bounds = Vec::new();
    if !method.type_params.is_empty() {
        bounds.push("Self: Sized".to_string());
    }
    let cache = crate::item_assembly::CloneRequirementCache::with_storage_context(
        facts,
        representations,
        signatures,
        program,
    );
    for (parameter, capabilities) in
        crate::item_assembly::source_method_class_type_param_capabilities_with_cache(
            owner,
            method,
            Some(representations),
            &[program],
            &cache,
        )
    {
        let parameter = owner_substitutions
            .and_then(|substitutions| substitutions.get(&parameter))
            .map(|actual| {
                emit_type(
                    &crate::slot_render::rust_type_for_java_generic_arg_with_representations(
                        actual,
                        &crate::effective_facts::EffectiveFacts::new(facts),
                        representations,
                    ),
                )
            })
            .unwrap_or(parameter);
        bounds.push(format!("{parameter}: {}", capabilities.join(" + ")));
    }
    if bounds.is_empty() {
        String::new()
    } else {
        format!(" where {}", bounds.join(", "))
    }
}

fn source_class_bound_trait_method_return_type_with_shape(
    method: &MethodDecl,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    return_shape_override: Option<&RustSlotShape>,
    representations: &RepresentationPlan,
) -> Option<RustType> {
    if method.return_type == JavaType::Void {
        if exceptions.wrap_returns_in_result() {
            return Some(exception_result_type(RustType::Unit));
        }
        return None;
    }
    let rust_return = return_shape_override
        .map(|shape| {
            rust_type_for_slot_with_facts_and_representations(shape, facts, representations)
        })
        .unwrap_or_else(|| {
            crate::slot_render::rust_type_for_java_type_with_facts_and_representations(
                &method.return_type,
                facts,
                representations,
            )
        });
    if exceptions.wrap_returns_in_result() {
        Some(exception_result_type(rust_return))
    } else {
        Some(rust_return)
    }
}

fn source_class_bound_trait_impl_method(
    ty: &TypeDecl,
    bound: &TypeDecl,
    bound_method: &MethodDecl,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    representations: &RepresentationPlan,
    placement: crate::storage_strategy::StoragePlacement,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> String {
    runtime_fragments.transaction_value(|runtime_fragments| {

    let owner_bindings =
        crate::inherited_members::source_ancestor_type_arguments(program, ty, bound)
            .unwrap_or_default();
    let owner_bindings = crate::java_type_substitution::without_shadowed_binders(
        &owner_bindings,
        &bound_method.type_params,
    );
    let effective_contract =
        crate::java_type_substitution::specialized_method(bound_method, &owner_bindings);
    let effective_candidate = |owner: &TypeDecl, method: &MethodDecl| {
        let bindings = crate::inherited_members::source_ancestor_type_arguments(program, ty, owner)
            .unwrap_or_default();
        crate::java_type_substitution::specialized_method(method, &bindings)
    };
    let candidates = implementing_method_candidates_in_hierarchy(ty, bound_method, program);
    let trait_return_shape = source_class_bound_trait_method_return_shape_plan(
        bound,
        bound_method,
        candidates.as_slice(),
        signatures,
    )
    .map(|shape| source_bound_contract_shape_in_frame(&shape, &owner_bindings, representations));
    let trait_return_shape_for_body = trait_return_shape.clone();
    let signature = source_class_bound_trait_method_signature_in_frame(
        bound,
        bound_method,
        program,
        signatures,
        facts,
        exceptions,
        trait_return_shape,
        representations,
        &owner_bindings,
    );
    if candidates.is_empty() {
        return trait_impl_method_message_policy(
            ty,
            bound_method,
            TraitImplMethodFallbackPolicy::MissingImplementation,
        )
        .compile_error_body(&signature);
    }
    let (implementing_owner, implementing_method) = candidates
        .iter()
        .copied()
        .find(|(owner, candidate)| {
            trait_impl_method_compatibility_error_with_facts(
                &effective_contract,
                &effective_candidate(owner, candidate),
                Some(facts),
            )
            .is_none()
        })
        .unwrap_or(candidates[0]);
    if let Some(message) = trait_impl_method_compatibility_error_with_facts(
        &effective_contract,
        &effective_candidate(implementing_owner, implementing_method),
        Some(facts),
    ) {
        return trait_impl_method_message_policy(
            ty,
            bound_method,
            TraitImplMethodFallbackPolicy::IncompatibleImplementation { error: message },
        )
        .compile_error_body(&signature);
    }
    let rust_name = implementing_method
        .rust_name
        .clone()
        .unwrap_or_else(|| crate::parser::to_snake_case(&implementing_method.name));
    let bound_signature = signatures.required_method_signature(bound, bound_method);
    let forwarding_owner = trait_impl_forwarding_owner_for_inherited_source_method(
        ty,
        implementing_owner,
        implementing_method,
    );
    let implementation_signature = signatures
        .method_signature(forwarding_owner, implementing_method)
        .unwrap_or_else(|| {
            signatures.required_method_signature(implementing_owner, implementing_method)
        });
    let emitted_implementation = effective_candidate(implementing_owner, implementing_method);
    let trait_param_shapes =
        trait_method_param_shape_plan(bound, bound_method, program, signatures);
    let args = bound_signature
        .params()
        .iter()
        .enumerate()
        .map(|(index, param)| {
            let trait_shape = source_bound_contract_shape_in_frame(
                trait_param_shapes.get(index).unwrap_or(&param.shape()),
                &owner_bindings,
                representations,
            );
            let implementation_shape = implementation_signature.params().get(index).map(|param| {
                crate::lower::emitted_rewritten_source_param_shape(
                    &emitted_implementation,
                    &implementing_method.params[index],
                    &emitted_implementation.params[index],
                    &forwarding_owner.name,
                    param.shape(),
                    representations,
                )
            });
            trait_impl_forwarded_arg_with_facts(
                param.name(),
                &trait_shape,
                implementation_shape.as_ref(),
                facts,
             runtime_fragments)
        })
        .collect::<Vec<_>>()
        .join(", ");
    // The trait is implemented for the shared Java-reference carrier itself.
    // Every method on an implemented shared source receiver has a companion
    // accepting that carrier, while the ordinary borrowed method may be
    // omitted whenever its body needs canonical identity (even transitively).
    // Keep the forwarding ABI uniform instead of trying to rediscover which
    // individual borrowed bodies survived representation lowering.
    let uses_outer_handle_companion = placement.shared();
    let receiver_arg = if uses_outer_handle_companion {
        "std::clone::Clone::clone(self)".to_string()
    } else if placement.shared() {
        "&**self".to_string()
    } else {
        trait_impl_forwarding_receiver_arg(
            ty,
            forwarding_owner,
            Some(implementation_signature.receiver()),
        )
    };
    let receiver_arg = if args.is_empty() {
        receiver_arg
    } else {
        format!("{receiver_arg}, {args}")
    };
    let implementing_owner_name = rust_name_for_java_named_type(&forwarding_owner.name);
    let call_name = if uses_outer_handle_companion {
        format!("{rust_name}_with_outer")
    } else {
        rust_name
    };
    let call = format!("{implementing_owner_name}::{call_name}({receiver_arg})");
    let call = adapt_source_class_bound_trait_impl_return(
        call,
        trait_return_shape_for_body
            .as_ref()
            .or(bound_signature.return_shape()),
        &implementation_signature.return_shape_cloned(),
        exceptions,
        facts,
     runtime_fragments);
    let body = if source_class_bound_trait_method_return_type_with_shape(
        bound_method,
        facts,
        exceptions,
        trait_return_shape_for_body.as_ref(),
        representations,
    )
    .is_some()
    {
        call
    } else {
        format!("{call};")
    };
    format!("{} {{ {body} }}", signature.trim_end_matches(';'))

    })
}

fn source_class_bound_trait_method_return_shape_plan(
    bound: &TypeDecl,
    bound_method: &MethodDecl,
    candidates: &[(&TypeDecl, &MethodDecl)],
    signatures: &SignaturePlan,
) -> Option<RustSlotShape> {
    let bound_shape = signatures
        .required_method_signature(bound, bound_method)
        .return_shape()
        .cloned()?;
    for (implementation_owner, implementation_method) in candidates {
        if trait_impl_method_compatibility_error(bound_method, implementation_method).is_some() {
            continue;
        }
        let Some(implementation_shape) = signatures
            .method_signature(implementation_owner, implementation_method)
            .unwrap_or_else(|| {
                signatures.required_method_signature(implementation_owner, implementation_method)
            })
            .return_shape()
            .cloned()
        else {
            continue;
        };
        if trait_return_shape_should_widen_to_implementation(&bound_shape, &implementation_shape) {
            return Some(implementation_shape);
        }
    }
    Some(bound_shape)
}

fn source_class_bound_trait_method_implementation_candidates<'a>(
    program: &'a Program,
    bound: &'a TypeDecl,
    bound_method: &MethodDecl,
) -> Vec<(&'a TypeDecl, &'a MethodDecl)> {
    program
        .types
        .iter()
        .filter(|ty| {
            matches!(ty.kind, TypeKind::Class | TypeKind::Enum)
                && source_class_bounds_for_type(program, ty)
                    .into_iter()
                    .any(|candidate_bound| candidate_bound.name == bound.name)
        })
        .filter_map(|ty| {
            implementing_method_candidates_in_hierarchy(ty, bound_method, program)
                .into_iter()
                .find(|candidate| {
                    trait_impl_method_compatibility_error(bound_method, candidate.1).is_none()
                })
        })
        .collect()
}

fn adapt_source_class_bound_trait_impl_return(
    call: String,
    trait_return_shape: Option<&RustSlotShape>,
    implementation_return_shape: &Option<RustSlotShape>,
    exceptions: MethodExceptionPlan,
    facts: &FactSet,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> String {
    runtime_fragments.transaction_value(|runtime_fragments| {

    adapt_trait_impl_forwarded_return(
        call,
        trait_return_shape,
        implementation_return_shape,
        exceptions,
        facts,
     runtime_fragments)

    })
}

pub(crate) fn implemented_interfaces_for_type(program: &Program, ty: &TypeDecl) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_implemented_interfaces_for_type(program, ty, &mut seen, &mut out);
    out
}

fn collect_implemented_interfaces_for_type(
    program: &Program,
    ty: &TypeDecl,
    seen: &mut HashSet<String>,
    out: &mut Vec<String>,
) {
    for interface_name in &ty.implements {
        collect_implemented_interface_name(program, &ty.name, interface_name, seen, out);
    }
    if let Some(super_name) = ty.extends.as_deref() {
        if ty.kind == TypeKind::Interface {
            // For an interface, `extends` names a *super-interface*, which the
            // type implements. Treating it as a superclass meant a class
            // implementing `P extends G` never got `impl G for C`, so the
            // subtrait bound could not be satisfied (`E0277`).
            collect_implemented_interface_name(program, &ty.name, super_name, seen, out);
        } else if let Some(super_ty) =
            find_type_decl_for_owner_context(program, &ty.name, super_name)
        {
            collect_implemented_interfaces_for_type(program, super_ty, seen, out);
        }
    }
}

fn collect_implemented_interface_name(
    program: &Program,
    owner_name: &str,
    interface_name: &str,
    seen: &mut HashSet<String>,
    out: &mut Vec<String>,
) {
    let parsed_name = match crate::parser::parse_hierarchy_type(interface_name) {
        JavaType::Named { name, .. } => name,
        _ => interface_name.to_string(),
    };
    let interface = find_type_decl_for_owner_context(program, owner_name, &parsed_name);
    let canonical_name = interface
        .map(|interface| interface.name.as_str())
        .unwrap_or(&parsed_name);
    if !seen.insert(canonical_name.to_string()) {
        return;
    }
    out.push(canonical_name.to_string());
    if let Some(interface) = interface {
        collect_implemented_interfaces_for_type(program, interface, seen, out);
    }
}

fn trait_item_for_type(
    ty: &TypeDecl,
    trait_name: &str,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
    sync_trait: bool,
) -> String {
    let trait_name = rust_name_for_java_named_type(trait_name);
    let mut methods = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) => Some(trait_method_signature(
                ty,
                method,
                signatures,
                facts,
                exceptions.method_plan(ty, method),
                representations,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    let object_defaults =
        external_object_interface_trait_default_methods(ty, &trait_name, Some(facts), None);
    methods.extend(trait_object_support_method_signatures(&trait_name));
    let forwarding = shared_handle_forwarding_impl_with_policy(&trait_name, &methods, sync_trait)
        .map(|item| format!("\n\n{item}"))
        .unwrap_or_default();
    let closure_adapter = if sync_trait {
        None
    } else {
        zero_arg_functional_method(ty).and_then(|functional_method| {
            zero_arg_closure_trait_impl(
                ty,
                &trait_name,
                facts,
                signatures,
                exceptions.method_plan(ty, functional_method),
                None,
            )
        })
    };
    // A boxed source-interface object is the canonical owned representation
    // when that interface appears as a generic argument.  Forward the same
    // canonical trait surface through the box so it can satisfy Java bounds
    // such as `F extends Factory<P>`.  Reuse the signature forwarding policy
    // used by Rc/Arc carriers; the closure blanket impl is the one case where
    // a generic Box impl would overlap Rust's coherence rules.
    let boxed_forwarding = closure_adapter
        .is_none()
        .then(|| boxed_trait_forwarding_impl_with_generics(&trait_name, &[], &methods))
        .flatten()
        .map(|item| format!("\n\n{item}"))
        .unwrap_or_default();
    // Defaults have bodies rather than forwarding signatures, so append them
    // only after all carrier implementations have consumed the canonical
    // semicolon-terminated surface.
    methods.extend(object_defaults);
    let closure_adapter = closure_adapter
        .map(|item| format!("\n\n{item}"))
        .unwrap_or_default();
    materialize_trait_object_support_defaults(&mut methods, &trait_name);
    format!(
        "{reference_abi_doc}pub trait {trait_name}{send_bound} {{\n{}\n}}\n\n{}\n\n{}{forwarding}{boxed_forwarding}{closure_adapter}",
        methods.join("\n"),
        dyn_trait_anonymous_impl(&trait_name),
        boxed_dyn_trait_clone_impl(&trait_name),
        send_bound = if sync_trait { ": ::std::marker::Send" } else { "" },
        reference_abi_doc=source_interface_canonical_reference_abi_documentation(),
    )
}

/// Rust has no owned trait-object upcast from `Box<dyn Derived>` to
/// `Box<dyn Parent>`.  Java does, so materialize a local carrier for every
/// reachable source parent: the derived box implements the parent's canonical
/// abstract surface, then `From` can box that carrier without losing identity.
pub(crate) struct InterfaceAncestorInstantiation<'a> {
    pub(crate) interface: &'a TypeDecl,
    pub(crate) args: Vec<JavaType>,
}

pub(crate) fn interface_ancestor_instantiations<'a>(
    program: &'a Program,
    interface: &'a TypeDecl,
) -> Vec<InterfaceAncestorInstantiation<'a>> {
    interface_ancestor_instantiations_with(program, interface, |_, actual| actual.clone())
}

/// Project the written arguments in each edge's lexical frame before
/// replacing binders with values carried from earlier edges.
pub(crate) fn interface_ancestor_instantiations_with<'a>(
    program: &'a Program,
    interface: &'a TypeDecl,
    project_argument: impl Fn(&TypeDecl, &JavaType) -> JavaType,
) -> Vec<InterfaceAncestorInstantiation<'a>> {
    fn visit<'a>(
        program: &'a Program,
        interface: &'a TypeDecl,
        substitutions: &HashMap<String, JavaType>,
        seen: &mut HashSet<String>,
        out: &mut Vec<InterfaceAncestorInstantiation<'a>>,
        project_argument: &impl Fn(&TypeDecl, &JavaType) -> JavaType,
    ) {
        for parent_name in interface.extends.iter().chain(interface.implements.iter()) {
            let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(parent_name)
            else {
                continue;
            };
            let Some(parent) = find_type_decl_for_owner_context(program, &interface.name, &name)
            else {
                continue;
            };
            if !seen.insert(parent.name.clone()) {
                continue;
            }
            let args = parent
                .type_params
                .iter()
                .enumerate()
                .map(|(index, type_param)| {
                    let actual = args.get(index)
                        .map(|actual| project_argument(interface, actual))
                        .unwrap_or_else(|| JavaType::Named {
                            name: type_param.clone(),
                            args: Vec::new(),
                        });
                    crate::resolve::substitute_method_type_variables(&actual, substitutions)
                })
                .collect::<Vec<_>>();
            let parent_substitutions = parent
                .type_params
                .iter()
                .cloned()
                .zip(args.iter().cloned())
                .collect::<HashMap<_, _>>();
            if parent.kind == TypeKind::Interface {
                out.push(InterfaceAncestorInstantiation {
                    interface: parent,
                    args,
                });
            }
            visit(program, parent, &parent_substitutions, seen, out, project_argument);
        }
    }

    let mut ancestors = Vec::new();
    visit(
        program,
        interface,
        &HashMap::new(),
        &mut HashSet::new(),
        &mut ancestors,
        &project_argument,
    );
    ancestors
}

pub(crate) fn interface_method_types_in_target(
    program: &Program,
    target: &TypeDecl,
    owner: &TypeDecl,
    method: &MethodDecl,
) -> (JavaType, Vec<JavaType>) {
    let substitutions = interface_ancestor_instantiations(program, target)
        .into_iter()
        .find(|ancestor| ancestor.interface.name == owner.name)
        .map(|ancestor| {
            owner
                .type_params
                .iter()
                .cloned()
                .zip(ancestor.args)
                .filter(|(name, _)| !method.type_params.contains(name))
                .collect::<HashMap<_, _>>()
        })
        .unwrap_or_default();
    let return_type =
        crate::resolve::substitute_method_type_variables(&method.return_type, &substitutions);
    let param_types = method
        .params
        .iter()
        .map(|param| crate::resolve::substitute_method_type_variables(&param.ty, &substitutions))
        .collect::<Vec<_>>();
    (return_type, param_types)
}

pub(crate) fn interface_type_arguments_in_target(
    program: &Program,
    target: &TypeDecl,
    owner: &TypeDecl,
) -> Option<Vec<JavaType>> {
    (target.name != owner.name)
        .then(|| interface_ancestor_instantiations(program, target))?
        .into_iter()
        .find(|ancestor| ancestor.interface.name == owner.name)
        .map(|ancestor| ancestor.args)
}

pub(crate) fn source_interface_upcast_facts(
    program: &Program,
) -> Vec<crate::facts::SourceInterfaceUpcastFact> {
    fn collect(
        program: &Program,
        ty: &TypeDecl,
        out: &mut Vec<crate::facts::SourceInterfaceUpcastFact>,
    ) {
        if ty.kind == TypeKind::Interface {
            for parent in interface_ancestor_instantiations(program, ty) {
                out.push(crate::facts::SourceInterfaceUpcastFact {
                    source_type: JavaType::Named {
                        name: ty.name.clone(),
                        args: ty
                            .type_params
                            .iter()
                            .map(|name| JavaType::Named {
                                name: name.clone(),
                                args: Vec::new(),
                            })
                            .collect(),
                    },
                    target_type: JavaType::Named {
                        name: parent.interface.name.clone(),
                        args: parent.args,
                    },
                    type_params: ty.type_params.clone(),
                });
            }
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                collect(program, nested, out);
            }
        }
    }
    let mut out = Vec::new();
    for ty in &program.types {
        collect(program, ty, &mut out);
    }
    out
}

fn boxed_interface_upcast_impls(
    ty: &TypeDecl,
    derived_trait_name: &str,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
) -> Option<String> {
    if ty.kind != TypeKind::Interface {
        return None;
    }
    let parents = interface_ancestor_instantiations(program, ty);
    let derived_contracts = specialized_interface_instance_contracts(program, ty, &HashMap::new());
    let derived_trait_path =
        parameterized_interface_trait_path(derived_trait_name, &ty.type_params);
    let forwarded_producer_parent = representations.source_producer_declaration(ty, program, facts)
        .and_then(|declaration| declaration.parent());
    let generic_impl_params = if ty.type_params.is_empty() {
        String::new()
    } else {
        format!(
            "<{}>",
            ty.type_params
                .iter()
                .map(|name| format!("{name}: 'static"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    (!parents.is_empty()).then(|| {
        parents
            .into_iter()
            .map(|parent_instantiation| {
                let parent = parent_instantiation.interface;
                let parent_trait_name = rust_name_for_java_named_type(&parent.name);
                let parent_trait_path = if forwarded_producer_parent == Some(parent) {
                    // This impl forwards the child's declaration binder. A
                    // concrete use site still renders both owning ABIs.
                    parameterized_interface_trait_path(&parent_trait_name, &ty.type_params)
                } else {
                    crate::slot_render::parameterized_dyn_trait_path(
                        &parent_trait_name,
                        &JavaType::Named {
                            name: parent.name.clone(),
                            args: parent_instantiation.args.clone(),
                        },
                        &crate::effective_facts::EffectiveFacts::new(facts),
                        representations,
                    )
                };
                let substitutions = parent
                    .type_params
                    .iter()
                    .cloned()
                    .zip(parent_instantiation.args.iter().cloned())
                    .collect::<HashMap<_, _>>();
                let mut parent_signatures = specialized_interface_instance_contracts(program, parent, &substitutions)
                    .into_iter()
                    // A generic method has no trait-object vtable slot. When
                    // the derived surface selects this exact default body,
                    // inherit that body on the upcast carrier instead of
                    // trying to call it through the erased child. Do not
                    // silently substitute a parent default for an override.
                    .filter(|contract| !(contract.method.body.is_some()
                        && !contract.method.type_params.is_empty()
                        && derived_contracts.iter().any(|selected|
                            selected.owner.name == contract.owner.name
                                && selected.method == contract.method)))
                    .map(|contract| {
                        let owner = contract.owner;
                        let method = contract.method;
                        let return_type = contract.return_type.clone();
                        let param_types = contract.param_types.clone();
                        let return_shape = specialized_interface_method_return_shape(
                            owner, method, &return_type, program, signatures, representations,
                        );
                        let signature = trait_method_signature_with_receiver_and_return_shape_and_params(
                            owner,
                            method,
                            signatures,
                            facts,
                            trait_method_exception_plan(owner, method, program, exceptions),
                            trait_method_receiver_plan(owner, method, program, signatures, representations),
                            return_shape.clone(),
                            program,
                            Some(&param_types),
                            representations,
                            Some(&contract.owner_substitutions),
                        );
                        let parent_slot = crate::java_signature::JavaCallableSlotKey::source_method_with_substitutions(method, &contract.owner_substitutions);
                        let selected = derived_contracts.iter().find(|derived| {
                            crate::java_signature::JavaCallableSlotKey::source_method_with_substitutions(
                                derived.method, &derived.owner_substitutions,
                            ).matches_with_type_aliases(&parent_slot)
                        });
                        let callee_name = selected.map(|derived| crate::java_signature::source_method_rust_name(derived.method));
                        let covariant_erased_return = selected.is_some_and(|derived| {
                            interface_contract_return_refines(program, &derived.return_type, &return_type)
                                && matches!(&return_type, JavaType::Named { name, .. } if matches!(name.as_str(), "Object" | "java.lang.Object"))
                        });
                        let source_return = selected.and_then(|derived| {
                            let actual = specialized_interface_method_return_shape(
                                derived.owner, derived.method, &derived.return_type, program, signatures, representations,
                            )?;
                            let target = return_shape.clone()?;
                            let actual_effect = trait_method_exception_plan(derived.owner, derived.method, program, exceptions);
                            let target_effect = trait_method_exception_plan(owner, method, program, exceptions);
                            Some((actual, target, actual_effect, target_effect))
                        });
                        (signature, covariant_erased_return, callee_name, source_return)
                    })
                    .collect::<Vec<_>>();
                parent_signatures.extend(
                    trait_object_support_method_signatures(&parent_trait_path)
                        .into_iter()
                        .map(|signature| (signature, false, None, None)),
                );
                let methods = parent_signatures
                    .iter()
                    .map(|(signature, covariant_erased_return, callee_name, source_return)| {
                        if let Some((actual, target, actual_effect, target_effect)) = source_return {
                            if let Some(method) = forwarded_covariant_source_upcast_method(
                                signature, callee_name.as_deref(), actual, target,
                                *actual_effect, *target_effect, facts, representations, program,
                            ) { return Some(method); }
                        }
                        if *covariant_erased_return {
                            return forwarded_covariant_object_upcast_method(signature, callee_name.as_deref());
                        }
                        forwarded_trait_method_with_callee(signature, SharedTraitHandle::OwnedField, None, callee_name.as_deref())
                    })
                    .collect::<Option<Vec<_>>>()
                    .expect("parent interface methods have a supported receiver")
                    .join("\n");
                let methods = if let Some(parent_original) = crate::source_callbacks::source_producer_original_reference_recipe(
                    parent, program, facts, representations, signatures,
                ) {
                    match crate::source_callbacks::source_producer_original_reference_recipe(
                        ty, program, facts, representations, signatures,
                    ) {
                        Some(derived_original) => format!("{methods}\n    fn {}(&self) -> JavaErasedValue {{ {}::{}(&*self.0) }}",
                            parent_original.method_name, trait_value_path(&derived_trait_path), derived_original.method_name),
                        None => format!("{methods}\n    fn {}(&self) -> JavaErasedValue {{ compile_error!(\"source parent original-reference projection requires its derived owning protocol\") }}", parent_original.method_name),
                    }
                } else { methods };
                let carrier_name = format!(
                    "__JavaInterfaceUpcast{derived_trait_name}To{parent_trait_name}"
                );
                let carrier_path =
                    parameterized_interface_trait_path(&carrier_name, &ty.type_params);
                let carrier_declaration = if ty.type_params.is_empty() {
                    format!(
                        "#[derive(Clone)]\nstruct {carrier_name}(std::boxed::Box<dyn {derived_trait_path}>);"
                    )
                } else {
                    format!(
                        "struct {carrier_name}{generic_impl_params}(std::boxed::Box<dyn {derived_trait_path}>);\n\nimpl{generic_impl_params} Clone for {carrier_path} {{\n    fn clone(&self) -> Self {{ Self(std::clone::Clone::clone(&self.0)) }}\n}}"
                    )
                };
                format!(
                    "{carrier_declaration}\n\nimpl{generic_impl_params} {parent_trait_path} for {carrier_path} {{\n{methods}\n}}\n\nimpl{generic_impl_params} From<std::boxed::Box<dyn {derived_trait_path}>> for std::boxed::Box<dyn {parent_trait_path}> {{\n    fn from(value: std::boxed::Box<dyn {derived_trait_path}>) -> Self {{ std::boxed::Box::new({carrier_name}(value)) }}\n}}"
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    })
}

// A typed proper-source parent result conversion, shared by both kinds of
// source interface bridges. It consumes a returned header exactly once and
// never invokes the source method during capability/shape construction.
pub(crate) fn adapt_covariant_source_parent_result(
    call: &str, actual: &RustSlotShape, target: &RustSlotShape,
    actual_effect: MethodExceptionPlan, target_effect: MethodExceptionPlan,
    facts: &FactSet, representations: &RepresentationPlan, program: &Program,
) -> Option<String> {
    let constructor = representations.source_covariant_parent_payload_constructor(actual, target, facts, program)?;
    let actual_nullable = actual.optional_element_type().is_some();
    let target_nullable = target.optional_element_type().is_some();
    // Covariance itself never checks Java null. If a non-null schema cannot
    // admit the actual nullable result, leave this unsupported for the solver.
    if actual_nullable && !target_nullable { return None; }
    let adapt = |value: &str| match (actual_nullable, target_nullable) {
        (true, true) => format!("{value}.map(|__java_covariant| {constructor}(__java_covariant))"),
        (false, true) => format!("Some({constructor}({value}))"),
        (false, false) => format!("{constructor}({value})"),
        (true, false) => unreachable!(),
    };
    match (actual_effect.wrap_returns_in_result(), target_effect.wrap_returns_in_result()) {
        (true, true) => Some(format!("{call}.map(|__java_covariant_result| {})", adapt("__java_covariant_result"))),
        (false, true) => Some(format!("Ok({})", adapt(call))),
        (false, false) => Some(adapt(call)),
        // Do not convert a checked failure to panic or discard it.
        (true, false) => None,
    }
}

fn forwarded_covariant_source_upcast_method(
    signature: &str, callee_name: Option<&str>, actual: &RustSlotShape, target: &RustSlotShape,
    actual_effect: MethodExceptionPlan, target_effect: MethodExceptionPlan,
    facts: &FactSet, representations: &RepresentationPlan, program: &Program,
) -> Option<String> {
    let declaration = signature.trim().strip_suffix(';')?;
    let body = declaration.strip_prefix("fn ")?;
    if !declaration.contains("&self") && !declaration.contains("&mut self") { return None; }
    let open = body.find('(')?;
    let name = callee_name.unwrap_or(body[..open].split('<').next()?.trim());
    let close = matching_paren(body, open)?;
    let args = forwarded_argument_names(&body[open + 1..close])?;
    let call = format!("(*self.0).{name}({})", args.join(", "));
    let adapted = adapt_covariant_source_parent_result(&call, actual, target, actual_effect, target_effect, facts, representations, program)?;
    Some(format!("    {declaration} {{ {adapted} }}"))
}

fn forwarded_covariant_object_upcast_method(
    signature: &str,
    callee_name: Option<&str>,
) -> Option<String> {
    let signature_without_semicolon = signature.trim().strip_suffix(';')?;
    let body = signature_without_semicolon.strip_prefix("fn ")?;
    let open = body.find('(')?;
    let name = body[..open].split('<').next()?.trim();
    let name = callee_name.unwrap_or(name);
    let close = matching_paren(body, open)?;
    let args = forwarded_argument_names(&body[open + 1..close])?;
    Some(format!(
        "    {signature_without_semicolon} {{ std::boxed::Box::new((*self.0).{name}({})) as std::boxed::Box<dyn std::any::Any> }}",
        args.join(", ")
    ))
}

fn trait_item_for_type_with_program(
    ty: &TypeDecl,
    trait_name: &str,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
    sync_trait: bool,
) -> String {
    let trait_name = rust_name_for_java_named_type(trait_name);
    let methods = specialized_interface_abstract_contracts(program, ty)
        .into_iter()
        .map(|contract| {
            let owner = contract.owner;
            let method = contract.method;
            let return_shape = specialized_interface_method_return_shape(
                owner,
                method,
                &contract.return_type,
                program,
                signatures,
                representations,
            );
            trait_method_signature_with_receiver_and_return_shape_and_params(
                owner,
                method,
                signatures,
                facts,
                trait_method_exception_plan(owner, method, program, exceptions),
                trait_method_receiver_plan(owner, method, program, signatures, representations),
                return_shape,
                program,
                Some(&contract.param_types),
                representations,
                Some(&contract.owner_substitutions),
            )
        })
        .collect::<Vec<_>>();
    source_interface_trait_item_with_surface(
        ty,
        &trait_name,
        program,
        signatures,
        facts,
        exceptions,
        representations,
        sync_trait,
        methods.clone(),
        methods,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn source_interface_trait_item_with_surface(
    ty: &TypeDecl,
    trait_name: &str,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
    sync_trait: bool,
    mut methods: Vec<String>,
    mut forwarding_signatures: Vec<String>,
) -> String {
    let requires_sync = source_interface_requires_sync(program, ty, facts)
        || representations.source_interface_reference_sync(&ty.name) == Some(true);
    let sync_trait = sync_trait || requires_sync;
    let trait_path = parameterized_interface_trait_path(trait_name, &ty.type_params);
    let object_defaults = external_object_interface_trait_default_methods(
        ty,
        &trait_path,
        Some(facts),
        Some(program),
    );
    methods.extend(trait_object_support_method_signatures(&trait_path));
    forwarding_signatures.extend(trait_object_support_method_signatures(&trait_path));
    if let Some(cursor) = signatures.source_interface_cursor(ty) {
        let signature = format!(
            "    fn __java_iterator_view(&self) -> JavaIterator<Option<{}>>;",
            cursor.binder,
        );
        methods.push(signature.clone());
        forwarding_signatures.push(signature);
    }
    if let Some(factory) = facts.native_hash_map_parent_layouts.erased_factory_interface(ty, facts) {
        let declaration = format!(
            "    fn __java_invoke_erased_key(&self, key: Option<JavaErasedValue>) -> Result<Option<{}>, JavaException> where {}: Clone + std::any::Any",
            factory.output, factory.input
        );
        methods.push(format!(
            "{declaration} {{ let key = key.map(java_retarget_erased_generic_value_result::<JavaErasedValue, {}>).transpose()?; self.{}(key) }}",
            factory.input, factory.rust_method
        ));
        forwarding_signatures.push(format!("{declaration};"));
    }
    if let Some(original) = crate::source_callbacks::source_producer_original_reference_recipe(
        ty, program, facts, representations, signatures,
    ) {
        let signature = format!("    fn {}(&self) -> JavaErasedValue;", original.method_name);
        methods.push(signature.clone());
        forwarding_signatures.push(signature);
    }
    let forwarding = shared_handle_forwarding_impl_with_policy_and_generics_and_cell_policy(
        &trait_path,
        &ty.type_params,
        &forwarding_signatures,
        sync_trait,
        !interface_has_interior_mutable_implementor(program, ty, facts, representations),
    )
    .map(|item| format!("\n\n{item}"))
    .unwrap_or_default();
    let abstract_contracts = specialized_interface_abstract_contracts(program, ty);
    let closure_adapter = (!sync_trait
        && ty.type_params.is_empty()
        && abstract_contracts.len() == 1
        && abstract_contracts[0].owner.name == ty.name)
        .then(|| {
            zero_arg_closure_trait_impl(
                ty,
                &trait_name,
                facts,
                signatures,
                zero_arg_functional_method(ty)
                    .map(|method| trait_method_exception_plan(ty, method, program, exceptions))
                    .unwrap_or_else(|| MethodExceptionPlan::new(false)),
                Some(representations),
            )
        })
        .flatten();
    let boxed_forwarding = closure_adapter
        .is_none()
        .then(|| {
            boxed_trait_forwarding_impl_with_generics(
                &trait_path,
                &ty.type_params,
                &forwarding_signatures,
            )
        })
        .flatten()
        .map(|item| format!("\n\n{item}"))
        .unwrap_or_default();
    methods.extend(object_defaults);
    let closure_adapter = closure_adapter
        .map(|item| format!("\n\n{item}"))
        .unwrap_or_default();
    let upcasts = boxed_interface_upcast_impls(
        ty,
        &trait_name,
        program,
        signatures,
        facts,
        exceptions,
        representations,
    )
    .map(|item| format!("\n\n{item}"))
    .unwrap_or_default();
    let generic_retarget = [
        generic_interface_retarget_adapter_item(ty, program, signatures, facts, exceptions, representations),
        phantom_interface_views::phantom_interface_view_adapter_item(ty, program, signatures, facts, exceptions, representations),
    ].into_iter().flatten().map(|item| format!("\n\n{item}")).collect::<String>();
    let producer_erasure = producer_erasure_adapter_item(
        ty, program, signatures, facts, exceptions, representations,
    )
        .map(|item| format!("\n\n{item}"))
        .unwrap_or_default();
    let producer_recovery = producer_recovery_adapter_item(ty, program, signatures, facts, exceptions, representations)
        .map(|item| format!("\n\n{item}"))
        .unwrap_or_default();
    let reference_forwarding = representations.source_interface_reference_sync(&ty.name).and_then(|sync| {
        let methods = forwarding_signatures.iter().map(|signature| forwarded_trait_method(signature, SharedTraitHandle::Boxed, Some(&trait_path))).collect::<Option<Vec<_>>>()?;
        let generics = if ty.type_params.is_empty() { String::new() } else { format!("<{}>", ty.type_params.join(", ")) };
        let handle = if sync { "std::sync::Arc" } else { "std::rc::Rc" };
        let wrapper = crate::slot_render::reference_trait_type_name(&trait_path);
        let value_path = trait_value_path(&trait_path);
        Some(format!("\n\npub struct {wrapper}({handle}<dyn {trait_path}>);\nimpl{generics} Clone for {wrapper} {{ fn clone(&self) -> Self {{ Self(std::clone::Clone::clone(&self.0)) }} }}\nimpl{generics} std::ops::Deref for {wrapper} {{ type Target = dyn {trait_path}; fn deref(&self) -> &Self::Target {{ &*self.0 }} }}\nimpl{generics} {wrapper} {{\n    pub fn new<__JavaReference: {trait_path} + 'static>(value: __JavaReference) -> Self {{ Self({handle}::new(value)) }}\n    pub fn as_ref(&self) -> &(dyn {trait_path} + 'static) {{ &*self.0 }}\n}}\nimpl{generics} JavaReferenceIdentity for {wrapper} {{ fn java_reference_identity(&self) -> *const () {{ {value_path}::__java_reference_identity(&**self) }} }}\nimpl{generics} {trait_path} for {wrapper} {{\n{}\n}}", methods.join("\n")))
    }).unwrap_or_default();
    materialize_trait_object_support_defaults(&mut methods, &trait_path);
    format!(
        "{reference_abi_doc}pub trait {trait_path}{send_bound} {{\n{}\n}}\n\n{}\n\n{}{forwarding}{boxed_forwarding}{closure_adapter}{upcasts}{generic_retarget}{producer_erasure}{producer_recovery}{reference_forwarding}",
        methods.join("\n"),
        dyn_trait_anonymous_impl_with_generics(&trait_path, &ty.type_params),
        boxed_dyn_trait_clone_impl_with_generics(&trait_path, &ty.type_params),
        reference_abi_doc=source_interface_canonical_reference_abi_documentation(),
        send_bound = if requires_sync {
            ": ::std::marker::Send + ::std::marker::Sync"
        } else if sync_trait {
            ": ::std::marker::Send"
        } else {
            ""
        },
    )
}

/// Erase a fixed-input producer's result without evaluating the callback or
/// requiring its result to implement Clone. Exception binders occur only in
/// throws clauses, whose physical ABI already preserves JavaException.
fn producer_default_forwarders(
    interface: &TypeDecl,
    source_args: &str,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
) -> Option<String> {
    let mut items = Vec::new();
    let trait_name = rust_name_for_java_named_type(&interface.name);
    for method in crate::source_callback_erasure::independent_default_methods(interface)? {
        let receiver = trait_method_receiver_plan(interface, method, program, signatures, representations);
        let signature = trait_method_signature_with_receiver_and_return_shape(
            interface, method, signatures, facts,
            trait_method_exception_plan(interface, method, program, exceptions), receiver,
            trait_method_return_shape_plan(interface, method, program, signatures),
            program, representations,
        );
        let signature = signature.trim().strip_suffix(';')?;
        let inner = if receiver == Some(ReceiverPlan::Mutable) {
            "&mut *self.__java_inner"
        } else {
            "&*self.__java_inner"
        };
        let args = method.params.iter().map(|param| rust_identifier_token(&param.name))
            .collect::<Vec<_>>();
        items.push(format!("{signature} {{ {trait_name}::<{source_args}>::{name}({inner}{comma}{args}) }}",
            name = crate::java_signature::source_method_rust_name(method),
            comma = if args.is_empty() { "" } else { ", " }, args = args.join(", ")));
    }
    Some(items.join("\n"))
}

fn producer_erasure_adapter_item(
    interface: &TypeDecl,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
) -> Option<String> {
    if crate::source_callbacks::source_producer_header_recipe(interface, program, facts, representations, signatures).is_some() { return None; }

    let contract = representations.producer_erasure_contract(interface)?;
    let method = crate::source_callbacks::declared_single_abstract_method(interface)?;
    let source_shape = specialized_interface_method_return_shape(
        interface,
        method,
        &method.return_type,
        program,
        signatures,
        representations,
    )?;
    if !matches!(
        source_shape.ownership,
        OwnershipShape::Owned | OwnershipShape::CopyValue
    ) {
        return None;
    }
    let target_args = (0..interface.type_params.len())
        .map(|index| {
            if index == contract.result_parameter {
                "JavaErasedValue"
            } else {
                "JavaException"
            }
        })
        .collect::<Vec<_>>();
    let substitutions = interface
        .type_params
        .iter()
        .cloned()
        .zip(target_args.iter().map(|name| JavaType::Named {
            name: (*name).to_string(),
            args: Vec::new(),
        }))
        .collect::<HashMap<_, _>>();
    let effective_return =
        crate::resolve::substitute_method_type_variables(&method.return_type, &substitutions);
    let target_shape = specialized_interface_method_return_shape(
        interface,
        method,
        &effective_return,
        program,
        signatures,
        representations,
    )?;
    let receiver =
        trait_method_receiver_plan(interface, method, program, signatures, representations);
    let exception_plan = trait_method_exception_plan(interface, method, program, exceptions);
    let signature = trait_method_signature_with_receiver_and_return_shape_and_params(
        interface,
        method,
        signatures,
        facts,
        exception_plan,
        receiver,
        Some(target_shape),
        program,
        Some(&contract.parameter_types),
        representations,
        Some(&substitutions),
    );
    let signature = signature.trim().strip_suffix(';')?;
    let args = method
        .params
        .iter()
        .map(|param| rust_identifier_token(&param.name))
        .collect::<Vec<_>>();
    let trait_name = rust_name_for_java_named_type(&interface.name);
    let source_args = interface.type_params.join(", ");
    let defaults = producer_default_forwarders(
        interface, &source_args, program, signatures, facts, exceptions, representations,
    )?;
    let target_args = target_args.join(", ");
    let adapter = producer_erasure_adapter_name(&interface.name);
    let generics = interface
        .type_params
        .iter()
        .map(|parameter| format!("{parameter}: 'static"))
        .collect::<Vec<_>>()
        .join(", ");
    let inner = if receiver == Some(ReceiverPlan::Mutable) {
        "&mut *self.__java_inner"
    } else {
        "&*self.__java_inner"
    };
    let call = format!(
        "{trait_name}::<{source_args}>::{}({inner}{comma}{args})",
        contract.rust_method_name,
        comma = if args.is_empty() { "" } else { ", " },
        args = args.join(", ")
    );
    // Only the solver's nullable storage wrapper is traversed. A nominal
    // Optional in T remains the payload itself, not another nullable layer.
    let converted = if crate::types::optional_element_type(&source_shape.java_ty).is_some() {
        "__java_value.map(JavaErasedValue::new)"
    } else {
        "JavaErasedValue::new(__java_value)"
    };
    let body = if exception_plan.wrap_returns_in_result() {
        format!("{call}.map(|__java_value| {converted})")
    } else {
        format!("{{ let __java_value = {call}; {converted} }}")
    };
    Some(format!(
        r#"pub struct {adapter}<{generics}> {{
    __java_inner: std::boxed::Box<dyn {trait_name}<{source_args}>>,
}}
impl<{generics}> {adapter}<{source_args}> {{
    pub fn new(__java_inner: std::boxed::Box<dyn {trait_name}<{source_args}>>) -> Self {{ Self {{ __java_inner }} }}
}}
impl<{generics}> Clone for {adapter}<{source_args}> {{
    fn clone(&self) -> Self {{ Self {{ __java_inner: self.__java_inner.clone() }} }}
}}
impl<{generics}> {trait_name}<{target_args}> for {adapter}<{source_args}> {{
    {signature} {{ {body} }}
    {defaults}
    fn as_any(&self) -> &dyn std::any::Any {{ {trait_name}::<{source_args}>::as_any(&*self.__java_inner) }}
    fn __java_reference_identity(&self) -> *const () {{ {trait_name}::<{source_args}>::__java_reference_identity(&*self.__java_inner) }}
    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> {{ {trait_name}::<{source_args}>::clone_any(&*self.__java_inner) }}
    fn clone_box(&self) -> std::boxed::Box<dyn {trait_name}<{target_args}>> {{ std::boxed::Box::new(self.clone()) }}
}}"#
    ))
}

pub(crate) fn producer_erasure_adapter_name(interface_name: &str) -> String {
    format!(
        "__JavaEraseProducer{}",
        rust_name_for_java_named_type(interface_name)
    )
}

pub(crate) fn producer_recovery_adapter_name(interface_name: &str) -> String {
    format!(
        "__JavaRecoverProducer{}",
        rust_name_for_java_named_type(interface_name)
    )
}

fn producer_recovery_adapter_item(
    interface: &TypeDecl,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
) -> Option<String> {
    if crate::source_callbacks::source_producer_header_recipe(interface, program, facts, representations, signatures).is_some() { return None; }

    let contract = representations.producer_erasure_contract(interface)?;
    let method = crate::source_callbacks::declared_single_abstract_method(interface)?;
    let exception_plan = trait_method_exception_plan(interface, method, program, exceptions);
    // A view may fail at invocation. Its public trait ABI must retain that
    // Java exception instead of turning it into a panic in an infallible SAM.
    if !exception_plan.wrap_returns_in_result() {
        return None;
    }
    let source_shape = specialized_interface_method_return_shape(
        interface,
        method,
        &method.return_type,
        program,
        signatures,
        representations,
    )?;
    if !matches!(
        source_shape.ownership,
        OwnershipShape::Owned | OwnershipShape::CopyValue
    ) {
        return None;
    }
    let mut recovered = "__JavaRecoveredResult".to_string();
    while interface.type_params.contains(&recovered) {
        recovered.push('_');
    }
    let effects = contract
        .effect_parameters
        .iter()
        .map(|index| interface.type_params[*index].clone())
        .collect::<Vec<_>>();
    let mut parameters = vec![format!("{recovered}: 'static")];
    parameters.extend(effects.iter().map(|effect| format!("{effect}: 'static")));
    let generics = parameters.join(", ");
    let mut adapter_args = vec![recovered.clone()];
    adapter_args.extend(effects.clone());
    let adapter_args = adapter_args.join(", ");
    let source_args = (0..interface.type_params.len())
        .map(|index| {
            if index == contract.result_parameter {
                "JavaErasedValue".to_string()
            } else {
                interface.type_params[index].clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let defaults = producer_default_forwarders(
        interface, &source_args, program, signatures, facts, exceptions, representations,
    )?;
    let target_args = (0..interface.type_params.len())
        .map(|index| {
            if index == contract.result_parameter {
                recovered.clone()
            } else {
                "JavaException".to_string()
            }
        })
        .collect::<Vec<_>>();
    let substitutions = interface
        .type_params
        .iter()
        .cloned()
        .zip(target_args.iter().map(|name| JavaType::Named {
            name: name.clone(),
            args: Vec::new(),
        }))
        .collect::<HashMap<_, _>>();
    let effective_return =
        crate::resolve::substitute_method_type_variables(&method.return_type, &substitutions);
    let target_shape = specialized_interface_method_return_shape(
        interface,
        method,
        &effective_return,
        program,
        signatures,
        representations,
    )?;
    let receiver =
        trait_method_receiver_plan(interface, method, program, signatures, representations);
    let signature = trait_method_signature_with_receiver_and_return_shape_and_params(
        interface,
        method,
        signatures,
        facts,
        exception_plan,
        receiver,
        Some(target_shape),
        program,
        Some(&contract.parameter_types),
        representations,
        Some(&substitutions),
    );
    let signature = signature.trim().strip_suffix(';')?;
    let args = method
        .params
        .iter()
        .map(|param| rust_identifier_token(&param.name))
        .collect::<Vec<_>>();
    let inner = if receiver == Some(ReceiverPlan::Mutable) {
        "&mut *self.__java_inner"
    } else {
        "&*self.__java_inner"
    };
    let trait_name = rust_name_for_java_named_type(&interface.name);
    let target_args = target_args.join(", ");
    let adapter = producer_recovery_adapter_name(&interface.name);
    let call = format!(
        "{trait_name}::<{source_args}>::{}({inner}{comma}{args})",
        contract.rust_method_name,
        comma = if args.is_empty() { "" } else { ", " },
        args = args.join(", ")
    );
    let converted = if source_shape.optional_element_type().is_some() {
        "__java_value.map(self.__java_recover).transpose()".to_string()
    } else {
        "(self.__java_recover)(__java_value)".to_string()
    };
    Some(format!(
        r#"pub struct {adapter}<{generics}> {{
    __java_inner: std::boxed::Box<dyn {trait_name}<{source_args}>>,
    __java_recover: fn(JavaErasedValue) -> Result<{recovered}, JavaException>,
}}
impl<{generics}> {adapter}<{adapter_args}> {{
    pub fn new(__java_inner: std::boxed::Box<dyn {trait_name}<{source_args}>>, __java_recover: fn(JavaErasedValue) -> Result<{recovered}, JavaException>) -> Self {{ Self {{ __java_inner, __java_recover }} }}
}}
impl<{generics}> Clone for {adapter}<{adapter_args}> {{
    fn clone(&self) -> Self {{ Self {{ __java_inner: self.__java_inner.clone(), __java_recover: self.__java_recover }} }}
}}
impl<{generics}> {trait_name}<{target_args}> for {adapter}<{adapter_args}> {{
    {signature} {{ {call}.and_then(|__java_value| {converted}) }}
    {defaults}
    fn as_any(&self) -> &dyn std::any::Any {{ {trait_name}::<{source_args}>::as_any(&*self.__java_inner) }}
    fn __java_reference_identity(&self) -> *const () {{ {trait_name}::<{source_args}>::__java_reference_identity(&*self.__java_inner) }}
    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> {{ {trait_name}::<{source_args}>::clone_any(&*self.__java_inner) }}
    fn clone_box(&self) -> std::boxed::Box<dyn {trait_name}<{target_args}>> {{ std::boxed::Box::new(self.clone()) }}
}}"#
    ))
}

/// Emit an invariant-generic trait adapter for Java's explicitly unchecked
/// casts between two instantiations of the same interface.
///
/// Java erases the interface argument and checks concrete values when a
/// bridge method eventually consumes them. Rust bakes that argument into the
/// trait-object vtable, so reinterpreting `Box<dyn Interface<A>>` as
/// `Box<dyn Interface<B>>` would be unsound. The adapter keeps the original
/// vtable and performs owned, runtime-checked conversions at every method
/// boundary. It is emitted only when the complete abstract contract uses the
/// interface parameter in shapes that can be converted without borrowing or
/// alias fabrication.
fn generic_interface_retarget_adapter_item(
    interface: &TypeDecl,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
) -> Option<String> {
    if crate::source_callbacks::source_producer_header_recipe(interface, program, facts, representations, signatures).is_some() { return None; }

    let [type_param] = interface.type_params.as_slice() else {
        return None;
    };
    let contracts = specialized_interface_instance_contracts(program, interface, &HashMap::new());
    if !generic_interface_supports_retarget_adapter(program, interface, signatures) {
        return None;
    }

    let trait_name = rust_name_for_java_named_type(&interface.name);
    let adapter_name = generic_interface_retarget_adapter_name(&interface.name);
    let needs_java_key = contracts.iter().any(|contract| {
        std::iter::once(&contract.return_type)
            .chain(contract.param_types.iter())
            .any(|ty| crate::item_assembly::java_type_uses_type_param_as_hash_key(ty, type_param, &[program]))
    });
    let from = "__JavaFrom";
    let to = "__JavaTo";
    let supports_erased_bound = representations
        .erased_wildcard_bound_carrier_for(&interface.name, 0)
        .is_some()
        && crate::representation::program_declares_unbounded_wildcard_use(program, &interface.name);
    let substitutions = |replacement: &str| {
        HashMap::from([(
            type_param.clone(),
            JavaType::Named {
                name: replacement.to_string(),
                args: Vec::new(),
            },
        )])
    };
    let target_substitutions = substitutions(to);
    let mut methods = Vec::new();
    for contract in contracts {
        let target_return = crate::resolve::substitute_method_type_variables(
            &contract.return_type,
            &target_substitutions,
        );
        let target_params = contract
            .param_types
            .iter()
            .map(|ty| crate::resolve::substitute_method_type_variables(ty, &target_substitutions))
            .collect::<Vec<_>>();
        let return_shape = specialized_interface_method_return_shape(
            contract.owner,
            contract.method,
            &target_return,
            program,
            signatures,
            representations,
        );
        let target_owner_substitutions = contract
            .owner
            .type_params
            .iter()
            .map(|parameter| {
                let identity = JavaType::Named {
                    name: parameter.clone(),
                    args: Vec::new(),
                };
                let actual = contract
                    .owner_substitutions
                    .get(parameter)
                    .unwrap_or(&identity);
                (
                    parameter.clone(),
                    crate::resolve::substitute_method_type_variables(actual, &target_substitutions),
                )
            })
            .collect();
        let signature = trait_method_signature_with_receiver_and_return_shape_and_params(
            contract.owner,
            contract.method,
            signatures,
            facts,
            trait_method_exception_plan(contract.owner, contract.method, program, exceptions),
            trait_method_receiver_plan(
                contract.owner,
                contract.method,
                program,
                signatures,
                representations,
            ),
            return_shape,
            program,
            Some(&target_params),
            representations,
            Some(&target_owner_substitutions),
        );
        let signature = signature.trim().strip_suffix(';')?;
        let contract_params = specialized_interface_method_param_shapes(
            contract.owner,
            contract.method,
            Some(&contract.param_types),
            program,
            signatures,
        );
        let args = contract
            .method
            .params
            .iter()
            .zip(&contract_params)
            .map(|(param, shape)| {
                let name = rust_identifier_token(&param.name);
                generic_retarget_value_expr(
                    &name,
                    &shape.java_ty,
                    type_param,
                    &interface.name,
                    to,
                    from,
                    supports_erased_bound,
                )
            })
            .collect::<Option<Vec<_>>>()?;
        let rust_name = contract
            .method
            .rust_name
            .clone()
            .unwrap_or_else(|| crate::parser::to_snake_case(&contract.method.name));
        let receiver = match trait_method_receiver_plan(
            contract.owner,
            contract.method,
            program,
            signatures,
            representations,
        )
        .unwrap_or(ReceiverPlan::Shared)
        {
            ReceiverPlan::Mutable => "&mut *self.__java_inner",
            ReceiverPlan::Shared | ReceiverPlan::None => "&*self.__java_inner",
        };
        let call = format!(
            "{trait_name}::<{from}>::{rust_name}({receiver}{comma}{args})",
            comma = if args.is_empty() { "" } else { ", " },
            args = args.join(", "),
        );
        let exception_plan =
            trait_method_exception_plan(contract.owner, contract.method, program, exceptions);
        let body = if matches!(contract.return_type, JavaType::Void) {
            call
        } else {
            let contract_return = specialized_interface_method_return_shape(
                contract.owner,
                contract.method,
                &contract.return_type,
                program,
                signatures,
                representations,
            )?;
            let converted = generic_retarget_value_expr(
                "__java_value",
                &contract_return.java_ty,
                type_param,
                &interface.name,
                from,
                to,
                supports_erased_bound,
            )?;
            if exception_plan.wrap_returns_in_result() {
                format!("{call}.map(|__java_value| {converted})")
            } else {
                format!("{{ let __java_value = {call}; {converted} }}")
            }
        };
        methods.push(format!("    {signature} {{ {body} }}"));
    }
    methods.push(format!("    fn as_any(&self) -> &dyn std::any::Any {{ {trait_name}::<{from}>::as_any(&*self.__java_inner) }}"));
    methods.push(format!("    fn __java_reference_identity(&self) -> *const () {{ {trait_name}::<{from}>::__java_reference_identity(&*self.__java_inner) }}"));
    methods.push(format!("    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> {{ {trait_name}::<{from}>::clone_any(&*self.__java_inner) }}"));
    methods.push(format!(
        "    fn clone_box(&self) -> std::boxed::Box<dyn {trait_name}<{to}>> {{ std::boxed::Box::new(std::clone::Clone::clone(self)) }}"
    ));
    let generic_bound = match (supports_erased_bound, needs_java_key) {
        (true, true) => "Clone + JavaMapKey + 'static",
        (false, true) => "JavaMapKey + 'static",
        (true, false) => "Clone + 'static",
        (false, false) => "'static",
    };
    Some(format!(
        "pub struct {adapter_name}<{from}: {generic_bound}, {to}: {generic_bound}> {{\n    __java_inner: std::boxed::Box<dyn {trait_name}<{from}>>,\n    __java_marker: std::marker::PhantomData<fn({to})>,\n}}\n\nimpl<{from}: {generic_bound}, {to}: {generic_bound}> Clone for {adapter_name}<{from}, {to}> {{\n    fn clone(&self) -> Self {{ Self {{ __java_inner: std::clone::Clone::clone(&self.__java_inner), __java_marker: std::marker::PhantomData }} }}\n}}\n\nimpl<{from}: {generic_bound}, {to}: {generic_bound}> {adapter_name}<{from}, {to}> {{\n    pub fn new(__java_inner: std::boxed::Box<dyn {trait_name}<{from}>>) -> Self {{ Self {{ __java_inner, __java_marker: std::marker::PhantomData }} }}\n}}\n\nimpl<{from}: {generic_bound}, {to}: {generic_bound}> {trait_name}<{to}> for {adapter_name}<{from}, {to}> {{\n{}\n}}",
        methods.join("\n")
    ))
}

pub(crate) fn generic_interface_retarget_adapter_name(interface_name: &str) -> String {
    format!(
        "__JavaGenericRetarget{}",
        rust_name_for_java_named_type(interface_name)
    )
}

pub(crate) fn generic_interface_supports_retarget_adapter(
    program: &Program,
    interface: &TypeDecl,
    signatures: &SignaturePlan,
) -> bool {
    let [type_param] = interface.type_params.as_slice() else {
        return false;
    };
    let contracts = specialized_interface_instance_contracts(program, interface, &HashMap::new());
    !contracts.is_empty()
        && contracts.iter().all(|contract| {
            !contract.method.modifiers.contains(&Modifier::Static)
                && !contract.method.type_params.contains(type_param)
                && contract.param_types.iter().all(|ty| {
                    generic_retarget_type_is_supported(ty, type_param, &interface.name, program)
                })
                && generic_retarget_type_is_supported(
                    &contract.return_type,
                    type_param,
                    &interface.name,
                    program,
                )
                // Retargeting uses owned, checked conversions. A borrowed
                // dependent input cannot be turned into a boxed adapter by
                // fabricating ownership or extending its borrow lifetime.
                && specialized_interface_method_param_shapes(
                    contract.owner, contract.method, Some(&contract.param_types), program, signatures,
                ).iter().all(|shape| generic_retarget_shape_is_supported(shape, type_param))
                && trait_method_return_shape_plan(contract.owner, contract.method, program, signatures)
                    .is_none_or(|shape| generic_retarget_shape_is_supported(
                        &crate::shape_projection::specialize_slot_shape_java_type(
                            &shape, &contract.return_type,
                        ),
                        type_param,
                    ))
        })
}

fn generic_retarget_shape_is_supported(shape: &RustSlotShape, type_param: &str) -> bool {
    if !java_type_mentions_type_param(&shape.java_ty, type_param) {
        return true;
    }
    // The value converter below consumes native sequences and maps their
    // elements. Owning a Java reference is not proof that its allocation can
    // be consumed: a retained root or descendant needs a live generic view,
    // not a detached collection with a different element instantiation.
    matches!(
        shape.ownership,
        OwnershipShape::Owned | OwnershipShape::CopyValue
    ) && !shape.native_allocation.shared()
        && !shape
            .nested_native_allocations
            .iter()
            .any(|(_, placement)| placement.shared())
}

fn generic_retarget_type_is_supported(
    ty: &JavaType,
    type_param: &str,
    interface_name: &str,
    program: &Program,
) -> bool {
    if let Some(element) = crate::types::optional_element_type(ty) {
        return generic_retarget_type_is_supported(&element, type_param, interface_name, program);
    }
    if !java_type_mentions_type_param(ty, type_param) {
        return true;
    }
    match ty {
        JavaType::Named { name, args } if name == type_param && args.is_empty() => true,
        JavaType::Array(element) => {
            generic_retarget_type_is_supported(element, type_param, interface_name, program)
        }
        JavaType::Named { name, args }
            if args.len() == 1
                && (crate::facts::external_type_name_matches(name, interface_name)
                    || (generic_retarget_collection_name(name)
                        && find_type_decl_for_owner_context(program, interface_name, name)
                            .is_none())) =>
        {
            generic_retarget_type_is_supported(&args[0], type_param, interface_name, program)
        }
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound)))
        | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) => {
            generic_retarget_type_is_supported(bound, type_param, interface_name, program)
        }
        _ => false,
    }
}

fn generic_retarget_value_expr(
    value: &str,
    ty: &JavaType,
    type_param: &str,
    interface_name: &str,
    source_param: &str,
    target_param: &str,
    supports_erased_bound: bool,
) -> Option<String> {
    if !java_type_mentions_type_param(ty, type_param) {
        return Some(value.to_string());
    }
    if let Some(element) = crate::types::optional_element_type(ty) {
        let converted = generic_retarget_value_expr(
            "__java_present",
            &element,
            type_param,
            interface_name,
            source_param,
            target_param,
            supports_erased_bound,
        )?;
        return Some(format!("{value}.map(|__java_present| {converted})"));
    }
    match ty {
        JavaType::Named { name, args } if name == type_param && args.is_empty() => {
            Some(if supports_erased_bound {
                format!(
                    "java_retarget_erased_generic_value::<{source_param}, {target_param}>({value})"
                )
            } else {
                format!(
                    "*(std::boxed::Box::new({value}) as std::boxed::Box<dyn std::any::Any>).downcast::<{target_param}>().expect(\"invalid Java erased generic interface cast\")"
                )
            })
        }
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound)))
        | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) => {
            generic_retarget_value_expr(
                value,
                bound,
                type_param,
                interface_name,
                source_param,
                target_param,
                supports_erased_bound,
            )
        }
        JavaType::Array(element) => {
            let converted = generic_retarget_value_expr(
                "__java_element",
                element,
                type_param,
                interface_name,
                source_param,
                target_param,
                supports_erased_bound,
            )?;
            Some(format!(
                "{value}.into_iter().map(|__java_element| __java_element.map(|__java_element| {converted})).collect()"
            ))
        }
        JavaType::Named { name, args }
            if args.len() == 1 && generic_retarget_collection_name(name) =>
        {
            let converted = generic_retarget_value_expr(
                "__java_element",
                &args[0],
                type_param,
                interface_name,
                source_param,
                target_param,
                supports_erased_bound,
            )?;
            Some(format!(
                "{value}.into_iter().map(|__java_element| {converted}).collect()"
            ))
        }
        JavaType::Named { name, args }
            if args.len() == 1
                && crate::facts::external_type_name_matches(name, interface_name) =>
        {
            let adapter = generic_interface_retarget_adapter_name(interface_name);
            let trait_name = rust_name_for_java_named_type(interface_name);
            Some(format!(
                "std::boxed::Box::new({adapter}::<{source_param}, {target_param}>::new({value})) as std::boxed::Box<dyn {trait_name}<{target_param}>>"
            ))
        }
        _ => None,
    }
}

fn generic_retarget_collection_name(name: &str) -> bool {
    matches!(
        crate::stdlib::canonical_external_receiver_type_key(name).as_str(),
        "Collection" | "List" | "ArrayList" | "LinkedList" | "Set" | "HashSet" | "LinkedHashSet"
    )
}

fn interface_has_interior_mutable_implementor(
    program: &Program,
    interface: &TypeDecl,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> bool {
    fn visit(
        program: &Program,
        ty: &TypeDecl,
        interface: &TypeDecl,
        facts: &FactSet,
        representations: &RepresentationPlan,
    ) -> bool {
        let placement = crate::storage_strategy::effective_storage_placement(
            facts.storage_placement_for(&ty.name),
            representations.storage_placement_for(&ty.name),
        );
        (matches!(ty.kind, TypeKind::Class | TypeKind::Enum)
            && placement.shared()
            && placement.interior_mutable()
            && placement.is_implemented()
            && implemented_interfaces_for_type(program, ty).iter().any(|name| {
                crate::facts::external_type_name_matches(name, &interface.name)
            })) || ty
            .members
            .iter()
            .any(|member| matches!(member, Member::Type(nested) if visit(program, nested, interface, facts, representations)))
    }

    program
        .types
        .iter()
        .any(|ty| visit(program, ty, interface, facts, representations))
}

pub(crate) fn parameterized_interface_trait_path(
    trait_name: &str,
    type_params: &[String],
) -> String {
    if type_params.is_empty() {
        trait_name.to_string()
    } else {
        format!("{trait_name}<{}>", type_params.join(", "))
    }
}

/// An inherited Java method is viewed through the type arguments on each
/// `extends` edge.  Keep its declaration for signature/exception lookup, but
/// record the effective types separately; replacing only the owner name loses
/// `Source<String>.value(): String` when the declaration returns `T`.
pub(crate) struct SpecializedInterfaceContract<'a> {
    pub(crate) owner: &'a TypeDecl,
    pub(crate) method: &'a MethodDecl,
    pub(crate) return_type: JavaType,
    pub(crate) param_types: Vec<JavaType>,
    pub(crate) owner_substitutions: HashMap<String, JavaType>,
    depth: usize,
}

pub(crate) fn interface_contract_return_refines(
    program: &Program,
    candidate: &JavaType,
    inherited: &JavaType,
) -> bool {
    if candidate == inherited {
        return false;
    }
    let is_object = |ty: &JavaType| {
        matches!(ty, JavaType::Named { name, .. } | JavaType::Unknown(name)
            if matches!(name.as_str(), "Object" | "java.lang.Object"))
    };
    if is_object(inherited) {
        return matches!(
            candidate,
            JavaType::String | JavaType::Named { .. } | JavaType::Array(_)
        );
    }
    let (
        JavaType::Named {
            name: candidate, ..
        },
        JavaType::Named { name: target, .. },
    ) = (candidate, inherited)
    else {
        return false;
    };
    let mut pending = vec![candidate.clone()];
    let mut seen = HashSet::new();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(ty) = find_type_decl_for_owner_context(program, &name, &name) else {
            continue;
        };
        for parent in ty.extends.iter().chain(ty.implements.iter()) {
            let JavaType::Named { name: parent, .. } = crate::parser::parse_hierarchy_type(parent)
            else {
                continue;
            };
            if parent == *target {
                return true;
            }
            pending.push(parent);
        }
    }
    false
}

pub(crate) fn specialized_interface_abstract_contracts<'a>(
    program: &'a Program,
    interface: &'a TypeDecl,
) -> Vec<SpecializedInterfaceContract<'a>> {
    specialized_interface_contracts(program, interface, false, &HashMap::new())
}

pub(crate) fn specialized_interface_instance_contracts<'a>(
    program: &'a Program,
    interface: &'a TypeDecl,
    substitutions: &HashMap<String, JavaType>,
) -> Vec<SpecializedInterfaceContract<'a>> {
    specialized_interface_contracts(program, interface, true, substitutions)
}

/// Named parent-default calls retain a body even after a child overrides the
/// virtual slot. Instantiations come from the same ancestry walk as upcasts.
pub(crate) fn declared_interface_default_contracts<'a>(
    program: &'a Program,
    interface: &'a TypeDecl,
) -> Vec<SpecializedInterfaceContract<'a>> {
    let mut out = Vec::new();
    for ancestor in interface_ancestor_instantiations(program, interface) {
        let owner = ancestor.interface;
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            if method.body.is_none() || method.modifiers.contains(&Modifier::Static) {
                continue;
            }
            let substitutions = owner
                .type_params
                .iter()
                .cloned()
                .zip(ancestor.args.iter().cloned())
                .filter(|(name, _)| !method.type_params.contains(name))
                .collect();
            out.push(SpecializedInterfaceContract {
                owner,
                method,
                return_type: crate::resolve::substitute_method_type_variables(
                    &method.return_type,
                    &substitutions,
                ),
                param_types: method
                    .params
                    .iter()
                    .map(|param| {
                        crate::resolve::substitute_method_type_variables(&param.ty, &substitutions)
                    })
                    .collect(),
                owner_substitutions: substitutions,
                depth: 0,
            });
        }
    }
    out
}

fn specialized_interface_contracts<'a>(
    program: &'a Program,
    interface: &'a TypeDecl,
    include_defaults: bool,
    initial_substitutions: &HashMap<String, JavaType>,
) -> Vec<SpecializedInterfaceContract<'a>> {
    fn visit<'a>(
        program: &'a Program,
        interface: &'a TypeDecl,
        substitutions: &HashMap<String, JavaType>,
        depth: usize,
        include_defaults: bool,
        path: &mut HashSet<String>,
        out: &mut Vec<SpecializedInterfaceContract<'a>>,
    ) {
        if !path.insert(interface.name.clone()) {
            return;
        }
        for parent_name in interface.extends.iter().chain(interface.implements.iter()) {
            let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(parent_name)
            else {
                continue;
            };
            let Some(parent) = find_type_decl_for_owner_context(program, &interface.name, &name)
            else {
                continue;
            };
            if parent.kind != TypeKind::Interface {
                continue;
            }
            let parent_substitutions = parent
                .type_params
                .iter()
                .enumerate()
                .map(|(index, type_param)| {
                    let actual = args.get(index).cloned().unwrap_or_else(|| JavaType::Named {
                        name: type_param.clone(),
                        args: Vec::new(),
                    });
                    (
                        type_param.clone(),
                        crate::resolve::substitute_method_type_variables(&actual, substitutions),
                    )
                })
                .collect::<HashMap<_, _>>();
            visit(
                program,
                parent,
                &parent_substitutions,
                depth + 1,
                include_defaults,
                path,
                out,
            );
        }
        for member in &interface.members {
            let Member::Method(method) = member else {
                continue;
            };
            if method.modifiers.contains(&Modifier::Private)
                || method.modifiers.contains(&Modifier::Static)
            {
                continue;
            }
            let visible_substitutions = substitutions
                .iter()
                .filter(|(name, _)| !method.type_params.contains(name))
                .map(|(name, ty)| (name.clone(), ty.clone()))
                .collect::<HashMap<_, _>>();
            let return_type = crate::resolve::substitute_method_type_variables(
                &method.return_type,
                &visible_substitutions,
            );
            let param_types = method
                .params
                .iter()
                .map(|param| {
                    crate::resolve::substitute_method_type_variables(
                        &param.ty,
                        &visible_substitutions,
                    )
                })
                .collect::<Vec<_>>();
            let key = (
                method.name.as_str(),
                method
                    .params
                    .iter()
                    .zip(&param_types)
                    .map(|(param, ty)| {
                        crate::java_signature::erased_type_name(ty, param.is_varargs)
                    })
                    .collect::<Vec<_>>(),
            );
            let contract = SpecializedInterfaceContract {
                owner: interface,
                method,
                return_type,
                param_types,
                owner_substitutions: visible_substitutions,
                depth,
            };
            if let Some(index) = out.iter().position(|existing| {
                existing.method.name == key.0
                    && existing
                        .method
                        .params
                        .iter()
                        .zip(&existing.param_types)
                        .map(|(param, ty)| {
                            crate::java_signature::erased_type_name(ty, param.is_varargs)
                        })
                        .collect::<Vec<_>>()
                        == key.1
            }) {
                // Synthetic inherited surfaces carry no new Java override.
                // Keep the actual ancestor's slot/name when it is available;
                // native-only contracts still enter through the empty case.
                if method.modifiers.contains(&Modifier::InheritedContract) {
                    continue;
                }
                // Java's combined contract keeps a covariant return even
                // when the more general parent appeared first. A child
                // declaration with the same return replaces inherited copies.
                if interface_contract_return_refines(
                    program,
                    &contract.return_type,
                    &out[index].return_type,
                ) || (contract.return_type == out[index].return_type && depth < out[index].depth)
                {
                    out[index] = contract;
                }
            } else {
                out.push(contract);
            }
        }
        path.remove(&interface.name);
    }

    let mut contracts = Vec::new();
    visit(
        program,
        interface,
        initial_substitutions,
        0,
        include_defaults,
        &mut HashSet::new(),
        &mut contracts,
    );
    // Select overriding defaults before asking which effective methods remain
    // abstract. Filtering bodies during the walk resurrects hidden contracts.
    if !include_defaults {
        contracts.retain(|contract| contract.method.body.is_none());
    }
    contracts
}

pub(crate) fn zero_arg_closure_trait_impl(
    ty: &TypeDecl,
    trait_name: &str,
    facts: &FactSet,
    signatures: &SignaturePlan,
    exceptions: MethodExceptionPlan,
    representations: Option<&RepresentationPlan>,
) -> Option<String> {
    // A blanket `impl<P, F: Fn() -> P> Trait<P> for F` overlaps the generic
    // `Trait<P> for Box<T>` forwarding impl whenever `Box<T>` is callable.
    // Parameterized functional interfaces therefore use the nominal adapter
    // emitted at the conversion site; keep this blanket shortcut for the
    // coherence-safe non-generic case only.
    if !ty.type_params.is_empty() {
        return None;
    }
    let method = zero_arg_functional_method(ty)?;
    let rust_name = method
        .rust_name
        .clone()
        .unwrap_or_else(|| crate::parser::to_snake_case(&method.name));
    let return_ty = if matches!(method.return_type, JavaType::Void) {
        RustType::Unit
    } else {
        let return_shape = signatures
            .required_method_signature(ty, method)
            .return_shape()
            .cloned()
            .unwrap_or_else(|| RustSlotShape::for_storage(method.return_type.clone()));
        if let Some(representations) = representations {
            crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                &return_shape,
                facts,
                representations,
            )
        } else {
            rust_type_for_slot_with_facts(&return_shape, facts)
        }
    };
    let return_ty = if exceptions.wrap_returns_in_result() {
        exception_result_type(return_ty)
    } else {
        return_ty
    };
    let return_ty = emit_type(&return_ty);
    let mutable =
        signatures.required_method_signature(ty, method).receiver() == ReceiverPlan::Mutable;
    let closure_trait = if mutable { "std::ops::FnMut" } else { "std::ops::Fn" };
    let receiver = if mutable { "&mut self" } else { "&self" };
    let fn_bound = format!("{closure_trait}() -> {return_ty}");
    let method_return = format!(" -> {return_ty}");
    let method_body = "self()".to_string();
    let impl_params = trait_impl_lifetime_params(&ty.type_params);
    let impl_params = if impl_params.is_empty() {
        "__JavaAnonymous".to_string()
    } else {
        format!("{impl_params}, __JavaAnonymous")
    };
    Some(format!(
        "impl<{impl_params}> {trait_name} for __JavaAnonymous\nwhere\n    __JavaAnonymous: {fn_bound} + Clone + 'static,\n{{\n    fn {rust_name}({receiver}){method_return} {{ {method_body} }}\n    fn as_any(&self) -> &dyn std::any::Any {{ self }}\n    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> {{ std::boxed::Box::new(std::clone::Clone::clone(self)) }}\n    fn clone_box(&self) -> std::boxed::Box<dyn {trait_name}> {{ std::boxed::Box::new(std::clone::Clone::clone(self)) }}\n}}"
    ))
}

pub(crate) fn zero_arg_functional_method(ty: &TypeDecl) -> Option<&MethodDecl> {
    if ty.kind != TypeKind::Interface {
        return None;
    }
    let mut methods = ty.members.iter().filter_map(|member| match member {
        Member::Method(method) if method.body.is_none() => Some(method),
        _ => None,
    });
    let method = methods.next()?;
    if methods.next().is_some()
        || !method.params.is_empty()
        || !method.type_params.is_empty()
        || method.modifiers.contains(&Modifier::Static)
    {
        return None;
    }
    Some(method)
}

#[derive(Clone, Copy)]
struct SharedTraitAdapter {
    sync: bool,
    interior_mutable: bool,
}

fn shared_trait_adapter_for_placement(
    placement: crate::storage_strategy::StoragePlacement, companion_only: bool,
) -> Option<SharedTraitAdapter> {
    (placement.shared() && (placement.interior_mutable() || companion_only))
        .then_some(SharedTraitAdapter { sync: placement.sync(), interior_mutable: placement.interior_mutable() })
}

pub(crate) fn specialized_interface_contract_method(
    contract: &SpecializedInterfaceContract<'_>,
) -> MethodDecl {
    let mut method = contract.method.clone();
    method.return_type = contract.return_type.clone();
    for (param, ty) in method.params.iter_mut().zip(&contract.param_types) {
        param.ty = ty.clone();
    }
    for thrown in &mut method.throws {
        *thrown =
            crate::resolve::substitute_method_type_variables(thrown, &contract.owner_substitutions);
    }
    for bound in method.type_param_bounds.iter_mut().flatten() {
        *bound =
            crate::resolve::substitute_method_type_variables(bound, &contract.owner_substitutions);
    }
    method
}

/// The concrete owning From endpoint shared by the SOURCE producer emitter
/// and value-boundary planner. This is not a permission to clone a payload.
#[derive(Clone, Debug)]
pub(crate) struct SourceProducerFromEndpoint {
    pub(crate) source_header: String,
    pub(crate) target_header: String,
    pub(crate) actual_interface: JavaType,
    pub(crate) implementation_signatures: Vec<crate::signature::MethodSignaturePlan>,
}
impl SourceProducerFromEndpoint {
    fn impl_item(&self, body: &str) -> String {
        format!("impl From<{}> for {} {{ fn from(value: {}) -> Self {{ {} }} }}",
            self.source_header, self.target_header, self.source_header, body)
    }
}
pub(crate) fn source_producer_from_endpoint(
    source: &TypeDecl, interface: &TypeDecl, program: &Program,
    facts: &FactSet, representations: &RepresentationPlan, signatures: &SignaturePlan,
) -> Option<SourceProducerFromEndpoint> {
    if !source.type_params.is_empty() || source.kind != TypeKind::Class
        || representations.current_source_owner_in_program(&source.name, facts, program)? != source.name
        || representations.current_source_owner_in_program(&interface.name, facts, program)? != interface.name
    { return None; }
    // The supplied emitter view must be this complete current declaration,
    // not a same-name clone with changed implementation/header evidence.
    let mut current = Vec::new();
    for ty in &program.types { collect_type_decls_for_trait_receiver(ty, &mut current); }
    let mut current = current.into_iter().filter(|ty| ty.name == source.name);
    if current.next()? != source || current.next().is_some() { return None; }
    let recipe = crate::source_callbacks::source_producer_header_recipe(
        interface, program, facts, representations, signatures)?;
    let header = source_interface_canonical_header_impl_policy_with_context(
        source, program, program, facts, representations)
        .or_else(|| source_canonical_header_from_published_body_receipt(
            source, program, facts, representations, signatures))?;
    let args = interface_type_arguments_in_target(program, source, interface)?;
    if args.len() != interface.type_params.len() { return None; }
    let actual_interface = JavaType::Named { name: interface.name.clone(), args: args.clone() };
    let trait_base = dyn_trait_name_for(representations, &interface.name)?;
    let trait_path = crate::slot_render::parameterized_dyn_trait_path(
        &trait_base, &actual_interface, &crate::effective_facts::EffectiveFacts::new(facts), representations);
    let target_header = format!("Box<dyn {trait_path}>");
    if target_header != recipe.header.owned_rust_type { return None; }
    let substitutions = interface.type_params.iter().cloned().zip(args).collect();
    let mut implementation_signatures = Vec::new();
    for contract in specialized_interface_instance_contracts(program, interface, &substitutions) {
        let effective = specialized_interface_contract_method(&contract);
        let candidates = implementing_method_candidates_in_hierarchy(source, &effective, program);
        // Use the SAME facts-aware override selector as trait_impl_method.
        let selected = select_compatible_interface_implementation(
            source, &effective, program, &candidates, Some(facts));
        if let Some((owner, method)) = selected {
            implementation_signatures.push(signatures.method_signature(owner, method)?.clone());
        } else if contract.method.body.is_none() { return None; }
    }
    Some(SourceProducerFromEndpoint { source_header: header.physical_header, target_header, actual_interface, implementation_signatures })
}

fn trait_impl_for_type(
    ty: &TypeDecl,
    interface: &TypeDecl,
    substitutions: &HashMap<String, JavaType>,
    program: &Program,
    trait_name: &str,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
    emitted_methods: Option<&HashSet<String>>,
    canonical_factory: Option<&SourceCanonicalFactory<'_>>,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    let trait_name = rust_name_for_java_named_type(trait_name);
    let impl_type_name = rust_name_for_java_named_type(&ty.name);
    let impl_type = crate::item_assembly::rust_use_name_for_source_type(ty);
    let placement = crate::storage_strategy::effective_storage_placement(
        facts.storage_placement_for(&ty.name),
        representations.storage_placement_for(&ty.name),
    );
    let contracts = specialized_interface_instance_contracts(program, interface, substitutions);
    let companion_only = emitted_methods.is_some_and(|emitted| {
        contracts.iter().any(|contract| {
            let method = specialized_interface_contract_method(contract);
            let candidates = implementing_method_candidates_in_hierarchy(ty, &method, program);
            let Some((owner, implementation)) =
                select_compatible_interface_implementation(ty, &method, program, &candidates, Some(facts))
            else {
                return false;
            };
            if trait_impl_forwarding_owner_for_inherited_source_method(ty, owner, implementation)
                .name
                != ty.name
            {
                return false;
            }
            let name = implementation
                .rust_name
                .clone()
                .unwrap_or_else(|| crate::parser::to_snake_case(&implementation.name));
            !emitted.contains(&name)
                && emitted.contains(&crate::java_naming::outer_handle_companion_name(&name))
        })
    });
    // A borrowed payload cannot recover the Java owning reference. Use the
    // already emitted ABI inventory, not a second analysis of method bodies.
    let cursor = signatures.source_interface_cursor(interface);
    let shared_adapter = shared_trait_adapter_for_placement(placement, companion_only || cursor.is_some());
    if cursor.is_some() && shared_adapter.is_none() {
        return Some(format!("compile_error!({:?});", format!(
            "native Iterator interface view from {} to {} requires its canonical owning source receiver",
            ty.name, interface.name,
        )));
    }
    let cursor_projection = if let Some(cursor) = cursor {
        let projection = substitutions.get(&cursor.binder).and_then(|item| {
            crate::java_iterator_plan::source_interface_view(
                ty, item.clone(), program, facts, representations, signatures,
            )
        }).filter(|(plan, _)| {
            emitted_methods.is_some_and(|emitted| {
                [&plan.has_next, &plan.next].into_iter().chain(plan.remove.as_ref()).all(|operation| {
                    if plan.placement.interior_mutable() {
                        emitted.contains(&crate::java_naming::outer_handle_companion_name(operation.rust_name()))
                    } else {
                        emitted.contains(operation.rust_name())
                    }
                })
            })
        });
        if projection.is_none() {
            return Some(format!("compile_error!({:?});", format!(
                "native Iterator interface view from {} to {} has no matching compiled cursor ABI",
                ty.name, interface.name,
            )));
        }
        projection
    } else {
        None
    };
    let cursor_capabilities = cursor_projection.as_ref().map(|(plan, _)| {
        crate::java_iterator_plan::owning_view_class_capabilities(
            ty, plan, program, facts, representations, signatures,
        )
    }).unwrap_or_default();
    let concrete_is_clone = crate::item_assembly::source_type_supports_struct_derive_clone(
        ty,
        signatures,
        facts,
        representations,
        program,
    );
    let mut impl_params =
        crate::item_assembly::rust_impl_params_for_source_type(ty, program, Some(representations));
    let mut carrier_params = impl_params.clone();
    let clone_cache = crate::item_assembly::CloneRequirementCache::with_storage_context(
        facts,
        representations,
        signatures,
        program,
    );
    for (index, (type_param, rendered)) in ty
        .type_params
        .iter()
        .zip(impl_params.iter_mut())
        .enumerate()
    {
        use crate::item_assembly::TraitImplCapability;
        for capability in [
            TraitImplCapability::Clone,
            TraitImplCapability::JavaMapKey,
            TraitImplCapability::ReferenceIdentity,
            TraitImplCapability::JavaHashCode,
            TraitImplCapability::ObjectDisplay,
            TraitImplCapability::ArrayDeepDisplay,
        ] {
            if capability == TraitImplCapability::Clone
                && !concrete_is_clone
                && shared_adapter.is_none()
            {
                continue;
            }
            let bound = capability.rust_bound();
            let declares_param = rendered == type_param
                || rendered
                    .strip_prefix(type_param)
                    .is_some_and(|suffix| suffix.starts_with(':'));
            let cursor_needs_capability = cursor_capabilities.get(type_param)
                .is_some_and(|capabilities| capabilities.contains(&bound));
            if declares_param
                && (cursor_needs_capability || crate::item_assembly::source_type_param_needs_trait_impl_capability(
                    ty,
                    interface,
                    type_param,
                    capability,
                    signatures,
                    facts,
                    representations,
                    program,
                    &clone_cache,
                ))
                && !rendered
                    .split(['+', ':'])
                    .any(|existing| existing.trim() == bound)
            {
                if rendered == type_param {
                    rendered.push_str(": ");
                } else {
                    rendered.push_str(" + ");
                }
                rendered.push_str(bound);
                if capability != TraitImplCapability::Clone {
                    // Keep existing non-Clone well-formedness obligations on
                    // the nominal carrier; only payload Clone is scoped away.
                    if carrier_params[index] == *type_param {
                        carrier_params[index].push_str(": ");
                    } else {
                        carrier_params[index].push_str(" + ");
                    }
                    carrier_params[index].push_str(bound);
                }
            }
        }
    }
    let impl_generics = (!impl_params.is_empty())
        .then(|| format!("<{}>", impl_params.join(", ")))
        .unwrap_or_default();
    let carrier_generics = (!carrier_params.is_empty())
        .then(|| format!("<{}>", carrier_params.join(", ")))
        .unwrap_or_default();
    // Carry the implementor's substitutions through the existing ancestry
    // walk. Mutating a declaration copy specializes only local methods and
    // leaves inherited edges such as Parent<T> with an unbound T; it also
    // loses the declaration identity used by the signature solver.
    let method_items = |immutable_shared_receiver| {
        contracts
            .iter()
            .filter_map(|contract| {
                let method_owner = contract.owner;
                let effective_method = specialized_interface_contract_method(contract);
                trait_impl_method(
                    ty,
                    method_owner,
                    contract.method,
                    &effective_method,
                    program,
                    // Receiver mutability belongs to the declared override slot.
                    // The specialized clone substitutes generic parameter types
                    // and is not a SignaturePlan identity; looking it up can choose
                    // a different receiver than the emitted trait declaration.
                    trait_method_receiver_plan(
                        method_owner,
                        contract.method,
                        program,
                        signatures,
                        representations,
                    ),
                    signatures,
                    facts,
                    trait_method_exception_plan(
                        method_owner,
                        &effective_method,
                        program,
                        exceptions,
                    ),
                    exceptions,
                    representations,
                    shared_adapter,
                    &contract.owner_substitutions,
                    immutable_shared_receiver,
                    canonical_factory,
                 runtime_fragments)
            })
            .collect::<Vec<_>>()
    };
    let original_reference = crate::source_callbacks::source_producer_original_reference_recipe(
        interface, program, facts, representations, signatures,
    );
    let original_method = |header_loan: &str| -> Option<String> {
        let recipe = original_reference.as_ref()?;
        let actual = crate::shape_projection::storage_shape_for_java_type(representations,
            JavaType::Named { name: ty.name.clone(), args: Vec::new() });
        let mut target = recipe.producer.header.result.clone();
        target.java_ty = crate::types::without_nullable(&target.java_ty).clone();
        target.ownership = crate::slot_shape::OwnershipShape::Owned;
        target.native_allocation = Default::default();
        target.erased_reference_storage.require_canonical_at(&[]);
        let body = canonical_factory.and_then(|factory| factory(&actual, &target, None))
            .map(|factory| format!("({factory})(std::clone::Clone::clone({header_loan}))"))
            .unwrap_or_else(|| "compile_error!(\"original SOURCE producer reference requires its emitted complete owner factory\")".into());
        Some(format!("    fn {}(&self) -> JavaErasedValue {{ {body} }}", recipe.method_name))
    };
    let mut methods = method_items(false);
    if let Some(adapter) = shared_adapter {
        methods.extend(shared_trait_object_support_impl_methods(&trait_name));
        if let Some(method) = original_method("&self.0") { methods.push(method); }
        if let Some((plan, shape)) = cursor_projection.as_ref() {
            let carrier = emit_type(&rust_type_for_slot_with_facts_and_representations(
                shape, facts, representations,
            ));
            let body = crate::java_iterator_plan::render_owning_view(
                plan, &impl_type_name, "std::clone::Clone::clone(&self.0)", None,
                |operation| exceptions.method_plan(operation.declaring_ty(), operation.method())
                    .wrap_returns_in_result(),
            );
            methods.push(format!("    fn __java_iterator_view(&self) -> {carrier} {{ {body} }}"));
        }
        let trait_base = trait_name.split('<').next().unwrap_or(&trait_name);
        let adapter_name = format!("__JavaShared{impl_type_name}As{trait_base}");
        let type_args = (!ty.type_params.is_empty())
            .then(|| format!("<{}>", ty.type_params.join(", ")))
            .unwrap_or_default();
        let adapter_type = format!("{adapter_name}{type_args}");
        let clone_impl = shared_reference_carrier_clone_impl(&carrier_generics, &adapter_type);
        let handle = if !adapter.interior_mutable {
            format!(
                "{}<{impl_type}>",
                if adapter.sync {
                    "std::sync::Arc"
                } else {
                    "std::rc::Rc"
                }
            )
        } else if adapter.sync {
            format!("std::sync::Arc<std::sync::Mutex<{impl_type}>>")
        } else {
            format!("std::rc::Rc<std::cell::RefCell<{impl_type}>>")
        };
        let direct_methods = methods
            .iter()
            .map(|method| method.replace("&self.0", "self").replace("self.0", "self"))
            .collect::<Vec<_>>()
            .join("\n");
        let reference_conversion = source_interface_reference_from_impl(
            &interface.name,
            &trait_name,
            &impl_generics,
            &handle,
            &impl_type,
            placement,
            representations,
         runtime_fragments);
        let producer_from = source_producer_from_endpoint(ty, interface, program, facts, representations, signatures)
            .filter(|endpoint| impl_generics.is_empty() && endpoint.source_header == handle
                && endpoint.target_header == format!("Box<dyn {trait_name}>"))
            .map(|endpoint| endpoint.impl_item(&format!("std::boxed::Box::new({adapter_name}(value))")));
        let from_item = producer_from.unwrap_or_else(|| format!(
            "impl{impl_generics} From<{handle}> for std::boxed::Box<dyn {trait_name}> {{ fn from(value: {handle}) -> Self {{ std::boxed::Box::new({adapter_name}(value)) }} }}"));
        return Some(format!(
            "pub struct {adapter_name}{carrier_generics}(pub {handle});\n\n{clone_impl}\n\nimpl{impl_generics} {trait_name} for {adapter_type} {{\n{}\n}}\n\nimpl{impl_generics} {trait_name} for {handle} {{\n{direct_methods}\n}}\n\n{from_item}{reference_conversion}",
            methods.join("\n")
        ));
    }
    methods.extend(trait_object_support_impl_methods(
        &trait_name,
        concrete_is_clone,
    ));
    let concrete_impl = format!(
        "impl{impl_generics} {trait_name} for {impl_type} {{\n{}\n}}",
        methods.join("\n")
    );
    if placement.shared() && !placement.interior_mutable() && placement.is_implemented() {
        let handle = if placement.sync() {
            "std::sync::Arc"
        } else {
            "std::rc::Rc"
        };
        let mut forwarded = if original_reference.is_some() {
            let mut owning = method_items(true);
            owning.extend(trait_object_support_impl_methods(&trait_name, true));
            if let Some(method) = original_method("self") { owning.push(method); }
            owning
        } else { methods
            .iter()
            .filter_map(|method| concrete_trait_impl_method_signature(method))
            .map(|signature| {
                forwarded_trait_method(&signature, SharedTraitHandle::Direct, Some(&trait_name))
            })
            .collect::<Option<Vec<_>>>()
            .unwrap_or_else(|| {
                // A virtual slot can require &mut self because a different
                // implementation mutates. This immutable payload's selected
                // source methods still need only shared access. Forward to
                // those inherent methods, not through an impossible &mut T
                // projection out of Rc<T>/Arc<T>.
                let mut forwarded = method_items(true);
                // Rc/Arc itself is always cloneable; its payload need not be.
                forwarded.extend(trait_object_support_impl_methods(&trait_name, true));
                forwarded
            }) };
        if ty.compiler_anonymous_origin.as_ref().is_some_and(|origin|origin.current_type_matches(ty)) {
            for method in &mut forwarded {
                if method.trim_start().starts_with("fn clone_any(") {
                    *method="    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { std::boxed::Box::new(JavaAnonymousOriginalReference::java_anonymous_original_reference(self)) }".into();
                }
            }
        }
        let reference_conversion = source_interface_reference_from_impl(
            &interface.name,
            &trait_name,
            &impl_generics,
            &format!("{handle}<{impl_type}>"),
            &impl_type,
            placement,
            representations,
         runtime_fragments);
        let producer_from = source_producer_from_endpoint(ty, interface, program, facts, representations, signatures)
            .filter(|endpoint| impl_generics.is_empty() && endpoint.source_header == format!("{handle}<{impl_type}>")
                && endpoint.target_header == format!("Box<dyn {trait_name}>"))
            .map(|endpoint| endpoint.impl_item("std::boxed::Box::new(value)"));
        let from_item = producer_from.unwrap_or_else(|| format!(
            "impl{impl_generics} From<{handle}<{impl_type}>> for std::boxed::Box<dyn {trait_name}> {{ fn from(value: {handle}<{impl_type}>) -> Self {{ std::boxed::Box::new(value) }} }}"));
        let concrete_impl = if original_reference.is_some() { String::new() } else { concrete_impl };
        return Some(format!(
            "{concrete_impl}\n\nimpl{impl_generics} {trait_name} for {handle}<{impl_type}> {{\n{}\n}}\n\n{from_item}{reference_conversion}",
            forwarded.join("\n")
        ));
    }
    Some(concrete_impl)

    })
}

fn source_interface_reference_from_impl(
    interface: &str,
    trait_path: &str,
    generics: &str,
    source: &str,
    bare: &str,
    placement: crate::storage_strategy::StoragePlacement,
    representations: &RepresentationPlan,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> String {
    runtime_fragments.transaction_value(|runtime_fragments| {

    representations.source_interface_reference_sync(interface).map(|_| {
        let target = crate::slot_render::reference_trait_type_name(trait_path);
        let wrapped = runtime_fragments.render_expr(&crate::slot_render::storage_placement_construction_expr(placement, RustExpr::Var("value".into())));
        format!("\n\nimpl{generics} From<{source}> for {target} {{ fn from(value: {source}) -> Self {{ Self::new(value) }} }}\n\nimpl{generics} From<{bare}> for {target} {{ fn from(value: {bare}) -> Self {{ Self::new({wrapped}) }} }}")
    }).unwrap_or_default()

    })
}

fn shared_reference_carrier_clone_impl(generics: &str, carrier: &str) -> String {
    format!(
        "impl{generics} Clone for {carrier} {{\n    fn clone(&self) -> Self {{ Self(std::clone::Clone::clone(&self.0)) }}\n}}"
    )
}

fn concrete_trait_impl_method_signature(method: &str) -> Option<String> {
    let (signature, _) = method.split_once(" {")?;
    Some(format!("{};", signature.trim_end()))
}

/// Trait declarations supply a fallback for ordinary registered source
/// carriers; forwarding surfaces keep a body-free signature and preserve the
/// concrete object's identity operation across representation changes.
pub(crate) fn materialize_trait_object_support_defaults(methods: &mut [String], trait_name: &str) {
    for method in methods {
        if method.trim() == "fn __java_reference_identity(&self) -> *const ();" {
            *method = format!(
                "    fn __java_reference_identity(&self) -> *const () {{ JavaReferenceIdentity::java_reference_identity(<Self as {trait_name}>::as_any(self)) }}"
            );
        }
    }
}

pub(crate) fn trait_object_support_method_signatures(trait_name: &str) -> Vec<String> {
    vec![
        "    fn as_any(&self) -> &dyn std::any::Any;".to_string(),
        "    fn __java_reference_identity(&self) -> *const ();".to_string(),
        "    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any>;".to_string(),
        format!("    fn clone_box(&self) -> std::boxed::Box<dyn {trait_name}>;"),
    ]
}

/// Java Object methods remain callable through an interface reference even
/// though they are not declared by the interface itself.  Source interfaces
/// lower to Rust traits, so these methods belong on the trait surface; emitting
/// an inherent `impl TraitName` is invalid Rust.  Keep this policy beside the
/// other trait-object support methods so every representation path shares it.
pub(crate) fn external_object_interface_trait_default_methods(
    ty: &TypeDecl,
    trait_name: &str,
    facts: Option<&FactSet>,
    program: Option<&Program>,
) -> Vec<String> {
    let declares_to_string = ty.members.iter().any(|member| {
        matches!(member, Member::Method(method)
            if method.params.is_empty()
                && matches!(method.name.as_str(), "toString" | "to_string"))
    });
    let has_source_interface_parent = program.is_some_and(|program| {
        ty.extends.iter().chain(&ty.implements).any(|parent| {
            let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(parent) else {
                return false;
            };
            find_type_decl_for_owner_context(program, &ty.name, &name)
                .is_some_and(|parent| parent.kind == TypeKind::Interface)
        })
    });
    let context_free_inherits_to_string = program.is_none()
        && facts.is_some_and(|facts| {
            crate::inherited_members::external_inherited_instance_methods_for_type(ty, facts)
                .into_iter()
                .any(|method| {
                    method.arg_count() == 0
                        && (matches!(method.method_name(), "toString" | "to_string")
                            || matches!(method.rust_name(), "toString" | "to_string"))
                })
        });
    if declares_to_string
        || has_source_interface_parent
        || (program.is_none() && !context_free_inherits_to_string)
    {
        return Vec::new();
    }
    vec![format!(
        "    fn to_string(&self) -> JavaLogicalString {{ match java_source_object_string_result(<Self as {trait_name}>::as_any(self)) {{ Some(result) => result.map(java_erased_object_string_display).unwrap_or_else(|error| panic!(\"uncaught Java exception in toString: {{:?}}\", error)), None => format!(\"{{}}@0\", {trait_name:?}).into() }} }}"
    )]
}

pub(crate) fn trait_object_support_impl_methods(
    trait_name: &str,
    concrete_is_clone: bool,
) -> Vec<String> {
    let clone_box = if concrete_is_clone {
        format!(
            "    fn clone_box(&self) -> std::boxed::Box<dyn {trait_name}> {{ std::boxed::Box::new(std::clone::Clone::clone(self)) }}"
        )
    } else {
        format!(
            "    fn clone_box(&self) -> std::boxed::Box<dyn {trait_name}> {{ panic!(\"java2rust: clone_box for {trait_name} requires a cloneable Java object carrier\") }}"
        )
    };
    vec![
        "    fn as_any(&self) -> &dyn std::any::Any { self }".to_string(),
        if concrete_is_clone {
            "    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { std::boxed::Box::new(std::clone::Clone::clone(self)) }".to_string()
        } else {
            format!(
                "    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> {{ panic!(\"java2rust: clone_any for {trait_name} requires a cloneable Java object carrier\") }}"
            )
        },
        clone_box,
    ]
}

fn shared_trait_object_support_impl_methods(trait_name: &str) -> Vec<String> {
    vec![
        // A Java interface value carries the runtime identity of the concrete
        // object, not the implementation detail used to adapt that object to
        // a Rust trait object.  Expose the shared handle stored in the adapter
        // so an explicit Java interface-to-class cast can recover it.  The
        // direct shared-handle impl below rewrites `&self.0` to `self`.
        "    fn as_any(&self) -> &dyn std::any::Any { &self.0 }".to_string(),
        "    fn __java_reference_identity(&self) -> *const () { JavaReferenceIdentity::java_reference_identity(&self.0) }".to_string(),
        "    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { std::boxed::Box::new(std::clone::Clone::clone(&self.0)) }".to_string(),
        format!(
            "    fn clone_box(&self) -> std::boxed::Box<dyn {trait_name}> {{ std::boxed::Box::new(std::clone::Clone::clone(self)) }}"
        ),
    ]
}

pub(crate) fn boxed_dyn_trait_clone_impl(trait_name: &str) -> String {
    // Qualified rather than `self.clone_box()`. A Java interface that extends
    // another lowers to a subtrait, and both declare `clone_box`, so an
    // unqualified call is ambiguous (`E0034`). Naming the trait picks the one
    // whose return type matches this `Box`.
    format!(
        "impl Clone for std::boxed::Box<dyn {trait_name}> {{\n    fn clone(&self) -> Self {{ {trait_name}::clone_box(&**self) }}\n}}\n\nimpl JavaReferenceIdentity for dyn {trait_name} + '_ {{\n    fn java_reference_identity(&self) -> *const () {{ {trait_name}::__java_reference_identity(self) }}\n}}"
    )
}

pub(crate) fn boxed_dyn_trait_clone_impl_with_generics(
    trait_path: &str,
    type_params: &[String],
) -> String {
    if type_params.is_empty() {
        return boxed_dyn_trait_clone_impl(trait_path);
    }
    // Cloning a trait object only delegates to its object-safe `clone_box`
    // method. It does not downcast through `Any` or construct a new concrete
    // implementor, so the trait's generic arguments need no `'static` bound.
    // Reusing the anonymous-object lifetime parameters here unnecessarily
    // made every struct containing `Box<dyn Trait<T>>` require `T: 'static`.
    let impl_params = type_params.join(", ");
    let value_path = trait_value_path(trait_path);
    format!(
        "impl<{impl_params}> Clone for std::boxed::Box<dyn {trait_path}> {{\n    fn clone(&self) -> Self {{ {value_path}::clone_box(&**self) }}\n}}\n\nimpl<{impl_params}> JavaReferenceIdentity for dyn {trait_path} + '_ {{\n    fn java_reference_identity(&self) -> *const () {{ {value_path}::__java_reference_identity(self) }}\n}}"
    )
}

fn trait_value_path(trait_path: &str) -> String {
    trait_path.replacen('<', "::<", 1)
}

fn trait_impl_lifetime_params(type_params: &[String]) -> String {
    type_params
        .iter()
        .map(|name| format!("{name}: 'static"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Forwards a trait through a shared handle: `impl<T: Trait> Trait for Rc<T>`.
///
/// `Rc<T>` does not implement what `T` implements, so without this a wrapped
/// value cannot satisfy a Java bound like `Standards<T extends Named>` --
/// which is how the shared representation reaches user generics at all
/// ([0002b](../claude_audits/0002b-shared-representation-design.md)).
///
/// A direct `Rc<T>`/`Arc<T>` implementation is valid only for an `&self`-only
/// surface. Mutable shared storage instead gets implementations for
/// `Rc<RefCell<T>>` and `Arc<Mutex<T>>`, which acquire the handle's interior
/// mutability per call. A borrowed return can be forwarded through a direct
/// `Rc<T>`/`Arc<T>` because it is tied to the handle's own `&self` lifetime;
/// it is deliberately not forwarded through either cell handle, whose guard
/// would be dropped at the method boundary.
#[cfg(test)]
pub(crate) fn shared_handle_forwarding_impl(
    trait_name: &str,
    signatures: &[String],
) -> Option<String> {
    shared_handle_forwarding_impl_with_policy(trait_name, signatures, false)
}

/// A `Send`-bound interface cannot be implemented by an `Rc` wrapper or an
/// unconstrained `Arc<T>`. Its shared forwarding uses only `Arc<Mutex<T>>`;
/// the trait bound itself ensures `T: Send` for that implementation.
pub(crate) fn shared_handle_forwarding_impl_with_policy(
    trait_name: &str,
    signatures: &[String],
    sync_trait: bool,
) -> Option<String> {
    shared_handle_forwarding_impl_with_policy_and_generics(trait_name, &[], signatures, sync_trait)
}

pub(crate) fn shared_handle_forwarding_impl_with_policy_and_generics(
    trait_name: &str,
    type_params: &[String],
    signatures: &[String],
    sync_trait: bool,
) -> Option<String> {
    shared_handle_forwarding_impl_with_policy_and_generics_and_cell_policy(
        trait_name,
        type_params,
        signatures,
        sync_trait,
        true,
    )
}

fn shared_handle_forwarding_impl_with_policy_and_generics_and_cell_policy(
    trait_name: &str,
    type_params: &[String],
    signatures: &[String],
    sync_trait: bool,
    emit_cell_handle_blankets: bool,
) -> Option<String> {
    let direct_methods = signatures
        .iter()
        .map(|signature| {
            forwarded_trait_method(signature, SharedTraitHandle::Direct, Some(trait_name))
        })
        .collect::<Option<Vec<_>>>();
    let local_methods = signatures
        .iter()
        .map(|signature| {
            forwarded_trait_method(signature, SharedTraitHandle::Local, Some(trait_name))
        })
        .collect::<Option<Vec<_>>>();
    let sync_methods = signatures
        .iter()
        .map(|signature| {
            forwarded_trait_method(signature, SharedTraitHandle::Sync, Some(trait_name))
        })
        .collect::<Option<Vec<_>>>();
    // An empty trait is *trivially* forwardable, and the impl is still required:
    // a Java class used as a bare type-parameter bound (`<T extends HeaderLine>`)
    // may declare no methods at all, and without `impl .. for Rc<..>` the bound
    // `Rc<FormatLine>: HeaderLineBound` still fails. Returning `None` here was a
    // bug that made exactly that case unfixable.
    // `__JavaShared`, not `T`: a Java interface method may declare its own type
    // parameter (`<T> T id(T value)`), and an inner generic that shadows the
    // impl's is E0403. Pinned by `does_not_shadow_a_method_type_parameter`.
    //
    // Both handles: the tier picks `Arc` for anything reachable from a Java
    // `static` (which must be `Sync`) and `Rc` otherwise, so a bound like
    // `Standards<T extends Named>` can be met by either.
    //
    // No `?Sized`: a forwarded method may need `Self: Sized`, and the wrap only
    // ever targets concrete source types, never `Rc<dyn Trait>`. The `'static`
    // bound is required by the trait-object support methods (`as_any` and
    // `clone_box`) once the handle itself can be boxed as `dyn Trait`.
    let mut implementations = Vec::new();
    // A parameterized trait admits downstream implementations such as
    // `Source<Local> for RefCell<T>` under Rust's orphan rules. Blanket impls
    // for both `Rc<T>` and `Rc<RefCell<T>>` therefore overlap. Keep mutable
    // cell handles on their authoritative representation and put direct
    // immutable handles behind a generated nominal carrier.
    let impl_prefix = if type_params.is_empty() {
        String::new()
    } else {
        format!("{}, ", trait_impl_lifetime_params(type_params))
    };
    let generic_direct_carriers = (!type_params.is_empty() && !sync_trait).then(|| {
        let trait_base = trait_name.split('<').next().unwrap_or(trait_name);
        [("Local", "std::rc::Rc"), ("Sync", "std::sync::Arc")]
            .into_iter()
            .map(|(suffix, handle)| {
                let carrier = format!("__JavaDirect{trait_base}{suffix}Carrier");
                let clone_impl = shared_reference_carrier_clone_impl("<__JavaShared>", &format!("{carrier}<__JavaShared>"));
                format!(
                    "pub struct {carrier}<__JavaShared>({handle}<__JavaShared>);\n\n{clone_impl}\n\nimpl<__JavaShared> From<{handle}<__JavaShared>> for {carrier}<__JavaShared> {{\n    fn from(value: {handle}<__JavaShared>) -> Self {{ Self(value) }}\n}}"
                )
            })
            .collect::<Vec<_>>()
    });
    if let Some(carriers) = &generic_direct_carriers {
        implementations.extend(carriers.iter().cloned());
    }
    if let Some(methods) = direct_methods
        && !sync_trait
    {
        if !type_params.is_empty() {
            let trait_base = trait_name.split('<').next().unwrap_or(trait_name);
            for suffix in ["Local", "Sync"] {
                let carrier = format!("__JavaDirect{trait_base}{suffix}Carrier");
                let body = methods
                    .iter()
                    .map(|method| {
                        if method.trim_start().starts_with("fn as_any(") {
                            method.replace("{ self }", "{ &self.0 }")
                        } else if method.trim_start().starts_with("fn clone_any(") {
                            method.replace("clone(self)", "clone(&self.0)")
                        } else {
                            method.replace("&**self", "&*self.0").replace(
                                "java_reference_identity(self)",
                                "java_reference_identity(&self.0)",
                            )
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                implementations.push(format!(
                    "impl<{impl_prefix}__JavaShared: {trait_name} + 'static> {trait_name} for {carrier}<__JavaShared> {{\n{body}\n}}"
                ));
            }
        }
    }
    let cell_handles = [
        (
            "std::rc::Rc<std::cell::RefCell<__JavaShared>>",
            if sync_trait { None } else { local_methods },
        ),
        (
            "std::sync::Arc<std::sync::Mutex<__JavaShared>>",
            sync_methods,
        ),
    ];
    for (handle, methods) in cell_handles {
        if !emit_cell_handle_blankets {
            continue;
        }
        if let Some(methods) = methods {
            implementations.push(format!(
                "impl<{impl_prefix}__JavaShared: {trait_name} + 'static> {trait_name} for {handle} {{\n{}\n}}",
                methods.join("\n")
            ));
        }
    }
    (!implementations.is_empty()).then(|| implementations.join("\n\n"))
}

/// Forwards a source interface through its canonical owned trait-object
/// carrier. This is intentionally generic over the boxed implementor so a
/// boxed subinterface also satisfies its source superinterface bounds.
pub(crate) fn boxed_trait_forwarding_impl_with_generics(
    trait_name: &str,
    type_params: &[String],
    signatures: &[String],
) -> Option<String> {
    let methods = signatures
        .iter()
        .map(|signature| {
            forwarded_trait_method(signature, SharedTraitHandle::Boxed, Some(trait_name))
        })
        .collect::<Option<Vec<_>>>()?;
    let impl_prefix = if type_params.is_empty() {
        String::new()
    } else {
        // Like boxed_dyn_trait_clone_impl_with_generics, this only delegates
        // through an existing trait object. It neither downcasts a generic
        // argument nor exposes the Box itself as Any. Do not impose the
        // anonymous/retarget adapters' unrelated 'static requirement here.
        format!("{}, ", type_params.join(", "))
    };
    // A Sized-only method cannot be forwarded through an unsized payload.
    // This is the same constraint imposed on the shared-handle forwarders.
    let unsized_bound = if signatures
        .iter()
        .any(|signature| signature.contains("Self: Sized"))
    {
        ""
    } else {
        " + ?Sized"
    };
    Some(format!(
        "impl<{impl_prefix}__JavaBoxed: {trait_name}{unsized_bound}> {trait_name} for std::boxed::Box<__JavaBoxed> {{\n{}\n}}",
        methods.join("\n")
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SharedTraitHandle {
    Direct,
    /// An owned `Box<dyn Trait>` stored in a wrapper's first field. Unlike a
    /// shared Java-reference handle, this can forward both `&self` and
    /// `&mut self` parent-interface methods.
    OwnedField,
    Local,
    Sync,
    Boxed,
}

/// Turns one rendered trait-method signature into a forwarding implementation.
///
/// The signature is text this module just produced, so the parse is closed over
/// our own output rather than arbitrary Rust: `    fn name<generics>(&self, a: A) -> R;`
fn forwarded_trait_method(
    signature: &str,
    handle: SharedTraitHandle,
    trait_name: Option<&str>,
) -> Option<String> {
    forwarded_trait_method_with_callee(signature, handle, trait_name, None)
}

fn forwarded_trait_method_with_callee(
    signature: &str,
    handle: SharedTraitHandle,
    trait_name: Option<&str>,
    callee_name: Option<&str>,
) -> Option<String> {
    let trimmed = signature.trim();
    let body = trimmed.strip_prefix("fn ")?.strip_suffix(';')?;
    let mutable_receiver = trimmed.contains("&mut self");
    if !mutable_receiver && !trimmed.contains("&self") {
        return None;
    }
    let open = body.find('(')?;
    let name = body[..open].split('<').next()?.trim();
    let close = matching_paren(body, open)?;
    let args = forwarded_argument_names(&body[open + 1..close])?;
    let signature_without_semicolon = trimmed.strip_suffix(';')?;
    if name == "__java_reference_identity" && args.is_empty() {
        let body = match handle {
            SharedTraitHandle::Boxed => format!(
                "{}::__java_reference_identity(&**self)",
                trait_value_path(trait_name?)
            ),
            SharedTraitHandle::OwnedField => "(*self.0).__java_reference_identity()".into(),
            _ => "JavaReferenceIdentity::java_reference_identity(self)".into(),
        };
        return Some(format!("    {signature_without_semicolon} {{ {body} }}"));
    }
    if name == "clone_box" && args.is_empty() {
        if handle == SharedTraitHandle::Boxed {
            let trait_name = trait_value_path(trait_name?);
            return Some(format!(
                "    {signature_without_semicolon} {{ {trait_name}::clone_box(&**self) }}"
            ));
        }
        return Some(format!(
            "    {signature_without_semicolon} {{ std::boxed::Box::new(std::clone::Clone::clone(self)) }}"
        ));
    }
    if matches!(name, "as_any" | "clone_any") && args.is_empty() {
        if handle == SharedTraitHandle::Boxed {
            let trait_name = trait_value_path(trait_name?);
            return Some(format!(
                "    {signature_without_semicolon} {{ {trait_name}::{name}(&**self) }}"
            ));
        }
        if handle == SharedTraitHandle::OwnedField {
            return Some(format!(
                "    {signature_without_semicolon} {{ (*self.0).{name}() }}"
            ));
        }
        // The handle, not its payload, is the Java reference value. Returning
        // the payload here makes an interface downcast recover and clone `T`,
        // silently severing Java alias identity (and mismatching an `Rc<T>` /
        // `Arc<T>` destination). Cell handles already expose themselves for
        // the same reason; direct handles must do so as well.
        let body = if name == "as_any" {
            "self"
        } else {
            "std::boxed::Box::new(std::clone::Clone::clone(self))"
        };
        return Some(format!("    {signature_without_semicolon} {{ {body} }}"));
    }
    if (signature_return_is_borrowed(signature)
        && !matches!(
            handle,
            SharedTraitHandle::Direct | SharedTraitHandle::OwnedField | SharedTraitHandle::Boxed
        ))
        || (mutable_receiver && handle == SharedTraitHandle::Direct)
    {
        return None;
    }
    let name = callee_name.unwrap_or(name);
    let receiver = match handle {
        SharedTraitHandle::Direct => "(**self)".to_string(),
        SharedTraitHandle::OwnedField => "(*self.0)".to_string(),
        SharedTraitHandle::Local if mutable_receiver => "self.borrow_mut()".to_string(),
        SharedTraitHandle::Local => "self.borrow()".to_string(),
        SharedTraitHandle::Sync if mutable_receiver => "self.lock().unwrap()".to_string(),
        SharedTraitHandle::Sync => "self.lock().unwrap()".to_string(),
        SharedTraitHandle::Boxed => "(**self)".to_string(),
    };
    if let Some(trait_name) = trait_name {
        let trait_name = trait_value_path(trait_name);
        let borrow = if mutable_receiver { "&mut *" } else { "&*" };
        let receiver = match handle {
            SharedTraitHandle::Direct
            | SharedTraitHandle::OwnedField
            | SharedTraitHandle::Boxed => {
                if mutable_receiver {
                    if handle == SharedTraitHandle::OwnedField {
                        "&mut *self.0".to_string()
                    } else {
                        "&mut **self".to_string()
                    }
                } else {
                    if handle == SharedTraitHandle::OwnedField {
                        "&*self.0".to_string()
                    } else {
                        "&**self".to_string()
                    }
                }
            }
            SharedTraitHandle::Local | SharedTraitHandle::Sync => {
                format!("{borrow}{receiver}")
            }
        };
        let arguments = std::iter::once(receiver)
            .chain(args)
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!(
            "    {signature_without_semicolon} {{ {trait_name}::{name}({arguments}) }}"
        ))
    } else {
        Some(format!(
            "    {signature_without_semicolon} {{ {receiver}.{name}({}) }}",
            args.join(", ")
        ))
    }
}

fn signature_return_is_borrowed(signature: &str) -> bool {
    signature
        .split_once(" -> ")
        .is_some_and(|(_, return_and_bounds)| return_and_bounds.trim_start().starts_with('&'))
}

fn matching_paren(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, ch) in text.char_indices().skip(open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// Parameter names after the receiver, splitting on commas that are not inside
/// a generic argument list or a nested parameter list.
fn forwarded_argument_names(params: &str) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for ch in params.chars() {
        match ch {
            '<' | '(' | '[' => {
                depth += 1;
                current.push(ch);
            }
            '>' | ')' | ']' => {
                depth = depth.checked_sub(1)?;
                current.push(ch);
            }
            ',' if depth == 0 => {
                names.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    names.push(current);
    Some(
        names
            .into_iter()
            .filter_map(|param| {
                let param = param.trim();
                if param.is_empty() || param.ends_with("self") {
                    return None;
                }
                Some(param.split(':').next()?.trim().to_string())
            })
            .collect(),
    )
}

pub(crate) fn dyn_trait_anonymous_impl(trait_name: &str) -> String {
    format!(
        "impl dyn {trait_name} {{\n    pub fn anonymous() -> std::boxed::Box<dyn {trait_name}> {{ panic!(\"java2rust: anonymous class body for {trait_name} requires object lowering\") }}\n}}"
    )
}

pub(crate) fn dyn_trait_anonymous_impl_with_generics(
    trait_path: &str,
    type_params: &[String],
) -> String {
    if type_params.is_empty() {
        return dyn_trait_anonymous_impl(trait_path);
    }
    let impl_params = trait_impl_lifetime_params(type_params);
    format!(
        "impl<{impl_params}> dyn {trait_path} {{\n    pub fn anonymous() -> std::boxed::Box<dyn {trait_path}> {{ panic!(\"java2rust: anonymous class body for {trait_path} requires object lowering\") }}\n}}"
    )
}

fn trait_impl_method(
    ty: &TypeDecl,
    interface: &TypeDecl,
    declared_interface_method: &MethodDecl,
    interface_method: &MethodDecl,
    program: &Program,
    trait_receiver: Option<ReceiverPlan>,
    signatures: &SignaturePlan,
    facts: &FactSet,
    interface_exceptions: MethodExceptionPlan,
    exceptions: &ProgramExceptionPlan,
    representations: &RepresentationPlan,
    shared_adapter: Option<SharedTraitAdapter>,
    owner_substitutions: &HashMap<String, JavaType>,
    immutable_shared_receiver: bool,
    canonical_factory: Option<&SourceCanonicalFactory<'_>>,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {

    let authenticated_producer = crate::source_callbacks::source_producer_header_recipe(
        interface, program, facts, representations, signatures,
    ).filter(|recipe| recipe.declaration.matches_method(declared_interface_method));
    let mut trait_return_shape = specialized_interface_method_return_shape(
        interface,
        declared_interface_method,
        &declared_interface_method.return_type,
        program,
        signatures,
        representations,
    );
    if authenticated_producer.is_none() && let Some(mut specialized_shape) = specialized_interface_trait_return_shape(
        ty,
        interface,
        declared_interface_method,
        interface_method,
        program,
        signatures,
        representations,
    ) {
        if let Some(solved_trait_shape) = trait_return_shape.as_ref()
            && !matches!(solved_trait_shape.dispatch, DispatchShape::Concrete)
            && matches!(specialized_shape.dispatch, DispatchShape::Concrete)
        {
            // Specialization refines the declared Java type, but the emitted
            // trait signature remains authoritative for its Rust dispatch
            // carrier. Analysis/context copies do not necessarily carry the
            // emitted interface's boxed-trait decision.
            specialized_shape.dispatch = solved_trait_shape.dispatch.clone();
        }
        trait_return_shape = Some(specialized_shape);
    }
    if authenticated_producer.is_none() && trait_return_shape.as_ref().is_some_and(|shape| {
        shape.java_ty != interface_method.return_type
            && shape.optional_element_type().as_ref() != Some(&interface_method.return_type)
            && !java_types_differ_only_by_nested_optionality(
                &shape.java_ty,
                &interface_method.return_type,
            )
    }) {
        let shape = trait_return_shape.as_mut().expect("checked above");
        if java_types_share_named_erasure(&shape.java_ty, &interface_method.return_type) {
            // Full-package analysis can reach the emitted interface through a
            // generic declaration copy (`Product<T>`) while the effective
            // contract has already been specialized (`Product<Value>`).
            // Substitute the Java type without discarding the solved boxed-
            // trait dispatch: the latter is the trait ABI we must implement.
            shape.java_ty = interface_method.return_type.clone();
        } else {
            trait_return_shape = Some(crate::shape_projection::storage_shape_for_java_type(
                representations,
                interface_method.return_type.clone(),
            ));
        }
    }
    let trait_return_shape_for_body = trait_return_shape.clone();
    let specialized_param_types = interface_method
        .params
        .iter()
        .map(|param| param.ty.clone())
        .collect::<Vec<_>>();
    let trait_param_shapes = final_instantiated_interface_method_param_shapes(
        interface, declared_interface_method, Some(&specialized_param_types),
        program, signatures, facts, representations,
    );
    let signature = trait_method_signature_with_receiver_and_return_shape_and_param_shapes(
        interface,
        declared_interface_method,
        signatures,
        facts,
        interface_exceptions,
        trait_receiver,
        trait_return_shape,
        program,
        &trait_param_shapes,
        representations,
        Some(owner_substitutions),
    );
    let candidates = implementing_method_candidates_in_hierarchy(ty, interface_method, program);
    if candidates.is_empty() {
        if interface_method.body.is_some() {
            return None;
        }
        if let Some(body) = external_template_method_trait_impl_body(ty, interface_method) {
            return Some(format!("{} {{ {body} }}", signature.trim_end_matches(';')));
        }
        return Some(
            trait_impl_method_message_policy(
                ty,
                interface_method,
                TraitImplMethodFallbackPolicy::MissingImplementation,
            )
            .compile_error_body(&signature),
        );
    };
    let effective_candidate = |owner: &TypeDecl, candidate: &MethodDecl| {
        let substitutions =
            crate::inherited_members::source_ancestor_type_arguments(program, ty, owner)
                .unwrap_or_default();
        crate::java_type_substitution::specialized_method(candidate, &substitutions)
    };
    let covariant_return = |candidate: &MethodDecl| {
        interface_contract_return_refines(
            program,
            &candidate.return_type,
            &interface_method.return_type,
        ) && trait_impl_method_compatibility_error_with_facts(interface_method, candidate, Some(facts))
            == Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch)
    };
    let compatible =
        select_compatible_interface_implementation(ty, interface_method, program, &candidates, Some(facts));
    // A `default` method that nothing overrides keeps the interface's body --
    // that is what `default` means. Candidates are gathered by *name*, so an
    // unrelated overload (`f(String)`) is offered for `f(int)`, and taking
    // `candidates[0]` regardless then reported the two as incompatible and
    // emitted `panic!("incompatible Java interface method implementation")`
    // beside the method that does exist. That compiled with no diagnostic and
    // aborted at run time through the trait object, while a call on the concrete
    // type was fine. The no-candidates branch above already defers to the
    // default; this is the same case reached with a namesake in the way.
    // See claude_audits/0065.
    if compatible.is_none() && interface_method.body.is_some() {
        return None;
    }
    let (implementing_owner, implementing_method) = compatible.unwrap_or(candidates[0]);
    let effective_implementation = effective_candidate(implementing_owner, implementing_method);
    if let Some(message) =
        trait_impl_method_compatibility_error_with_facts(interface_method, &effective_implementation, Some(facts))
            .filter(|_| !covariant_return(&effective_implementation))
    {
        return Some(
            trait_impl_method_message_policy(
                ty,
                interface_method,
                TraitImplMethodFallbackPolicy::IncompatibleImplementation { error: message },
            )
            .compile_error_body(&signature),
        );
    }
    if let Some(body) = enum_trait_impl_method_body(ty, interface_method) {
        return Some(format!("{} {{ {body} }}", signature.trim_end_matches(';')));
    }
    let rust_name = implementing_method
        .rust_name
        .clone()
        .unwrap_or_else(|| crate::parser::to_snake_case(&implementing_method.name));
    let interface_signature =
        signatures.required_method_signature(interface, declared_interface_method);
    let forwarding_owner = trait_impl_forwarding_owner_for_inherited_source_method(
        ty,
        implementing_owner,
        implementing_method,
    );
    let implementation_signature = signatures
        .method_signature(forwarding_owner, implementing_method)
        .unwrap_or_else(|| {
            signatures.required_method_signature(implementing_owner, implementing_method)
        });
    if immutable_shared_receiver && implementation_signature.receiver() == ReceiverPlan::Mutable {
        return None;
    }
    let mut argument_prelude = Vec::new();
    let mut argument_names = interface_signature.params().iter()
        .map(|param| rust_identifier_token(param.name()))
        .chain(std::iter::once("self".to_string())).collect::<HashSet<_>>();
    let source_scope = source_parameter_type_scope(program, interface)
        .zip(source_parameter_type_scope(program, implementing_owner))
        .map(|(mut declared, implementation)| {
            declared.extend(implementation);
            declared.extend(interface_method.type_params.iter().cloned());
            declared.extend(effective_implementation.type_params.iter().cloned());
            declared
        });
    let args = interface_signature
        .params()
        .iter()
        .enumerate()
        .map(|(index, param)| {
            let implementation_shape = implementation_signature.params().get(index).map(|param| {
                crate::lower::emitted_rewritten_source_param_shape(
                    &effective_implementation,
                    &implementing_method.params[index],
                    &effective_implementation.params[index],
                    &forwarding_owner.name,
                    param.shape(),
                    representations,
                )
            });
            let trait_shape = trait_param_shapes.get(index).unwrap_or(&param.shape());
            // The two declarations deliberately have separate solved ABIs.
            // Adapt only a proven reference header; lending a copied wrapper
            // must not hold a payload guard across the Java implementation.
            if implementing_method.body.is_some()
                && source_scope.as_ref().is_some_and(|scope| {
                    [&interface_method.params[index].ty, &effective_implementation.params[index].ty]
                        .iter().all(|ty| !matches!(crate::types::without_nullable(ty),
                            JavaType::Named { name, .. } if scope.contains(name)))
                })
                && let Some(plan) = implementation_shape.as_ref().and_then(|shape|
                    source_interface_forwarded_argument_plan_with_signatures(
                        param.name(), index, trait_shape, shape,
                        facts, representations, &mut argument_names, Some((program,signatures)),
                    ))
            {
                argument_prelude.extend(plan.prelude);
                return Some(runtime_fragments.render_expr(&plan.argument));
            }
            Some(trait_impl_forwarded_arg_with_facts(
                param.name(),
                trait_shape,
                implementation_shape.as_ref(),
                facts,
             runtime_fragments))
        })
        .collect::<Option<Vec<_>>>()?
        .join(", ");
    let body_receiver = if immutable_shared_receiver {
        Some(ReceiverPlan::Shared)
    } else {
        trait_receiver
    };
    let receiver_arg = if interface_method.modifiers.contains(&Modifier::Static) {
        String::new()
    } else if args.is_empty() {
        trait_impl_forwarding_receiver_arg(ty, forwarding_owner, body_receiver)
    } else {
        format!(
            "{}, {args}",
            trait_impl_forwarding_receiver_arg(ty, forwarding_owner, body_receiver)
        )
    };
    let implementing_owner_name = rust_name_for_java_named_type(&forwarding_owner.name);
    let call = if let Some(adapter) = shared_adapter {
        if forwarding_owner.name == ty.name {
            let comma_args = (!args.is_empty())
                .then(|| format!(", {args}"))
                .unwrap_or_default();
            let companion = crate::java_naming::outer_handle_companion_name(&rust_name);
            format!(
                "{implementing_owner_name}::{companion}(std::clone::Clone::clone(&self.0){comma_args})"
            )
        } else {
            let borrowed = if !adapter.interior_mutable {
                "self.0"
            } else if adapter.sync {
                "self.0.lock().unwrap()"
            } else if matches!(trait_receiver, Some(ReceiverPlan::Mutable)) {
                "self.0.borrow_mut()"
            } else {
                "self.0.borrow()"
            };
            let borrow = if matches!(trait_receiver, Some(ReceiverPlan::Mutable)) {
                "&mut *"
            } else {
                "&*"
            };
            let receiver = format!("{borrow}{borrowed}");
            let receiver_arg = if args.is_empty() {
                receiver
            } else {
                format!("{receiver}, {args}")
            };
            format!("{implementing_owner_name}::{rust_name}({receiver_arg})")
        }
    } else {
        format!("{implementing_owner_name}::{rust_name}({receiver_arg})")
    };
    let producer_return = authenticated_producer.as_ref().map(|recipe| {
        let return_factory = |actual: &RustSlotShape, target: &RustSlotShape| {
            canonical_factory?(actual, target, Some((implementing_owner, implementing_method)))
        };
        implementation_signature.return_shape().and_then(|actual|
            adapt_source_producer_canonical_result(&call, actual, &recipe.header.result,
                exceptions.method_plan(implementing_owner, implementing_method), interface_exceptions,
                facts, Some(&return_factory)))
            .unwrap_or_else(|| "compile_error!(\"selected SOURCE producer bridge requires its original owning result header factory\")".into())
    });
    let source_parent_return = implementation_signature.return_shape().and_then(|actual|
        trait_return_shape_for_body.as_ref().or(interface_signature.return_shape()).and_then(|target|
            adapt_covariant_source_parent_result(&call, actual, target,
                exceptions.method_plan(implementing_owner, implementing_method), interface_exceptions,
                facts, representations, program)));
    let source_parent_result_adapted = producer_return.is_some() || source_parent_return.is_some();
    let call = if let Some(adapted) = producer_return { adapted
    } else if let Some(adapted) = source_parent_return {
        adapted
    } else if covariant_return(&effective_implementation) {
        adapt_covariant_trait_impl_return(
            call,
            trait_return_shape_for_body
                .as_ref()
                .or(interface_signature.return_shape()),
            &implementation_signature.return_shape_cloned(),
            interface_exceptions,
            facts,
            representations,
            program,
        )
    } else {
        call
    };
    let call = if source_parent_result_adapted || covariant_return(&effective_implementation) {
        call
    } else {
        adapt_trait_impl_forwarded_return(
            call,
            trait_return_shape_for_body
                .as_ref()
                .or(interface_signature.return_shape()),
            &implementation_signature.return_shape_cloned(),
            interface_exceptions,
            facts,
         runtime_fragments)
    };
    let body = if interface_exceptions.wrap_returns_in_result()
        || signatures
            .required_method_signature(interface, declared_interface_method)
            .return_shape()
            .is_some()
    {
        call
    } else {
        format!("{call};")
    };
    let prelude = runtime_fragments.render_statements(&argument_prelude, 0);
    Some(format!("{} {{ {prelude}{body} }}", signature.trim_end_matches(';')))

    })
}

/// A typed copy of the original source reference, followed (when necessary)
/// by a loan of that *wrapper*. Neither branch clones or lends the payload.
struct SourceInterfaceForwardedArgumentPlan {
    prelude: Vec<RustStmt>,
    argument: RustExpr,
}

fn source_parameter_type_scope(program: &Program, owner: &TypeDecl) -> Option<HashSet<String>> {
    fn visit(ty: &TypeDecl, owner: &TypeDecl, inherited: &HashSet<String>, found: &mut Vec<HashSet<String>>) {
        let mut scope = inherited.clone();
        scope.extend(ty.type_params.iter().cloned());
        if ty.name == owner.name && ty.source_names == owner.source_names { found.push(scope.clone()); }
        for member in &ty.members {
            if let Member::Type(child) = member {
                let inherited = if child.has_enclosing_instance_in(ty.kind) { &scope } else { &HashSet::new() };
                visit(child, owner, inherited, found);
            }
        }
    }
    let mut found = Vec::new();
    for ty in &program.types { visit(ty, owner, &HashSet::new(), &mut found); }
    (found.len() == 1).then(|| found.remove(0))
}

fn source_interface_forwarded_argument_plan(
    name: &str,
    index: usize,
    boundary: &RustSlotShape,
    implementation: &RustSlotShape,
    facts: &FactSet,
    representations: &RepresentationPlan,
    names: &mut HashSet<String>,
) -> Option<SourceInterfaceForwardedArgumentPlan> {
    source_interface_forwarded_argument_plan_with_signatures(name,index,boundary,implementation,facts,representations,names,None)
}

fn source_interface_forwarded_argument_plan_with_signatures(
    name: &str,
    index: usize,
    boundary: &RustSlotShape,
    implementation: &RustSlotShape,
    facts: &FactSet,
    representations: &RepresentationPlan,
    names: &mut HashSet<String>,
    signature_context: Option<(&Program,&SignaturePlan)>,
) -> Option<SourceInterfaceForwardedArgumentPlan> {
    let runtime_builder = crate::runtime_support::FragmentBuilder::new(None);
    let runtime_fragments = &runtime_builder;
    let runtime_value = (|| {

    use crate::slot_shape::BorrowTarget;
    if !matches!(boundary.ownership, OwnershipShape::SharedBorrow | OwnershipShape::Owned)
        || !matches!(implementation.ownership, OwnershipShape::Owned | OwnershipShape::MutableBorrow)
        || (boundary.ownership == OwnershipShape::Owned
            && implementation.ownership != OwnershipShape::MutableBorrow)
        || boundary.java_ty != implementation.java_ty
        || boundary.native_allocation.sync() != implementation.native_allocation.sync()
    { return None; }
    let nullable = boundary.optional_element_type().is_some();
    if nullable != implementation.optional_element_type().is_some() { return None; }
    let owned_element = |shape: &RustSlotShape| {
        let mut owned = if let Some(element) = shape.optional_element_type() {
            crate::conversion_plan::optional_element_slot_shape(shape, element)
        } else { shape.clone() };
        owned.ownership = OwnershipShape::Owned;
        owned.borrow_target = BorrowTarget::Carrier;
        if let DispatchShape::DynTrait { trait_name } = &owned.dispatch {
            owned.dispatch = DispatchShape::BoxedDynTrait { trait_name: trait_name.clone() };
        }
        owned
    };
    let owned = owned_element(boundary);
    let destination = owned_element(implementation);
    if !matches!(owned.dispatch, DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { .. })
        || owned.dispatch != destination.dispatch
    { return None; }
    // Published canonical-copy evidence comes from actual source headers and
    // the emitted source-interface ABI. A Clone bound or matching name alone
    // is not this proof; stale or absent publication declines this bridge.
    let _lease = crate::source_interface_projection::acquire_catalog_lease(facts, representations)?;
    let proof = crate::source_interface_projection::selected_capability_plan(&owned, facts)?;
    crate::source_interface_projection::current_header_copy_contract(
        &owned,signature_context.map(|context|context.0),signature_context.map(|context|context.1),facts,representations,
    )?;
    let owned_rust = rust_type_for_slot_with_facts_and_representations(
        &owned, facts, representations,
    );
    let source_rust = crate::emit::emit_type(&owned_rust);
    let target_rust = crate::emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &destination, facts, representations,
    ));
    if source_rust != target_rust || source_rust != proof.owned_rust_type { return None; }
    let full_owned_rust = if nullable {
        RustType::Option(Box::new(owned_rust.clone()))
    } else { owned_rust.clone() };
    let render = |ty: &RustType| crate::emit::emit_type(ty);
    let actual_target = render(&rust_type_for_slot_with_facts_and_representations(
        implementation, facts, representations,
    ));
    let mutable_reference = |ty: RustType| RustType::Ref {
        mutable: true, lifetime: None, inner: Box::new(ty),
    };
    // Normalized owned equality proves the header, but not which layer the
    // implementation borrows. Match its final emitted ABI before making a loan.
    #[derive(Clone, Copy)]
    enum Loan { Move, Carrier, OptionalCarrier, Payload, OptionalPayload }
    let mutable = implementation.ownership == OwnershipShape::MutableBorrow;
    let loan = if !mutable {
        if actual_target != render(&full_owned_rust) { return None; }
        Loan::Move
    } else if actual_target == render(&mutable_reference(full_owned_rust.clone())) {
        Loan::Carrier
    } else if nullable && actual_target == render(&RustType::Option(Box::new(
        mutable_reference(owned_rust.clone()),
    ))) {
        Loan::OptionalCarrier
    } else {
        let RustType::Generic { base, args } = &owned_rust else { return None; };
        if base != "Box" || args.len() != 1 || !matches!(&args[0], RustType::DynTrait(_)) {
            return None;
        }
        let borrowed_payload = mutable_reference(args[0].clone());
        if !nullable && actual_target == render(&borrowed_payload) {
            Loan::Payload
        } else if nullable && actual_target == render(&RustType::Option(Box::new(borrowed_payload))) {
            Loan::OptionalPayload
        } else { return None; }
    };
    let name = rust_identifier_token(name);
    let copy = |value: RustExpr| match &owned.dispatch {
        DispatchShape::BoxedDynTrait { .. } => RustExpr::MethodCall {
            receiver: Box::new(value), method: "clone_box".into(), args: vec![],
        },
        DispatchShape::ReferenceDynTrait { .. } => RustExpr::Call {
            function: Box::new(RustExpr::Raw(format!("<{source_rust} as std::clone::Clone>::clone"))),
            args: vec![value],
        },
        _ => unreachable!(),
    };
    let value = if boundary.ownership == OwnershipShape::Owned {
        // Transfer the existing owning header once. Copying the payload or
        // cloning a header here would invent a different ownership operation.
        if render(&rust_type_for_slot_with_facts_and_representations(boundary, facts, representations))
            != render(&full_owned_rust) { return None; }
        RustExpr::Var(name)
    } else if nullable {
        RustExpr::MethodCall {
            receiver: Box::new(RustExpr::MethodCall {
                receiver: Box::new(RustExpr::Var(name)), method: "as_deref".into(), args: vec![],
            }),
            method: "map".into(), args: vec![RustExpr::Raw(format!(
                "|__java_source_header| {}", runtime_fragments.render_expr(&copy(RustExpr::Var("__java_source_header".into()))),
            ))],
        }
    } else { copy(RustExpr::Var(name)) };
    let mut temporary = format!("__java_source_argument_{index}");
    while !names.insert(temporary.clone()) { temporary.push('_'); }
    let prelude = vec![RustStmt::Let {
        mutable, name: temporary.clone(), ty: Some(full_owned_rust), value: Some(value),
    }];
    let argument = match loan {
        Loan::Move => RustExpr::Var(temporary),
        Loan::Carrier => crate::coercion::force_mutable_borrow_projection(RustExpr::Var(temporary)),
        Loan::OptionalCarrier => RustExpr::MethodCall {
            receiver: Box::new(RustExpr::Var(temporary)), method: "as_mut".into(), args: vec![],
        },
        Loan::OptionalPayload => {
            let RustType::Generic { args, .. } = &owned_rust else { unreachable!(); };
            // as_deref_mut fixes the object's bound too early and can require
            // a loan lasting until the owned Box is dropped. Reborrow each
            // boxed payload with the already-verified implementation ABI.
            let payload_loan = render(&mutable_reference(args[0].clone()));
            RustExpr::MethodCall {
                receiver: Box::new(RustExpr::MethodCall {
                    receiver: Box::new(RustExpr::Var(temporary)), method: "as_mut".into(), args: vec![],
                }),
                method: "map".into(),
                args: vec![RustExpr::Raw(format!(
                    "|__java_source_header| -> {payload_loan} {{ &mut **__java_source_header }}",
                ))],
            }
        },
        Loan::Payload => crate::coercion::force_mutable_borrow_projection(RustExpr::Unary {
            op: "*".into(), expr: Box::new(RustExpr::Var(temporary)),
        }),
    };
    Some(SourceInterfaceForwardedArgumentPlan { prelude, argument })

    })();
    runtime_builder.finish(runtime_value)
}

fn java_types_share_named_erasure(left: &JavaType, right: &JavaType) -> bool {
    match (left, right) {
        (
            JavaType::Named {
                name: left_name,
                args: left_args,
            },
            JavaType::Named {
                name: right_name,
                args: right_args,
            },
        ) => {
            left_args.len() == right_args.len()
                && crate::facts::external_type_name_matches(left_name, right_name)
        }
        _ => false,
    }
}

/// Specialize the already-solved generic trait ABI for one implementor.
///
/// Re-projecting directly from the Java declaration loses solver decisions
/// nested below collections (for example `List<Optional<List<O>>>`).  Keep the
/// solved shape and substitute only its declared interface parameters, using
/// the resolver's canonical recursive substitution.
fn specialized_interface_trait_return_shape(
    target: &TypeDecl,
    interface: &TypeDecl,
    declared_interface_method: &MethodDecl,
    effective_interface_method: &MethodDecl,
    program: &Program,
    signatures: &SignaturePlan,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    let original_interface =
        find_type_decl_for_owner_context(program, &target.name, &interface.name)?;
    let original_method = original_interface.members.iter().find_map(|member| {
        let Member::Method(method) = member else {
            return None;
        };
        (crate::java_signature::JavaCallableSlotKey::source_method(method)
            == crate::java_signature::JavaCallableSlotKey::source_method(declared_interface_method))
        .then_some(method)
    })?;
    specialized_interface_method_return_shape(
        original_interface,
        original_method,
        &effective_interface_method.return_type,
        program,
        signatures,
        representations,
    )
}

fn java_types_differ_only_by_nested_optionality(left: &JavaType, right: &JavaType) -> bool {
    if let Some(inner) = crate::types::optional_element_type(left) {
        return java_types_differ_only_by_nested_optionality(&inner, right);
    }
    if let Some(inner) = crate::types::optional_element_type(right) {
        return java_types_differ_only_by_nested_optionality(left, &inner);
    }
    match (left, right) {
        (JavaType::Array(left), JavaType::Array(right)) => {
            java_types_differ_only_by_nested_optionality(left, right)
        }
        (
            JavaType::Named {
                name: left_name,
                args: left_args,
            },
            JavaType::Named {
                name: right_name,
                args: right_args,
            },
        ) => {
            crate::facts::external_type_name_matches(left_name, right_name)
                && left_args.len() == right_args.len()
                && left_args
                    .iter()
                    .zip(right_args)
                    .all(|(left, right)| java_types_differ_only_by_nested_optionality(left, right))
        }
        (JavaType::Wildcard(left), JavaType::Wildcard(right)) => match (left, right) {
            (None, None) => true,
            (
                Some(crate::java_ir::WildcardBound::Extends(left)),
                Some(crate::java_ir::WildcardBound::Extends(right)),
            )
            | (
                Some(crate::java_ir::WildcardBound::Super(left)),
                Some(crate::java_ir::WildcardBound::Super(right)),
            ) => java_types_differ_only_by_nested_optionality(left, right),
            _ => false,
        },
        _ => left == right,
    }
}

/// The concrete method keeps its solved typed result. Only this selected
/// interface bridge erases the returned original header; null and checked
/// completion shells are traversed once, never recovered to nominal T here.
fn adapt_source_producer_canonical_result(
    call: &str, actual: &RustSlotShape, target: &RustSlotShape,
    actual_effect: MethodExceptionPlan, target_effect: MethodExceptionPlan,
    facts: &FactSet,
    canonical_factory: Option<&dyn Fn(&RustSlotShape, &RustSlotShape) -> Option<String>>,
) -> Option<String> {
    if !crate::erased_reference_storage::canonical_header_slot(target, facts) { return None; }
    let actual_null = actual.optional_element_type().is_some();
    let target_null = target.optional_element_type().is_some();
    if actual_null && !target_null { return None; }
    let factory = if crate::erased_reference_storage::canonical_header_slot(actual, facts) {
        if actual.native_allocation.sync() != target.native_allocation.sync() { return None; }
        None
    } else { Some(canonical_factory?(actual, target)?) };
    let payload = |name: &str| match &factory { Some(factory) => format!("({factory})({name})"), None => name.to_string() };
    let adapt = |value: &str| match (actual_null, target_null) {
        (true, true) => {
            // A concrete SOURCE return may lend the whole nullable owning
            // header. Project that carrier loan before mapping its payload;
            // Option::map must never move the Option through &/&mut.
            let receiver = if actual.borrow_target == crate::slot_shape::BorrowTarget::Carrier {
                match actual.ownership {
                    OwnershipShape::SharedBorrow => format!("{value}.as_ref()"),
                    OwnershipShape::MutableBorrow => format!("{value}.as_mut()"),
                    _ => value.to_string(),
                }
            } else { value.to_string() };
            format!("{receiver}.map(|__java_producer_value| {})", payload("__java_producer_value"))
        },
        (false, true) => format!("Some({})", payload(value)),
        (false, false) => payload(value),
        (true, false) => unreachable!(),
    };
    match (actual_effect.wrap_returns_in_result(), target_effect.wrap_returns_in_result()) {
        (true, true) => Some(format!("{call}.map(|__java_producer_result| {})", adapt("__java_producer_result"))),
        (false, true) => Some(format!("{{ let __java_producer_result = {call}; Ok({}) }}", adapt("__java_producer_result"))),
        (false, false) => Some(format!("{{ let __java_producer_result = {call}; {} }}", adapt("__java_producer_result"))),
        (true, false) => None,
    }
}

fn adapt_trait_impl_forwarded_return(
    call: String,
    trait_return_shape: Option<&RustSlotShape>,
    implementation_return_shape: &Option<RustSlotShape>,
    interface_exceptions: MethodExceptionPlan,
    facts: &FactSet,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> String {
    runtime_fragments.transaction_value(|runtime_fragments| {

    let (Some(target), Some(actual)) = (trait_return_shape, implementation_return_shape) else {
        return call;
    };
    let plan = crate::conversion_plan::plan_slot_conversion(
        actual.clone(),
        crate::conversion_plan::Slot::Return(target.clone()),
        facts,
    );
    let call_expr =
        crate::coercion::recover_parseable_raw_operand_projection(RustExpr::raw_leaf(call.clone()));
    let converted = if interface_exceptions.wrap_returns_in_result() {
        // The exception carrier is not the Java return value. Adapt only the
        // successful payload, retaining the callee's error and single evaluation.
        let value = RustExpr::Var("__java_return_value".to_string());
        let converted =
            crate::conversion_lowering::apply_slot_expr_conversion(value.clone(), &plan);
        if converted.unshaped() == &value {
            return call;
        }
        RustExpr::MethodCall {
            receiver: Box::new(call_expr),
            method: "map".to_string(),
            args: vec![RustExpr::Closure {
                is_move: false,
                params: vec![crate::rust_ir::RustClosureParam {
                    pattern: "__java_return_value".to_string(),
                    ty: None,
                }],
                return_type: None,
                body: crate::rust_ir::RustClosureBody::Expr(Box::new(converted)),
            }],
        }
    } else {
        crate::conversion_lowering::apply_slot_expr_conversion(call_expr, &plan)
    };
    runtime_fragments.render_expr(&converted)

    })
}

fn adapt_covariant_trait_impl_return(
    call: String,
    trait_return_shape: Option<&RustSlotShape>,
    implementation_return_shape: &Option<RustSlotShape>,
    interface_exceptions: MethodExceptionPlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
    program: &Program,
) -> String {
    let Some(trait_shape) = trait_return_shape else {
        return call;
    };
    let projected_trait_shape = crate::shape_projection::project_java_value_shape(
        Some(representations),
        trait_shape.java_ty.clone(),
    );
    let trait_dispatch = if matches!(trait_shape.dispatch, DispatchShape::Concrete)
        && !matches!(projected_trait_shape.dispatch, DispatchShape::Concrete)
    {
        &projected_trait_shape.dispatch
    } else {
        &trait_shape.dispatch
    };
    let implementation_shared_adapter = implementation_return_shape
        .as_ref()
        .and_then(|shape| {
            shape
                .optional_element_type()
                .or_else(|| Some(shape.java_ty.clone()))
        })
        .and_then(|java_ty| match java_ty {
            JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name),
            _ => None,
        })
        .is_some_and(|type_name| {
            let placement = representations.storage_placement_for(&type_name);
            placement.shared() && placement.interior_mutable() && placement.is_implemented()
        });
    let implementation_closed_carrier_variant = implementation_return_shape
        .as_ref()
        .and_then(|shape| {
            shape
                .optional_element_type()
                .or_else(|| Some(shape.java_ty.clone()))
        })
        .and_then(|java_ty| match java_ty {
            JavaType::Named { name, .. } | JavaType::Unknown(name) => {
                representations.source_hierarchy_carrier_parts_for_variant(&name)
            }
            _ => None,
        });
    let conversion = |value: &str| match trait_dispatch {
        DispatchShape::ReferenceDynTrait { trait_name, sync } => {
            let path = crate::slot_render::parameterized_dyn_trait_path(
                trait_name,
                &trait_shape.java_ty,
                &crate::effective_facts::EffectiveFacts::new(facts),
                representations,
            );
            let target = crate::emit::emit_type(
                &crate::slot_render::rust_reference_dyn_trait_type(path, *sync),
            );
            format!("std::convert::Into::<{target}>::into({value})")
        }
        DispatchShape::BoxedDynTrait { trait_name } | DispatchShape::DynTrait { trait_name } => {
            // The dispatch name identifies the declaration that owns the
            // trait object.  Do not copy accidental arguments from a solved
            // use-site shape onto a declaration which is not generic (for
            // example `BlockData<Box<dyn BlockData>>`).  Source declaration
            // arity is authoritative; external traits without a declaration
            // retain the representation-aware fallback.
            let declared_trait_is_non_generic =
                source_declared_type_arity_by_emitted_name(program, trait_name) == Some(0);
            let trait_path = if declared_trait_is_non_generic {
                trait_name.clone()
            } else {
                crate::slot_render::parameterized_dyn_trait_path(
                    trait_name,
                    &trait_shape.java_ty,
                    &crate::effective_facts::EffectiveFacts::new(facts),
                    representations,
                )
            };
            if implementation_shared_adapter {
                // Shared source implementors expose a nominal adapter and a
                // matching `From<Handle>` implementation.  Reuse that
                // canonical boundary: boxing the Rc/RefCell handle directly
                // asks the handle itself to implement the source interface.
                format!("std::convert::Into::<std::boxed::Box<dyn {trait_path}>>::into({value})")
            } else {
                format!("std::boxed::Box::new({value}) as std::boxed::Box<dyn {trait_path}>")
            }
        }
        DispatchShape::ErasedObject => {
            format!("std::boxed::Box::new({value}) as std::boxed::Box<dyn std::any::Any>")
        }
        DispatchShape::ClosedEnum { enum_name } => {
            if let Some((implementation_carrier, variant)) =
                implementation_closed_carrier_variant.as_ref()
                && implementation_carrier == enum_name
            {
                format!(
                    "{enum_name}::{}({value})",
                    closed_enum_payload_constructor_name(variant)
                )
            } else {
                value.to_string()
            }
        }
        _ => value.to_string(),
    };
    let implementation_is_optional = implementation_return_shape
        .as_ref()
        .is_some_and(|shape| shape.optional_element_type().is_some());
    let trait_is_optional = trait_shape.optional_element_type().is_some();
    let adapt_value = |value: &str| match (implementation_is_optional, trait_is_optional) {
        (true, true) => format!(
            "{value}.map(|__java_covariant| {})",
            conversion("__java_covariant")
        ),
        (false, true) => format!("Some({})", conversion(value)),
        (true, false) => conversion(&format!("{value}.expect(\"Java null receiver\")")),
        (false, false) => conversion(value),
    };
    if interface_exceptions.wrap_returns_in_result() {
        format!("{call}.map(|__java_value| {})", adapt_value("__java_value"))
    } else {
        adapt_value(&call)
    }
}

/// Return a source declaration's generic arity even when focused-package
/// analysis carries multiple equivalent declaration copies. A uniqueness-only
/// lookup rejects those copies as ambiguous, but their common arity is still
/// authoritative for emitted Rust trait syntax.
fn source_declared_type_arity_by_emitted_name(
    program: &Program,
    emitted_name: &str,
) -> Option<usize> {
    fn collect(ty: &TypeDecl, emitted_name: &str, arities: &mut HashSet<usize>) {
        if crate::item_assembly::rust_use_name_for_source_type(ty) == emitted_name {
            arities.insert(ty.type_params.len());
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                collect(nested, emitted_name, arities);
            }
        }
    }

    let mut arities = HashSet::new();
    for ty in &program.types {
        collect(ty, emitted_name, &mut arities);
    }
    (arities.len() == 1).then(|| *arities.iter().next().expect("one source type arity"))
}

fn trait_impl_forwarding_owner_for_inherited_source_method<'a>(
    ty: &'a TypeDecl,
    implementing_owner: &'a TypeDecl,
    implementing_method: &MethodDecl,
) -> &'a TypeDecl {
    if implementing_owner.name != ty.name && implementing_method.body.is_some() {
        ty
    } else {
        implementing_owner
    }
}

fn trait_impl_forwarding_receiver_arg(
    ty: &TypeDecl,
    implementing_owner: &TypeDecl,
    trait_receiver: Option<ReceiverPlan>,
) -> String {
    if implementing_owner.name == ty.name {
        return "self".to_string();
    }
    let owner_name = rust_name_for_java_named_type(&implementing_owner.name);
    match trait_receiver.unwrap_or(ReceiverPlan::Shared) {
        ReceiverPlan::Mutable => {
            format!(
                "&mut {{ let mut __java_super: {owner_name} = std::clone::Clone::clone(self).into(); __java_super }}"
            )
        }
        ReceiverPlan::Shared | ReceiverPlan::None => {
            format!(
                "&{{ let __java_super: {owner_name} = std::clone::Clone::clone(self).into(); __java_super }}"
            )
        }
    }
}

fn forwarded_arg_requires_owned_view_materialization(
    boundary_shape: &RustSlotShape,
    implementation_shape: &RustSlotShape,
) -> bool {
    boundary_shape.java_ty == implementation_shape.java_ty
        && boundary_shape.ownership == OwnershipShape::SharedBorrow
        && matches!(boundary_shape.view, ViewShape::Slice | ViewShape::Str)
        && implementation_shape.view == ViewShape::Native
        && matches!(
            implementation_shape.ownership,
            OwnershipShape::Owned | OwnershipShape::SharedBorrow
        )
}

#[cfg(test)]
fn trait_impl_forwarded_arg(
    arg_name: &str,
    trait_shape: &RustSlotShape,
    implementation_shape: Option<&RustSlotShape>,
) -> String {
    trait_impl_forwarded_arg_with_facts(
        arg_name,
        trait_shape,
        implementation_shape,
        &FactSet::default(),
     &mut crate::runtime_support::FragmentBuilder::new(None))
}

/// A native identity String is an owning reference wrapper, not Deref<str>.
/// Choose a header loan only when BOTH selected slots and actual rendered ABI
/// agree; the legacy UTF8 String/text-view lane keeps its ordinary as_deref.
fn native_string_header_forwarded_argument(
    arg_name: &str, actual: &RustSlotShape, target: &RustSlotShape, facts: &FactSet,
) -> Option<String> {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if !facts.java_string_identity_representation
        || actual.ownership != OwnershipShape::Owned
        || target.ownership != OwnershipShape::SharedBorrow
        || actual.view != ViewShape::Native
        || !matches!(target.view, ViewShape::Native | ViewShape::Str)
        || actual.dispatch != DispatchShape::Concrete || target.dispatch != DispatchShape::Concrete
        || crate::native_jdk_string::slot_owner(actual, &effective).is_none()
        || crate::native_jdk_string::slot_owner(target, &effective).is_none() { return None; }
    let source = rust_type_for_slot_with_facts(actual, facts);
    let destination = rust_type_for_slot_with_facts(target, facts);
    let header = RustType::Named("JavaString".into());
    let borrowed_header = RustType::Ref { mutable: false, lifetime: None, inner: Box::new(header.clone()) };
    match (source, destination) {
        (RustType::Option(source), RustType::Option(target))
            if source.as_ref() == &header && target.as_ref() == &borrowed_header => Some(format!("{arg_name}.as_ref()")),
        (source, target) if source == header && target == borrowed_header => Some(format!("&{arg_name}")),
        _ => None,
    }
}

fn trait_impl_forwarded_arg_with_facts(
    arg_name: &str,
    trait_shape: &RustSlotShape,
    implementation_shape: Option<&RustSlotShape>,
    facts: &FactSet,
 runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>) -> String {
    runtime_fragments.transaction_value(|runtime_fragments| {

    let arg_name = rust_identifier_token(arg_name);
    if let Some(value) = implementation_shape.and_then(|target|
        native_string_header_forwarded_argument(&arg_name, trait_shape, target, facts)) {
        return value;
    }
    if let Some(shape) = implementation_shape
        && trait_shape.java_ty == shape.java_ty
        && trait_shape.view == shape.view
        && (matches!(
            trait_shape.view,
            ViewShape::Native | ViewShape::ListInterface | ViewShape::JavaSemanticHash
        ) || matches!(
            trait_shape.dispatch,
            DispatchShape::ReferenceDynTrait { .. }
        ))
        && ((trait_shape.ownership == OwnershipShape::Owned
            && shape.ownership == OwnershipShape::SharedBorrow)
            || (matches!(
                trait_shape.ownership,
                OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
            ) && (trait_shape.borrow_target == crate::slot_shape::BorrowTarget::Carrier
                || trait_shape.native_allocation.shared())
                && shape.ownership == OwnershipShape::Owned))
    {
        // Both directions use the ordinary ownership conversion. In
        // particular &Rc/&Arc -> owned copies the Java reference, never its
        // payload, and cannot be forwarded unchanged just because types match.
        let plan = crate::conversion_plan::plan_slot_conversion(
            trait_shape.clone(),
            crate::conversion_plan::Slot::Argument(shape.clone()),
            facts,
        );
        return runtime_fragments.render_expr(&crate::conversion_lowering::apply_slot_expr_conversion(
            RustExpr::Var(arg_name),
            &plan,
        ));
    }
    if implementation_shape.is_some_and(|shape| {
        trait_shape.java_ty == shape.java_ty
            && trait_shape.ownership == OwnershipShape::Owned
            && trait_shape.view == ViewShape::Native
            && shape.ownership == OwnershipShape::MutableBorrow
            && shape.view == ViewShape::Native
    }) {
        // The public hierarchy slot owns the argument, while a concrete
        // override may only mutate it for the duration of the call. Borrow a
        // moved temporary so the carrier parameter itself need not be declared
        // `mut`, and each match arm can apply the same adapter independently.
        return format!("&mut {{ {arg_name} }}");
    }
    if implementation_shape.is_some_and(|shape| {
        trait_shape.optional_element_type().is_some()
            && trait_shape.java_ty == shape.java_ty
            && trait_shape.ownership == OwnershipShape::Owned
            && trait_shape.view == ViewShape::Native
            && shape.ownership == OwnershipShape::SharedBorrow
            && matches!(shape.view, ViewShape::Slice | ViewShape::Str)
    }) {
        return format!("{arg_name}.as_deref()");
    }
    if implementation_shape.is_some_and(|shape| {
        trait_shape.ownership == OwnershipShape::Owned
            && trait_shape.view == ViewShape::Native
            && shape.ownership == OwnershipShape::SharedBorrow
            && shape.view == ViewShape::Str
            && shape.java_ty == trait_shape.java_ty
    }) {
        return format!("&{arg_name}");
    }
    if implementation_shape.is_some_and(|shape| {
        trait_shape.ownership == OwnershipShape::Owned
            && trait_shape.view == ViewShape::Native
            && shape.ownership == OwnershipShape::SharedBorrow
            && shape.view == ViewShape::Slice
            && shape.java_ty == trait_shape.java_ty
    }) {
        return format!("&{arg_name}");
    }
    if implementation_shape.is_some_and(|shape| {
        trait_shape.ownership == OwnershipShape::SharedBorrow
            && trait_shape.view == ViewShape::Slice
            && shape.ownership == OwnershipShape::SharedBorrow
            && shape.view == ViewShape::Native
            && shape.java_ty == trait_shape.java_ty
    }) {
        return format!("&{arg_name}.to_vec()");
    }
    if implementation_shape.is_some_and(|shape| {
        trait_shape.ownership == OwnershipShape::SharedBorrow
            && trait_shape.view == ViewShape::Str
            && shape.ownership == OwnershipShape::SharedBorrow
            && shape.view == ViewShape::Native
            && shape.java_ty == trait_shape.java_ty
    }) {
        return format!("&{arg_name}.to_string()");
    }
    if implementation_shape.is_some_and(|shape| {
        trait_shape.ownership == OwnershipShape::SharedBorrow
            && trait_shape.view == ViewShape::Slice
            && shape.ownership == OwnershipShape::Owned
            && shape.view == ViewShape::Native
            && shape.java_ty == trait_shape.java_ty
    }) {
        return format!("{arg_name}.to_vec()");
    }
    if implementation_shape.is_some_and(|shape| {
        trait_shape.ownership == OwnershipShape::SharedBorrow
            && trait_shape.view == ViewShape::Str
            && shape.ownership == OwnershipShape::Owned
            && shape.view == ViewShape::Native
            && shape.java_ty == trait_shape.java_ty
    }) {
        return format!("{arg_name}.to_string()");
    }
    arg_name

    })
}

#[cfg(test)]
mod trait_impl_forwarded_arg_tests {
    use super::*;

    #[test]
    fn borrowed_generic_carriers_use_the_ordinary_owned_conversion() {
        let owned = RustSlotShape::for_storage(JavaType::Named {
            name: "T".to_string(),
            args: Vec::new(),
        });
        let mut borrowed = owned.clone();
        borrowed.ownership = OwnershipShape::SharedBorrow;
        borrowed.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        let facts = FactSet::default();
        let forwarded =
            trait_impl_forwarded_arg_with_facts("value", &borrowed, Some(&owned), &facts, &mut crate::runtime_support::FragmentBuilder::new(None));
        let plan = crate::conversion_plan::plan_slot_conversion(
            borrowed,
            crate::conversion_plan::Slot::Argument(owned),
            &facts,
        );
        let expected =
            crate::emit::emit_expr(&crate::conversion_lowering::apply_slot_expr_conversion(
                RustExpr::Var("value".to_string()),
                &plan,
            ));
        assert_eq!(forwarded, expected);
        assert_ne!(forwarded, "value");
    }

    #[test]
    fn owned_generic_trait_arguments_use_the_ordinary_borrow_conversion() {
        let owned = RustSlotShape::for_storage(JavaType::Named {
            name: "Payload".into(),
            args: vec![],
        });
        let mut borrowed = owned.clone();
        borrowed.ownership = OwnershipShape::SharedBorrow;
        assert_eq!(
            trait_impl_forwarded_arg("payload", &owned, Some(&borrowed)),
            "&payload"
        );
        let owned = RustSlotShape::for_storage(crate::types::optional_java_type(owned.java_ty));
        let mut borrowed = owned.clone();
        borrowed.ownership = OwnershipShape::SharedBorrow;
        assert_eq!(
            trait_impl_forwarded_arg("payload", &owned, Some(&borrowed)),
            "payload.as_ref()"
        );
    }

    #[test]
    fn owned_trait_values_borrow_for_string_and_array_views() {
        let owned_string = RustSlotShape::for_storage(JavaType::String);
        let mut borrowed_string = owned_string.clone();
        borrowed_string.ownership = OwnershipShape::SharedBorrow;
        borrowed_string.view = ViewShape::Str;
        assert_eq!(
            trait_impl_forwarded_arg("sample", &owned_string, Some(&borrowed_string)),
            "&sample"
        );

        let array = JavaType::Array(Box::new(JavaType::Primitive(
            crate::java_ir::PrimitiveType::Int,
        )));
        let owned_array = RustSlotShape::for_storage(array);
        let mut borrowed_slice = owned_array.clone();
        borrowed_slice.ownership = OwnershipShape::SharedBorrow;
        borrowed_slice.view = ViewShape::Slice;
        assert_eq!(
            trait_impl_forwarded_arg("values", &owned_array, Some(&borrowed_slice)),
            "&values"
        );

        assert_eq!(
            trait_impl_forwarded_arg("values", &borrowed_slice, Some(&owned_array)),
            "values.to_vec()"
        );

        let owned_writer = RustSlotShape::for_storage(JavaType::Named {
            name: "Writer".to_string(),
            args: Vec::new(),
        });
        let mut mutably_borrowed_writer = owned_writer.clone();
        mutably_borrowed_writer.ownership = OwnershipShape::MutableBorrow;
        assert_eq!(
            trait_impl_forwarded_arg("writer", &owned_writer, Some(&mutably_borrowed_writer),),
            "&mut { writer }"
        );

        let mut borrowed_native_array = owned_array.clone();
        borrowed_native_array.ownership = OwnershipShape::SharedBorrow;
        assert_eq!(
            trait_impl_forwarded_arg("values", &borrowed_slice, Some(&borrowed_native_array)),
            "&values.to_vec()"
        );
    }
}

fn enum_trait_impl_method_body(ty: &TypeDecl, interface_method: &MethodDecl) -> Option<String> {
    if ty.kind != TypeKind::Enum
        || !interface_method.params.is_empty()
        || interface_method.return_type != crate::java_ir::JavaType::String
    {
        return None;
    }
    Some("self.to_string()".to_string())
}

fn external_template_method_trait_impl_body(
    ty: &TypeDecl,
    interface_method: &MethodDecl,
) -> Option<String> {
    let super_type = ty.extends.as_deref()?;
    let hook = crate::external_packs::external_template_method_hook_for_super_method(
        super_type,
        &interface_method.name,
        interface_method.params.len(),
    )?;
    let hook_method = ty.members.iter().find_map(|member| match member {
        Member::Method(method)
            if method
                .rust_name
                .as_deref()
                .unwrap_or_else(|| method.name.as_str())
                == hook.hook_method
                || crate::parser::to_snake_case(&method.name) == hook.hook_method =>
        {
            Some(method)
        }
        _ => None,
    })?;
    if hook_method.params.len() != interface_method.params.len() {
        return None;
    }
    let args = interface_method
        .params
        .iter()
        .map(|param| rust_identifier_token(&param.name))
        .collect::<Vec<_>>()
        .join(", ");
    let call_args = if args.is_empty() {
        "self".to_string()
    } else {
        format!("self, {args}")
    };
    Some(format!("{}::{}({call_args});", ty.name, hook.hook_method))
}

/// Qualified platform String and the intrinsic language String can describe
/// the same Java declaration after generic specialization. Only the default
/// backend's exact owner equivalence participates in this comparison.
fn trait_impl_method_compatibility_error_with_facts(
    interface_method: &MethodDecl,
    implementing_method: &MethodDecl,
    facts: Option<&FactSet>,
) -> Option<TraitImplMethodCompatibilityError> {
    if implementing_method.params.len() != interface_method.params.len() {
        return Some(TraitImplMethodCompatibilityError::ParameterCountMismatch);
    }
    let effective = facts.map(crate::effective_facts::EffectiveFacts::new);
    let same_type = |actual: &JavaType, expected: &JavaType| {
        actual == expected || effective.as_ref().is_some_and(|facts| {
            crate::native_jdk_string::same_default_backend_owner(actual, expected, facts)
        })
    };
    if implementing_method
        .params
        .iter()
        .zip(interface_method.params.iter())
        .any(|(actual, expected)| {
            !same_type(&actual.ty, &expected.ty) || actual.is_varargs != expected.is_varargs
        })
    {
        return Some(TraitImplMethodCompatibilityError::ParameterTypeMismatch);
    }
    // Only the same Java parameter slot can refine a covariant return. Checking
    // returns first lets an unrelated overload look like a covariant override.
    if !same_type(&implementing_method.return_type, &interface_method.return_type) {
        return Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch);
    }
    None
}

fn trait_impl_method_compatibility_error(
    interface_method: &MethodDecl,
    implementing_method: &MethodDecl,
) -> Option<TraitImplMethodCompatibilityError> {
    trait_impl_method_compatibility_error_with_facts(interface_method, implementing_method, None)
}

pub(crate) fn trait_impl_method_message_policy(
    ty: &TypeDecl,
    interface_method: &MethodDecl,
    policy: TraitImplMethodFallbackPolicy,
) -> TraitImplMethodMessagePolicy {
    let message = match policy {
        TraitImplMethodFallbackPolicy::MissingImplementation => {
            format!(
                "missing Java interface method implementation: {}.{}",
                ty.name, interface_method.name
            )
        }
        TraitImplMethodFallbackPolicy::IncompatibleImplementation { error } => {
            let reason = match error {
                TraitImplMethodCompatibilityError::ReturnTypeMismatch => {
                    "return type does not match interface"
                }
                TraitImplMethodCompatibilityError::ParameterCountMismatch => {
                    "parameter count does not match interface"
                }
                TraitImplMethodCompatibilityError::ParameterTypeMismatch => {
                    "parameter types do not match interface"
                }
            };
            format!(
                "incompatible Java interface method implementation: {}.{} {reason}",
                ty.name, interface_method.name
            )
        }
    };
    TraitImplMethodMessagePolicy { message }
}

fn trait_method_signature(
    ty: &TypeDecl,
    method: &MethodDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    representations: &RepresentationPlan,
) -> String {
    trait_method_signature_with_receiver(
        ty,
        method,
        signatures,
        facts,
        exceptions,
        None,
        &Program::default(),
        representations,
    )
}

fn trait_method_signature_with_receiver(
    ty: &TypeDecl,
    method: &MethodDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    receiver_override: Option<ReceiverPlan>,
    program: &Program,
    representations: &RepresentationPlan,
) -> String {
    trait_method_signature_with_receiver_and_return_shape(
        ty,
        method,
        signatures,
        facts,
        exceptions,
        receiver_override,
        None,
        program,
        representations,
    )
}

pub(crate) fn trait_method_signature_with_receiver_and_return_shape(
    ty: &TypeDecl,
    method: &MethodDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    receiver_override: Option<ReceiverPlan>,
    return_shape_override: Option<RustSlotShape>,
    program: &Program,
    representations: &RepresentationPlan,
) -> String {
    trait_method_signature_with_receiver_and_return_shape_and_params(
        ty,
        method,
        signatures,
        facts,
        exceptions,
        receiver_override,
        return_shape_override,
        program,
        None,
        representations,
        None,
    )
}

pub(crate) fn trait_method_signature_with_receiver_and_return_shape_and_params(
    ty: &TypeDecl,
    method: &MethodDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    receiver_override: Option<ReceiverPlan>,
    return_shape_override: Option<RustSlotShape>,
    program: &Program,
    specialized_param_types: Option<&[JavaType]>,
    representations: &RepresentationPlan,
    owner_substitutions: Option<&HashMap<String, JavaType>>,
) -> String {
    let param_shapes = final_instantiated_interface_method_param_shapes(
        ty, method, specialized_param_types, program, signatures, facts, representations,
    );
    trait_method_signature_with_receiver_and_return_shape_and_param_shapes(
        ty, method, signatures, facts, exceptions, receiver_override,
        return_shape_override, program, &param_shapes, representations, owner_substitutions,
    )
}

fn trait_method_signature_with_receiver_and_return_shape_and_param_shapes(
    ty: &TypeDecl,
    method: &MethodDecl,
    signatures: &SignaturePlan,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    receiver_override: Option<ReceiverPlan>,
    return_shape_override: Option<RustSlotShape>,
    program: &Program,
    param_shapes: &[RustSlotShape],
    representations: &RepresentationPlan,
    owner_substitutions: Option<&HashMap<String, JavaType>>,
) -> String {
    let signature = signatures.required_method_signature(ty, method);
    let mut params = Vec::new();
    if !method.modifiers.contains(&Modifier::Static) {
        params.push(match receiver_override.unwrap_or(signature.receiver()) {
            ReceiverPlan::Mutable => "&mut self".to_string(),
            ReceiverPlan::Shared | ReceiverPlan::None => "&self".to_string(),
        });
    }
    params.extend(signature.params().iter().enumerate().map(|(index, param)| {
        let shape = param_shapes.get(index).unwrap_or(&param.shape());
        format!(
            "{}: {}",
            rust_identifier_token(param.name()),
            emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    shape,
                    facts,
                    representations,
                )
            )
        )
    }));
    let return_type = trait_method_return_type_with_exception_plan(
        method,
        signatures,
        ty,
        facts,
        exceptions,
        return_shape_override,
        representations,
    )
    .map(|ty| format!(" -> {}", emit_type(&ty)))
    .unwrap_or_default();
    let rust_name = method
        .rust_name
        .clone()
        .unwrap_or_else(|| crate::parser::to_snake_case(&method.name));
    let type_params = rust_method_type_params(method, program, &ty.name);
    // Default bodies and every forwarding surface must carry the same
    // per-method payload capabilities as ordinary source methods. Merely
    // mentioning an interface argument must not constrain its handle.
    let where_clause = source_trait_method_where_clause(
        ty,
        method,
        program,
        signatures,
        facts,
        representations,
        owner_substitutions,
    );
    format!(
        "    fn {rust_name}{type_params}({}){return_type}{where_clause};",
        params.join(", ")
    )
}

fn rust_method_type_params(method: &MethodDecl, program: &Program, owner_name: &str) -> String {
    if method.type_params.is_empty() {
        return String::new();
    }
    let owner = find_type_decl_for_owner_context(program, owner_name, owner_name);
    let params =
        crate::item_assembly::function_type_params_with_optional_lifetime_and_support_contexts(
            Some(&method.name),
            &method.type_params,
            &method.type_param_bounds,
            false,
            &[program],
            &method.params,
            method.body.as_ref(),
            owner,
            Some(&method.return_type),
        );
    format!("<{}>", params.join(", "))
}

pub(crate) fn trait_method_return_shape_plan(
    interface: &TypeDecl,
    interface_method: &MethodDecl,
    program: &Program,
    signatures: &SignaturePlan,
) -> Option<RustSlotShape> {
    if let Some(shape) = signatures.interface_return_shape(interface, interface_method) {
        return shape.clone();
    }
    let interface_shape = signatures
        .required_method_signature(interface, interface_method)
        .return_shape()
        .cloned()?;
    let interface_shape =
        trait_shape_with_declared_generic_contract(interface_shape, &interface_method.return_type);
    for implementor in program
        .types
        .iter()
        .filter(|ty| type_implements_interface(program, ty, interface))
    {
        let Some((implementation_owner, implementation)) =
            implementing_method_candidates_in_hierarchy(implementor, interface_method, program)
                .into_iter()
                .find(|candidate| {
                    trait_impl_method_compatibility_error(interface_method, candidate.1).is_none()
                })
        else {
            continue;
        };
        let Some(implementation_shape) = signatures
            .method_signature(implementation_owner, implementation)
            .unwrap_or_else(|| {
                signatures.required_method_signature(implementation_owner, implementation)
            })
            .return_shape()
            .cloned()
        else {
            continue;
        };
        if trait_return_shape_should_widen_to_implementation(
            &interface_shape,
            &implementation_shape,
        ) {
            return Some(trait_shape_with_declared_generic_contract(
                implementation_shape,
                &interface_method.return_type,
            ));
        }
    }
    Some(interface_shape)
}

/// Apply an instantiated Java contract to the solved interface ABI. Generic
/// substitution must not discard nullable wrappers selected by signature
/// solving. Declarations, default bodies and forwarding adapters share this
/// projection rather than constructing unrelated storage shapes.
pub(crate) fn specialized_interface_method_return_shape(
    interface: &TypeDecl,
    method: &MethodDecl,
    effective_return: &JavaType,
    program: &Program,
    signatures: &SignaturePlan,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    let solved = trait_method_return_shape_plan(interface, method, program, signatures)?;
    if representations.uses_erased_producer_result(&JavaType::Named { name: interface.name.clone(), args: vec![] })
        && solved.ownership == OwnershipShape::Owned
        && solved.erased_reference_storage.at(&[]) == crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader
        && matches!(crate::types::without_nullable(&solved.java_ty), JavaType::Named { name, args }
            if args.is_empty() && matches!(name.as_str(), "Object" | "java.lang.Object"))
    {
        // The declaration's final ABI transports the original erased header.
        // Nominal T remains on the solved slot for the real caller's checkcast;
        // substituting an implementation's Token here would split the vtable.
        return Some(solved);
    }
    let shape = crate::shape_projection::specialize_slot_shape_java_type(&solved, effective_return);
    let generic_value = matches!(&method.return_type, JavaType::Named { name, args }
        if args.is_empty()
            && (interface.type_params.contains(name) || method.type_params.contains(name)));
    if generic_value {
        // An escaping type parameter uses an owned generic value, not the
        // erased or borrowed view inferred from one implementation. Preserve
        // the solver's optionality while selecting that value's representation.
        let mut stored = crate::shape_projection::storage_shape_for_java_type(
            representations,
            shape.java_ty.clone(),
        );
        // Owning a generic result does not detach its Java allocation. These
        // qualifiers belong to the solved value domain, independently of the
        // borrow/view selected for a particular implementation's return.
        stored.native_allocation = shape.native_allocation;
        stored.nested_native_allocations = shape.nested_native_allocations.clone();
        if stored.java_ty == shape.java_ty {
            // Reprojection changes the Rust passing representation, not the
            // Java descriptor or its already-solved nested collection views.
            stored.retain_nominal_java_type(shape.nominal_java_type());
            stored.nested_collection_views = shape.nested_collection_views;
        }
        Some(stored)
    } else {
        Some(shape)
    }
}

fn trait_shape_with_declared_generic_contract(
    mut shape: RustSlotShape,
    declared: &JavaType,
) -> RustSlotShape {
    fn restore(actual: &JavaType, declared: &JavaType) -> Option<JavaType> {
        if let Some(actual_element) = crate::types::optional_element_type(actual) {
            return restore(&actual_element, declared).map(crate::types::optional_java_type);
        }
        let (
            JavaType::Named {
                name: actual_name,
                args: actual_args,
            },
            JavaType::Named {
                name: declared_name,
                args: declared_args,
            },
        ) = (actual, declared)
        else {
            return None;
        };
        (actual_args.is_empty()
            && !declared_args.is_empty()
            && crate::facts::external_type_name_matches(actual_name, declared_name))
        .then(|| declared.clone())
    }

    if let Some(restored) = restore(&shape.java_ty, declared) {
        // Signature solving may strengthen nullability, ownership, view, or
        // dispatch from implementations and call sites. Those are valid ABI
        // decisions, but Java erasure must not discard type arguments that
        // are explicit in the interface declaration: every implementation of
        // `Iterator<T>` still shares the same `T` contract.
        shape.java_ty = restored;
    }
    shape
}

pub(crate) fn trait_method_param_shape_plan(
    interface: &TypeDecl,
    interface_method: &MethodDecl,
    program: &Program,
    signatures: &SignaturePlan,
) -> Vec<RustSlotShape> {
    let interface_signature = signatures.required_method_signature(interface, interface_method);
    let mut param_shapes = interface_signature
        .params()
        .iter()
        .map(|param| param.shape().clone())
        .collect::<Vec<_>>();
    // A bounded Java method type parameter is still a reference value.  Keep
    // that aliasing contract in the Rust trait ABI instead of consuming the
    // generic value.  Unbounded method parameters retain their existing owned
    // ABI (which is also used by identity-style generic methods).
    for (index, param) in interface_method.params.iter().enumerate() {
        let JavaType::Named { name, args } = &param.ty else {
            continue;
        };
        if !args.is_empty() {
            continue;
        }
        let Some(type_param_index) = interface_method
            .type_params
            .iter()
            .position(|type_param| type_param == name)
        else {
            continue;
        };
        if interface_method
            .type_param_bounds
            .get(type_param_index)
            .is_some_and(Option::is_some)
            && let Some(shape) = param_shapes.get_mut(index)
        {
            shape.ownership = OwnershipShape::SharedBorrow;
        }
    }
    if interface.kind != TypeKind::Interface {
        return param_shapes;
    }
    for implementor in program
        .types
        .iter()
        .filter(|ty| type_implements_interface(program, ty, interface))
    {
        let Some((implementation_owner, implementation)) =
            implementing_method_candidates_in_hierarchy(implementor, interface_method, program)
                .into_iter()
                .find(|candidate| {
                    trait_impl_method_compatibility_error(interface_method, candidate.1).is_none()
                })
        else {
            continue;
        };
        let implementation_signature = signatures
            .method_signature(implementation_owner, implementation)
            .unwrap_or_else(|| {
                signatures.required_method_signature(implementation_owner, implementation)
            });
        for (index, implementation_param) in implementation_signature.params().iter().enumerate() {
            let Some(interface_shape) = param_shapes.get_mut(index) else {
                continue;
            };
            if trait_param_shape_should_widen_to_implementation(
                interface_shape,
                &implementation_param.shape(),
            ) {
                *interface_shape = implementation_param.shape().clone();
            } else if let Some(declared_param) = implementation.params.get(index)
                && trait_param_shape_should_widen_to_declared_source_param(
                    interface_shape,
                    declared_param,
                )
            {
                *interface_shape = RustSlotShape::for_storage(declared_param.ty.clone());
            }
        }
    }
    param_shapes
}

fn trait_shape_has_declared_java_type(shape: &RustSlotShape, declared: &JavaType) -> bool {
    shape.java_ty == *declared || shape.optional_element_type().as_ref() == Some(declared)
}

pub(crate) fn specialized_interface_method_param_shapes(
    interface: &TypeDecl,
    method: &MethodDecl,
    effective_params: Option<&[JavaType]>,
    program: &Program,
    signatures: &SignaturePlan,
) -> Vec<RustSlotShape> {
    let mut shapes = trait_method_param_shape_plan(interface, method, program, signatures);
    if let Some(effective_params) = effective_params {
        for (shape, effective) in shapes.iter_mut().zip(effective_params) {
            if !trait_shape_has_declared_java_type(shape, effective) {
                *shape = crate::shape_projection::specialize_slot_shape_java_type(shape, effective);
            }
        }
    }
    shapes
}

/// Final source-interface ABI for an exactly instantiated declaration. Both the
/// printed trait method and its implementation forwarding consume this plan.
/// Logical specialization remains separate for callers without final Reps.
fn final_instantiated_interface_method_param_shapes(
    interface: &TypeDecl,
    method: &MethodDecl,
    effective_params: Option<&[JavaType]>,
    program: &Program,
    signatures: &SignaturePlan,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Vec<RustSlotShape> {
    let mut shapes = specialized_interface_method_param_shapes(
        interface, method, effective_params, program, signatures,
    );
    let Some(effective_params) = effective_params else { return shapes; };
    let Some(owner_scope) = source_parameter_type_scope(program, interface) else { return shapes; };
    let mut scope = owner_scope.clone();
    scope.extend(method.type_params.iter().cloned());
    fn source_interface_matches(ty: &TypeDecl, name: &str, matches: &mut usize) {
        if ty.kind == TypeKind::Interface
            && ty.source_names.as_ref().is_some_and(|source| ty.name == name || source.canonical == name)
        { *matches += 1; }
        for member in &ty.members {
            if let Member::Type(child) = member { source_interface_matches(child, name, matches); }
        }
    }
    for ((shape, declared), effective) in shapes.iter_mut().zip(&method.params).zip(effective_params) {
        // This is an owner-binder substitution, never an unresolved method
        // binder or an arbitrary Concrete value that happens to share a name.
        let JavaType::Named { name: binder, args } = crate::types::without_nullable(&declared.ty) else { continue; };
        if !args.is_empty() || !owner_scope.contains(binder) || method.type_params.contains(binder)
            || declared.ty == *effective || !matches!(shape.dispatch, DispatchShape::Concrete)
        { continue; }
        let JavaType::Named { name, args } = crate::types::without_nullable(effective) else { continue; };
        if !args.is_empty() || scope.contains(name) { continue; }
        let mut matches = 0;
        for ty in &program.types { source_interface_matches(ty, name, &mut matches); }
        if matches != 1 { continue; }
        let mut effective_param = declared.clone();
        effective_param.ty = effective.clone();
        let projected = crate::lower::emitted_rewritten_source_param_shape(
            method, declared, &effective_param, &interface.name, shape, representations,
        );
        if !matches!(projected.dispatch,
            DispatchShape::ReferenceDynTrait { .. } | DispatchShape::BoxedDynTrait { .. })
        { continue; }
        // The physical projector owns dispatch/view selection. All solved
        // qualifiers and Java provenance stay on the original instantiated
        // slot, and its complete emitted ABI must already agree.
        let mut normalized = shape.clone();
        normalized.dispatch = projected.dispatch;
        normalized.view = projected.view;
        let render = |shape: &RustSlotShape| emit_type(
            &rust_type_for_slot_with_facts_and_representations(shape, facts, representations),
        );
        if render(shape) == render(&normalized) { *shape = normalized; }
    }
    shapes
}

fn trait_param_shape_should_widen_to_implementation(
    interface_shape: &RustSlotShape,
    implementation_shape: &RustSlotShape,
) -> bool {
    if implementation_shape
        .optional_element_type()
        .is_some_and(|element_ty| element_ty == interface_shape.java_ty)
    {
        return true;
    }
    if interface_shape.java_ty == implementation_shape.java_ty
        && matches!(interface_shape.dispatch, DispatchShape::Concrete)
        && matches!(
            implementation_shape.dispatch,
            DispatchShape::ClosedEnum { .. }
        )
    {
        return true;
    }
    if interface_shape.ownership != OwnershipShape::SharedBorrow
        || interface_shape.java_ty != implementation_shape.java_ty
    {
        return false;
    }
    if implementation_shape.ownership == OwnershipShape::Owned {
        return true;
    }
    implementation_shape.ownership == OwnershipShape::SharedBorrow
        && implementation_shape.view == ViewShape::DynTraitView
        && matches!(
            implementation_shape.dispatch,
            DispatchShape::DynTrait { .. } | DispatchShape::BoxedDynTrait { .. }
        )
}

fn trait_param_shape_should_widen_to_declared_source_param(
    interface_shape: &RustSlotShape,
    implementation_param: &crate::java_ir::Param,
) -> bool {
    interface_shape.ownership == OwnershipShape::SharedBorrow
        && interface_shape.java_ty == implementation_param.ty
        && !matches!(
            implementation_param.ty,
            JavaType::String | JavaType::Array(_) | JavaType::Primitive(_) | JavaType::Void
        )
        && crate::stdlib::java_collection_kind_for_type(&implementation_param.ty).is_none()
}

fn trait_return_shape_should_widen_to_implementation(
    interface_shape: &RustSlotShape,
    implementation_shape: &RustSlotShape,
) -> bool {
    if implementation_shape
        .optional_element_type()
        .is_some_and(|element_ty| element_ty == interface_shape.java_ty)
    {
        return true;
    }
    if interface_shape.java_ty == implementation_shape.java_ty
        && matches!(interface_shape.dispatch, DispatchShape::Concrete)
        && matches!(
            implementation_shape.dispatch,
            DispatchShape::ClosedEnum { .. }
        )
    {
        // The concrete implementation and the generated trait must name the
        // same Rust ABI. A source hierarchy carrier is not covariant metadata:
        // retaining the interface's stale Concrete tag renders the payload's
        // Rc/Arc storage type while the implementation returns the carrier.
        return true;
    }
    interface_shape.ownership == OwnershipShape::SharedBorrow
        && implementation_shape.ownership == OwnershipShape::Owned
        && interface_shape.java_ty == implementation_shape.java_ty
}

pub(crate) fn trait_method_receiver_plan(
    interface: &TypeDecl,
    interface_method: &MethodDecl,
    program: &Program,
    signatures: &SignaturePlan,
    representations: &RepresentationPlan,
) -> Option<ReceiverPlan> {
    if interface_method.modifiers.contains(&Modifier::Static) {
        return None;
    }
    if interface.kind == TypeKind::Interface
        && representations
            .source_interface_reference_sync(&interface.name)
            .is_some()
    {
        return Some(ReceiverPlan::Shared);
    }
    // Receiver capability is solved once for the whole batch. The signature
    // fixpoint joins override groups, generic interface implementations, and
    // equivalent qualified/nested owner aliases while deliberately widening
    // only the trait slot (not immutable concrete implementations). Repeating
    // those whole-program traversals during every trait emission is both
    // expensive and risks diverging from the call-site ABI.
    let _ = program;
    Some(
        signatures
            .required_method_signature(interface, interface_method)
            .receiver(),
    )
}

fn collect_type_decls_for_trait_receiver<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
    out.push(ty);
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_type_decls_for_trait_receiver(nested, out);
        }
    }
}

/// Concrete source methods implementing one interface slot, using the same
/// generic-erasure compatibility rule as trait emission. Signature solving
/// also consumes this relation so calls through interface-typed fields see
/// the exact receiver ABI the emitted trait will expose.
pub(crate) fn source_interface_method_implementations<'a>(
    interface: &'a TypeDecl,
    interface_method: &'a MethodDecl,
    program: &'a Program,
) -> Vec<(&'a TypeDecl, &'a MethodDecl)> {
    let mut types = Vec::new();
    for ty in &program.types {
        collect_type_decls_for_trait_receiver(ty, &mut types);
    }
    types
        .into_iter()
        .filter(|ty| {
            ty.kind == TypeKind::Class
                && implemented_interfaces_for_type(program, ty)
                    .iter()
                    .any(|implemented| {
                        crate::facts::external_type_name_matches(implemented, &interface.name)
                    })
        })
        .filter_map(|implementor| {
            let (return_type, param_types) =
                interface_method_types_in_target(program, implementor, interface, interface_method);
            let mut effective_contract = interface_method.clone();
            effective_contract.return_type = return_type;
            for (param, ty) in effective_contract.params.iter_mut().zip(param_types) {
                param.ty = ty;
            }
            implementing_method_candidates_in_hierarchy(implementor, interface_method, program)
                .into_iter()
                .find(|(owner, candidate)| {
                    let substitutions = crate::inherited_members::source_ancestor_type_arguments(
                        program,
                        implementor,
                        owner,
                    )
                    .unwrap_or_default();
                    let effective_candidate = crate::java_type_substitution::specialized_method(
                        candidate,
                        &substitutions,
                    );
                    match trait_impl_method_compatibility_error(
                        &effective_contract,
                        &effective_candidate,
                    ) {
                        None => true,
                        Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch) => {
                            interface_contract_return_refines(
                                program,
                                &effective_candidate.return_type,
                                &effective_contract.return_type,
                            )
                        }
                        _ => false,
                    }
                })
        })
        .collect()
}

/// The trait declaration's exception plan.
///
/// This used to join over every implementor with `|=`, re-doing the override
/// equalization the fallibility fixpoint already performs — a second store, and
/// the one 0010 is named for. That workaround was load-bearing only because
/// `override_groups_for_program` keyed its groups on the *Java* method name
/// while the plan is keyed on the Rust name, so the fixpoint's equalization
/// never matched. With the keys agreeing, the solved plan is authoritative and
/// this is a plain lookup.
pub(crate) fn trait_method_exception_plan(
    interface: &TypeDecl,
    interface_method: &MethodDecl,
    program: &Program,
    exceptions: &ProgramExceptionPlan,
) -> MethodExceptionPlan {
    let _ = program;
    exceptions.method_plan(interface, interface_method)
}

fn trait_method_return_type_with_exception_plan(
    method: &MethodDecl,
    signatures: &SignaturePlan,
    ty: &TypeDecl,
    facts: &FactSet,
    exceptions: MethodExceptionPlan,
    return_shape_override: Option<RustSlotShape>,
    representations: &RepresentationPlan,
) -> Option<RustType> {
    let return_shape = return_shape_override
        .or_else(|| {
            signatures
                .required_method_signature(ty, method)
                .return_shape()
                .cloned()
        })
        .map(|shape| trait_shape_with_declared_generic_contract(shape, &method.return_type));
    let rust_return = return_shape.as_ref().map(|shape| {
        crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            shape,
            facts,
            representations,
        )
    });
    if exceptions.wrap_returns_in_result() {
        Some(exception_result_type(rust_return.unwrap_or(RustType::Unit)))
    } else {
        rust_return
    }
}

fn dyn_trait_name_for(
    representations: &RepresentationPlan,
    interface_name: &str,
) -> Option<String> {
    match &representations
        .type_representation(interface_name)?
        .representation()
    {
        ObjectRepresentation::DynTrait { trait_name } => Some(trait_name.clone()),
        _ => None,
    }
}

fn implementing_method_candidates<'a>(
    ty: &'a TypeDecl,
    interface_method: &MethodDecl,
) -> Vec<&'a MethodDecl> {
    let candidates = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) if method.name == interface_method.name => Some(method),
            _ => None,
        })
        .collect();
    order_candidates_by_signature_identity(candidates, interface_method)
}

/// See the note on the `lower.rs` twin: candidates stay name-collected so a
/// differently-spelled parameter type cannot lose a real implementation, but the
/// exact signature match is tried first so an inherited overload cannot displace
/// an override ([0009](../claude_audits/done/0009-overload-identity-collapses-onto-rust-name.md)).
fn order_candidates_by_signature_identity<'a>(
    mut candidates: Vec<&'a MethodDecl>,
    interface_method: &MethodDecl,
) -> Vec<&'a MethodDecl> {
    let wanted = crate::java_signature::JavaCallableSlotKey::source_method(interface_method);
    candidates.sort_by_key(|candidate| {
        crate::java_signature::JavaCallableSlotKey::source_method(candidate) != wanted
    });
    candidates
}

fn select_compatible_interface_implementation<'a>(
    ty: &TypeDecl,
    contract: &MethodDecl,
    program: &Program,
    candidates: &[(&'a TypeDecl, &'a MethodDecl)],
    facts: Option<&FactSet>,
) -> Option<(&'a TypeDecl, &'a MethodDecl)> {
    candidates.iter().copied().find(|(owner, candidate)| {
        let substitutions =
            crate::inherited_members::source_ancestor_type_arguments(program, ty, owner)
                .unwrap_or_default();
        let candidate =
            crate::java_type_substitution::specialized_method(candidate, &substitutions);
        let error = trait_impl_method_compatibility_error_with_facts(contract, &candidate, facts);
        error.is_none()
            || (error == Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch)
                && interface_contract_return_refines(
                    program,
                    &candidate.return_type,
                    &contract.return_type,
                ))
    })
}

/// Use the concrete trait emitter's override/provider policy when certifying
/// allocation coordinates before final signatures have been solved.
pub(crate) fn selected_interface_implementation_with_facts<'a>(
    ty: &'a TypeDecl,
    contract: &MethodDecl,
    program: &'a Program,
    facts: &FactSet,
) -> Option<(&'a TypeDecl, &'a MethodDecl)> {
    let candidates = implementing_method_candidates_in_hierarchy(ty, contract, program);
    select_compatible_interface_implementation(ty, contract, program, &candidates, Some(facts))
}

pub(crate) fn selected_interface_implementation<'a>(
    ty: &'a TypeDecl,
    contract: &MethodDecl,
    program: &'a Program,
) -> Option<(&'a TypeDecl, &'a MethodDecl)> {
    let candidates = implementing_method_candidates_in_hierarchy(ty, contract, program);
    select_compatible_interface_implementation(ty, contract, program, &candidates, None)
}

pub(crate) fn implementing_method_candidates_in_hierarchy<'a>(
    ty: &'a TypeDecl,
    interface_method: &MethodDecl,
    program: &'a Program,
) -> Vec<(&'a TypeDecl, &'a MethodDecl)> {
    let direct_candidates = implementing_method_candidates(ty, interface_method);
    let mut seen_slots = direct_candidates
        .iter()
        .map(|method| crate::java_signature::JavaCallableSlotKey::source_method(method))
        .collect::<HashSet<_>>();
    let mut out = direct_candidates
        .into_iter()
        .map(|method| (ty, method))
        .collect::<Vec<_>>();
    if let Some(super_name) = ty.extends.as_deref()
        && let Some(super_ty) = find_type_decl_for_owner_context(program, &ty.name, super_name)
    {
        out.extend(
            implementing_method_candidates_in_hierarchy(super_ty, interface_method, program)
                .into_iter()
                .filter(|(_, method)| {
                    seen_slots.insert(crate::java_signature::JavaCallableSlotKey::source_method(
                        method,
                    ))
                }),
        );
    }
    for inherited in crate::inherited_members::inherited_instance_method_refs_for_type(ty, program)
    {
        let method = inherited.method();
        if inherited.declaring_ty().kind == TypeKind::Interface
            && method.body.is_some()
            && method.name == interface_method.name
            && seen_slots.insert(crate::java_signature::JavaCallableSlotKey::source_method(
                method,
            ))
        {
            out.push((inherited.declaring_ty(), method));
        }
    }
    out
}

fn type_implements_interface(program: &Program, ty: &TypeDecl, interface: &TypeDecl) -> bool {
    ty.kind == TypeKind::Class
        && implemented_interfaces_for_type(program, ty)
            .iter()
            .any(|implemented| implemented == &interface.name)
}

fn source_class_bounds_for_type<'a>(program: &'a Program, ty: &TypeDecl) -> Vec<&'a TypeDecl> {
    let mut seen = HashSet::new();
    source_type_param_bounds(program)
        .into_iter()
        .filter_map(|bound| {
            find_type_decl_for_owner_context(program, &bound.owner_name, &bound.bound_name)
        })
        .filter(|bound| {
            matches!(bound.kind, TypeKind::Class)
                && (bound.name == ty.name || source_type_extends(program, ty, &bound.name))
                && seen.insert(bound.name.clone())
        })
        .collect()
}

fn source_class_is_used_as_type_param_bound(program: &Program, type_name: &str) -> bool {
    source_type_param_bounds(program).into_iter().any(|bound| {
        find_type_decl_for_owner_context(program, &bound.owner_name, &bound.bound_name)
            .is_some_and(|ty| ty.name == type_name)
            || bound.bound_name == type_name
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SourceTypeParamBound {
    owner_name: String,
    bound_name: String,
}

fn source_type_param_bounds(program: &Program) -> Vec<SourceTypeParamBound> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for ty in &program.types {
        collect_source_type_param_bounds_in_type(program, ty, &mut seen, &mut out);
    }
    out
}

fn collect_source_type_param_bounds_in_type(
    program: &Program,
    ty: &TypeDecl,
    seen: &mut HashSet<SourceTypeParamBound>,
    out: &mut Vec<SourceTypeParamBound>,
) {
    collect_bound_names(
        &ty.name,
        &ty.type_param_bounds,
        &[&ty.type_params],
        seen,
        out,
    );
    for member in &ty.members {
        match member {
            Member::Method(method) => {
                let scope = [&ty.type_params[..], &method.type_params[..]];
                collect_bound_names(&ty.name, &method.type_param_bounds, &scope, seen, out);
                let capture_bounds =
                    crate::inherited_members::synthesized_source_wildcard_bounds_for_method(
                        method,
                        ty,
                        &[program],
                    );
                collect_bound_names(&ty.name, &capture_bounds, &scope, seen, out);
            }
            Member::Constructor(constructor) => collect_bound_names(
                &ty.name,
                &constructor.type_param_bounds,
                &[&ty.type_params, &constructor.type_params],
                seen,
                out,
            ),
            Member::Type(nested) => {
                collect_source_type_param_bounds_in_type(program, nested, seen, out)
            }
            _ => {}
        }
    }
}

fn collect_bound_names(
    owner_name: &str,
    bounds: &[Option<JavaType>],
    type_param_scopes: &[&[String]],
    seen: &mut HashSet<SourceTypeParamBound>,
    out: &mut Vec<SourceTypeParamBound>,
) {
    fn collect_one(
        owner_name: &str,
        bound: &JavaType,
        type_param_scopes: &[&[String]],
        seen: &mut HashSet<SourceTypeParamBound>,
        out: &mut Vec<SourceTypeParamBound>,
    ) {
        if let JavaType::Intersection(bounds) = bound {
            for bound in bounds {
                collect_one(owner_name, bound, type_param_scopes, seen, out);
            }
            return;
        }
        if let JavaType::Named { name, .. } = bound {
            if type_param_scopes.iter().any(|scope| scope.contains(name)) {
                return;
            }
            let bound = SourceTypeParamBound {
                owner_name: owner_name.to_string(),
                bound_name: name.clone(),
            };
            if seen.insert(bound.clone()) {
                out.push(bound);
            }
        }
    }
    for bound in bounds.iter().flatten() {
        collect_one(owner_name, bound, type_param_scopes, seen, out);
    }
}

fn source_type_extends(program: &Program, ty: &TypeDecl, target_name: &str) -> bool {
    let mut next = ty.extends.as_deref();
    let mut owner_name = ty.name.as_str();
    while let Some(name) = next {
        let erased_name = name.split('<').next().unwrap_or(name).trim();
        if erased_name == target_name {
            return true;
        }
        let Some(super_ty) = find_type_decl_for_owner_context(program, owner_name, erased_name)
        else {
            return false;
        };
        if super_ty.name == target_name {
            return true;
        }
        owner_name = &super_ty.name;
        next = super_ty.extends.as_deref();
    }
    false
}

#[cfg(test)]
fn find_type_decl<'a>(program: &'a Program, type_name: &str) -> Option<&'a TypeDecl> {
    if let Some(cached) = cached_type_decl_path(program, None, type_name) {
        return cached.and_then(|path| type_decl_at_path(program, &path));
    }
    let resolved = find_type_decl_uncached(program, type_name);
    cache_type_decl_path(program, None, type_name, resolved);
    resolved
}

#[cfg(test)]
fn find_type_decl_uncached<'a>(program: &'a Program, type_name: &str) -> Option<&'a TypeDecl> {
    #[cfg(test)]
    TYPE_DECL_LOOKUP_MISS_COUNT.with(|count| count.set(count.get() + 1));
    let mut matches = TypeDeclMatches::default();
    for ty in &program.types {
        collect_type_decl_matches(ty, type_name, program.package.as_deref(), &mut matches);
    }
    unique_type_decl(matches.exact)
        .or_else(|| unique_type_decl(matches.package_qualified_emitted_alias))
        .or_else(|| unique_type_decl(matches.source_qualified_alias))
        .or_else(|| unique_type_decl(matches.emitted_alias))
        .or_else(|| unique_type_decl(matches.simple))
}

fn find_type_decl_for_owner_context<'a>(
    program: &'a Program,
    owner_name: &str,
    type_name: &str,
) -> Option<&'a TypeDecl> {
    // Hierarchy edges and receiver types may include arguments. Declaration
    // lookup uses the erased name; callers retain the full type for the
    // existing ancestor-argument substitution pass. Normalize at this shared
    // boundary so interface discovery and method forwarding cannot disagree.
    let erased_name = type_name
        .contains('<')
        .then(|| match crate::parser::parse_hierarchy_type(type_name) {
            JavaType::Named { name, .. } => Some(name),
            _ => None,
        })
        .flatten();
    let type_name = erased_name.as_deref().unwrap_or(type_name);
    if let Some(cached) = cached_type_decl_path(program, Some(owner_name), type_name) {
        return cached.and_then(|path| type_decl_at_path(program, &path));
    }
    let resolved = find_type_decl_for_owner_context_uncached(program, owner_name, type_name);
    cache_type_decl_path(program, Some(owner_name), type_name, resolved);
    resolved
}

fn find_type_decl_for_owner_context_uncached<'a>(
    program: &'a Program,
    owner_name: &str,
    type_name: &str,
) -> Option<&'a TypeDecl> {
    #[cfg(test)]
    TYPE_DECL_LOOKUP_MISS_COUNT.with(|count| count.set(count.get() + 1));
    let mut matches = TypeDeclMatches::default();
    for ty in &program.types {
        collect_type_decl_matches(ty, type_name, program.package.as_deref(), &mut matches);
    }
    unique_type_decl(matches.exact)
        .or_else(|| unique_type_decl(matches.package_qualified_emitted_alias))
        .or_else(|| unique_type_decl(matches.source_qualified_alias))
        .or_else(|| unique_same_package_type_decl(matches.simple.as_slice(), owner_name))
        .or_else(|| unique_type_decl(matches.emitted_alias))
        .or_else(|| unique_type_decl(matches.simple))
}

/// `Some(None)` means a cached miss; `None` means that no lookup session is
/// active or this query has not been cached yet.
fn cached_type_decl_path(
    program: &Program,
    owner_name: Option<&str>,
    type_name: &str,
) -> Option<Option<TypeDeclPath>> {
    let address = program as *const Program as usize;
    TYPE_DECL_LOOKUP_SESSION.with(|slot| {
        let session = slot.borrow();
        let cache = session.as_ref()?.by_program_address.get(&address)?;
        match owner_name {
            Some(owner_name) => cache
                .owner_qualified
                .get(owner_name)?
                .get(type_name)
                .cloned(),
            None => cache.unqualified.get(type_name).cloned(),
        }
    })
}

fn cache_type_decl_path(
    program: &Program,
    owner_name: Option<&str>,
    type_name: &str,
    resolved: Option<&TypeDecl>,
) {
    let path = resolved.and_then(|resolved| type_decl_path(program, resolved));
    let address = program as *const Program as usize;
    TYPE_DECL_LOOKUP_SESSION.with(|slot| {
        let mut session = slot.borrow_mut();
        let Some(session) = session.as_mut() else {
            return;
        };
        let cache = session.by_program_address.entry(address).or_default();
        match owner_name {
            Some(owner_name) => {
                cache
                    .owner_qualified
                    .entry(owner_name.to_string())
                    .or_default()
                    .insert(type_name.to_string(), path);
            }
            None => {
                cache.unqualified.insert(type_name.to_string(), path);
            }
        }
    });
}

fn type_decl_path(program: &Program, target: &TypeDecl) -> Option<TypeDeclPath> {
    for (top_level, ty) in program.types.iter().enumerate() {
        let mut nested_members = Vec::new();
        if collect_type_decl_path(ty, target, &mut nested_members) {
            return Some(TypeDeclPath {
                top_level,
                nested_members,
            });
        }
    }
    None
}

fn collect_type_decl_path(
    current: &TypeDecl,
    target: &TypeDecl,
    nested_members: &mut Vec<usize>,
) -> bool {
    if std::ptr::eq(current, target) {
        return true;
    }
    for (member_index, member) in current.members.iter().enumerate() {
        let Member::Type(nested) = member else {
            continue;
        };
        nested_members.push(member_index);
        if collect_type_decl_path(nested, target, nested_members) {
            return true;
        }
        nested_members.pop();
    }
    false
}

fn type_decl_at_path<'a>(program: &'a Program, path: &TypeDeclPath) -> Option<&'a TypeDecl> {
    let mut current = program.types.get(path.top_level)?;
    for member_index in &path.nested_members {
        let Member::Type(nested) = current.members.get(*member_index)? else {
            return None;
        };
        current = nested;
    }
    Some(current)
}

#[derive(Default)]
struct TypeDeclMatches<'a> {
    exact: Vec<&'a TypeDecl>,
    package_qualified_emitted_alias: Vec<&'a TypeDecl>,
    source_qualified_alias: Vec<&'a TypeDecl>,
    emitted_alias: Vec<&'a TypeDecl>,
    simple: Vec<&'a TypeDecl>,
}

fn unique_type_decl(matches: Vec<&TypeDecl>) -> Option<&TypeDecl> {
    match matches.as_slice() {
        [ty] => Some(*ty),
        _ => None,
    }
}

fn unique_same_package_type_decl<'a>(
    matches: &[&'a TypeDecl],
    owner_name: &str,
) -> Option<&'a TypeDecl> {
    let owner_package = java_owner_package_prefix(owner_name)?;
    let mut same_package = matches
        .iter()
        .copied()
        .filter(|ty| java_owner_package_prefix(&ty.name) == Some(owner_package))
        .collect::<Vec<_>>();
    same_package.dedup_by(|left, right| left.name == right.name);
    unique_type_decl(same_package)
}

fn java_owner_package_prefix(name: &str) -> Option<&str> {
    name.rsplit_once('.').map(|(package, _)| package)
}

fn collect_type_decl_matches<'a>(
    ty: &'a TypeDecl,
    type_name: &str,
    package: Option<&str>,
    matches: &mut TypeDeclMatches<'a>,
) {
    let simple_name = ty.name.rsplit('.').next().unwrap_or(&ty.name);
    if ty.name == type_name {
        matches.exact.push(ty);
    } else if package.is_some_and(|package| {
        rust_name_for_java_named_type(&format!("{package}.{}", ty.name)) == type_name
    }) {
        matches.package_qualified_emitted_alias.push(ty);
    } else if ty
        .source_names
        .as_ref()
        .is_some_and(|names| names.canonical == type_name || names.binary == type_name)
        || package.is_some_and(|package| format!("{package}.{}", ty.name) == type_name)
    {
        matches.source_qualified_alias.push(ty);
    } else if rust_name_for_java_named_type(&ty.name) == type_name {
        matches.emitted_alias.push(ty);
    } else if simple_name == type_name || rust_name_for_java_named_type(simple_name) == type_name {
        matches.simple.push(ty);
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_type_decl_matches(nested, type_name, package, matches);
        }
    }
}

#[cfg(test)]
mod type_emission_tests {
    #[test]
    fn source_equals_selection_inherits_the_object_override_not_a_same_arity_overload() {
        let parsed = crate::parser::parse_java_source(
            "class Parent { public boolean equals(int n) { return false; } public boolean equals(Object other) { return true; } } class Child extends Parent {}",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let child = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Child")
            .unwrap();
        let (declaring, method) = super::source_hierarchy_equals_method(
            child,
            &resolved.program,
            &crate::facts::FactSet::default(),
        )
        .expect("the parsed inherited declaration is sufficient evidence");
        assert_eq!(declaring.name, "Parent");
        assert!(crate::semantic_analysis::method_overrides_object_equals(
            declaring,
            method,
            &resolved.program,
            &crate::facts::FactSet::default()
        ));
        assert!(
            matches!(&method.params[0].ty, crate::java_ir::JavaType::Named { name, .. } if name == "Object")
        );
    }

    #[test]
    fn selected_method_frames_include_root_and_rebase_direct_child_binders() {
        let parsed = crate::parser::parse_java_source(
            "class Root<T> { public int hashCode() { return 0; } } class Child<U> extends Root<U> { public int hashCode() { return 1; } }",
        );
        let root = &parsed.program.types[0];
        let method = root
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let frames = super::source_hierarchy_selected_method_frames(
            root,
            method,
            &["Root".into(), "Child".into()],
            &parsed.program,
        );
        assert_eq!(frames.len(), 2);
        for (declaring, _, bindings) in frames {
            let parameter = &declaring.type_params[0];
            assert_eq!(
                bindings.get(parameter),
                Some(&crate::java_ir::JavaType::Named {
                    name: "T".into(),
                    args: Vec::new(),
                })
            );
        }
    }

    #[test]
    fn generic_payload_lookup_accepts_the_carriers_base_variant_name() {
        let parsed =
            crate::parser::parse_java_source("class Root<T> {} class Child<U> extends Root<U> {}");
        let payloads = super::emitted_carrier_payload_types(&parsed.program, "Child");
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].type_params, ["U"]);
        assert_eq!(
            super::emitted_carrier_payload_types(&parsed.program, "Child<U>").len(),
            1
        );
    }

    #[test]
    fn runtime_class_metadata_does_not_depend_on_hash_protocol_availability() {
        let translated = crate::translate_source(include_str!(
            "../tests/fixtures/generic_reference_boundaries.java"
        ));
        assert!(!translated.diagnostics.has_errors());
        assert!(translated.rust.contains(
            "Self::BoundaryBaseBuilder(_, ..) => JavaClass::<()>::literal(\"BoundaryBaseBuilder\")"
        ));
        assert!(
            !translated
                .rust
                .contains("JavaHashCode for BoundaryBaseBuilderValue")
        );
    }

    #[test]
    fn generic_interface_implementation_matching_rejects_unrelated_same_arity_overload() {
        let parsed = crate::parser::parse_java_source(
            r#"
interface Picker<T> { T pick(T value); }
class Item {}
class Special extends Item {}
interface CovariantPicker<T> { Item select(T value); }
class Words implements Picker<String> {
    public Integer pick(Integer value) { return null; }
    public String pick(String value) { return value; }
}
class Items implements CovariantPicker<String> {
    public Special select(Integer value) { return null; }
    public Item select(String value) { return null; }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let interface = &resolved.program.types[0];
        let method = interface
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let implementations =
            super::source_interface_method_implementations(interface, method, &resolved.program);
        assert_eq!(implementations.len(), 1);
        assert_eq!(implementations[0].0.name, "Words");
        assert_eq!(
            implementations[0].1.params[0].ty,
            crate::java_ir::JavaType::String
        );
        let covariant_interface = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "CovariantPicker")
            .unwrap();
        let covariant_method = covariant_interface
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let implementations = super::source_interface_method_implementations(
            covariant_interface,
            covariant_method,
            &resolved.program,
        );
        assert_eq!(implementations.len(), 1);
        assert_eq!(
            implementations[0].1.params[0].ty,
            crate::java_ir::JavaType::String
        );
    }

    use super::{
        RepresentationTypeEmission, TraitImplMethodCompatibilityError,
        TraitImplMethodFallbackPolicy, TraitImplMethodMessagePolicy,
        adapt_covariant_trait_impl_return, interface_ancestor_instantiations,
        raw_type_item_for_with_facts, source_hierarchy_carrier_forwarding_method,
        source_hierarchy_carrier_item_for_type, source_hierarchy_carrier_receiver_plan,
        source_hierarchy_virtual_dispatch_trait_item_for_type,
        specialized_interface_abstract_contracts, trait_impl_emissions_for_type_with_facts,
        trait_impl_method_message_policy, trait_item_for_type_with_program,
        type_emission_for_program_with_facts_and_exceptions, type_emission_for_with_facts,
    };
    use crate::exception_plan::{MethodExceptionPlan, ProgramExceptionPlan};
    use crate::facts::{
        FactProvenance, FactSet, HierarchyOverride, HierarchyStrategy, TypeCapabilityOverride,
    };
    use crate::java_ir::{JavaType, Member};
    use crate::parser::parse_java_source;
    use crate::representation::{
        ObjectRepresentation, RepresentationPlan, RepresentationProvenance, TypeRepresentation,
        plan_representations,
    };
    use crate::resolve::resolve_program;
    use crate::semantic_analysis::analyze_program;
    use crate::signature::{ReceiverPlan, SignaturePlan, solve_signatures_with_facts};
    use crate::slot_shape::{DispatchShape, RustSlotShape};
    use crate::storage_strategy::TypeStorageFacts;
    use crate::usage::{analyze_usage, analyze_usage_with_facts};

    #[test]
    fn interface_destination_sync_capability_follows_native_ancestry_only() {
        let parsed = parse_java_source(
            r#"
import java.util.function.DoubleConsumer;
interface Plain { int value(); }
interface Child extends Plain, DoubleConsumer {}
interface Leaf extends Child {}
interface Local { int value(); }
class Roots { static DoubleConsumer callback; static Plain plain; }
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let mut facts = semantic.facts;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &resolved.program,
            &usage,
            &facts,
        );
        assert!(
            facts
                .storage_strategies
                .native_callback_requires_sync("DoubleConsumer")
        );
        let representations = RepresentationPlan::default();
        for name in ["Child", "Leaf"] {
            let interface = resolved
                .program
                .types
                .iter()
                .find(|ty| ty.name == name)
                .unwrap();
            assert!(super::source_interface_requires_sync(
                &resolved.program,
                interface,
                &facts
            ));
            assert!(super::source_interface_requires_send(
                &resolved.program,
                interface,
                &representations,
                &facts
            ));
        }
        for name in ["Plain", "Local"] {
            let interface = resolved
                .program
                .types
                .iter()
                .find(|ty| ty.name == name)
                .unwrap();
            assert!(!super::source_interface_requires_sync(
                &resolved.program,
                interface,
                &facts
            ));
            assert_eq!(
                super::source_interface_requires_send(
                    &resolved.program,
                    interface,
                    &representations,
                    &facts
                ),
                name == "Plain"
            );
        }
    }

    #[test]
    fn native_string_return_compatibility_confirms_resolved_factory_contract() {
        let parsed = parse_java_source(include_str!(
            "../tests/fixtures/FallibleCovariantFactoryProbe.java"
        ));
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let find = |name: &str| resolved.program.types.iter()
            .find(|ty| ty.name == name).unwrap();
        let product = find("Product");
        let text = find("TextProduct");
        let substitutions = super::interface_type_arguments_in_target(
            &resolved.program, text, product,
        ).unwrap();
        let bindings = product.type_params.iter().cloned()
            .zip(substitutions).collect();
        let contracts = super::specialized_interface_instance_contracts(
            &resolved.program, product, &bindings,
        );
        let contract = super::specialized_interface_contract_method(
            contracts.iter().find(|c| c.method.name == "value").unwrap(),
        );
        let implementation = text.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "value" => Some(method),
            _ => None,
        }).unwrap();
        assert!(matches!(&contract.return_type,JavaType::Named{name,args}if name=="java.lang.String"&&args.is_empty()),"{:?}",contract.return_type);
        assert_eq!(implementation.return_type,JavaType::String);
        // Record the pre-repair semantic mismatch, independently of Rust ABI
        // rendering. The valid original Java override must still be selected.
        assert_eq!(super::trait_impl_method_compatibility_error(&contract, implementation),
            Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch),
            "resolved return types: {:?} / {:?}", contract.return_type, implementation.return_type);
        assert!(crate::native_jdk_string::same_default_backend_owner(
            &contract.return_type, &implementation.return_type,
            &crate::effective_facts::EffectiveFacts::new(&resolved.facts),
        ));
        assert_eq!(super::trait_impl_method_compatibility_error_with_facts(
            &contract, implementation, Some(&resolved.facts)), None);
        let candidates = super::implementing_method_candidates_in_hierarchy(
            text, &contract, &resolved.program,
        );
        assert!(super::select_compatible_interface_implementation(
            text, &contract, &resolved.program, &candidates, Some(&resolved.facts),
        ).is_some());
    }

    #[test]
    fn native_string_return_compatibility_keeps_backend_and_parameter_guards() {
        let parsed = parse_java_source("interface Named { String name(); } class Text { public String name() { return \"text\"; } }");
        let method = |ty: &crate::java_ir::TypeDecl| ty.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "name" => Some(method.clone()),
            _ => None,
        }).unwrap();
        let implementation = method(&parsed.program.types[1]);
        let mut contract = method(&parsed.program.types[0]);
        contract.return_type = JavaType::Named { name: "java.lang.String".into(), args: vec![] };
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        fn check(expected: &crate::java_ir::MethodDecl, actual: &crate::java_ir::MethodDecl, facts: &crate::facts::FactSet) -> Option<TraitImplMethodCompatibilityError> { super::trait_impl_method_compatibility_error_with_facts(expected, actual, Some(facts)) }
        assert_eq!(check(&contract, &implementation, &facts), None);
        assert_eq!(check(&implementation, &contract, &facts), None);
        // Equivalence is not supplied to context-free semantic readers.
        assert_eq!(super::trait_impl_method_compatibility_error_with_facts(
            &contract, &implementation, None), Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch));
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(), rust_type_name: "ForeignString".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        assert_eq!(check(&contract, &implementation, &facts), Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch));
        let mut disabled = crate::stdlib::rust_stdlib_signature_facts();
        disabled.hierarchy_overrides.push(HierarchyOverride {
            type_name: "java.lang.String".into(), strategy: HierarchyStrategy::ErasedObject,
            provenance: FactProvenance::UserOverride,
        });
        assert_eq!(check(&contract, &implementation, &disabled), Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch));
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        for name in ["String", "source.String", "T"] {
            let mut source_contract = contract.clone();
            source_contract.return_type = JavaType::Named { name: name.into(), args: vec![] };
            assert_eq!(check(&source_contract, &implementation, &facts), Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch));
        }
        let mut wrong_arity = implementation.clone();
        let parameter = crate::parser::parse_java_source("class P { String name(int x) { return null; } }");
        wrong_arity.params = method(&parameter.program.types[0]).params;
        assert_eq!(check(&contract, &wrong_arity, &facts), Some(TraitImplMethodCompatibilityError::ParameterCountMismatch));
        let mut parameter_contract = contract.clone();
        parameter_contract.params = wrong_arity.params.clone();
        parameter_contract.params[0].ty = JavaType::String;
        assert_eq!(check(&parameter_contract, &wrong_arity, &facts), Some(TraitImplMethodCompatibilityError::ParameterTypeMismatch));
        parameter_contract.params[0].ty = wrong_arity.params[0].ty.clone();
        parameter_contract.params[0].is_varargs = !wrong_arity.params[0].is_varargs;
        assert_eq!(check(&parameter_contract, &wrong_arity, &facts), Some(TraitImplMethodCompatibilityError::ParameterTypeMismatch));
        let mut string_implementation = wrong_arity.clone();
        string_implementation.params[0].ty = JavaType::String;
        parameter_contract.params[0].ty = contract.return_type.clone();
        parameter_contract.params[0].is_varargs = false;
        assert_eq!(check(&parameter_contract, &string_implementation, &facts), None);
        assert_eq!(check(&parameter_contract, &string_implementation, &disabled), Some(TraitImplMethodCompatibilityError::ParameterTypeMismatch));
        assert_eq!(super::trait_impl_method_compatibility_error(&parameter_contract, &string_implementation),
            Some(TraitImplMethodCompatibilityError::ParameterTypeMismatch));
        parameter_contract.params[0].ty = JavaType::Named { name: "source.String".into(), args: vec![] };
        assert_eq!(check(&parameter_contract, &string_implementation, &facts), Some(TraitImplMethodCompatibilityError::ParameterTypeMismatch));
        let mut unrelated = implementation.clone();
        unrelated.return_type = JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
        assert_eq!(check(&contract, &unrelated, &facts), Some(TraitImplMethodCompatibilityError::ReturnTypeMismatch));
    }

    #[test]
    fn implementor_substitutions_reach_inherited_contracts_without_cloning_declarations() {
        let parsed = parse_java_source(
            "interface Parent<T> { T item(); <T> T echo(T value); } interface Child<T> extends Parent<T> {}",
        );
        let parent = &parsed.program.types[0];
        let child = &parsed.program.types[1];
        let substitutions = std::collections::HashMap::from([("T".to_string(), JavaType::String)]);
        let contracts =
            super::specialized_interface_instance_contracts(&parsed.program, child, &substitutions);
        assert_eq!(contracts.len(), 2);
        let item = contracts
            .iter()
            .find(|contract| contract.method.name == "item")
            .unwrap();
        assert_eq!(item.return_type, JavaType::String);
        assert!(std::ptr::eq(item.owner, parent));
        let echo = contracts
            .iter()
            .find(|contract| contract.method.name == "echo")
            .unwrap();
        let method_param = JavaType::Named {
            name: "T".to_string(),
            args: vec![],
        };
        assert_eq!(echo.return_type, method_param);
        assert_eq!(echo.param_types, vec![method_param]);
    }

    #[test]
    fn covariant_return_does_not_parameterize_a_non_generic_trait_declaration() {
        let parsed = parse_java_source(
            "interface BlockData {} class ConcreteBlockData implements BlockData {}",
        );
        let mut trait_shape = RustSlotShape::for_storage(JavaType::Named {
            name: "BlockData".to_string(),
            // Model a polluted solved use-site shape: declaration arity must
            // still decide whether the emitted trait path is parameterized.
            args: vec![JavaType::Named {
                name: "BlockData".to_string(),
                args: Vec::new(),
            }],
        });
        trait_shape.dispatch = DispatchShape::BoxedDynTrait {
            trait_name: "BlockData".to_string(),
        };
        let implementation_shape = Some(RustSlotShape::for_storage(JavaType::Named {
            name: "ConcreteBlockData".to_string(),
            args: Vec::new(),
        }));

        let rendered = adapt_covariant_trait_impl_return(
            "Self::make()".to_string(),
            Some(&trait_shape),
            &implementation_shape,
            MethodExceptionPlan::new(false),
            &FactSet::default(),
            &RepresentationPlan::default(),
            &parsed.program,
        );

        assert!(rendered.contains("Box<dyn BlockData>"), "{rendered}");
        assert!(!rendered.contains("BlockData<BlockData>"), "{rendered}");
    }

    #[test]
    fn hierarchy_carrier_field_accessor_uses_nested_carrier_representation() {
        let parsed = parse_java_source(
            r#"
class BlockOutputStream {}
class ParallelBlockOutputStream extends BlockOutputStream {}

class Serializer {
    BlockOutputStream stream;
    Serializer(BlockOutputStream stream) { this.stream = stream; }
}
class ParasiteSerializer extends Serializer {
    ParasiteSerializer(BlockOutputStream stream) { super(stream); }
}
class Use {
    BlockOutputStream anonymousOutput() {
        return new BlockOutputStream() {};
    }
    Serializer anonymousSerializer(BlockOutputStream stream) {
        return new Serializer(stream) {};
    }
    Serializer serializer(boolean parallel, BlockOutputStream stream) {
        return parallel ? new ParasiteSerializer(stream) : new Serializer(stream);
    }
    BlockOutputStream output(boolean parallel, BlockOutputStream stream) {
        return serializer(parallel, stream).stream;
    }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let serializer = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Serializer")
            .expect("serializer type");
        let rendered = source_hierarchy_carrier_item_for_type(
            &representations,
            serializer,
            &signatures,
            &semantic.facts,
            &ProgramExceptionPlan::default(),
            &resolved.program,
            None,
         &mut crate::runtime_support::FragmentBuilder::new(None))
        .expect("serializer hierarchy carrier");

        assert!(
            rendered.contains("pub fn stream(&self) -> Option<BlockOutputStreamValue>"),
            "{rendered}"
        );
        assert!(
            !rendered.contains("std::rc::Rc<BlockOutputStreamValue>"),
            "{rendered}"
        );
    }

    #[test]
    fn carrier_field_queries_distinguish_java_spelling_from_emitted_accessor() {
        let parsed =
            parse_java_source("class Child { int self; int self__; } class Leaf extends Child {}");
        let child = parsed
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Child")
            .unwrap();
        let escaped = super::source_hierarchy_carrier_field_access_name(
            child,
            super::SourceCarrierFieldName::Java("self"),
            &parsed.program,
        )
        .unwrap();
        let literal = super::source_hierarchy_carrier_field_access_name(
            child,
            super::SourceCarrierFieldName::Java("self__"),
            &parsed.program,
        )
        .unwrap();
        assert_ne!(
            escaped, literal,
            "distinct Java fields require distinct getters"
        );
        assert_eq!(
            super::source_hierarchy_carrier_field_access_name(
                child,
                super::SourceCarrierFieldName::Rust(&crate::java_naming::source_instance_field_rust_name(child, "self")),
                &parsed.program,
            ),
            Some(escaped.clone())
        );
        assert_eq!(
            super::source_hierarchy_carrier_field_access_name(
                child,
                super::SourceCarrierFieldName::Rust(&crate::java_naming::source_instance_field_rust_name(child, "self__")),
                &parsed.program,
            ),
            Some(literal.clone())
        );
    }

    #[test]
    fn hierarchy_carrier_field_accessor_escapes_keyword_storage_names() {
        let parsed = parse_java_source(
            r#"
class Base {
    String type;
}
class Child extends Base {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let mut representations = RepresentationPlan::default();
        representations.insert_test_type_representation(TypeRepresentation::new(
            "Base",
            ObjectRepresentation::SourceHierarchyCarrier {
                carrier_name: "BaseValue".to_string(),
                variants: vec!["Base".to_string(), "Child".to_string()],
            },
            RepresentationProvenance::ParsedSource,
            vec!["Child".to_string()],
        ));
        representations.insert_test_type_representation(TypeRepresentation::new(
            "Child",
            ObjectRepresentation::ConcreteStruct,
            RepresentationProvenance::ParsedSource,
            Vec::new(),
        ));
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let base = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .expect("base type");
        let rendered = source_hierarchy_carrier_item_for_type(
            &representations,
            base,
            &signatures,
            &semantic.facts,
            &ProgramExceptionPlan::default(),
            &resolved.program,
            None,
         &mut crate::runtime_support::FragmentBuilder::new(None))
        .expect("base hierarchy carrier");

        assert!(rendered.contains("pub fn r#type(&self)"), "{rendered}");
        assert!(rendered.contains("value.r#type"), "{rendered}");
        assert!(!rendered.contains("value.type"), "{rendered}");
    }

    #[test]
    fn nested_hierarchy_carrier_exposes_flattened_inherited_fields() {
        let parsed = parse_java_source(
            r#"
class Base {
    private String key;
    private String value;
}
class Mid extends Base {}
final class Leaf extends Mid {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let mut representations = RepresentationPlan::default();
        representations.insert_test_type_representation(TypeRepresentation::new(
            "Mid",
            ObjectRepresentation::SourceHierarchyCarrier {
                carrier_name: "MidValue".to_string(),
                variants: vec!["Mid".to_string(), "Leaf".to_string()],
            },
            RepresentationProvenance::ParsedSource,
            vec!["Leaf".to_string()],
        ));
        for type_name in ["Base", "Leaf"] {
            representations.insert_test_type_representation(TypeRepresentation::new(
                type_name,
                ObjectRepresentation::ConcreteStruct,
                RepresentationProvenance::ParsedSource,
                Vec::new(),
            ));
        }
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let mid = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Mid")
            .expect("mid type");
        let rendered = source_hierarchy_carrier_item_for_type(
            &representations,
            mid,
            &signatures,
            &semantic.facts,
            &ProgramExceptionPlan::default(),
            &resolved.program,
            None,
         &mut crate::runtime_support::FragmentBuilder::new(None))
        .expect("mid hierarchy carrier");

        assert!(
            rendered.contains("pub fn key(&self) -> Option<JavaString>")
                && rendered.contains("pub fn value(&self) -> Option<JavaString>"),
            "{rendered}"
        );
        assert!(
            rendered.contains("Self::Mid(value, ..) => std::clone::Clone::clone(&value.key)")
                && rendered
                    .contains("Self::Leaf(value, ..) => std::clone::Clone::clone(&value.key)"),
            "{rendered}"
        );
    }

    #[test]
    fn ancestor_instantiations_compose_type_arguments_across_interface_edges() {
        let parsed = parse_java_source(
            r#"
interface Source<T> { T value(); }
interface Relay<U> extends Source<U> {}
interface Joined extends Relay<String> {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let joined = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Joined")
            .unwrap();
        let ancestors = interface_ancestor_instantiations(&resolved.program, joined);
        assert_eq!(ancestors.len(), 2);
        assert_eq!(ancestors[0].interface.name, "Relay");
        assert_eq!(ancestors[0].args, vec![JavaType::String]);
        assert_eq!(ancestors[1].interface.name, "Source");
        assert_eq!(ancestors[1].args, vec![JavaType::String]);
    }

    #[test]
    fn inherited_generic_contracts_substitute_type_arguments_through_interface_chain() {
        let parsed = parse_java_source(
            r#"
interface Source<T> { T value(); T echo(T input); }
interface Relay<U> extends Source<U> {}
interface Named { String value(); }
interface Joined extends Relay<String>, Named {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        for (name, type_param) in [("Source", "T"), ("Relay", "U")] {
            let interface = resolved
                .program
                .types
                .iter()
                .find(|ty| ty.name == name)
                .unwrap();
            let rendered = trait_item_for_type_with_program(
                interface,
                &interface.name,
                &resolved.program,
                &signatures,
                &semantic.facts,
                &ProgramExceptionPlan::default(),
                &representations,
                false,
            );
            assert!(
                rendered.contains(&format!("pub trait {name}<{type_param}>")),
                "{rendered}"
            );
            assert!(
                rendered.contains(&format!("fn value(&self) -> {type_param};")),
                "{rendered}"
            );
            assert!(
                rendered.contains(&format!(
                    "fn echo(&self, input: {type_param}) -> {type_param};"
                )),
                "{rendered}"
            );
            assert!(
                rendered.contains(&format!("impl<{type_param}: 'static, __JavaShared:")),
                "{rendered}"
            );
        }
        let source_ty = JavaType::Named {
            name: "Source".to_string(),
            args: vec![JavaType::String],
        };
        let mut source_slot = crate::slot_shape::RustSlotShape::for_storage(source_ty);
        source_slot.view = crate::slot_shape::ViewShape::DynTraitView;
        source_slot.dispatch = crate::slot_shape::DispatchShape::BoxedDynTrait {
            trait_name: "Source".to_string(),
        };
        assert_eq!(
            crate::emit::emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    &source_slot,
                    &semantic.facts,
                    &representations,
                )
            ),
            "Box<dyn Source<JavaString>>"
        );
        let joined = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Joined")
            .unwrap();
        let contracts = specialized_interface_abstract_contracts(&resolved.program, joined);
        assert_eq!(contracts.len(), 2);
        let value = contracts
            .iter()
            .find(|contract| contract.method.name == "value")
            .unwrap();
        assert_eq!(value.return_type, JavaType::String);
        let echo = contracts
            .iter()
            .find(|contract| contract.method.name == "echo")
            .unwrap();
        assert_eq!(echo.return_type, JavaType::String);
        assert_eq!(echo.param_types, vec![JavaType::String]);

        let rendered = trait_item_for_type_with_program(
            joined,
            &joined.name,
            &resolved.program,
            &signatures,
            &semantic.facts,
            &ProgramExceptionPlan::default(),
            &representations,
            false,
        );
        assert!(
            rendered.contains("fn value(&self) -> JavaString;"),
            "{rendered}"
        );
        assert!(
            rendered.contains("fn echo(&self, input: JavaString) -> JavaString;"),
            "{rendered}"
        );
        assert!(
            rendered.contains("impl Source<JavaString> for __JavaInterfaceUpcastJoinedToSource"),
            "{rendered}"
        );
        assert!(
            rendered.contains("impl Relay<JavaString> for __JavaInterfaceUpcastJoinedToRelay"),
            "{rendered}"
        );
    }

    #[test]
    fn interface_upcast_wrapper_forwards_mutable_parent_contract() {
        let parsed = parse_java_source(
            r#"
interface Parent { void mutate(); }
interface Child extends Parent {}
class Implementation implements Child {
    int value;
    public void mutate() { value++; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let child = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Child")
            .unwrap();

        let rendered = trait_item_for_type_with_program(
            child,
            &child.name,
            &resolved.program,
            &signatures,
            &semantic.facts,
            &ProgramExceptionPlan::default(),
            &representations,
            false,
        );

        assert!(
            rendered.contains("impl Parent for __JavaInterfaceUpcastChildToParent"),
            "{rendered}"
        );
        assert!(
            rendered.contains("fn mutate(&mut self)") && rendered.contains("(*self.0).mutate()"),
            "{rendered}"
        );
    }

    #[test]
    fn colliding_parent_contracts_choose_covariant_return_in_either_order() {
        let parsed = parse_java_source(
            r#"
interface General { Object value(); }
interface Specific { String value(); }
interface GeneralFirst extends General, Specific {}
interface SpecificFirst extends Specific, General {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        for name in ["GeneralFirst", "SpecificFirst"] {
            let combined = resolved
                .program
                .types
                .iter()
                .find(|ty| ty.name == name)
                .unwrap();
            let contracts = specialized_interface_abstract_contracts(&resolved.program, combined);
            assert_eq!(contracts.len(), 1, "{name}");
            assert_eq!(contracts[0].return_type, JavaType::String, "{name}");
        }
    }

    #[test]
    fn source_hierarchy_carrier_forwards_parameterized_instance_methods() {
        let parsed = parse_java_source("class Base { int value(int input) { return input; } }");
        let method = parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .expect("base method");

        let rendered = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Base".to_string()],
            &crate::representation::RepresentationPlan::default(),
            &FactSet::default(),
            &SignaturePlan::default(),
            MethodExceptionPlan::new(false),
            &parsed.program.types[0],
            method,
            &parsed.program,
            &SignaturePlan::default(),
            None,
            false,
        )
        .expect("instance method forwards");

        assert!(
            rendered.contains("pub fn value(&self, input: i32) -> i32"),
            "{rendered}"
        );
        assert!(
            rendered.contains(
                "Self::Base(__java_carrier_payload, ..) => __java_carrier_payload.value(input)"
            ),
            "{rendered}"
        );
    }

    #[test]
    fn source_hierarchy_display_keeps_the_owning_header_for_virtual_text() {
        use crate::storage_strategy::Escape;
        let parsed = parse_java_source(
            "class Base { public String toString() { return super.toString(); } } class Child extends Base {}",
        );
        let base = &parsed.program.types[0];
        for mutable in [false, true] {
            for sync in [false, true] {
                let storage = TypeStorageFacts::default()
                    .with_escape(Escape::Stored)
                    .with_mutated(mutable)
                    .with_static_reachable(sync);
                let mut plan = plan_representations(&parsed.program, &FactSet::default());
                // This is a carrier-consumer contract test, not storage
                // inference: install each intended solved placement in the
                // plan actually consumed by the emitter. Input FactSet
                // storage alone is recomputed by plan_representations.
                for owner in ["Base", "Child"] {
                    plan.insert_test_storage_facts(owner, storage.clone());
                    assert_eq!(plan.storage_placement_for(owner), storage.placement());
                }
                let rendered = super::source_hierarchy_carrier_display_impl(
                    "BaseValue", &["Base".into(), "Child".into()],
                    &plan, base, &parsed.program, false, false,
                );
                for variant in ["Base", "Child"] {
                    assert!(rendered.contains(&format!(
                        "{}: JavaObjectDisplay", storage.placement().wrap(variant.into())
                    )), "{rendered}");
                    assert!(rendered.contains(&format!(
                        "Self::{variant}(value, ..) => java_native_format_text(f, &java_erased_display_unwrap(JavaObjectDisplay::java_object_display_result(value)))"
                    )), "{rendered}");
                }
                assert!(!rendered.contains("value.borrow()") && !rendered.contains("value.lock()")
                    && !rendered.contains("Display::fmt(&**value"), "{rendered}");
            }
        }
    }

    #[test]
    fn source_hierarchy_carrier_qualifies_java_to_string_on_shared_payload() {
        let parsed = parse_java_source(
            r#"
class Base {
    public String toString() { return "base"; }
}
class Use {
    boolean same(Base value) {
        Base alias = value;
        return alias == value;
    }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        assert!(representations.storage_placement_for("Base").shared());
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let base = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .expect("base type");
        let to_string = base
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "toString" => Some(method),
                _ => None,
            })
            .expect("toString method");

        let rendered = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Base".to_string()],
            &representations,
            &semantic.facts,
            &signatures,
            MethodExceptionPlan::new(false),
            base,
            to_string,
            &resolved.program,
            &signatures,
            None,
            false,
        )
        .expect("carrier method");

        assert!(
            rendered.contains(
                "Self::Base(__java_carrier_payload, ..) => Base::to_string_with_outer(std::clone::Clone::clone(__java_carrier_payload))"
            ),
            "{rendered}"
        );
    }

    #[test]
    fn source_hierarchy_carrier_reuses_payload_overload_qualified_name() {
        let mut parsed = parse_java_source(
            r#"
class Base { void compute(int input) {} }
class Child extends Base { void compute(int input) {} }
"#,
        );
        let owner = &parsed.program.types[0];
        let root_method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method.clone()),
                _ => None,
            })
            .expect("base method");
        let child = parsed
            .program
            .types
            .iter_mut()
            .find(|ty| ty.name == "Child")
            .expect("child type");
        let child_method = child
            .members
            .iter_mut()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .expect("child method");
        child_method.rust_name = Some("compute_int".to_string());
        let owner = parsed.program.types[0].clone();

        let rendered = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Base".to_string(), "Child".to_string()],
            &crate::representation::RepresentationPlan::default(),
            &FactSet::default(),
            &SignaturePlan::default(),
            MethodExceptionPlan::new(false),
            &owner,
            &root_method,
            &parsed.program,
            &SignaturePlan::default(),
            None,
            false,
        )
        .expect("instance method forwards");

        assert!(
            rendered.contains("pub fn compute_int(&self, input: i32)")
                && rendered.contains(
                    "Self::Base(__java_carrier_payload, ..) => __java_carrier_payload.compute(input)"
                )
                && rendered.contains(
                    "Self::Child(__java_carrier_payload, ..) => __java_carrier_payload.compute_int(input)"
                ),
            "{rendered}"
        );
    }

    #[test]
    fn source_hierarchy_carrier_matches_generic_super_slot_after_substitution() {
        let mut parsed = parse_java_source(
            r#"
class Base<T> { void write(T value) {} }
class Child extends Base<String> { void write(String value) {} }
"#,
        );
        let child_method = parsed.program.types[1]
            .members
            .iter_mut()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .expect("child method");
        child_method.rust_name = Some("write_string".to_string());
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let owner = &resolved.program.types[0];
        let root_method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .expect("base method");

        let rendered = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Base".to_string(), "Child".to_string()],
            &representations,
            &semantic.facts,
            &signatures,
            MethodExceptionPlan::new(false),
            owner,
            root_method,
            &resolved.program,
            &signatures,
            None,
            false,
        )
        .expect("instance method forwards");

        assert!(
            rendered.contains("Self::Child(__java_carrier_payload, ..)")
                && rendered.contains(
                    "write(&*(Box::new(value) as Box<dyn std::any::Any>).downcast::<JavaString>()"
                ),
            "{rendered}"
        );
    }

    #[test]
    fn source_hierarchy_carrier_reuses_method_type_parameter_bounds() {
        let parsed = parse_java_source(
            r#"
class Observation {}
class Base {
    <O extends Observation> void consume(O value) {
        value.toString();
        value.toString();
    }
}
"#,
        );
        let owner = parsed
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .expect("base type");
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "consume" => Some(method),
                _ => None,
            })
            .expect("generic method");

        let rendered = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Base".to_string()],
            &crate::representation::RepresentationPlan::default(),
            &FactSet::default(),
            &SignaturePlan::default(),
            MethodExceptionPlan::new(false),
            owner,
            method,
            &parsed.program,
            &SignaturePlan::default(),
            None,
            false,
        )
        .expect("carrier method");

        assert!(
            rendered.contains("pub fn consume<O: ObservationBound + Clone>(&self, value: O)"),
            "{rendered}"
        );

        let mut erased_summary_method = method.clone();
        erased_summary_method.type_param_bounds = vec![None];
        erased_summary_method.body = None;
        let rendered_from_erased_summary = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Base".to_string()],
            &crate::representation::RepresentationPlan::default(),
            &FactSet::default(),
            &SignaturePlan::default(),
            MethodExceptionPlan::new(false),
            owner,
            &erased_summary_method,
            &parsed.program,
            &SignaturePlan::default(),
            None,
            false,
        )
        .expect("carrier method from erased summary");
        assert!(
            rendered_from_erased_summary
                .contains("pub fn consume<O: ObservationBound + Clone>(&self, value: O)"),
            "{rendered_from_erased_summary}"
        );

        // Focused-package analysis may keep the short emitted declaration as
        // a bodyless summary while the package-qualified copy retains the
        // source bound.  Both erase to the same carrier variant.
        let mut support = parsed.program.clone();
        let base_index = support
            .types
            .iter()
            .position(|ty| ty.name == "Base")
            .expect("base index");
        let qualified_base = support.types[base_index].clone();
        if let Some(Member::Method(summary_method)) = support.types[base_index]
            .members
            .iter_mut()
            .find(|member| matches!(member, Member::Method(method) if method.name == "consume"))
        {
            summary_method.type_param_bounds = vec![None];
            summary_method.body = None;
        }
        support.types.push(qualified_base);
        let summary_owner = &support.types[base_index];
        let summary_method = summary_owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "consume" => Some(method),
                _ => None,
            })
            .expect("summary method");
        let rendered_from_duplicate_summary = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Base".to_string()],
            &crate::representation::RepresentationPlan::default(),
            &FactSet::default(),
            &SignaturePlan::default(),
            MethodExceptionPlan::new(false),
            summary_owner,
            summary_method,
            &support,
            &SignaturePlan::default(),
            None,
            false,
        )
        .expect("carrier method from duplicate summary");
        assert!(
            rendered_from_duplicate_summary
                .contains("pub fn consume<O: ObservationBound + Clone>(&self, value: O)"),
            "{rendered_from_duplicate_summary}"
        );
    }

    #[test]
    fn source_hierarchy_carrier_joins_clone_bounds_from_every_payload() {
        let parsed = parse_java_source(
            r#"
import java.util.List;

abstract class Base {
    abstract <T> T select(List<T> values);
}
class CloneUsingChild extends Base {
    <T> T select(List<T> values) { return values.get(0); }
}
class PlainChild extends Base {
    <T> T select(List<T> values) { return null; }
}
"#,
        );
        let owner = parsed
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .expect("base type");
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "select" => Some(method),
                _ => None,
            })
            .expect("generic method");

        // Keep the non-cloning payload last. The old winner-takes-all policy
        // selected this body and lost the Clone obligation required by the
        // other match arm.
        let rendered = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["CloneUsingChild".to_string(), "PlainChild".to_string()],
            &crate::representation::RepresentationPlan::default(),
            &FactSet::default(),
            &SignaturePlan::default(),
            MethodExceptionPlan::new(false),
            owner,
            method,
            &parsed.program,
            &SignaturePlan::default(),
            None,
            false,
        )
        .expect("carrier method");

        assert!(rendered.contains("pub fn select<T: Clone>"), "{rendered}");
    }

    #[test]
    fn source_hierarchy_carrier_joins_mutable_concrete_override_receiver() {
        let parsed = parse_java_source(
            r#"
abstract class Base {
    abstract int poll();
}
class Child extends Base {
    int count;
    int poll() { return count++; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let base = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .unwrap();
        let poll = base
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "poll" => Some(method),
                _ => None,
            })
            .unwrap();

        assert_eq!(
            source_hierarchy_carrier_receiver_plan(
                &["Child".to_string()],
                base,
                poll,
                &representations,
                &resolved.program,
                &SignaturePlan::default(),
                &signatures,
            ),
            ReceiverPlan::Mutable
        );
    }

    #[test]
    fn all_handle_source_hierarchy_carrier_forwards_mutation_through_shared_receiver() {
        let parsed = parse_java_source(
            r#"
class Base {
    int count;
    void bump() { count++; }
}
class Child extends Base {
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let mut representations = RepresentationPlan::default();
        representations.insert_test_type_representation(TypeRepresentation::new(
            "Base",
            ObjectRepresentation::SourceHierarchyCarrier {
                carrier_name: "BaseValue".to_string(),
                variants: vec!["Base".to_string(), "Child".to_string()],
            },
            RepresentationProvenance::ParsedSource,
            vec!["Child".to_string()],
        ));
        representations.insert_test_type_representation(TypeRepresentation::new(
            "Child",
            ObjectRepresentation::ConcreteStruct,
            RepresentationProvenance::ParsedSource,
            Vec::new(),
        ));
        for type_name in ["Base", "Child"] {
            representations.insert_test_storage_facts(
                type_name,
                TypeStorageFacts::default()
                    .with_locally_aliased(true)
                    .with_mutated(true),
            );
        }
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let base = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .unwrap();
        let bump = base
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "bump" => Some(method),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            signatures.method_receiver(base, bump),
            Some(ReceiverPlan::Mutable)
        );

        let rendered = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Base".to_string(), "Child".to_string()],
            &representations,
            &semantic.facts,
            &signatures,
            MethodExceptionPlan::new(false),
            base,
            bump,
            &resolved.program,
            &signatures,
            None,
            false,
        )
        .expect("carrier bump forwarder");

        assert!(rendered.contains("pub fn bump(&self)"), "{rendered}");
        assert!(rendered.contains("bump_with_outer"), "{rendered}");
    }

    #[test]
    fn source_hierarchy_carrier_uses_the_payloads_post_solver_shared_param_abi() {
        let parsed = parse_java_source(
            r#"
class Record {
    int value;
}
abstract class Base {
    abstract int compare(Record record);
    int score(Record record) { return record.value; }
}
class Left extends Base {
    int compare(Record record) { record.value = 1; return score(record); }
}
class Right extends Base {
    int compare(Record record) { return score(record); }
}
class Use {
    int run(Base base, Record record) {
        Record alias = record;
        alias.value = 2;
        return base.compare(record);
    }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = resolved.facts.clone();
        facts.hierarchy_overrides.push(HierarchyOverride {
            type_name: "Base".to_string(),
            strategy: HierarchyStrategy::ClosedEnum {
                enum_name: "BaseValue".to_string(),
                variants: vec!["Left".to_string(), "Right".to_string()],
            },
            provenance: FactProvenance::UserOverride,
        });
        let semantic = analyze_program(&resolved.program, &resolved.facts, &facts);
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let base = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .expect("base type");
        let compare = base
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "compare" => Some(method),
                _ => None,
            })
            .expect("compare method");

        let rendered = source_hierarchy_carrier_forwarding_method(
            "BaseValue",
            &["Left".to_string(), "Right".to_string()],
            &representations,
            &semantic.facts,
            &signatures,
            MethodExceptionPlan::new(false),
            base,
            compare,
            &resolved.program,
            &signatures,
            None,
            false,
        )
        .expect("carrier method");

        assert!(
            rendered.contains(
                "pub fn compare(&self, record: std::rc::Rc<std::cell::RefCell<Record>>) -> i32"
            ),
            "{rendered}"
        );
        assert!(
            rendered.contains("__java_carrier_payload.compare(record)"),
            "{rendered}"
        );
    }

    #[test]
    fn source_hierarchy_carrier_does_not_forward_private_methods() {
        let parsed =
            parse_java_source("class Base { private int helper(int input) { return input; } }");
        let method = parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .expect("private method");

        assert!(
            source_hierarchy_carrier_forwarding_method(
                "BaseValue",
                &["Base".to_string()],
                &crate::representation::RepresentationPlan::default(),
                &FactSet::default(),
                &SignaturePlan::default(),
                MethodExceptionPlan::new(false),
                &parsed.program.types[0],
                method,
                &parsed.program,
                &SignaturePlan::default(),
                None,
                false,
            )
            .is_none()
        );
    }

    #[test]
    fn source_class_type_parameter_bound_does_not_expose_private_methods() {
        let generated = crate::translate_source(
            r#"
            class Base {
                private int hidden(int value) { return value; }
                public int visible(int value) { return hidden(value); }
            }
            class Use<T extends Base> {
                int apply(T value) { return value.visible(7); }
            }
            "#,
        )
        .rust;
        let bound_trait = generated
            .split("pub trait BaseBound")
            .nth(1)
            .and_then(|tail| tail.split("}\n").next())
            .expect("source class bound trait should be emitted");

        assert!(bound_trait.contains("fn visible("), "{generated}");
        assert!(
            !bound_trait.contains("fn hidden("),
            "private methods are statically bound and cannot be trait requirements: {generated}"
        );
    }

    #[test]
    fn bounded_source_type_parameter_nested_calls_use_bound_trait_dispatch() {
        let generated = crate::translate_source(
            r#"
            class Base {
                private Base peer;
                private int value;
                Base(Base peer, int value) { this.peer = peer; this.value = value; }
                public int getValue() { return value; }
                public void setValue(int value) { this.value = value; }
            }
            class Use<T extends Base> {
                boolean same(T left, T right) {
                    return left.getValue() == right.getValue();
                }
            }
            "#,
        )
        .rust;
        let use_impl = generated
            .split("impl<T: BaseBound")
            .nth(1)
            .expect("generic Use implementation should be emitted");

        assert!(use_impl.contains("left.get_value()"), "{generated}");
        assert!(use_impl.contains("right.get_value()"), "{generated}");
        assert!(
            !use_impl.contains("Base::get_value_with_outer"),
            "bounded generic receivers must not use a concrete carrier ABI: {generated}"
        );
    }

    #[test]
    fn anonymous_class_base_emits_object_safe_parameterized_dispatch_surface() {
        let parsed = parse_java_source(
            "class Base { int value(int input) { return input; } } class Use { Base make() { return new Base() {}; } }",
        );
        let facts = FactSet::default();
        let plan = plan_representations(&parsed.program, &facts);
        let base = parsed
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .expect("base type");

        let rendered = source_hierarchy_virtual_dispatch_trait_item_for_type(
            &plan,
            base,
            &SignaturePlan::default(),
            &facts,
            &ProgramExceptionPlan::default(),
            &parsed.program,
            None,
        )
        .expect("anonymous base gets a dispatch surface");
        assert!(
            rendered.contains("pub trait BaseAnonymousDispatchClone"),
            "{rendered}"
        );
        assert!(
            rendered.contains("impl Clone for Box<dyn BaseAnonymousDispatch>"),
            "{rendered}"
        );
        assert!(
            rendered.contains(
                "pub trait BaseAnonymousDispatch: BaseAnonymousDispatchClone + std::fmt::Display"
            ),
            "{rendered}"
        );
        assert!(
            rendered.contains("fn value(&self, input: i32) -> i32;"),
            "{rendered}"
        );
    }

    #[test]
    fn anonymous_carrier_dispatch_includes_same_source_superclass_method() {
        let parsed = parse_java_source(
            "class Parent { int inherited(int value) { return value; } } class Base extends Parent {} class Use { Base make() { return new Base() {}; } }",
        );
        let facts = FactSet::default();
        let plan = plan_representations(&parsed.program, &facts);
        let base = parsed
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Base")
            .expect("base type");
        let inherited = crate::inherited_members::inherited_instance_method_refs_for_type(
            base,
            &parsed.program,
        );
        assert!(
            inherited
                .iter()
                .any(|method| method.method().name == "inherited"),
            "{inherited:?}"
        );
        let rendered = source_hierarchy_virtual_dispatch_trait_item_for_type(
            &plan,
            base,
            &SignaturePlan::default(),
            &facts,
            &ProgramExceptionPlan::default(),
            &parsed.program,
            None,
        )
        .expect("anonymous base gets a dispatch surface");
        assert!(
            rendered.contains("fn inherited(&self, value: i32) -> i32;"),
            "{rendered}"
        );
    }

    #[test]
    fn raw_type_item_bridge_is_test_only_projection_of_type_emission() {
        let parsed = parse_java_source(
            r#"
interface Expr {}
class Add implements Expr {}
class Num implements Expr {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = FactSet::default();
        facts.hierarchy_overrides.push(HierarchyOverride {
            type_name: "Expr".to_string(),
            strategy: HierarchyStrategy::ClosedEnum {
                enum_name: "ExprValue".to_string(),
                variants: vec!["Add".to_string(), "Num".to_string()],
            },
            provenance: FactProvenance::UserOverride,
        });

        let representations = plan_representations(&resolved.program, &facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &analyze_usage(&resolved.program),
            &facts,
        );
        let expr_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Expr")
            .unwrap();
        let add_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Add")
            .unwrap();

        let expected =
            "#[derive(Clone, PartialEq)]\npub enum ExprValue {\n    Add(Add),\n    Num(Num),\n}"
                .to_string();
        assert_eq!(
            type_emission_for_with_facts(&representations, expr_ty, &signatures, &facts),
            RepresentationTypeEmission::RawRustItem(expected.clone())
        );
        assert_eq!(
            raw_type_item_for_with_facts(&representations, expr_ty, &signatures, &facts),
            Some(expected)
        );
        assert_eq!(
            raw_type_item_for_with_facts(&representations, add_ty, &signatures, &facts),
            None
        );
    }

    #[test]
    fn representation_lowering_owns_non_struct_type_emission() {
        let parsed = parse_java_source(
            r#"
interface Expr {}
class Add implements Expr {}
class Num implements Expr {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = FactSet::default();
        facts.hierarchy_overrides.push(HierarchyOverride {
            type_name: "Expr".to_string(),
            strategy: HierarchyStrategy::ClosedEnum {
                enum_name: "ExprValue".to_string(),
                variants: vec!["Add".to_string(), "Num".to_string()],
            },
            provenance: FactProvenance::UserOverride,
        });

        let representations = plan_representations(&resolved.program, &facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &analyze_usage(&resolved.program),
            &facts,
        );
        let expr_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Expr")
            .unwrap();
        let add_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Add")
            .unwrap();

        assert_eq!(
            type_emission_for_with_facts(&representations, expr_ty, &signatures, &FactSet::default()),
            RepresentationTypeEmission::RawRustItem(
                "#[derive(Clone, PartialEq)]\npub enum ExprValue {\n    Add(Add),\n    Num(Num),\n}"
                    .to_string()
            )
        );
        assert_eq!(
            type_emission_for_with_facts(
                &representations,
                add_ty,
                &signatures,
                &FactSet::default()
            ),
            RepresentationTypeEmission::LowerAsConcreteStruct
        );
        let enum_parsed = parse_java_source(
            r#"
class Holder {
    enum Type {
        SNP,
        INDEL
    }
}
"#,
        );
        let enum_resolved = resolve_program(&enum_parsed.program, enum_parsed.diagnostics);
        let enum_representations =
            plan_representations(&enum_resolved.program, &FactSet::default());
        let enum_signatures = solve_signatures_with_facts(
            &enum_resolved.program,
            &enum_representations,
            &analyze_usage(&enum_resolved.program),
            &FactSet::default(),
        );
        let holder_ty = enum_resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Holder")
            .unwrap();
        let enum_ty = holder_ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Type(ty) if ty.name.ends_with(".Type") => Some(ty),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            crate::object_model::rust_enum_variant_name_from_parsed_constant("s_n_p"),
            "SNP"
        );
        assert!(matches!(
            enum_representations
                .type_representation("Holder.Type")
                .map(|representation| representation.representation()),
            Some(ObjectRepresentation::JavaEnum { enum_name, variants })
                if enum_name == "Holder.Type" && variants == &vec!["SNP".to_string(), "INDEL".to_string()]
        ));
        let RepresentationTypeEmission::RawRustItem(enum_item) = type_emission_for_with_facts(
            &enum_representations,
            enum_ty,
            &enum_signatures,
            &FactSet::default(),
        ) else {
            panic!("Java enum should emit a raw Rust enum item");
        };
        assert!(enum_item.contains("pub enum Holder_Type"));
        assert!(enum_item.contains("SNP"));
        assert!(enum_item.contains("INDEL"));
        assert!(enum_item.contains("impl Default for Holder_Type"));
        assert!(enum_item.contains("pub fn values() -> Vec<Self>"));
        assert!(enum_item.contains("pub fn value_of<T: AsRef<str>>(name: T) -> Self"));
        assert!(enum_item.contains("pub fn ordinal(&self) -> i32"));
        assert!(enum_item.contains("impl std::fmt::Display for Holder_Type"));
        assert!(enum_item.contains("impl JavaAppendValue for Holder_Type"));
        assert!(enum_item.contains("impl JavaAppendValue for &Holder_Type"));
    }

    #[test]
    fn representation_lowering_emits_dyn_trait_method_signatures_from_signature_plan() {
        let parsed = parse_java_source(
            r#"
interface Named {
    String name();
    int score(String prefix);
    Product create();
}
class Product {}

"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let named_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Named")
            .unwrap();

        let RepresentationTypeEmission::RawRustItem(item) = type_emission_for_with_facts(
            &representations,
            named_ty,
            &signatures,
            &FactSet::default(),
        ) else {
            panic!("interface should emit a raw trait item");
        };
        assert!(item.contains("pub trait Named"));
        assert!(item.contains("fn name(&self) -> String;"));
        assert!(
            item.contains("fn score(&self, prefix: String) -> i32;"),
            "{item}"
        );
        assert!(item.contains("fn create(&self) -> Product;"), "{item}");
        assert!(!item.contains("fn create(&self) -> &Product;"), "{item}");
        assert!(item.contains("impl Clone for std::boxed::Box<dyn Named>"));
        assert!(!item.contains("Named for std::rc::Rc<__JavaShared>"));
        assert!(item.contains("Named for std::rc::Rc<std::cell::RefCell<__JavaShared>>"));
    }

    #[test]
    fn trait_contract_adopts_source_hierarchy_carrier_abi_from_implementation() {
        let parsed = parse_java_source(
            r#"
interface RootSource {
    Root get();
    void set(Root value);
    Root[] all();
    void replace(Root[] values);
}
class Root {
    static Root SHARED = new Root();
    Root alias;
    int value;
    Root() { alias = this; }
}
class RootSourceImpl implements RootSource {
    public Root get() { return new Root(); }
    public void set(Root value) {}
    public Root[] all() { return new Root[0]; }
    public void replace(Root[] values) {}
}
class Use {
    Root anonymousRoot() { return new Root() {}; }
    RootSource source() { return new RootSourceImpl(); }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let source = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "RootSource")
            .unwrap();
        let RepresentationTypeEmission::RawRustItem(item) =
            type_emission_for_program_with_facts_and_exceptions(
                &representations,
                &resolved.program,
                source,
                &signatures,
                &semantic.facts,
                &ProgramExceptionPlan::default(),
             &mut crate::runtime_support::FragmentBuilder::new(None))
        else {
            panic!("interface should emit a raw trait item");
        };

        assert!(item.contains("fn get(&self) -> RootValue;"), "{item}");
        assert!(item.contains("fn set(&self, value: RootValue);"), "{item}");
        assert!(item.contains("Vec<Option<RootValue>>"), "{item}");
        assert!(!item.contains("Rc<Root>"), "{item}");
    }

    #[test]
    fn trait_contract_uses_source_hierarchy_carrier_without_visible_implementor() {
        let parsed = parse_java_source(
            r#"
interface RootSource {
    Root get(int index);
    void get(int index, Root target);
    Root getCopy(int index);
    Root[] all();
    void replace(Root[] values);
}
class Root {
    static Root SHARED = new Root();
    Root alias;
    int value;
    Root() { alias = this; }
}
class Child extends Root {
    Child alias;
    Child() { alias = this; }
    void bump() { value++; }
}
class Use {
    Root child() { return new Child(); }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let source = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "RootSource")
            .unwrap();
        let RepresentationTypeEmission::RawRustItem(item) =
            type_emission_for_program_with_facts_and_exceptions(
                &representations,
                &resolved.program,
                source,
                &signatures,
                &semantic.facts,
                &ProgramExceptionPlan::default(),
             &mut crate::runtime_support::FragmentBuilder::new(None))
        else {
            panic!("interface should emit a raw trait item");
        };

        assert!(
            item.contains("fn get_int(&self, index: i32) -> RootValue;"),
            "{item}"
        );
        assert!(item.contains("Vec<Option<RootValue>>"), "{item}");
        assert!(!item.contains("Rc<Root>"), "{item}");
    }

    #[test]
    fn representation_lowering_renders_trait_signatures_with_facts() {
        let parsed = parse_java_source(
            r#"
interface IdSource {
    ExternalIds ids(ExternalIds values);
}
class ExternalIds {}
class ExternalId {}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = resolved.facts.clone();
        facts
            .type_capability_overrides
            .push(TypeCapabilityOverride {
                type_name: "ExternalIds".to_string(),
                copy: None,
                clone: None,
                string_like: None,
                sequence_like: Some(JavaType::Named {
                    name: "ExternalId".to_string(),
                    args: Vec::new(),
                }),
                implements: Vec::new(),
                extends: None,
                final_type: None,
                object_safe_trait: None,
                provenance: FactProvenance::UserOverride,
            });
        let representations = plan_representations(&resolved.program, &facts);
        let usage = analyze_usage(&resolved.program);
        let signatures =
            solve_signatures_with_facts(&resolved.program, &representations, &usage, &facts);
        let source_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "IdSource")
            .unwrap();

        assert_eq!(
            type_emission_for_with_facts(&representations, source_ty, &signatures, &facts),
            RepresentationTypeEmission::RawRustItem(
                "pub trait IdSource {\n    fn ids(&self, values: Vec<ExternalId>) -> Vec<ExternalId>;\n    fn as_any(&self) -> &dyn std::any::Any;\n    fn __java_reference_identity(&self) -> *const () { JavaReferenceIdentity::java_reference_identity(<Self as IdSource>::as_any(self)) }\n    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any>;\n    fn clone_box(&self) -> std::boxed::Box<dyn IdSource>;\n}\n\nimpl dyn IdSource {\n    pub fn anonymous() -> std::boxed::Box<dyn IdSource> { panic!(\"java2rust: anonymous class body for IdSource requires object lowering\") }\n}\n\nimpl Clone for std::boxed::Box<dyn IdSource> {\n    fn clone(&self) -> Self { IdSource::clone_box(&**self) }\n}\n\nimpl JavaReferenceIdentity for dyn IdSource + '_ {\n    fn java_reference_identity(&self) -> *const () { IdSource::__java_reference_identity(self) }\n}\n\nimpl<__JavaShared: IdSource + 'static> IdSource for std::rc::Rc<std::cell::RefCell<__JavaShared>> {\n    fn ids(&self, values: Vec<ExternalId>) -> Vec<ExternalId> { IdSource::ids(&*self.borrow(), values) }\n    fn as_any(&self) -> &dyn std::any::Any { self }\n    fn __java_reference_identity(&self) -> *const () { JavaReferenceIdentity::java_reference_identity(self) }\n    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { std::boxed::Box::new(std::clone::Clone::clone(self)) }\n    fn clone_box(&self) -> std::boxed::Box<dyn IdSource> { std::boxed::Box::new(std::clone::Clone::clone(self)) }\n}\n\nimpl<__JavaShared: IdSource + 'static> IdSource for std::sync::Arc<std::sync::Mutex<__JavaShared>> {\n    fn ids(&self, values: Vec<ExternalId>) -> Vec<ExternalId> { IdSource::ids(&*self.lock().unwrap(), values) }\n    fn as_any(&self) -> &dyn std::any::Any { self }\n    fn __java_reference_identity(&self) -> *const () { JavaReferenceIdentity::java_reference_identity(self) }\n    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { std::boxed::Box::new(std::clone::Clone::clone(self)) }\n    fn clone_box(&self) -> std::boxed::Box<dyn IdSource> { std::boxed::Box::new(std::clone::Clone::clone(self)) }\n}\n\nimpl<__JavaBoxed: IdSource + ?Sized> IdSource for std::boxed::Box<__JavaBoxed> {\n    fn ids(&self, values: Vec<ExternalId>) -> Vec<ExternalId> { IdSource::ids(&**self, values) }\n    fn as_any(&self) -> &dyn std::any::Any { IdSource::as_any(&**self) }\n    fn __java_reference_identity(&self) -> *const () { IdSource::__java_reference_identity(&**self) }\n    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { IdSource::clone_any(&**self) }\n    fn clone_box(&self) -> std::boxed::Box<dyn IdSource> { IdSource::clone_box(&**self) }\n}"
                    .to_string()
            )
        );
    }

    #[test]
    fn representation_lowering_clones_cloneable_direct_dyn_trait_implementors() {
        let parsed = parse_java_source(
            r#"
interface Named {
    String name();
}

class Dog implements Named {
    public String name() { return "dog"; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let dog_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Dog")
            .unwrap();

        assert_eq!(
            trait_impl_emissions_for_type_with_facts(
                &representations,
                &resolved.program,
                dog_ty,
                &signatures,
                &semantic.facts,
            ),
            vec![
                "impl Named for Dog {\n    fn name(&self) -> JavaString { Dog::name(self) }\n    fn as_any(&self) -> &dyn std::any::Any { self }\n    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { std::boxed::Box::new(std::clone::Clone::clone(self)) }\n    fn clone_box(&self) -> std::boxed::Box<dyn Named> { std::boxed::Box::new(std::clone::Clone::clone(self)) }\n}".to_string()
            ]
        );
    }

    #[test]
    fn immutable_interface_implementor_owns_its_shared_handle_abi() {
        let source = r#"
interface BlockData {
    byte[] data();
}

class CompressedBlock implements BlockData {
    final byte[] bytes;
    CompressedBlock(byte[] bytes) { this.bytes = bytes; }
    public byte[] data() { return bytes; }
}

class BlockFactory {
    static BlockData make() { return new CompressedBlock(new byte[1]); }
    static CompressedBlock recover(BlockData value) {
        return (CompressedBlock) value;
    }
}
"#;
        let parsed = parse_java_source(source);
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let concrete = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "CompressedBlock")
            .unwrap();
        let impls = trait_impl_emissions_for_type_with_facts(
            &representations,
            &resolved.program,
            concrete,
            &signatures,
            &semantic.facts,
        );
        let rendered = impls.join("\n");

        assert!(
            rendered.contains("impl BlockData for std::rc::Rc<CompressedBlock>"),
            "{rendered}"
        );
        assert!(
            rendered.contains("fn as_any(&self) -> &dyn std::any::Any { self }"),
            "{rendered}"
        );

        let translation = crate::translate_source(source).rust;
        assert!(
            translation.contains("downcast_ref::<std::rc::Rc<CompressedBlock>>()"),
            "{translation}"
        );
    }

    #[test]
    fn trait_impl_forwarding_keeps_nullable_implementation_return_shape() {
        let parsed = parse_java_source(
            r#"
interface Named {
    String name();
}

class NullName implements Named {
    public String name() { return null; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let null_name = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "NullName")
            .unwrap();

        let impls = trait_impl_emissions_for_type_with_facts(
            &representations,
            &resolved.program,
            null_name,
            &signatures,
            &semantic.facts,
        );

        assert_eq!(impls.len(), 1);
        assert!(
            impls[0].contains("fn name(&self) -> Option<JavaString> { NullName::name(self) }"),
            "{}",
            impls[0]
        );
        assert!(
            !impls[0].contains("NullName::name(self).expect(\"Java null receiver\")"),
            "{}",
            impls[0]
        );
    }

    #[test]
    fn interface_arguments_propagate_through_parameterized_source_superclass() {
        let parsed = parse_java_source(
            "interface Source<T> {} class Parent<U> implements Source<U> {} class Child extends Parent<String> {}",
        );
        let source = &parsed.program.types[0];
        let child = &parsed.program.types[2];
        assert_eq!(
            super::interface_type_arguments_in_target(&parsed.program, child, source),
            Some(vec![JavaType::String])
        );
    }

    #[test]
    fn interface_arguments_resolve_in_the_edge_owner_without_capturing_type_parameters() {
        let parsed = parse_java_source(
            "class Outer { static class Data {} interface Source<T> {} static class Base implements Source<Data> {} } class T {} interface RootSource<X> {} class Root<T> implements RootSource<T> {}",
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let program = &resolved.program;
        let base = super::find_type_decl_for_owner_context(program, "Outer", "Base").unwrap();
        let source = super::find_type_decl_for_owner_context(program, "Outer", "Source").unwrap();
        let data = super::find_type_decl_for_owner_context(program, "Outer", "Data").unwrap();
        assert_eq!(
            super::interface_type_arguments_in_target(program, base, source),
            Some(vec![JavaType::Named {
                name: data.name.clone(),
                args: vec![]
            }])
        );
        let root = program.types.iter().find(|ty| ty.name == "Root").unwrap();
        let source = program
            .types
            .iter()
            .find(|ty| ty.name == "RootSource")
            .unwrap();
        assert_eq!(
            super::interface_type_arguments_in_target(program, root, source),
            Some(vec![JavaType::Named {
                name: "T".into(),
                args: vec![]
            }])
        );
    }

    #[test]
    fn trait_impl_forwarding_wraps_nonnull_return_for_nullable_trait_contract() {
        let parsed = parse_java_source(
            r#"
interface Bytes {
    byte[] data();
}

class MaybeBytes implements Bytes {
    byte[] value;
    public byte[] data() { return value; }
}

class PresentBytes implements Bytes {
    byte[] value;
    PresentBytes() { value = new byte[1]; }
    public byte[] data() { return value; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let present = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "PresentBytes")
            .unwrap();

        let impls = trait_impl_emissions_for_type_with_facts(
            &representations,
            &resolved.program,
            present,
            &signatures,
            &semantic.facts,
        );

        assert_eq!(impls.len(), 1);
        assert!(
            impls[0].contains("fn data(&self) -> Option<std::rc::Rc<std::cell::RefCell<Vec<i8>>>> { PresentBytes::data(self) }"),
            "{}",
            impls[0]
        );
    }

    #[test]
    fn representation_lowering_keeps_abstract_surface_without_raw_reference_endpoint() {
        let parsed = parse_java_source(
            r#"
interface Module {
    void reset();
    String name();
}

abstract class AbstractModule implements Module {
    public void helper() {}
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let representations = plan_representations(&resolved.program, &resolved.facts);
        let usage = analyze_usage(&resolved.program);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &resolved.facts,
        );
        let abstract_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "AbstractModule")
            .unwrap();

        let impls = trait_impl_emissions_for_type_with_facts(
            &representations,
            &resolved.program,
            abstract_ty,
            &signatures,
            &FactSet::default(),
        );

        assert!(impls.is_empty(), "an abstract layout is not an interface reference: {impls:?}");
        assert!(abstract_ty.members.iter().any(|member|
            matches!(member, Member::Method(method) if method.name == "helper" && method.body.is_some())));
        let interface = resolved.program.types.iter().find(|ty| ty.name == "Module").unwrap();
        for name in ["reset", "name"] {
            assert!(interface.members.iter().any(|member|
                matches!(member, Member::Method(method) if method.name == name && method.body.is_none())));
        }
    }

    #[test]
    fn abstract_payload_reference_role_replays_original_modifier_and_exact_owner() {
        let parsed = parse_java_source(
            "abstract class Base { int state; int next() { return ++state; } } class Concrete { int state; }",
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let representations = plan_representations(&resolved.program, &resolved.facts);
        let base = &resolved.program.types[0];
        assert!(representations.abstract_source_payload_is_not_reference(base, &resolved.program));
        let copy = base.clone();
        assert!(!representations.abstract_source_payload_is_not_reference(&copy, &resolved.program),
            "a detached declaration is not the emitted owner");
        let mut changed = resolved.program.clone();
        changed.types[1].modifiers.push(crate::java_ir::Modifier::Abstract);
        let changed_plan = plan_representations(&changed, &resolved.facts);
        assert!(!changed_plan.abstract_source_payload_is_not_reference(&changed.types[1], &changed),
            "a mutated current modifier cannot erase an originally concrete reference endpoint");
    }

    #[test]
    fn abstract_payload_proof_uses_owning_unit_without_losing_interface_inventory() {
        let owner = parse_java_source("abstract class ScopeBase implements ScopeContract { int state; public int next() { return ++state; } }");
        let inventory = parse_java_source("interface ScopeContract { int next(); } class ScopeConcrete implements ScopeContract { public int next() { return 7; } }");
        assert!(!owner.diagnostics.has_errors() && !inventory.diagnostics.has_errors());
        let mut merged = owner.program;
        merged.types.extend(inventory.program.types);
        let resolved = resolve_program(&merged, owner.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let representations = plan_representations(&resolved.program, &resolved.facts);
        let usage = analyze_usage(&resolved.program);
        let signatures = solve_signatures_with_facts(&resolved.program, &representations, &usage, &resolved.facts);
        // This distinct owning tree models per-unit resolution versus the
        // batch's cloned merged support inventory. Original syntax is retained.
        let mut owning = resolved.program.clone();
        owning.types.retain(|ty| ty.name == "ScopeBase");
        let base = &owning.types[0];
        assert!(!representations.abstract_owner_has_no_runtime_instances(&base.name),
            "exercise the exact original abstract-layout proof, not another omission tier");
        assert!(!representations.abstract_source_payload_is_not_reference(base, &resolved.program),
            "merged inventory cannot authenticate a foreign declaration pointer");
        assert!(representations.abstract_source_payload_is_not_reference(base, &owning));
        assert!(base.members.iter().any(|member| matches!(member,
            Member::Method(method) if method.name == "next" && method.body.is_some())));
        let fragments = crate::runtime_support::FragmentBuilder::new(None);
        let omitted = super::trait_impl_emissions_with_source_program_and_canonical_results(
            &representations, &resolved.program, &owning, base, &signatures,
            &resolved.facts, &ProgramExceptionPlan::default(), None, None, &fragments);
        assert!(omitted.is_empty(), "noninstantiable layout has no raw reference adapter: {omitted:?}");
        let concrete = resolved.program.types.iter().find(|ty| ty.name == "ScopeConcrete").unwrap();
        let concrete_items = super::trait_impl_emissions_with_source_program_and_canonical_results(
            &representations, &resolved.program, &resolved.program, concrete, &signatures,
            &resolved.facts, &ProgramExceptionPlan::default(), None, None, &fragments);
        assert!(concrete_items.iter().any(|item| item.contains("ScopeContract") && item.contains("next(")),
            "separate support interface inventory remains available: {concrete_items:?}");
        let detached = base.clone();
        assert!(!representations.abstract_source_payload_is_not_reference(&detached, &owning));
        let mut duplicate = owning.clone(); duplicate.types.push(base.clone());
        assert!(!representations.abstract_source_payload_is_not_reference(&duplicate.types[0], &duplicate));
    }

    #[test]
    fn representation_lowering_renders_trait_impls_with_facts() {
        let parsed = parse_java_source(
            r#"
interface IdSource {
    ExternalIds ids(ExternalIds values);
}
class ExternalIds {}
class ExternalId {}
class Source implements IdSource {
    public ExternalIds ids(ExternalIds values) { return values; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = resolved.facts.clone();
        facts
            .type_capability_overrides
            .push(TypeCapabilityOverride {
                type_name: "ExternalIds".to_string(),
                copy: None,
                clone: None,
                string_like: None,
                sequence_like: Some(JavaType::Named {
                    name: "ExternalId".to_string(),
                    args: Vec::new(),
                }),
                implements: Vec::new(),
                extends: None,
                final_type: None,
                object_safe_trait: None,
                provenance: FactProvenance::UserOverride,
            });
        let representations = plan_representations(&resolved.program, &facts);
        let usage = analyze_usage(&resolved.program);
        let signatures =
            solve_signatures_with_facts(&resolved.program, &representations, &usage, &facts);
        let source_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Source")
            .unwrap();

        assert_eq!(
            trait_impl_emissions_for_type_with_facts(
                &representations,
                &resolved.program,
                source_ty,
                &signatures,
                &facts,
            ),
            vec![
                // The user fact still supplies Vec<ExternalId> as content.
                // Returning the existing source reference retains its shared
                // carrier instead of promising an independent Vec value.
                "impl IdSource for Source {\n    fn ids(&self, values: std::rc::Rc<Vec<ExternalId>>) -> std::rc::Rc<Vec<ExternalId>> { Source::ids(self, values) }\n    fn as_any(&self) -> &dyn std::any::Any { self }\n    fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { std::boxed::Box::new(std::clone::Clone::clone(self)) }\n    fn clone_box(&self) -> std::boxed::Box<dyn IdSource> { std::boxed::Box::new(std::clone::Clone::clone(self)) }\n}"
                    .to_string()
            ]
        );
    }

    #[test]
    fn representation_lowering_reports_incompatible_dyn_trait_impl_methods() {
        let parsed = parse_java_source(
            r#"
interface Named {
    String name();
    int score(String prefix);
    int arity(String left, String right);
}

class BrokenNamed implements Named {
    public int name() { return 1; }
    public int score(int prefix) { return prefix; }
    public int arity(String left) { return 1; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let representations = plan_representations(&resolved.program, &resolved.facts);
        let usage = analyze_usage(&resolved.program);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &resolved.facts,
        );
        let broken_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "BrokenNamed")
            .unwrap();
        let named_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Named")
            .unwrap();
        let name_method = named_ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "name" => Some(method),
                _ => None,
            })
            .unwrap();

        let impls = trait_impl_emissions_for_type_with_facts(
            &representations,
            &resolved.program,
            broken_ty,
            &signatures,
            &FactSet::default(),
        );

        let message_policy = trait_impl_method_message_policy(
            broken_ty,
            name_method,
            TraitImplMethodFallbackPolicy::IncompatibleImplementation {
                error: TraitImplMethodCompatibilityError::ReturnTypeMismatch,
            },
        );
        assert_eq!(
            message_policy,
            TraitImplMethodMessagePolicy {
                message:
                    "incompatible Java interface method implementation: BrokenNamed.name return type does not match interface"
                        .to_string(),
            }
        );
        assert_eq!(
            message_policy.compile_error_body("fn name(&self) -> String;"),
            "fn name(&self) -> String { panic!(\"incompatible Java interface method implementation: BrokenNamed.name return type does not match interface\"); }"
        );

        assert_eq!(impls.len(), 1);
        assert!(impls[0].contains("impl Named for BrokenNamed"));
        assert!(
            impls[0].contains(
                "panic!(\"incompatible Java interface method implementation: BrokenNamed.name return type does not match interface\")"
            ),
            "{}",
            impls[0]
        );
        assert!(
            impls[0].contains(
                "panic!(\"incompatible Java interface method implementation: BrokenNamed.score parameter types do not match interface\")"
            ),
            "{}",
            impls[0]
        );
        assert!(
            impls[0].contains(
                "panic!(\"incompatible Java interface method implementation: BrokenNamed.arity parameter count does not match interface\")"
            ),
            "{}",
            impls[0]
        );
    }

    #[test]
    fn representation_lowering_prefers_compatible_dyn_trait_impl_overloads() {
        let parsed = parse_java_source(
            r#"
interface Named {
    int score(String prefix);
}

class OverloadedNamed implements Named {
    public int score(int prefix) { return prefix; }
    public int score(String prefix) { return 1; }
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let representations = plan_representations(&resolved.program, &resolved.facts);
        let usage = analyze_usage(&resolved.program);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &resolved.facts,
        );
        let overloaded_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "OverloadedNamed")
            .unwrap();

        let impls = trait_impl_emissions_for_type_with_facts(
            &representations,
            &resolved.program,
            overloaded_ty,
            &signatures,
            &FactSet::default(),
        );

        assert_eq!(impls.len(), 1);
        assert!(impls[0].contains("impl Named for OverloadedNamed"));
        assert!(!impls[0].contains("compile_error!"), "{}", impls[0]);
        assert!(
            impls[0].contains(
                "fn score(&self, prefix: String) -> i32 { OverloadedNamed::score_string(self, &prefix) }"
            ),
            "{}",
            impls[0]
        );
    }

    #[test]
    fn erased_object_alias_uses_rust_name_for_nested_java_type() {
        let parsed = parse_java_source(
            r#"
class AliasMin {
    static class A {}
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let mut facts = FactSet::default();
        facts.hierarchy_overrides.push(HierarchyOverride {
            type_name: "AliasMin.A".to_string(),
            strategy: HierarchyStrategy::ErasedObject,
            provenance: FactProvenance::UserOverride,
        });

        let representations = plan_representations(&resolved.program, &facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &analyze_usage(&resolved.program),
            &facts,
        );
        let nested_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "AliasMin")
            .and_then(|ty| {
                ty.members.iter().find_map(|member| {
                    if let crate::java_ir::Member::Type(nested) = member {
                        (nested.name == "AliasMin.A").then_some(nested)
                    } else {
                        None
                    }
                })
            })
            .expect("nested type should be parsed with Java owner path");

        assert_eq!(
            raw_type_item_for_with_facts(&representations, nested_ty, &signatures, &facts),
            Some("pub type AliasMin_A = Box<dyn std::any::Any>;".to_string())
        );
    }

    #[test]
    fn program_type_emission_renders_interface_method_type_params() {
        let parsed = parse_java_source(
            r#"
interface Mapper {
    <T> T id(T value);
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let mapper_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Mapper")
            .unwrap();

        let RepresentationTypeEmission::RawRustItem(rendered) =
            type_emission_for_program_with_facts_and_exceptions(
                &representations,
                &resolved.program,
                mapper_ty,
                &signatures,
                &FactSet::default(),
                &ProgramExceptionPlan::default(),
             &mut crate::runtime_support::FragmentBuilder::new(None))
        else {
            panic!("Mapper must lower to a trait item");
        };
        // `__JavaShared` rather than `T`: `id` declares its own `T` and an
        // inner generic shadowing the implementation's is E0403. The same
        // method must remain callable through both cell-backed handle forms.
        // Direct handles are emitted with each concrete implementation so the
        // ABI survives per-file support stripping without coherence overlap.
        for expected in [
            "pub trait Mapper {\n    fn id<T>(&self, value: T) -> T where Self: Sized;",
            "Mapper for std::rc::Rc<std::cell::RefCell<__JavaShared>>",
            "Mapper for std::sync::Arc<std::sync::Mutex<__JavaShared>>",
            "fn id<T>(&self, value: T) -> T where Self: Sized { Mapper::id(&*self.borrow(), value) }",
        ] {
            assert!(rendered.contains(expected), "{rendered}");
        }
    }

    #[test]
    fn program_type_emission_renders_interface_method_type_param_bounds() {
        let parsed = parse_java_source(
            r#"
interface Base {
    String name();
}

interface Mapper {
    <T extends Base> String nameOf(T value);
}
"#,
        );
        let resolved = resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = analyze_program(&resolved.program, &resolved.facts, &FactSet::default());
        let representations = plan_representations(&resolved.program, &semantic.facts);
        let usage = analyze_usage_with_facts(&resolved.program, &semantic.facts);
        let signatures = solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &usage,
            &semantic.facts,
        );
        let mapper_ty = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Mapper")
            .unwrap();

        let emission = type_emission_for_program_with_facts_and_exceptions(
            &representations,
            &resolved.program,
            mapper_ty,
            &signatures,
            &semantic.facts,
            &ProgramExceptionPlan::default(),
         &mut crate::runtime_support::FragmentBuilder::new(None));

        assert!(
            matches!(
                emission,
                RepresentationTypeEmission::RawRustItem(ref item)
                    if item.contains("fn name_of<T: Base>(&self, value: &T) -> JavaString where Self: Sized;")
            ),
            "{emission:?}"
        );
    }
}

#[cfg(test)]
mod type_lookup_tests {
    use super::{
        TYPE_DECL_LOOKUP_MISS_COUNT, find_type_decl, find_type_decl_for_owner_context,
        implemented_interfaces_for_type, rust_method_type_params, source_type_extends,
        with_type_decl_lookup_session,
    };
    use crate::diagnostics::Span;
    use crate::java_ir::{JavaType, Member, MethodDecl, Program, TypeDecl, TypeKind};

    fn empty_type(name: &str) -> TypeDecl {
        TypeDecl {
            source_names: None,
            original_declaration: None,
            compiler_anonymous_origin: None,
            kind: TypeKind::Class,
            name: name.to_string(),
            type_params: Vec::new(),
            type_param_bounds: Vec::new(),
            modifiers: Vec::new(),
            extends: None,
            implements: Vec::new(),
            permits: Vec::new(),
            members: Vec::new(),
            static_init_blocks: Vec::new(),
            span: Span::default(),
        }
    }

    fn empty_interface(name: &str) -> TypeDecl {
        TypeDecl {
            kind: TypeKind::Interface,
            ..empty_type(name)
        }
    }

    #[test]
    fn find_type_decl_refuses_ambiguous_simple_package_peer() {
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![empty_type("a.Named"), empty_type("b.Named")],
        };

        assert!(find_type_decl(&program, "Named").is_none());
        assert_eq!(
            find_type_decl(&program, "a.Named").map(|ty| ty.name.as_str()),
            Some("a.Named")
        );
        assert_eq!(
            find_type_decl(&program, "ANamed").map(|ty| ty.name.as_str()),
            Some("a.Named")
        );
    }

    #[test]
    fn find_type_decl_for_owner_context_prefers_same_package_peer() {
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                empty_type("a.Base"),
                empty_type("b.Base"),
                empty_type("b.Child"),
            ],
        };

        assert!(find_type_decl(&program, "Base").is_none());
        assert_eq!(
            find_type_decl_for_owner_context(&program, "b.Child", "Base")
                .map(|ty| ty.name.as_str()),
            Some("b.Base")
        );
    }

    #[test]
    fn scoped_type_lookup_session_reuses_precedence_aware_resolution() {
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                empty_type("a.Base"),
                empty_type("b.Base"),
                empty_type("b.Child"),
            ],
        };
        TYPE_DECL_LOOKUP_MISS_COUNT.with(|count| count.set(0));

        with_type_decl_lookup_session(|| {
            for _ in 0..3 {
                assert_eq!(
                    find_type_decl_for_owner_context(&program, "b.Child", "Base")
                        .map(|ty| ty.name.as_str()),
                    Some("b.Base")
                );
            }
        });

        assert_eq!(TYPE_DECL_LOOKUP_MISS_COUNT.with(|count| count.get()), 1);
    }

    #[test]
    fn find_type_decl_maps_package_qualified_nested_summary_identity_to_emitted_decl() {
        let parsed = crate::parser::parse_java_source(
            "package example.identity; class Outer { class Nested {} }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);

        assert_eq!(
            find_type_decl_for_owner_context(
                &resolved.program,
                "Outer",
                "example.identity.Outer.Nested",
            )
            .map(crate::item_assembly::rust_use_name_for_source_type),
            Some("Outer_Nested".to_string())
        );
    }

    #[test]
    fn source_type_extends_uses_same_package_before_ambiguous_simple_peer() {
        let mut child = empty_type("b.Child");
        child.extends = Some("Base".to_string());
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![empty_type("a.Base"), empty_type("b.Base"), child.clone()],
        };

        assert!(source_type_extends(&program, &child, "b.Base"));
        assert!(!source_type_extends(&program, &child, "a.Base"));
    }

    #[test]
    fn implemented_interfaces_use_same_package_before_ambiguous_simple_peer() {
        let mut child = empty_type("b.Child");
        child.implements = vec!["Named".to_string()];
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                empty_interface("a.Named"),
                empty_interface("b.Named"),
                child,
            ],
        };

        assert_eq!(
            implemented_interfaces_for_type(&program, &program.types[2]),
            vec!["b.Named".to_string()]
        );
    }

    #[test]
    fn method_type_param_bounds_use_owner_package_before_ambiguous_simple_peer() {
        let method = MethodDecl {
            original_type_context: None,
            name: "id".to_string(),
            rust_name: Some("id".to_string()),
            return_type: JavaType::Void,
            params: Vec::new(),
            type_params: vec!["T".to_string()],
            type_param_bounds: vec![Some(JavaType::Named {
                name: "Named".to_string(),
                args: Vec::new(),
            })],
            modifiers: Vec::new(),
            throws: Vec::new(),
            body: None,
            span: Span::default(),
        };
        let mut owner = empty_type("b.Owner");
        owner.members = vec![Member::Method(method.clone())];
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                empty_interface("a.Named"),
                empty_interface("b.Named"),
                owner,
            ],
        };

        assert_eq!(
            rust_method_type_params(&method, &program, "b.Owner"),
            "<T: BNamed>"
        );
    }
}

#[cfg(test)]
mod trait_return_shape_tests {
    use super::trait_return_shape_should_widen_to_implementation;
    use crate::java_ir::JavaType;
    use crate::slot_shape::{OwnershipShape, RustSlotShape};

    #[test]
    fn retarget_value_conversion_does_not_claim_retained_native_views() {
        let mut shape = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("List<T>"));
        assert!(super::generic_retarget_shape_is_supported(&shape, "T"));
        let shared = crate::storage_strategy::StoragePlacement::new(true, true, false);
        shape.native_allocation = shared;
        assert!(!super::generic_retarget_shape_is_supported(&shape, "T"));
        assert!(super::generic_retarget_shape_is_supported(&shape, "U"));
        shape.native_allocation = Default::default();
        shape.nested_native_allocations.push((vec![0], shared));
        assert!(!super::generic_retarget_shape_is_supported(&shape, "T"));
        shape.nested_native_allocations.clear();
        shape.ownership = OwnershipShape::SharedBorrow;
        assert!(!super::generic_retarget_shape_is_supported(&shape, "T"));
    }

    #[test]
    fn trait_return_shape_widens_to_optional_implementation_return() {
        let interface_shape = RustSlotShape::conservative(JavaType::String);
        let implementation_shape =
            RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::String));

        assert!(trait_return_shape_should_widen_to_implementation(
            &interface_shape,
            &implementation_shape
        ));
    }

    #[test]
    fn trait_return_shape_does_not_widen_to_unrelated_optional_return() {
        let interface_shape = RustSlotShape::conservative(JavaType::String);
        let implementation_shape = RustSlotShape::for_storage(crate::types::optional_java_type(
            JavaType::Primitive(crate::java_ir::PrimitiveType::Int),
        ));

        assert!(!trait_return_shape_should_widen_to_implementation(
            &interface_shape,
            &implementation_shape
        ));
    }

    #[test]
    fn trait_return_shape_keeps_owned_implementation_widening() {
        let mut interface_shape = RustSlotShape::conservative(JavaType::String);
        interface_shape.ownership = OwnershipShape::SharedBorrow;
        let implementation_shape = RustSlotShape::for_storage(JavaType::String);

        assert!(trait_return_shape_should_widen_to_implementation(
            &interface_shape,
            &implementation_shape
        ));
    }
}

#[cfg(test)]
mod shared_handle_forwarding_tests {
    use super::{boxed_trait_forwarding_impl_with_generics, shared_handle_forwarding_impl};

    #[test]
    fn forwards_a_read_only_surface_through_cell_handles() {
        let rendered = shared_handle_forwarding_impl(
            "Named",
            &[
                "    fn id(&self) -> String;".to_string(),
                "    fn as_any(&self) -> &dyn std::any::Any;".to_string(),
            ],
        )
        .expect("a &self-only surface forwards");
        assert!(rendered.contains(
            "impl<__JavaShared: Named + 'static> Named for std::rc::Rc<std::cell::RefCell<__JavaShared>>"
        ));
        assert!(rendered.contains("fn id(&self) -> String { Named::id(&*self.borrow()) }"));
        assert!(rendered.contains("fn as_any(&self) -> &dyn std::any::Any { self }"));
    }

    #[test]
    fn clone_box_forwarding_preserves_the_handle() {
        let rendered = shared_handle_forwarding_impl(
            "Named",
            &["    fn clone_box(&self) -> std::boxed::Box<dyn Named>;".to_string()],
        )
        .expect("forwards");

        assert!(
            rendered.contains(
                "fn clone_box(&self) -> std::boxed::Box<dyn Named> { std::boxed::Box::new(std::clone::Clone::clone(self)) }"
            ),
            "{rendered}"
        );
        assert!(!rendered.contains("(**self).clone_box()"), "{rendered}");
    }

    /// Arguments are forwarded by name, and a generic parameter list must not be
    /// mistaken for one: the comma in `HashMap<K, V>` is inside `<>`.
    #[test]
    fn forwards_arguments_without_splitting_generics() {
        let rendered = shared_handle_forwarding_impl(
            "Sink",
            &["    fn put<T0: ?Sized>(&self, key: std::collections::HashMap<i32, String>, value: &T0) -> bool;"
                .to_string()],
        )
        .expect("forwards");
        assert!(
            rendered.contains("{ Sink::put(&*self.borrow(), key, value) }"),
            "{rendered}"
        );
    }

    /// Mutating trait methods forward through the cell-backed shared handles.
    #[test]
    fn a_mutating_method_forwards_through_cell_handles() {
        let rendered = shared_handle_forwarding_impl(
            "Shape",
            &[
                "    fn size(&self) -> i32;".to_string(),
                "    fn grow(&mut self);".to_string(),
            ],
        )
        .expect("cell-backed handles forward mutating surfaces");
        assert!(rendered.contains("Shape for std::rc::Rc<std::cell::RefCell<__JavaShared>>"));
        assert!(rendered.contains("fn size(&self) -> i32 { Shape::size(&*self.borrow()) }"));
        assert!(rendered.contains("fn grow(&mut self) { Shape::grow(&mut *self.borrow_mut()) }"));
        assert!(rendered.contains("Shape for std::sync::Arc<std::sync::Mutex<__JavaShared>>"));
        assert!(
            rendered.contains("fn grow(&mut self) { Shape::grow(&mut *self.lock().unwrap()) }")
        );
        assert!(!rendered.contains("Shape for std::rc::Rc<__JavaShared>"));
    }

    #[test]
    fn forwards_fallible_interface_surface_with_trait_arguments_and_returns() {
        let rendered = shared_handle_forwarding_impl(
            "ParallelCompressor",
            &[
                "    fn wrap_and_write_header(&self, stream: OutputStream) -> Result<BlockOutputStreamValue, JavaException>;".to_string(),
                "    fn update_checksum_pre_compression(&mut self, current: Option<UncompressedBlockData>) -> Result<(), JavaException>;".to_string(),
                "    fn compress(&self, previous: Option<UncompressedBlockData>, current: Option<UncompressedBlockData>) -> Result<Option<Box<dyn BlockData>>, JavaException>;".to_string(),
                "    fn update_checksum_post_compression(&mut self, current: &dyn BlockData);".to_string(),
                "    fn write_trailer(&self, stream: BlockOutputStreamValue) -> Result<(), JavaException>;".to_string(),
                "    fn as_any(&self) -> &dyn std::any::Any;".to_string(),
                "    fn clone_box(&self) -> std::boxed::Box<dyn ParallelCompressor>;".to_string(),
            ],
        )
        .expect("the complete owned-return surface forwards through cell handles");
        assert!(
            rendered
                .contains("ParallelCompressor for std::rc::Rc<std::cell::RefCell<__JavaShared>>"),
            "{rendered}"
        );
    }

    #[test]
    fn borrowed_returns_require_a_nominal_direct_handle_impl() {
        assert!(
            shared_handle_forwarding_impl(
                "LabelSource",
                &[
                    "    fn label(&self) -> &str;".to_string(),
                    "    fn as_any(&self) -> &dyn std::any::Any;".to_string(),
                ],
            )
            .is_none()
        );
    }

    #[test]
    fn boxed_trait_carrier_forwards_parameterized_surface() {
        let rendered = boxed_trait_forwarding_impl_with_generics(
            "Product<T>",
            &["T".to_string()],
            &[
                "    fn value(&self, index: i32) -> T;".to_string(),
                "    fn as_any(&self) -> &dyn std::any::Any;".to_string(),
                "    fn clone_box(&self) -> std::boxed::Box<dyn Product<T>>;".to_string(),
            ],
        )
        .expect("boxed owned interface carrier forwards its trait surface");
        assert!(
            rendered.contains(
                "impl<T, __JavaBoxed: Product<T> + ?Sized> Product<T> for std::boxed::Box<__JavaBoxed>"
            ),
            "{rendered}"
        );
        assert!(
            rendered.contains("Product::<T>::value(&**self, index)"),
            "{rendered}"
        );
    }

    #[test]
    fn boxed_trait_carrier_forwards_mutating_multi_method_surface() {
        let rendered = boxed_trait_forwarding_impl_with_generics(
            "Opdf<O>",
            &["O".to_string()],
            &[
                "    fn log_probability(&mut self, o: O) -> Result<f64, JavaException>;".to_string(),
                "    fn generate(&mut self) -> Result<O, JavaException>;".to_string(),
                "    fn fit_o_array_double_array(&mut self, o: Vec<Option<O>>, weights: Vec<f64>) -> Result<(), JavaException>;".to_string(),
                "    fn clone(&self) -> Result<Box<dyn Opdf<O>>, JavaException>;".to_string(),
                "    fn as_any(&self) -> &dyn std::any::Any;".to_string(),
                "    fn clone_box(&self) -> std::boxed::Box<dyn Opdf<O>>;".to_string(),
            ],
        )
        .expect("boxed mutating interface carrier forwards its complete surface");
        assert!(
            rendered.contains("Opdf::<O>::fit_o_array_double_array(&mut **self, o, weights)"),
            "{rendered}"
        );
    }

    /// A Java interface method may declare its own type parameter; the impl's
    /// must not collide with it (E0403).
    #[test]
    fn boxed_forwarding_respects_sized_only_method_obligations() {
        let rendered = boxed_trait_forwarding_impl_with_generics(
            "Mapper",
            &[],
            &["fn id<T>(&self, value: T) -> T where Self: Sized;".to_string()],
        )
        .unwrap();
        assert!(
            rendered.contains("impl<__JavaBoxed: Mapper> Mapper for std::boxed::Box<__JavaBoxed>"),
            "{rendered}"
        );
        assert!(!rendered.contains("?Sized"), "{rendered}");
    }

    #[test]
    fn does_not_shadow_a_method_type_parameter() {
        let rendered = shared_handle_forwarding_impl(
            "Mapper",
            &["    fn id<T>(&self, value: T) -> T where Self: Sized;".to_string()],
        )
        .expect("forwards");
        assert!(!rendered.contains("impl<T:"), "{rendered}");
        assert!(rendered.contains("__JavaShared: Mapper"), "{rendered}");
    }

    /// A static (receiverless) method cannot be reached through a handle either.
    #[test]
    fn a_receiverless_method_rejects_the_surface() {
        assert!(
            shared_handle_forwarding_impl("Factory", &["    fn make() -> i32;".to_string()])
                .is_none()
        );
    }
}

/// Audited subset of the concrete source-interface emitter at
/// trait_impl_for_interface: the trait object must hold this owning header,
/// never the borrowed raw class payload implementation.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct CanonicalSourceHeaderImpl {
    pub java_owner:String,
    pub physical_header:String,
    pub placement:crate::storage_strategy::StoragePlacement,
    pub implementation:CanonicalSourceHeaderImplKind,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) enum CanonicalSourceHeaderImplKind {
    SharedCellAdapter,
    /// The immutable handle forwarding implementation and companion-only
    /// adapter both copy the owning Rc/Arc header, not the class payload.
    SharedImmutableOwningHandle,
}
pub(crate) fn source_interface_canonical_header_impl_policy(
    ty:&TypeDecl,facts:&FactSet,representations:&RepresentationPlan,
)->Option<CanonicalSourceHeaderImpl> {
    if ty.kind!=TypeKind::Class || !ty.type_params.is_empty()
        || ty.extends.is_some() || ty.modifiers.contains(&Modifier::Abstract)
    {return None}
    let java_ty=JavaType::Named{name:ty.name.clone(),args:vec![]};
    if representations.dispatch_for(&java_ty)!=DispatchShape::Concrete {return None}
    let fact_placement=facts.storage_placement_for(&ty.name);
    let placement=crate::storage_strategy::effective_storage_placement(
        fact_placement,representations.storage_placement_for(&ty.name));
    if !placement.shared() || !placement.is_implemented() || fact_placement!=placement {return None}
    Some(CanonicalSourceHeaderImpl {
        java_owner:ty.name.clone(),
        physical_header:placement.wrap(crate::item_assembly::rust_use_name_for_source_type(ty)),
        placement,implementation:if placement.interior_mutable() {
            CanonicalSourceHeaderImplKind::SharedCellAdapter
        } else {CanonicalSourceHeaderImplKind::SharedImmutableOwningHandle},
    })
}
/// Complete body context is explicit: a declaration-only summary cannot prove
/// that an omitted constructor is the Java implicit noarg constructor.
pub(crate) fn source_interface_canonical_header_impl_policy_with_context(
    ty:&TypeDecl, program:&Program, summaries:&Program,
    facts:&FactSet, representations:&RepresentationPlan,
)->Option<CanonicalSourceHeaderImpl> {
    if let Some(root) = source_interface_canonical_header_impl_policy(ty, facts, representations) {
        return Some(root);
    }
    if representations.construction_header_birth(ty,facts,program) {
        let placement=representations.storage_placement_for(&ty.name);
        return Some(CanonicalSourceHeaderImpl {
            java_owner:ty.name.clone(),physical_header:placement.wrap(crate::item_assembly::rust_use_name_for_source_type(ty)),placement,
            implementation:if placement.interior_mutable(){CanonicalSourceHeaderImplKind::SharedCellAdapter}else{CanonicalSourceHeaderImplKind::SharedImmutableOwningHandle},
        });
    }
    let (header, construction) = crate::flattened_state_base::canonical_header_with_flattened_state_base(
        ty, program, facts, representations,
    )?;
    if !crate::flattened_state_base::replay_owners_have_body_context(&construction, program, summaries) {
        return None;
    }
    Some(header)
}

/// No invented summary context: only the explicit postsolve full-body lease
/// published with the real corpus summaries can answer this narrow query.
pub(crate) fn source_canonical_header_from_published_body_receipt(
    ty: &TypeDecl, program: &Program, facts: &FactSet,
    representations: &RepresentationPlan, signatures: &SignaturePlan,
) -> Option<CanonicalSourceHeaderImpl> {
    crate::flattened_state_base::canonical_header_with_late_empty_state_base(
        ty, program, facts, representations, signatures,
    ).or_else(|| crate::flattened_state_base::canonical_header_with_completed_source(
        ty, program, facts, representations, signatures,
    )).map(|(header, _)| header)
}

/// Slot-aware late publication. Existing direct/early/assignment proofs keep
/// their original API and semantics; a late receipt is never a pre-solve fact.
pub(crate) fn source_interface_canonical_header_impl_policy_with_context_and_signatures(
    ty: &TypeDecl, program: &Program, summaries: &Program,
    facts: &FactSet, representations: &RepresentationPlan, signatures: &SignaturePlan,
) -> Option<CanonicalSourceHeaderImpl> {
    if let Some(header) = source_interface_canonical_header_impl_policy_with_context(
        ty, program, summaries, facts, representations,
    ) { return Some(header); }
    let (header, construction) = crate::flattened_state_base::canonical_header_with_late_empty_state_base(
        ty, program, facts, representations, signatures,
    ).or_else(|| crate::flattened_state_base::canonical_header_with_completed_source(
        ty, program, facts, representations, signatures,
    ))?;
    crate::flattened_state_base::replay_owners_have_body_context(&construction, program, summaries)
        .then_some(header)
}

/// A planned raw variant's owning interface adapter. This does not certify
/// conversions from the nominal hierarchy carrier or complete method effects.
/// Immutable exact source snapshot. Identity is a reflexive fast path; fresh
/// replay snapshots must compare every structured declaration field. A
/// non-reflexive floating literal in distinct snapshots conservatively fails.
#[derive(Clone, Debug)]
struct RawRootSourceDeclarationSnapshot(std::sync::Arc<TypeDecl>);
impl PartialEq for RawRootSourceDeclarationSnapshot {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0) || self.0.as_ref() == other.0.as_ref()
    }
}
impl Eq for RawRootSourceDeclarationSnapshot {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RawRootInterfaceHeaderCertificate {
    pub root_name: String,
    pub interface_name: String,
    pub header: CanonicalSourceHeaderImpl,
    carrier: String,
    variants: Vec<String>,
    owners: Vec<(String, String, String, RawRootSourceDeclarationSnapshot)>,
    methods: Vec<(String, String, crate::signature::MethodSignaturePlan)>,
}

fn raw_root_declaration_stamp(declaration: &TypeDecl) -> String {
    use std::hash::{Hash, Hasher};
    let mut state = std::collections::hash_map::DefaultHasher::new();
    format!("{declaration:?}").hash(&mut state);
    format!("{:016x}", state.finish())
}

/// Source ownership and strategy-selection provenance are independent. An
/// inferred open source hierarchy can legitimately end in a fallback strategy.
fn current_named_source_declaration(owner: &TypeDecl, facts: &FactSet) -> bool {
    let Some(names) = &owner.source_names else {
        return false;
    };
    let Some(origin) = &names.original_declaration else {
        return false;
    };
    let kind = match owner.kind {
        TypeKind::Class => "class_declaration",
        TypeKind::Interface => "interface_declaration",
        _ => return false,
    };
    let mut current_indexes = owner
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) => method.original_type_context.as_deref(),
            Member::Constructor(constructor) => constructor.original_type_context.as_deref(),
            _ => None,
        })
        .filter_map(|index| index.named_declaration_at(owner.span, kind))
        .filter(|selected| selected.original_name() == origin.original_name());
    let origin_matches = if let Some(selected) = current_indexes.next() {
        selected == origin && current_indexes.all(|selected| selected == origin)
    } else {
        // Empty declarations have no method context. Reparse only the private
        // immutable parser-owned bytes; this grants syntax identity, not JVM
        // selection, emission permission, or a successful emitted-method claim.
        let raw = crate::parser::parse_java_source(&origin.original_source_arc());
        fn matching_original_owner(
            types: &[TypeDecl],
            owner: &TypeDecl,
            names: &crate::java_ir::SourceTypeNames,
        ) -> bool {
            types.iter().any(|ty| {
                (ty.span == owner.span
                    && ty.kind == owner.kind
                    && ty.source_names.as_ref() == Some(names))
                    || ty.members.iter().any(|member| {
                        matches!(member,Member::Type(nested)
                    if matching_original_owner(std::slice::from_ref(nested),owner,names))
                    })
            })
        }
        !raw.diagnostics.has_errors()
            && raw.original_syntax.named_declaration_at(owner.span, kind) == Some(origin)
            && matching_original_owner(&raw.program.types, owner, names)
    };
    if !origin_matches {
        return false;
    }
    let mut declarations = facts.type_capability_overrides.iter().filter(|fact| {
        fact.provenance == crate::facts::FactProvenance::ParsedSource
            && fact.type_name == owner.name
    });
    let Some(declaration) = declarations.next() else {
        return false;
    };
    declarations.next().is_none()
        && declaration.copy.is_none()
        && declaration.clone.is_none()
        && declaration.string_like.is_none()
        && declaration.sequence_like.is_none()
        && declaration.implements
            == owner
                .implements
                .iter()
                .map(|name| crate::parser::parse_hierarchy_type(name))
                .collect::<Vec<_>>()
        && declaration.extends
            == owner
                .extends
                .as_ref()
                .map(|name| crate::parser::parse_hierarchy_type(name))
}

pub(crate) fn certify_emitted_closed_root_interface_header(
    root: &TypeDecl,
    interface: &TypeDecl,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
    emission: &crate::source_emission::SourceEmissionPlan,
) -> Option<RawRootInterfaceHeaderCertificate> {
    fn inventory<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
        for ty in types {
            out.push(ty);
            for member in &ty.members {
                if let Member::Type(nested) = member {
                    inventory(std::slice::from_ref(nested), out);
                }
            }
        }
    }
    let mut current = Vec::new();
    inventory(&program.types, &mut current);
    for selected in [root, interface] {
        if !current.iter().any(|ty| std::ptr::eq(*ty, selected))
            || current.iter().filter(|ty| ty.name == selected.name).count() != 1
        {
            return None;
        }
    }
    if root.kind != TypeKind::Class
        || root.extends.is_some()
        || !root.type_params.is_empty()
        || root.compiler_anonymous_origin.is_some()
        || root.modifiers.contains(&Modifier::Abstract)
        || interface.kind != TypeKind::Interface
        || !interface.type_params.is_empty()
        || interface.compiler_anonymous_origin.is_some()
    {
        return None;
    }
    let representation = representations.type_representation(&root.name)?;
    if representation.java_name() != root.name
        || !matches!(
            representation.provenance(),
            crate::representation::RepresentationProvenance::ParsedSource
                | crate::representation::RepresentationProvenance::ConservativeFallback
        )
        || !current_named_source_declaration(root, facts)
    {
        return None;
    }
    let crate::representation::ObjectRepresentation::SourceHierarchyCarrier {
        carrier_name,
        variants,
    } = representation.representation()
    else {
        return None;
    };
    let root_type = JavaType::Named {
        name: root.name.clone(),
        args: Vec::new(),
    };
    if !matches!(representations.dispatch_for(&root_type),
        DispatchShape::ClosedEnum { enum_name } if &enum_name==carrier_name)
    {
        return None;
    }
    let raw_owner = crate::item_assembly::rust_use_name_for_source_type(root);
    if carrier_name == &raw_owner || !variants.contains(&raw_owner) {
        return None;
    }
    let placement = crate::storage_strategy::effective_storage_placement(
        facts.storage_placement_for(&root.name),
        representations.storage_placement_for(&root.name),
    );
    let adapter = shared_trait_adapter_for_placement(placement, false)?;
    if !placement.is_implemented()
        || facts.storage_placement_for(&root.name) != placement
        || adapter.sync
        || !adapter.interior_mutable
    {
        return None;
    }
    let symbols = crate::resolve::source_symbols_from_canonical_program(program);
    if !implemented_interfaces_for_type(program, root)
        .iter()
        .any(|name| symbols.source_type_name(name) == symbols.source_type_name(&interface.name))
    {
        return None;
    }
    let mut owners = Vec::new();
    let mut add_owner = |owner: &TypeDecl| -> Option<()> {
        if owner.compiler_anonymous_origin.is_some()
            || !current_named_source_declaration(owner, facts)
            || !owner.type_params.is_empty()
            || !current.iter().any(|ty| std::ptr::eq(*ty, owner))
            || current.iter().filter(|ty| ty.name == owner.name).count() != 1
        {
            return None;
        }
        let java_owner = owner
            .source_names
            .as_ref()
            .map(|names| names.canonical.as_str())
            .unwrap_or(&owner.name);
        let rust_owner = crate::item_assembly::rust_use_name_for_source_type(owner);
        if emission.rust_owner(java_owner) != Some(rust_owner.as_str())
            || emission.rust_owner(&owner.name) != Some(rust_owner.as_str())
            || emission.rust_owner(&rust_owner) != Some(rust_owner.as_str())
            || owner.source_names.as_ref().is_some_and(|names| {
                emission.rust_owner(&names.binary) != Some(rust_owner.as_str())
            })
            || facts
                .external_crate_rust_type_name_for(&owner.name)
                .is_some()
            || facts
                .external_crate_rust_type_name_for(java_owner)
                .is_some()
        {
            return None;
        }
        let names = [
            owner.name.as_str(),
            java_owner,
            owner
                .source_names
                .as_ref()
                .map(|names| names.binary.as_str())
                .unwrap_or(java_owner),
            rust_owner.as_str(),
        ];
        if names
            .iter()
            .any(|name| facts.external_crate_rust_type_name_for(name).is_some())
            || facts.type_capability_overrides.iter().any(|fact| {
                fact.provenance != crate::facts::FactProvenance::ParsedSource
                    && names.iter().any(|name| fact.type_name.as_str() == *name)
            })
            || facts.hierarchy_overrides.iter().any(|fact| {
                !fact.is_source_fallback()
                    && names.iter().any(|name| fact.type_name.as_str() == *name)
            })
            || facts
                .owned_recovery_capability_facts
                .iter()
                .any(|fact| names.iter().any(|name| fact.type_name.as_str() == *name))
        {
            return None;
        }
        let row = (
            java_owner.to_string(),
            rust_owner,
            raw_root_declaration_stamp(owner),
            RawRootSourceDeclarationSnapshot(std::sync::Arc::new(owner.clone())),
        );
        if !owners.contains(&row) {
            owners.push(row);
        }
        Some(())
    };
    add_owner(root)?;
    add_owner(interface)?;
    let mut methods = Vec::new();
    for contract in specialized_interface_instance_contracts(program, interface, &HashMap::new()) {
        if !contract.method.type_params.is_empty() {
            return None;
        }
        add_owner(contract.owner)?;
        let declared = signatures.method_signature(contract.owner, contract.method)?;
        methods.push((
            contract.owner.name.clone(),
            format!(
                "{:?}",
                crate::java_signature::JavaCallableSlotKey::source_method(contract.method)
            ),
            declared.clone(),
        ));
        let method = specialized_interface_contract_method(&contract);
        if let Some((owner, implementation)) =
            selected_interface_implementation(root, &method, program)
        {
            if implementation.body.is_none()
                || implementation.modifiers.contains(&Modifier::Abstract)
            {
                return None;
            }
            add_owner(owner)?;
            let selected = signatures.method_signature(owner, implementation)?;
            // Header copying never adapts parameter/result value storage.
            // Preserve the emitter's receiver/exception decisions separately.
            if declared
                .params()
                .iter()
                .map(|p| p.shape())
                .collect::<Vec<_>>()
                != selected
                    .params()
                    .iter()
                    .map(|p| p.shape())
                    .collect::<Vec<_>>()
                || declared.return_shape() != selected.return_shape()
            {
                return None;
            }
            methods.push((
                owner.name.clone(),
                format!(
                    "{:?}",
                    crate::java_signature::JavaCallableSlotKey::source_method(implementation)
                ),
                selected.clone(),
            ));
        } else if contract.method.body.is_none() {
            return None;
        }
    }
    owners.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    Some(RawRootInterfaceHeaderCertificate {
        root_name: root.name.clone(),
        interface_name: interface.name.clone(),
        header: CanonicalSourceHeaderImpl {
            java_owner: root.name.clone(),
            physical_header: placement.wrap(raw_owner),
            placement,
            implementation: CanonicalSourceHeaderImplKind::SharedCellAdapter,
        },
        carrier: carrier_name.clone(),
        variants: variants.clone(),
        owners,
        methods,
    })
}

fn source_interface_canonical_reference_abi_documentation()->&'static str {
    "/// Java source-interface reference ABI.\n/// clone_box must copy an owning canonical Java reference header, preserving\n/// identity and shared mutable state. clone_any must expose the same original\n/// Java object header. Neither operation may clone a source payload or perform\n/// a Java user call. External Rust implementations must honor this contract.\n/// This reference-copy contract does not weaken Java null semantics.\n"
}

#[cfg(test)]
mod source_parameter_bridge_contracts {
    use super::*;
    const SAM: &str = include_str!("../tests/fixtures/SourceFormalAliasProbe.java");
    const MUTABLE: &str = include_str!("../tests/fixtures/SourceFormalMutableProbe.java");
    fn finalized(source: &str) -> (Program, FactSet, RepresentationPlan, SignaturePlan) {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let program = resolved.program;
        let semantic = crate::semantic_analysis::analyze_program(&program, &resolved.facts, &FactSet::default());
        let mut facts = semantic.facts;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &program, &semantic.usage, &resolved.facts,
        );
        let mut representations = crate::representation::plan_representations(&program, &facts);
        representations.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures = crate::signature::solve_signatures_and_provider_storage(
            &program, &mut representations, &semantic.usage, &mut facts, &program, None,
        ).into_parts().0;
        representations.source_generic_allocations = signatures.source_generic_allocations.clone();
        representations.install_hierarchy_products(&program, &signatures);
        crate::source_interface_projection::publish(&program, &mut facts, &representations);
        (program, facts, representations, signatures)
    }
    fn declaration<'a>(program: &'a Program, canonical: &str) -> &'a TypeDecl {
        fn visit<'a>(ty: &'a TypeDecl, name: &str) -> Option<&'a TypeDecl> {
            if ty.source_names.as_ref().is_some_and(|source| source.canonical == name) { return Some(ty); }
            ty.members.iter().find_map(|member| match member {
                Member::Type(child) => visit(child, name), _ => None,
            })
        }
        program.types.iter().find_map(|ty| visit(ty, canonical))
            .unwrap_or_else(|| panic!("missing original declaration {canonical}"))
    }
    fn shapes(program: &Program, signatures: &SignaturePlan, owner: &str) -> (RustSlotShape, RustSlotShape) {
        let interface = declaration(program, &format!("{owner}.Factory"));
        let counter = declaration(program, &format!("{owner}.Counter"));
        let method = |ty: &TypeDecl| ty.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "make" => Some(method), _ => None,
        }).unwrap().clone();
        let declaration = method(interface);
        let implementation = method(counter);
        (trait_method_param_shape_plan(interface, &declaration, program, signatures)[0].clone(),
            signatures.required_method_signature(counter, &implementation).params()[0].shape().clone())
    }
    #[test]
    fn parsed_nested_sam_bridge_copies_only_the_canonical_source_header() {
        let (program, facts, representations, signatures) = finalized(SAM);
        let (boundary, implementation) = shapes(&program, &signatures, "SourceFormalAliasProbe");
        let plan = source_interface_forwarded_argument_plan("value", 0, &boundary, &implementation,
            &facts, &representations, &mut HashSet::new()).expect("actual canonical source-interface copy receipt");
        let prelude = crate::emit::emit_statements(&plan.prelude, 0);
        assert!(prelude.contains("clone_box()"), "{prelude}");
        assert!(prelude.contains("as_deref().map"), "{prelude}");
        assert_eq!(crate::emit::emit_expr(&plan.argument), "__java_source_argument_0");
        assert!(!prelude.contains("borrow_mut"));
    }
    #[test]
    fn parsed_nullable_mutable_bridge_lends_a_named_reference_wrapper() {
        let (program, facts, representations, signatures) = finalized(MUTABLE);
        let (boundary, implementation) = shapes(&program, &signatures, "SourceFormalMutableProbe");
        let mut names = HashSet::from(["__java_source_argument_0".to_owned()]);
        let plan = source_interface_forwarded_argument_plan("value", 0, &boundary, &implementation,
            &facts, &representations, &mut names).expect("actual canonical reference-facade copy receipt");
        let prelude = crate::emit::emit_statements(&plan.prelude, 0);
        assert!(prelude.contains("let mut __java_source_argument_0_"), "{prelude}");
        assert!(prelude.contains("as std::clone::Clone>::clone"), "{prelude}");
        assert_eq!(crate::emit::emit_expr(&plan.argument), "__java_source_argument_0_.as_mut()");
        assert!(!prelude.contains("borrow_mut"));
    }
    #[test]
    fn source_header_bridge_declines_missing_copy_receipt_and_domain_upgrade() {
        let (program, mut facts, representations, signatures) = finalized(MUTABLE);
        let (boundary, implementation) = shapes(&program, &signatures, "SourceFormalMutableProbe");
        facts.invalidate_source_interface_projection_catalog();
        assert!(source_interface_forwarded_argument_plan("value", 0, &boundary, &implementation,
            &facts, &representations, &mut HashSet::new()).is_none());
        let (_, facts, _, _) = finalized(MUTABLE);
        let mut synchronized = implementation.clone();
        synchronized.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
        assert!(source_interface_forwarded_argument_plan("value", 0, &boundary, &synchronized,
            &facts, &representations, &mut HashSet::new()).is_none());
    }
    #[test]
    fn actual_source_null_staging_preserves_absence_before_facade_conversion() {
        let translated = crate::translate_source(MUTABLE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let body = translated.rust.split("impl SourceFormalMutableProbe {")
            .skip(1).find(|body| body.contains("pub fn run("))
            .expect("actual source owner implementation containing run");
        assert!(!body.contains("Into::<__JavaReferenceSourceFormalMutableProbe_Source>::into(Default::default())"), "{body}");
        assert!(body.contains("None::<__JavaReferenceSourceFormalMutableProbe_Source>"), "{body}");
        assert!(translated.rust.contains("value.as_deref(), Some(&__java_self)"));
    }
    #[test]
    fn source_header_bridge_does_not_treat_plain_payload_or_generic_binder_as_interface() {
        let source = "interface Source { int read(); } interface Factory<Source> { Source make(Source value); } class Impl<Source> implements Factory<Source> { public Source make(Source value) { return value; } } class Payload { int n; }";
        let (program, facts, representations, signatures) = finalized(source);
        let factory = declaration(&program, "Factory");
        let method = factory.members.iter().find_map(|member| if let Member::Method(method) = member { Some(method) } else { None }).unwrap();
        let shape = signatures.required_method_signature(factory, method).params()[0].shape();
        let mut target = shape.clone(); target.ownership = OwnershipShape::MutableBorrow;
        assert!(source_interface_forwarded_argument_plan("value", 0, shape, &target,
            &facts, &representations, &mut HashSet::new()).is_none());
        let payload = declaration(&program, "Payload");
        let mut shape = crate::shape_projection::storage_shape_for_java_type(&representations,
            JavaType::Named { name: payload.name.clone(), args: vec![] });
        shape.ownership = OwnershipShape::SharedBorrow;
        let mut target = shape.clone(); target.ownership = OwnershipShape::Owned;
        assert!(source_interface_forwarded_argument_plan("value", 0, &shape, &target,
            &facts, &representations, &mut HashSet::new()).is_none());
    }

    #[test]
    fn owned_canonical_headers_move_once_into_exact_mutable_facade_loans() {
        use crate::slot_shape::BorrowTarget;
        let (program, facts, representations, signatures) = finalized(MUTABLE);
        let (boundary, _) = shapes(&program, &signatures, "SourceFormalMutableProbe");
        for nullable in [true, false] {
            let mut owned = if nullable { boundary.clone() } else {
                crate::conversion_plan::optional_element_slot_shape(
                    &boundary, boundary.optional_element_type().unwrap(),
                )
            };
            owned.ownership = OwnershipShape::Owned;
            owned.borrow_target = BorrowTarget::Carrier;
            for target in [BorrowTarget::Carrier, BorrowTarget::Payload] {
                let mut implementation = owned.clone();
                implementation.ownership = OwnershipShape::MutableBorrow;
                implementation.borrow_target = target;
                let plan = source_interface_forwarded_argument_plan("value", 4, &owned,
                    &implementation, &facts, &representations, &mut HashSet::new())
                    .expect("published owned facade header has exact mutable ABI");
                assert!(matches!(&plan.prelude[..], [RustStmt::Let {
                    mutable: true, value: Some(RustExpr::Var(name)), ..
                }] if name == "value"));
                let prelude = crate::emit::emit_statements(&plan.prelude, 0);
                assert!(!prelude.contains("clone"), "{prelude}");
                let argument = crate::emit::emit_expr(&plan.argument);
                if nullable { assert_eq!(argument, "__java_source_argument_4.as_mut()"); }
                else { assert_eq!(argument, "&mut __java_source_argument_4"); }
            }
        }
    }
    #[test]
    fn owned_boxed_headers_distinguish_payload_and_carrier_mutable_loans() {
        use crate::slot_shape::BorrowTarget;
        let (program, facts, representations, signatures) = finalized(SAM);
        let (boundary, _) = shapes(&program, &signatures, "SourceFormalAliasProbe");
        for nullable in [true, false] {
            let mut owned = if nullable { boundary.clone() } else {
                crate::conversion_plan::optional_element_slot_shape(
                    &boundary, boundary.optional_element_type().unwrap(),
                )
            };
            owned.ownership = OwnershipShape::Owned;
            owned.borrow_target = BorrowTarget::Carrier;
            if let DispatchShape::DynTrait { trait_name } = &owned.dispatch {
                owned.dispatch = DispatchShape::BoxedDynTrait { trait_name: trait_name.clone() };
            }
            for target in [BorrowTarget::Carrier, BorrowTarget::Payload] {
                let mut implementation = owned.clone();
                implementation.ownership = OwnershipShape::MutableBorrow;
                implementation.borrow_target = target;
                if target == BorrowTarget::Payload {
                    let DispatchShape::BoxedDynTrait { trait_name } = &owned.dispatch else {
                        panic!("the parsed SAM owns a boxed source header");
                    };
                    implementation.dispatch = DispatchShape::DynTrait { trait_name: trait_name.clone() };
                }
                let plan = source_interface_forwarded_argument_plan("value", 2, &owned,
                    &implementation, &facts, &representations, &mut HashSet::new())
                    .expect("published boxed header must project the actual implementation loan");
                assert!(matches!(&plan.prelude[..], [RustStmt::Let {
                    mutable: true, value: Some(RustExpr::Var(name)), ..
                }] if name == "value"));
                let actual = crate::emit::emit_expr(&plan.argument);
                let target_type = rust_type_for_slot_with_facts_and_representations(
                    &implementation, &facts, &representations,
                );
                let expected = match (nullable, target) {
                    (true, BorrowTarget::Carrier) => "__java_source_argument_2.as_mut()".to_owned(),
                    (true, BorrowTarget::Payload) => {
                        let RustType::Option(payload_loan) = &target_type else {
                            panic!("nullable payload ABI is an optional reference");
                        };
                        format!("__java_source_argument_2.as_mut().map(|__java_source_header| -> {} {{ &mut **__java_source_header }})",
                            crate::emit::emit_type(payload_loan))
                    },
                    (false, BorrowTarget::Carrier) => "&mut __java_source_argument_2".to_owned(),
                    (false, BorrowTarget::Payload) => "&mut *__java_source_argument_2".to_owned(),
                };
                assert_eq!(actual, expected);
                // The rendered target independently distinguishes Box-carrier
                // loans from trait-object payload loans.
                let rendered = crate::emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                    &implementation, &facts, &representations,
                ));
                assert_eq!(rendered.contains("Box<"), target == BorrowTarget::Carrier, "{rendered}");
            }
        }
    }
    #[test]
    fn shared_boxed_bridge_also_obeys_the_final_carrier_loan_abi() {
        use crate::slot_shape::BorrowTarget;
        let (program, facts, representations, signatures) = finalized(SAM);
        let (boundary, _) = shapes(&program, &signatures, "SourceFormalAliasProbe");
        let mut implementation = boundary.clone();
        implementation.ownership = OwnershipShape::MutableBorrow;
        implementation.borrow_target = BorrowTarget::Carrier;
        let plan = source_interface_forwarded_argument_plan("value", 1, &boundary, &implementation,
            &facts, &representations, &mut HashSet::new()).expect("canonical copy then carrier loan");
        let prelude = crate::emit::emit_statements(&plan.prelude, 0);
        assert!(prelude.contains("as_deref().map"), "{prelude}");
        assert!(prelude.contains("clone_box()"), "{prelude}");
        assert_eq!(crate::emit::emit_expr(&plan.argument), "__java_source_argument_1.as_mut()");
    }
    #[test]
    fn owned_source_bridge_keeps_receipt_domain_and_target_abi_fences() {
        let (program, facts, representations, signatures) = finalized(MUTABLE);
        let (mut boundary, mut implementation) = shapes(&program, &signatures, "SourceFormalMutableProbe");
        boundary.ownership = OwnershipShape::Owned;
        boundary.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        let mut stale = facts.clone();
        stale.invalidate_source_interface_projection_catalog();
        assert!(source_interface_forwarded_argument_plan("value", 0, &boundary, &implementation,
            &stale, &representations, &mut HashSet::new()).is_none());
        implementation.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
        assert!(source_interface_forwarded_argument_plan("value", 0, &boundary, &implementation,
            &facts, &representations, &mut HashSet::new()).is_none());
        implementation = boundary.clone();
        implementation.ownership = OwnershipShape::SharedBorrow;
        assert!(source_interface_forwarded_argument_plan("value", 0, &boundary, &implementation,
            &facts, &representations, &mut HashSet::new()).is_none());
    }
    #[test]
    fn inherited_instantiated_source_parameter_uses_one_final_signature_contract() {
        let source = include_str!("../tests/fixtures/SourceFormalInheritedProbe.java");
        let (program, facts, representations, signatures) = finalized(source);
        let generic = declaration(&program, "GenericFactory");
        let counter = declaration(&program, "TopCounter");
        let make = |ty: &TypeDecl| ty.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "make" => Some(method.clone()), _ => None,
        }).unwrap();
        let declared = make(generic);
        let implementation = make(counter);
        let effective = implementation.params.iter().map(|param| param.ty.clone()).collect::<Vec<_>>();
        let logical = specialized_interface_method_param_shapes(
            generic, &declared, Some(&effective), &program, &signatures,
        );
        assert!(matches!(logical[0].dispatch, DispatchShape::Concrete));
        let final_shapes = final_instantiated_interface_method_param_shapes(
            generic, &declared, Some(&effective), &program, &signatures, &facts, &representations,
        );
        assert!(matches!(final_shapes[0].dispatch, DispatchShape::ReferenceDynTrait { .. }));
        let mut retained = final_shapes[0].clone();
        retained.dispatch = logical[0].dispatch.clone();
        retained.view = logical[0].view.clone();
        assert_eq!(retained, logical[0], "normalization preserves every solved qualifier");
        let render = |shape: &RustSlotShape| emit_type(
            &rust_type_for_slot_with_facts_and_representations(shape, &facts, &representations),
        );
        assert_eq!(render(&final_shapes[0]), render(&logical[0]));
        let signature = trait_method_signature_with_receiver_and_return_shape_and_params(
            generic, &declared, &signatures, &facts, MethodExceptionPlan::new(true),
            None, None, &program, Some(&effective), &representations, None,
        );
        assert!(signature.contains(&format!("value: {}", render(&final_shapes[0]))), "{signature}");
        let solved = signatures.required_method_signature(counter, &implementation);
        let implementation_shape = crate::lower::emitted_rewritten_source_param_shape(
            &implementation, &implementation.params[0], &implementation.params[0],
            &counter.name, solved.params()[0].shape(), &representations,
        );
        let plan = source_interface_forwarded_argument_plan("value", 0, &final_shapes[0],
            &implementation_shape, &facts, &representations, &mut HashSet::new())
            .expect("actual inherited canonical header bridge");
        assert!(matches!(&plan.prelude[..], [RustStmt::Let {
            mutable: true, value: Some(RustExpr::Var(name)), ..
        }] if name == "value"));
        assert_eq!(crate::emit::emit_expr(&plan.argument), "__java_source_argument_0.as_mut()");
    }
    #[test]
    fn inherited_source_forwarding_emits_the_final_owned_header_move() {
        let output = crate::translate_source(include_str!("../tests/fixtures/SourceFormalInheritedProbe.java"));
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        let owner = output.rust.split("impl FinalFactory for std::rc::Rc<std::cell::RefCell<TopCounter>> {")
            .nth(1).expect("actual source TopCounter FinalFactory implementation");
        let method = owner.split("fn as_any").next().unwrap();
        assert!(method.contains("value: Option<__JavaReferenceInheritedSource>"), "{method}");
        assert!(method.contains("let mut __java_source_argument_0: Option<__JavaReferenceInheritedSource> = value;"), "{method}");
        assert!(method.contains("__java_source_argument_0.as_mut()"), "{method}");
        assert!(!method.contains("clone_box"), "{method}");
    }
    #[test]
    fn instantiated_interface_parameters_do_not_project_lexical_or_method_binders() {
        let source = "interface Source { long read(); } interface OtherSource { long read(); } interface Generic<Source> { Source make(Source value); <Source> Source shadow(Source value); }";
        let (program, facts, representations, signatures) = finalized(source);
        let generic = declaration(&program, "Generic");
        let source_decl = declaration(&program, "OtherSource");
        for member in &generic.members {
            let Member::Method(method) = member else { continue; };
            let effective = method.params.iter().map(|param| param.ty.clone()).collect::<Vec<_>>();
            let logical = specialized_interface_method_param_shapes(
                generic, method, Some(&effective), &program, &signatures,
            );
            let final_shapes = final_instantiated_interface_method_param_shapes(
                generic, method, Some(&effective), &program, &signatures, &facts, &representations,
            );
            assert_eq!(logical, final_shapes, "same spelling is still the scoped binder");
            let mut implementation = final_shapes[0].clone();
            implementation.ownership = OwnershipShape::MutableBorrow;
            assert!(source_interface_forwarded_argument_plan("value", 0, &final_shapes[0],
                &implementation, &facts, &representations, &mut HashSet::new()).is_none());
            if method.name == "shadow" {
                // A bad owner-substitution map must not instantiate a method
                // binder that shadows it, even to a real source interface.
                let effective = [JavaType::Named { name: source_decl.name.clone(), args: vec![] }];
                let logical = specialized_interface_method_param_shapes(
                    generic, method, Some(&effective), &program, &signatures,
                );
                assert_eq!(final_instantiated_interface_method_param_shapes(
                    generic, method, Some(&effective), &program, &signatures, &facts, &representations,
                ), logical);
            }
        }
    }

}

#[cfg(test)]
mod anonymous_sync_primitive_cell_contracts {
    use super::anonymous_sync_primitive_cell_support;

    fn compile_probe(label: &str, body: &str, executable: bool) -> (std::path::PathBuf, std::process::Output) {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("java2rust_sync_primitive_{label}_{}_{nonce}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let source = format!("mod __primitive_cell_probe {{\n{}\n{body}\n}}\n{}\n",
            anonymous_sync_primitive_cell_support("__StatePrimitiveCell"),
            if executable { "fn main() { __primitive_cell_probe::run(); }" } else { "" });
        std::fs::write(dir.join("probe.rs"), source).unwrap();
        let mut command = std::process::Command::new("rustc");
        command.args(["--edition=2024", "--crate-name", "sync_primitive_cell_probe", "-C", "opt-level=0", "-C", "debuginfo=0", "-C", "debug-assertions=yes", "-C", "overflow-checks=yes"])
            .arg(dir.join("probe.rs"));
        if executable { command.arg("-o").arg(dir.join("probe")); }
        else { command.args(["--crate-type=lib", "--emit=metadata"]).arg("-o").arg(dir.join("probe.rmeta")); }
        let output = command.output().expect("compile private primitive cell API probe");
        std::fs::write(dir.join("compile.stdout"), &output.stdout).unwrap();
        std::fs::write(dir.join("compile.stderr"), &output.stderr).unwrap();
        (dir, output)
    }

    #[test]
    fn primitive_cell_value_api_is_send_sync_bit_preserving_and_reentrant() {
        let body = r#"
    fn assert_send_sync<T: ::std::marker::Send + ::std::marker::Sync>() {}
    fn checks() {
        assert_send_sync::<__StatePrimitiveCell<bool>>();
        assert_send_sync::<__StatePrimitiveCell<i8>>();
        assert_send_sync::<__StatePrimitiveCell<i16>>();
        assert_send_sync::<__StatePrimitiveCell<u16>>();
        assert_send_sync::<__StatePrimitiveCell<i32>>();
        assert_send_sync::<__StatePrimitiveCell<i64>>();
        assert_send_sync::<__StatePrimitiveCell<f32>>();
        assert_send_sync::<__StatePrimitiveCell<f64>>();
        let float = __StatePrimitiveCell::new(f64::from_bits(0x8000_0000_0000_0000));
        assert_eq!(float.get().to_bits(), 0x8000_0000_0000_0000);
        float.set(f64::from_bits(0x7ff8_1234_5678_9abc));
        assert_eq!(float.get().to_bits(), 0x7ff8_1234_5678_9abc);
        let narrow = __StatePrimitiveCell::new(-126_i8);
        assert_eq!(narrow.get(), -126);
        narrow.set(120);
        assert_eq!(narrow.get(), 120);
        let shared = std::sync::Arc::new(__StatePrimitiveCell::new(2.0_f64));
        let alias = std::sync::Arc::clone(&shared);
        let independent = std::sync::Arc::new(__StatePrimitiveCell::new(2.0_f64));
        assert!(std::sync::Arc::ptr_eq(&shared, &alias));
        assert!(!std::sync::Arc::ptr_eq(&shared, &independent));
        let old = shared.get();
        shared.set({ alias.set(6.0); assert_eq!(alias.get(), 6.0); old * 3.0 });
        assert_eq!(shared.get(), 6.0);
        assert_eq!(independent.get(), 2.0);
        // The caller computes before set. A failed caller computation does
        // not acquire a write lock or perform an outer write.
        let failed: Result<f64, &str> = { alias.set(9.0); Err("checked") };
        if let Ok(value) = failed { shared.set(value); }
        assert_eq!(shared.get(), 9.0);
        let thread_alias = std::sync::Arc::clone(&shared);
        std::thread::spawn(move || { assert_eq!(thread_alias.get(), 9.0); thread_alias.set(12.0); }).join().unwrap();
        assert_eq!(shared.get(), 12.0);
        // Poisoning is a Rust mutex condition, not a Java callback/error.
        // The declared recovery policy retains the actual stored value.
        let poison_alias = std::sync::Arc::clone(&shared);
        assert!(std::thread::spawn(move || {
            let mut guard = poison_alias.value.lock().unwrap();
            *guard = 15.0;
            panic!("intentional primitive-cell poison probe");
        }).join().is_err());
        assert_eq!(shared.get(), 15.0);
        shared.set(18.0);
        assert_eq!(shared.get(), 18.0);
    }
    pub fn run() {
        let (done, wait) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || { checks(); done.send(()).unwrap(); });
        wait.recv_timeout(std::time::Duration::from_secs(5)).expect("get/set must not retain a reentrant loan");
        worker.join().unwrap();
    }
"#;
        let (dir, compile) = compile_probe("values", body, true);
        assert!(compile.status.success(), "{}\nprobe:{}", String::from_utf8_lossy(&compile.stderr), dir.display());
        let run = std::process::Command::new(dir.join("probe")).output().expect("run private primitive cell API probe");
        std::fs::write(dir.join("run.stdout"), &run.stdout).unwrap();
        std::fs::write(dir.join("run.stderr"), &run.stderr).unwrap();
        assert!(run.status.success(), "{}\nprobe:{}", String::from_utf8_lossy(&run.stderr), dir.display());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn primitive_cell_api_does_not_clone_state_or_accept_noncopy_payloads() {
        for (label, body, bound) in [
            ("noncopy", "pub fn deny() { let _ = __StatePrimitiveCell::new(String::from(\"owned reference\")); }", "Copy"),
            ("clone", "pub fn deny() { let cell = __StatePrimitiveCell::new(1_i32); let _ = std::clone::Clone::clone(&cell); }", "Clone"),
        ] {
            let (dir, compile) = compile_probe(label, body, false);
            assert!(!compile.status.success(), "private value-cell API must reject {label}; probe:{}", dir.display());
            let error = String::from_utf8_lossy(&compile.stderr);
            assert!(error.contains(bound), "expected {bound} contract: {error}\nprobe:{}", dir.display());
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}

impl crate::runtime_support::RuntimeCommit for SourceInterfaceForwardedArgumentPlan {
    fn with_runtime(mut self, needs: crate::runtime_support::RuntimeNeeds) -> Self {
        self.argument = needs.preserve(self.argument); self
    }
}

#[cfg(test)]
mod source_virtual_field_slot_contracts {
    use super::*;

    #[test]
    fn field_getter_namespace_preserves_methods_inherited_reservations_and_storage_queries() {
        let mut program = crate::parser::parse_java_source(r#"
class Parent { static int __java_field_value() { return 20; } int inherited; }
class Base extends Parent {
    int value; int plain;
    int value() { return 10; }
    int __java_field_value_() { return 30; }
}
"#).program;
        let base = program.types.iter().find(|ty| ty.name == "Base").unwrap();
        let parent = program.types.iter().find(|ty| ty.name == "Parent").unwrap();
        let occupied = [base, parent].into_iter().flat_map(|ty| ty.members.iter())
            .filter_map(|member| match member { Member::Method(method) =>
                Some(method.rust_name.as_deref().unwrap_or(&method.name).to_string()), _ => None })
            .collect::<HashSet<_>>();
        let mut allocated = HashSet::new();
        for field in ["value", "plain", "inherited"] {
            let storage = source_hierarchy_carrier_field_storage_name(
                base, SourceCarrierFieldName::Java(field), &program,
            ).unwrap();
            let public = source_hierarchy_carrier_field_access_name(
                base, SourceCarrierFieldName::Java(field), &program,
            ).unwrap();
            let virtual_name = source_hierarchy_virtual_dispatch_field_getter_name(base, field, &program);
            assert!(!occupied.contains(&public) && !occupied.contains(&virtual_name));
            assert!(allocated.insert(public.clone()));
            assert!(allocated.insert(virtual_name.clone()));
            assert_eq!(source_hierarchy_carrier_field_access_name(
                base, SourceCarrierFieldName::Rust(&storage), &program,
            ), Some(public.clone()));
            if field == "plain" { assert_eq!(public, storage, "noncolliding public API is stable"); }
            if field == "value" { assert_ne!(public, storage, "field and Java method need distinct Rust names"); }
        }
        let before = source_hierarchy_field_getter_names(base, &program, true);
        // Allocation depends on the namespace, never member traversal order.
        program.types.iter_mut().for_each(|ty| ty.members.reverse());
        let base = program.types.iter().find(|ty| ty.name == "Base").unwrap();
        assert_eq!(before, source_hierarchy_field_getter_names(base, &program, true));
    }

    #[test]
    fn named_base_virtual_getters_share_solved_nullable_storage_in_local_and_sync_domains() {
        for sync in [false, true] {
            let source = format!(r#"
interface View {{ int code(); }}
class Concrete implements View {{ public int code() {{ return 7; }} }}
class Base {{
    View view; String text; int number;
    Base(View view, String text) {{ this.view = view; this.text = text; }}
    public View getView() {{ return view; }}
    public String getText() {{ return text; }}
    public int tag() {{ return 0; }}
}}
class Use {{
    {shared}
    static Base make(View view, String text) {{
        return new Base(view, text) {{ public int tag() {{ return 9; }} }};
    }}
    static boolean run() {{
        View view = new Concrete();
        Base first = make(view, "yes"); Base second = make(null, null);
        {publish}
        return first.getView() == view && second.getView() == null
            && first.getText() != null && second.getText() == null;
    }}
}}
"#, shared = if sync { "static Base shared;" } else { "" },
                publish = if sync { "shared = first;" } else { "" });
            let parsed = crate::parser::parse_java_source(&source);
            assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
            let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
            let program = resolved.program;
            let semantic = crate::semantic_analysis::analyze_program(
                &program, &resolved.facts, &FactSet::default(),
            );
            let mut facts = semantic.facts;
            facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
                &program, &semantic.usage, &resolved.facts,
            );
            let mut representations = crate::representation::plan_representations(&program, &facts);
            representations.project_source_hierarchy_carriers_into_facts(&mut facts);
            let signatures = crate::signature::solve_signatures_and_provider_storage(
                &program, &mut representations, &semantic.usage, &mut facts, &program, None,
            ).into_parts().0;
            representations.source_generic_allocations = signatures.source_generic_allocations.clone();
            representations.install_hierarchy_products(&program, &signatures);
            crate::source_interface_projection::publish(&program, &mut facts, &representations);
            let base = program.types.iter().find(|ty| ty.name == "Base").unwrap();
            assert_eq!(representations.storage_placement_for("Base").sync(), sync,
                "exercise actual inferred domains, not two identical source labels");
            let exceptions = ProgramExceptionPlan::default();
            let virtual_trait = source_hierarchy_virtual_dispatch_trait_item_for_type(
                &representations, base, &signatures, &facts, &exceptions, &program, None,
            ).expect("actual Base anonymous dispatch trait");
            let trait_owner = virtual_trait.split("pub trait BaseAnonymousDispatch:").nth(1)
                .expect("actual source Base trait, excluding clone support traits");
            let carrier = source_hierarchy_carrier_item_for_type(
                &representations, base, &signatures, &facts, &exceptions, &program, None,
                &crate::runtime_support::FragmentBuilder::new(None),
            ).expect("actual Base carrier");
            // Constructor factories and field accessors occupy separate
            // inherent impls. Inspect only complete blocks for this owner.
            let carrier_owners = carrier.split("impl BaseValue {").skip(1)
                .map(|body| body.split_once("\n}").expect("complete generated carrier impl").0)
                .collect::<Vec<_>>();
            assert!(!carrier_owners.is_empty(), "actual source Base carrier implementations");
            for member in &base.members {
                let Member::Field(field) = member else { continue; };
                let shape = signatures.required_declared_field_shape(base, field);
                let expected = emit_type(&rust_type_for_slot_with_facts_and_representations(
                    &shape, &facts, &representations,
                ));
                assert_eq!(emit_type(&source_hierarchy_virtual_dispatch_field_type(
                    base, field, &signatures, &facts, &representations,
                )), expected);
                if field.name != "number" {
                    assert!(shape.optional_element_type().is_some(), "nullable field {}: {shape:?}", field.name);
                    assert_ne!(expected, emit_type(&rust_type_for_java_type_with_facts(&field.ty, &facts)),
                        "the raw syntax renderer must not accidentally satisfy this regression");
                }
                let getter = source_hierarchy_virtual_dispatch_field_getter_name(base, &field.name, &program);
                assert!(trait_owner.contains(&format!("fn {getter}(&self) -> {expected};")), "{virtual_trait}");
                let public_getter = source_hierarchy_carrier_field_access_name(
                    base, SourceCarrierFieldName::Java(&field.name), &program,
                ).unwrap();
                let signature = format!("pub fn {public_getter}(&self) -> {expected}");
                let matching_owners = carrier_owners.iter().filter(|body| body.contains(&signature))
                    .collect::<Vec<_>>();
                assert_eq!(matching_owners.len(), 1, "one exact source Base field getter: {carrier}");
                let carrier_owner = matching_owners[0];
                assert!(carrier_owner.contains(&format!(".{getter}()")), "anonymous arm must use that same ABI: {carrier}");
            }
        }
    }

    #[test]
    fn virtual_field_reference_reads_keep_erased_reference_clone_policy() {
        let object = JavaType::Named { name: "java.lang.Object".into(), args: vec![] };
        let mut shape = RustSlotShape::for_storage(crate::types::nullable_java_type(object.clone()));
        shape.dispatch = DispatchShape::ErasedObject;
        shape.view = ViewShape::ErasedObjectView;
        assert_eq!(source_class_bound_field_read_from_shape(&shape, "self.__base.value"),
            "self.__base.value.as_ref().map(java_clone_erased_object_ref)");
        shape.java_ty = object;
        assert_eq!(source_class_bound_field_read_from_shape(&shape, "self.__base.value"),
            "java_clone_erased_object_ref(&self.__base.value)");
    }
}

#[cfg(test)]
mod raw_root_header_snapshot_contracts {
    use super::*;
    fn root(source: &str) -> TypeDecl {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Type(ty) => Some(ty.clone()),
                _ => None,
            })
            .unwrap()
    }
    #[test]
    fn exact_declaration_snapshot_is_reflexive_without_treating_equal_debug_as_source_identity() {
        let source = "class SnapshotOwner { static int other(){return 1;} static class Root { double value=1.0; int next(){return 1;} } }";
        let declaration = root(source);
        let finite = RawRootSourceDeclarationSnapshot(std::sync::Arc::new(declaration.clone()));
        assert_eq!(finite, finite);
        assert_eq!(finite, finite.clone());
        assert_eq!(
            finite,
            RawRootSourceDeclarationSnapshot(std::sync::Arc::new(declaration.clone()))
        );
        let changed = root(&source.replace("other(){return 1;}", "other(){return 2;}"));
        assert_eq!(
            format!("{declaration:?}"),
            format!("{changed:?}"),
            "diagnostic formatting omits original unit bytes"
        );
        assert_ne!(
            finite,
            RawRootSourceDeclarationSnapshot(std::sync::Arc::new(changed))
        );
        let mut nan = declaration;
        let field = nan
            .members
            .iter_mut()
            .find_map(|member| match member {
                Member::Field(field) => Some(field),
                _ => None,
            })
            .unwrap();
        field.initializer = Some(Expr::Literal(crate::java_ir::Literal::Double(f64::NAN)));
        let snapshot = RawRootSourceDeclarationSnapshot(std::sync::Arc::new(nan.clone()));
        assert_eq!(snapshot, snapshot);
        assert_eq!(snapshot, snapshot.clone());
        assert_ne!(
            snapshot,
            RawRootSourceDeclarationSnapshot(std::sync::Arc::new(nan))
        );
    }
}

#[cfg(test)]
#[path = "source_producer_bridge_tests.rs"]
mod source_producer_bridge_contracts;
