//! Publish coder callbacks only from the owned SOURCE hierarchy and actual
//! emitted owning companions. A logical coder result or base layout alone
//! cannot mint executable virtual dispatch.
use super::*;
use crate::native_charset_coder_provider::Kind;
use crate::original_java_authority::{
    OriginalDeclarationId, OriginalHierarchySelectedOwner, source_declaration_sites,
};
use crate::original_string_type_binding::{MemberTypePosition, PreparedMemberTypeTransportScope};
use crate::source_emission::SourceCallableEmissionInventory;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Atom {
    ByteBuffer,
    CharBuffer,
    Bytes,
    String,
    Action,
    CoderResult,
    Char,
    CharSequence,
    Charset,
    Object,
    Bool,
    Int,
    Void,
}

impl Atom {
    fn class(self) -> Option<&'static str> {
        match self {
            Self::ByteBuffer => Some("java.nio.ByteBuffer"),
            Self::CharBuffer => Some("java.nio.CharBuffer"),
            Self::String => Some("java.lang.String"),
            Self::Action => Some("java.nio.charset.CodingErrorAction"),
            Self::CoderResult => Some("java.nio.charset.CoderResult"),
            Self::CharSequence => Some("java.lang.CharSequence"),
            Self::Charset => Some("java.nio.charset.Charset"),
            Self::Object => Some("java.lang.Object"),
            Self::Bytes | Self::Char | Self::Bool | Self::Int | Self::Void => None,
        }
    }

    fn rust(self) -> &'static str {
        match self {
            Self::ByteBuffer => "JavaNioByteBuffer",
            Self::CharBuffer => "CharBuffer",
            Self::Bytes => "std::sync::Arc<std::sync::Mutex<Vec<i8>>>",
            Self::String => "JavaString",
            Self::Action => "JavaCodingErrorAction",
            Self::CoderResult => "JavaCoderResult",
            Self::Char => "JavaCodeUnit",
            Self::CharSequence => "JavaLocalCharSequence",
            Self::Charset => "JavaLocalCharset",
            Self::Object => "JavaErasedValue",
            Self::Bool => "bool",
            Self::Int => "i32",
            Self::Void => "()",
        }
    }

    fn logical_shape_matches(self, ty: &JavaType, declared: &JavaType) -> bool {
        let ty = payload_type(ty);
        let declared = payload_type(declared);
        ty == declared
            || match ty {
                JavaType::Named { name, args } => {
                    args.is_empty() && self.class() == Some(name.as_str())
                }
                JavaType::String => matches!(self, Self::String),
                _ => false,
            }
    }

    fn original_matches(
        self,
        ty: &JavaType,
        owner: &TypeDecl,
        member: &Member,
        position: MemberTypePosition,
        scope: &PreparedMemberTypeTransportScope<'_>,
    ) -> Option<bool> {
        match (self, ty) {
            (Self::Void, JavaType::Void)
            | (Self::Char, JavaType::Primitive(PrimitiveType::Char))
            | (Self::Int, JavaType::Primitive(PrimitiveType::Int))
            | (Self::Bool, JavaType::Primitive(PrimitiveType::Boolean)) => Some(true),
            (Self::Bytes, JavaType::Array(element)) => {
                Some(**element == JavaType::Primitive(PrimitiveType::Byte))
            }
            _ if self.class().is_none() => Some(false),
            (Self::String, JavaType::String) => {
                scope.member_type_transport(owner, member, position, ty)?;
                Some(true)
            }
            (_, JavaType::Named { args, .. }) if args.is_empty() => {
                let mask = scope.member_type_transport(owner, member, position, ty)?;
                Some(mask.canonical_class_name(ty)? == self.class()?)
            }
            _ => Some(false),
        }
    }
}

fn payload_type(ty: &JavaType) -> &JavaType {
    match ty {
        JavaType::Nullable(inner) => inner,
        _ => ty,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Argument {
    name: &'static str,
    atom: Atom,
    // At this runtime hook, the caller actually may pass Java null.
    nullable: bool,
}

impl Argument {
    const fn new(name: &'static str, atom: Atom, nullable: bool) -> Self {
        Self {
            name,
            atom,
            nullable,
        }
    }

    fn protocol_type(self) -> String {
        if self.nullable {
            format!("Option<&{}>", self.atom.rust())
        } else {
            self.atom.rust().into()
        }
    }

    fn render(self, actual: &RustType, locals: &mut Vec<String>) -> Option<RustExpr> {
        let name = self.name;
        let root = self.atom.rust();
        let actual = compact_type(actual);
        let value = if self.nullable {
            if actual == format!("Option<{root}>") {
                format!("{name}.cloned()")
            } else if actual == format!("Option<&{root}>") {
                name.into()
            } else if actual == format!("&Option<{root}>") {
                format!("&{name}.cloned()")
            } else if actual == format!("Option<&mut{root}>")
                || actual == format!("&mutOption<{root}>")
            {
                locals.push(format!("let mut {name}_header = {name}.cloned();"));
                if actual.starts_with("Option") {
                    format!("{name}_header.as_mut()")
                } else {
                    format!("&mut {name}_header")
                }
            } else {
                return None;
            }
        } else if actual == root {
            name.into()
        } else if actual == format!("&{root}") {
            format!("&{name}")
        } else if actual == format!("Option<{root}>") {
            format!("Some({name})")
        } else if actual == format!("Option<&{root}>") {
            format!("Some(&{name})")
        } else if actual == format!("&Option<{root}>") {
            format!("&Some({name})")
        } else {
            return None;
        };
        Some(RustExpr::raw_leaf(value))
    }
}

struct Operation {
    java: &'static str,
    rust: &'static str,
    args: &'static [Argument],
    result: Atom,
    inherited: Option<InheritedOperation>,
}

#[derive(Clone, Copy)]
enum InheritedOperation {
    Expression(&'static str),
    EncoderLegality,
}

const ENCODE_LOOP: &[Argument] = &[
    Argument::new("input", Atom::CharBuffer, true),
    Argument::new("output", Atom::ByteBuffer, true),
];
const DECODE_LOOP: &[Argument] = &[
    Argument::new("input", Atom::ByteBuffer, true),
    Argument::new("output", Atom::CharBuffer, true),
];
const ENCODE_FLUSH: &[Argument] = &[Argument::new("output", Atom::ByteBuffer, true)];
const DECODE_FLUSH: &[Argument] = &[Argument::new("output", Atom::CharBuffer, true)];
const ENCODE_REPLACEMENT: &[Argument] = &[Argument::new("replacement", Atom::Bytes, false)];
const DECODE_REPLACEMENT: &[Argument] = &[Argument::new("replacement", Atom::String, false)];
const LEGAL_REPLACEMENT: &[Argument] = &[Argument::new("replacement", Atom::Bytes, true)];
const ACTION: &[Argument] = &[Argument::new("action", Atom::Action, false)];
const CAN_ENCODE_CHAR: &[Argument] = &[Argument::new("value", Atom::Char, false)];
const CAN_ENCODE_SEQUENCE: &[Argument] = &[Argument::new("value", Atom::CharSequence, true)];
const OBJECT_EQUALS: &[Argument] = &[Argument::new("other", Atom::Object, true)];
const ENCODER_LEGALITY: Operation = Operation {
    java: "isLegalReplacement",
    rust: "is_legal_replacement",
    args: LEGAL_REPLACEMENT,
    result: Atom::Bool,
    inherited: Some(InheritedOperation::EncoderLegality),
};

fn operations(kind: Kind) -> Vec<Operation> {
    let (java_loop, rust_loop, loop_args, flush_args, replacement_args) = match kind {
        Kind::Encoder => (
            "encodeLoop",
            "encode_loop",
            ENCODE_LOOP,
            ENCODE_FLUSH,
            ENCODE_REPLACEMENT,
        ),
        Kind::Decoder => (
            "decodeLoop",
            "decode_loop",
            DECODE_LOOP,
            DECODE_FLUSH,
            DECODE_REPLACEMENT,
        ),
    };
    let mut result = vec![
        Operation {
            java: java_loop,
            rust: rust_loop,
            args: loop_args,
            result: Atom::CoderResult,
            inherited: None,
        },
        Operation {
            java: "implFlush",
            rust: "impl_flush",
            args: flush_args,
            result: Atom::CoderResult,
            inherited: Some(InheritedOperation::Expression(
                "Ok(Some(JavaCoderResult::UNDERFLOW))",
            )),
        },
        Operation {
            java: "implReset",
            rust: "impl_reset",
            args: &[],
            result: Atom::Void,
            inherited: Some(InheritedOperation::Expression("Ok(())")),
        },
        Operation {
            java: "implReplaceWith",
            rust: "impl_replace_with",
            args: replacement_args,
            result: Atom::Void,
            inherited: Some(InheritedOperation::Expression("Ok(())")),
        },
        Operation {
            java: "implOnMalformedInput",
            rust: "impl_on_malformed_input",
            args: ACTION,
            result: Atom::Void,
            inherited: Some(InheritedOperation::Expression("Ok(())")),
        },
        Operation {
            java: "implOnUnmappableCharacter",
            rust: "impl_on_unmappable_character",
            args: ACTION,
            result: Atom::Void,
            inherited: Some(InheritedOperation::Expression("Ok(())")),
        },
    ];
    if kind == Kind::Encoder {
        result.push(ENCODER_LEGALITY);
    }
    result
}

/// Early slot constraints for a declaration with the resolved JVM parameter
/// and return types. The emission pass separately joins original TYPE roles,
/// SOURCE inheritance and the physical companion ABI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SourceCoderCallbackSignature {
    args: &'static [Argument],
}

impl SourceCoderCallbackSignature {
    pub(crate) fn retained_byte_array(&self, index: usize) -> bool {
        self.args
            .get(index)
            .is_some_and(|argument| matches!(argument.atom, Atom::Bytes))
    }
}

/// Original declared-slot authority for a conservative SOURCE signature
/// requirement. It says nothing about an emitted companion or its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceCoderCallbackDemand {
    declaration: OriginalDeclarationId,
    name: &'static str,
    parameter_types: Vec<JavaType>,
    return_type: JavaType,
    result: Atom,
    signature: SourceCoderCallbackSignature,
}

impl SourceCoderCallbackDemand {
    pub(crate) fn current_signature(
        &self,
        owner: &TypeDecl,
        method: &MethodDecl,
    ) -> Option<SourceCoderCallbackSignature> {
        let owner_id = source_type_id(owner)?;
        let current_id = method_id(method)?;
        (current_id == &self.declaration
            && current_id.is_direct_method_of(owner_id)
            && owner.members.iter().filter(|member| {
                matches!(member, Member::Method(candidate) if method_id(candidate) == Some(current_id))
            }).count() == 1
            && self.name == method.name
            && instance_callback_declaration(method)
            && self.parameter_types.len() == method.params.len()
            && self
                .parameter_types
                .iter()
                .zip(self.signature.args)
                .zip(&method.params)
                .all(|((saved, argument), current)| {
                    !current.is_varargs && argument.atom.logical_shape_matches(&current.ty, saved)
                })
            && self
                .result
                .logical_shape_matches(&method.return_type, &self.return_type))
        .then_some(self.signature)
    }
}

fn instance_callback_declaration(method: &MethodDecl) -> bool {
    method.type_params.is_empty()
        && !method.modifiers.contains(&Modifier::Static)
        && !method.modifiers.contains(&Modifier::Private)
}

pub(crate) fn prepare_callback_demands(
    kind: Kind,
    saved: &TypeDecl,
    current: &TypeDecl,
    scope: &PreparedMemberTypeTransportScope<'_>,
) -> Vec<SourceCoderCallbackDemand> {
    let Some(owner_id) = source_type_id(saved) else {
        return Vec::new();
    };
    if source_type_id(current) != Some(owner_id) {
        return Vec::new();
    }
    let mut demands = Vec::new();
    for operation in operations(kind) {
        for (member, method) in matching_names(saved, &operation) {
            let Some(declaration) = method_id(method) else {
                continue;
            };
            if !declaration.is_direct_method_of(owner_id)
                || !instance_callback_declaration(method)
                || !operation.args.iter().zip(&method.params).enumerate().all(
                    |(index, (arg, param))| {
                        !param.is_varargs
                            && arg.atom.original_matches(
                                &param.ty,
                                saved,
                                member,
                                MemberTypePosition::MethodParameter(index),
                                scope,
                            ) == Some(true)
                    },
                )
                || operation.result.original_matches(
                    &method.return_type,
                    saved,
                    member,
                    MemberTypePosition::MethodReturn,
                    scope,
                ) != Some(true)
            {
                continue;
            }
            let demand = SourceCoderCallbackDemand {
                declaration: declaration.clone(),
                name: operation.java,
                parameter_types: method.params.iter().map(|param| param.ty.clone()).collect(),
                return_type: method.return_type.clone(),
                result: operation.result,
                signature: SourceCoderCallbackSignature {
                    args: operation.args,
                },
            };
            let mut candidates = current.members.iter().filter_map(|member| match member {
                Member::Method(method) if method_id(method) == Some(declaration) => Some(method),
                _ => None,
            });
            if let Some(method) = candidates.next()
                && candidates.next().is_none()
                && demand.current_signature(current, method).is_some()
            {
                demands.push(demand);
            }
        }
    }
    demands
}

pub(crate) fn callback_signature(
    kind: Kind,
    ty: &TypeDecl,
    method: &MethodDecl,
    facts: &FactSet,
) -> Option<SourceCoderCallbackSignature> {
    facts
        .native_charset_base_layouts
        .coder_callback_signature(kind, ty, method, facts)
}

fn compact_type(ty: &RustType) -> String {
    emit::emit_type(ty)
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

fn method_id(method: &MethodDecl) -> Option<&OriginalDeclarationId> {
    method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")
}

fn source_type_id(ty: &TypeDecl) -> Option<&OriginalDeclarationId> {
    ty.source_names.as_ref()?.original_declaration.as_ref()
}

fn exact_owner<'a>(program: &'a Program, id: &OriginalDeclarationId) -> Option<&'a TypeDecl> {
    let mut sites = source_declaration_sites(program)
        .into_iter()
        .map(|site| site.owner())
        .filter(|ty| source_type_id(ty) == Some(id));
    let ty = sites.next()?;
    sites.next().is_none().then_some(ty)
}

fn matching_names<'a>(
    ty: &'a TypeDecl,
    operation: &Operation,
) -> impl Iterator<Item = (&'a Member, &'a MethodDecl)> {
    let java = operation.java;
    let arity = operation.args.len();
    ty.members.iter().filter_map(move |member| match member {
        Member::Method(method) if method.name == java && method.params.len() == arity => {
            Some((member, method))
        }
        _ => None,
    })
}

#[derive(Clone, Copy)]
struct HierarchyEntry<'a> {
    saved: &'a TypeDecl,
    current: &'a TypeDecl,
}

fn owned_ancestry<'a>(
    ty: &'a TypeDecl,
    kind: Kind,
    ctx: LowerCtx<'a>,
) -> Option<Vec<HierarchyEntry<'a>>> {
    let prepared = ctx.prepared_original_types?;
    let mut ancestry: Vec<HierarchyEntry<'a>> = Vec::new();
    let mut current = ty;
    loop {
        let id = source_type_id(current)?;
        if ancestry
            .iter()
            .any(|entry| source_type_id(entry.current) == Some(id))
            || ctx
                .facts
                .native_charset_base_layouts
                .lookup_coder(current, ctx.facts)?
                .coder_kind()?
                != kind
        {
            return None;
        }
        let saved = exact_owner(prepared.namespace(), id)?;
        let names = saved.source_names.as_ref()?;
        if current.source_names.as_ref()? != names {
            return None;
        }
        ancestry.push(HierarchyEntry { current, saved });
        match prepared.original_selected_superclass_owner(
            names,
            usize::from(saved.extends.is_some()) + saved.implements.len(),
        )? {
            OriginalHierarchySelectedOwner::Source {
                canonical,
                binary,
                declaration,
            } => {
                current = exact_owner(ctx.support_local_type_program, declaration)?;
                let parent = current.source_names.as_ref()?;
                if &parent.canonical != canonical || &parent.binary != binary {
                    return None;
                }
            }
            OriginalHierarchySelectedOwner::Class {
                canonical,
                binary,
                module,
            } if canonical == kind.owner() && binary == kind.owner() && module == "java.base" => {
                return Some(ancestry);
            }
            _ => return None,
        }
    }
}

// Inspect the saved declaration image at every level before certifying an
// inherited default. The absence of a physical companion is never evidence
// that an override is absent.
fn source_override<'a>(
    ancestry: &[HierarchyEntry<'a>],
    operation: &Operation,
    scope: &PreparedMemberTypeTransportScope<'_>,
) -> Option<Option<(&'a TypeDecl, &'a MethodDecl)>> {
    for HierarchyEntry { current, saved } in ancestry.iter().copied() {
        let saved_methods = matching_names(saved, operation).collect::<Vec<_>>();
        let live_methods = matching_names(current, operation)
            .map(|(_, method)| method)
            .collect::<Vec<_>>();
        if saved_methods.len() != live_methods.len() {
            return None;
        }
        let mut selected = None;
        for (member, original) in saved_methods {
            let id = method_id(original)?;
            if !id.is_direct_method_of(source_type_id(saved)?) {
                return None;
            }
            let mut matching = live_methods
                .iter()
                .copied()
                .filter(|method| method_id(method) == Some(id));
            let live = matching.next()?;
            if matching.next().is_some() {
                return None;
            }
            let mut descriptor_matches = true;
            for (index, ((argument, original), live)) in operation
                .args
                .iter()
                .zip(&original.params)
                .zip(&live.params)
                .enumerate()
            {
                if original.is_varargs || live.is_varargs {
                    if matches!(argument.atom, Atom::Bytes)
                        && matches!(
                            original.ty,
                            JavaType::Primitive(PrimitiveType::Byte) | JavaType::Array(_)
                        )
                    {
                        // byte... can override byte[] at the JVM descriptor.
                        // Missing a supported varargs transport cannot select
                        // the inherited default in its place.
                        return None;
                    }
                    descriptor_matches = false;
                    break;
                }
                if !argument.atom.original_matches(
                    &original.ty,
                    saved,
                    member,
                    MemberTypePosition::MethodParameter(index),
                    scope,
                )? {
                    descriptor_matches = false;
                    break;
                }
                if !argument.atom.logical_shape_matches(&live.ty, &original.ty) {
                    return None;
                }
            }
            if !descriptor_matches {
                continue;
            }
            if selected.is_some()
                || !original.type_params.is_empty()
                || !live.type_params.is_empty()
                || original.body.is_none()
                || live.body.is_none()
                || original.modifiers.contains(&Modifier::Static)
                || live.modifiers.contains(&Modifier::Static)
                || original.modifiers.contains(&Modifier::Private)
                || live.modifiers.contains(&Modifier::Private)
                || !operation.result.original_matches(
                    &original.return_type,
                    saved,
                    member,
                    MemberTypePosition::MethodReturn,
                    scope,
                )?
                || !operation
                    .result
                    .logical_shape_matches(&live.return_type, &original.return_type)
            {
                return None;
            }
            selected = Some((current, live));
        }
        if selected.is_some() {
            return Some(selected);
        }
    }
    Some(None)
}

/// Exact declaration selection for a constructor choosing its origin channel.
/// A selected SOURCE body still needs its eventual companion admission.
pub(super) fn uses_inherited_legality(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<bool> {
    let prepared = ctx.prepared_original_types?;
    let ancestry = owned_ancestry(ty, Kind::Encoder, ctx)?;
    let scope = prepared.member_type_transport_scope(prepared.namespace())?;
    if source_override(&ancestry, &ENCODER_LEGALITY, &scope)?.is_some() {
        return Some(false);
    }
    default_member(Kind::Encoder.owner(), &ENCODER_LEGALITY, ctx.facts).then_some(true)
}

fn inherited_encoder_legality_body(ty: &TypeDecl, ctx: LowerCtx<'_>) -> Option<String> {
    let shape = ctx.signatures.field_shape(&ty.name, "__java_super")?;
    let ViewShape::NativeCharsetBase(witness) = &shape.view else {
        return None;
    };
    let placement = source_shared_storage_placement(&ty.name, ctx);
    if witness.coder_kind() != Some(Kind::Encoder)
        || !witness.current(ty, ctx.facts)
        || !placement.interior_mutable()
        || witness.sync() != placement.sync()
    {
        return None;
    }
    Some(encoder_legality_body(placement.sync()))
}

fn encoder_legality_body(sync: bool) -> String {
    let borrow = if sync {
        "self.lock().expect(\"Java shared object mutex poisoned\")"
    } else {
        "self.borrow()"
    };
    format!(
        "let base = {{ let owner = {borrow}; std::clone::Clone::clone(&owner.__java_super) }}; \
         base.is_legal_replacement_default(replacement)"
    )
}

/// Root methods that currently have implementation only for the authenticated
/// inherited JDK operation. A SOURCE override needs its own virtual transport
/// before a root can promise those operations.
pub(super) fn has_inherited_public_operations(ty: &TypeDecl, ctx: LowerCtx<'_>) -> bool {
    let check = || -> Option<()> {
        let kind = ctx
            .facts
            .native_charset_base_layouts
            .lookup_coder(ty, ctx.facts)?
            .coder_kind()?;
        let ancestry = owned_ancestry(ty, kind, ctx)?;
        let prepared = ctx.prepared_original_types?;
        let scope = prepared.member_type_transport_scope(prepared.namespace())?;
        let methods: &[(&str, &[Argument], Atom)] = match kind {
            Kind::Encoder => &[
                ("canEncode", CAN_ENCODE_CHAR, Atom::Bool),
                ("canEncode", CAN_ENCODE_SEQUENCE, Atom::Bool),
            ],
            Kind::Decoder => &[
                ("isAutoDetecting", &[], Atom::Bool),
                ("isCharsetDetected", &[], Atom::Bool),
                ("detectedCharset", &[], Atom::Charset),
            ],
        };
        let action_getters: &[(&str, &[Argument], Atom)] = &[
            ("malformedInputAction", &[], Atom::Action),
            ("unmappableCharacterAction", &[], Atom::Action),
        ];
        let object_methods: &[(&str, &[Argument], Atom)] = &[
            ("equals", OBJECT_EQUALS, Atom::Bool),
            ("hashCode", &[], Atom::Int),
            ("toString", &[], Atom::String),
        ];
        if !crate::native_operation_backend::default_owner("java.lang.Object", ctx.facts) {
            return None;
        }
        for (owner, group) in [
            (kind.owner(), methods),
            (kind.owner(), action_getters),
            ("java.lang.Object", object_methods),
        ] {
            for &(name, args, result) in group {
                let operation = Operation {
                    java: name,
                    rust: "",
                    args,
                    result,
                    inherited: None,
                };
                if source_override(&ancestry, &operation, &scope)?.is_some()
                    || !default_member(owner, &operation, ctx.facts)
                {
                    return None;
                }
            }
        }
        Some(())
    };
    check().is_some()
}

fn default_member(owner: &str, operation: &Operation, facts: &FactSet) -> bool {
    let args = operation
        .args
        .iter()
        .map(|arg| match arg.atom {
            Atom::Bytes => JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte))),
            Atom::Char => JavaType::Primitive(PrimitiveType::Char),
            atom => JavaType::Named {
                name: atom.class().expect("reference callback argument").into(),
                args: vec![],
            },
        })
        .collect::<Vec<_>>();
    crate::native_operation_backend::default_member(owner, operation.java, args.len(), &args, facts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nullable_callback_arguments_preserve_header_and_null() {
        let output = ENCODE_LOOP[1];
        let mut locals = Vec::new();
        let nonnull = RustType::Named("JavaNioByteBuffer".into());
        assert!(output.render(&nonnull, &mut locals).is_none());
        let owned = RustType::Option(Box::new(nonnull.clone()));
        assert_eq!(
            output.render(&owned, &mut locals),
            Some(RustExpr::raw_leaf("output.cloned()"))
        );
        assert!(locals.is_empty());
        let borrowed = RustType::Option(Box::new(RustType::Ref {
            mutable: true,
            lifetime: None,
            inner: Box::new(nonnull),
        }));
        assert_eq!(
            output.render(&borrowed, &mut locals),
            Some(RustExpr::raw_leaf("output_header.as_mut()"))
        );
        assert_eq!(locals, ["let mut output_header = output.cloned();"]);
    }

    #[test]
    fn encoder_default_legality_releases_the_source_receiver() {
        let recipe = operations(Kind::Encoder)
            .into_iter()
            .find(|operation| operation.java == "isLegalReplacement")
            .unwrap();
        assert!(matches!(
            recipe.inherited,
            Some(InheritedOperation::EncoderLegality)
        ));
        assert!(recipe.args[0].nullable);
        for sync in [false, true] {
            let body = encoder_legality_body(sync);
            assert!(body.contains(
                "clone(&owner.__java_super) }; base.is_legal_replacement_default(replacement)"
            ));
            assert_eq!(body.contains("self.lock()"), sync);
            assert_eq!(body.contains("self.borrow()"), !sync);
        }
        assert!(
            operations(Kind::Decoder)
                .iter()
                .all(|operation| operation.java != recipe.java)
        );
    }
}

pub(super) fn source_coder_callbacks_impl(
    ty: &TypeDecl,
    inventory: &SourceCallableEmissionInventory,
    ctx: LowerCtx<'_>,
    runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>,
) -> Option<String> {
    runtime_fragments.transaction(|runtime_fragments| {
        let kind = ctx
            .facts
            .native_charset_base_layouts
            .lookup_coder(ty, ctx.facts)?
            .coder_kind()?;
        let placement = source_shared_storage_placement(&ty.name, ctx);
        if !placement.shared()
            || !placement.is_implemented()
            || !ctx.source_emission.contains_exact_named_declaration(ty)
            || crate::native_charset_coder_provider::selected(kind.owner(), ctx.facts).is_none()
        {
            return None;
        }
        let prepared = ctx.prepared_original_types?;
        let ancestry = owned_ancestry(ty, kind, ctx)?;
        let scope = prepared.member_type_transport_scope(prepared.namespace())?;
        let mut methods = Vec::new();
        let mut bounds = Vec::new();
        for operation in operations(kind) {
            let mut locals = Vec::new();
            let result_type = if matches!(operation.result, Atom::CoderResult) {
                "Option<JavaCoderResult>"
            } else {
                operation.result.rust()
            };
            let body = if let Some((owner, method)) =
                source_override(&ancestry, &operation, &scope)?
            {
                let signature = source_implementation_signature_in_frame(ty, owner, method, ctx)?;
                let mut arguments = Vec::new();
                let mut expected = Vec::new();
                for ((argument, parameter), declared) in operation
                    .args
                    .iter()
                    .zip(signature.params())
                    .zip(&method.params)
                {
                    if !argument
                        .atom
                        .logical_shape_matches(&parameter.shape().java_ty, &declared.ty)
                        || (argument.nullable
                            && parameter.shape().optional_element_type().is_none())
                    {
                        return None;
                    }
                    let physical = rust_type_for_slot_with_facts_and_representations(
                        parameter.shape(),
                        ctx.facts,
                        ctx.representations,
                    );
                    arguments.push(argument.render(&physical, &mut locals)?);
                    expected.push(physical);
                }
                let call = source_protocol_method_call_from_emission(
                    ty, owner, method, arguments, &expected, inventory, ctx,
                )?;
                let logical_result = signature.return_shape();
                let actual_result = compact_type(&call.source_ok_type);
                let rendered = runtime_fragments.render_expr(&call.checked_call);
                for bound in call.where_bounds {
                    if !bounds.contains(&bound) {
                        bounds.push(bound);
                    }
                }
                match (operation.result, logical_result) {
                    (Atom::Void, None) if actual_result == "()" => rendered,
                    (result, Some(logical))
                        if result.logical_shape_matches(&logical.java_ty, &method.return_type) =>
                    {
                        if matches!(result, Atom::CoderResult)
                            && logical.optional_element_type().is_none()
                            && actual_result == result.rust()
                        {
                            format!("({rendered}).map(Some)")
                        } else if actual_result == result_type
                            && (!matches!(result, Atom::CoderResult)
                                || logical.optional_element_type().is_some())
                        {
                            rendered
                        } else {
                            return None;
                        }
                    }
                    _ => return None,
                }
            } else {
                if !default_member(kind.owner(), &operation, ctx.facts) {
                    return None;
                }
                match operation.inherited? {
                    InheritedOperation::Expression(body) => body.into(),
                    InheritedOperation::EncoderLegality => {
                        inherited_encoder_legality_body(ty, ctx)?
                    }
                }
            };
            let parameters = operation
                .args
                .iter()
                .map(|arg| format!(", {}: {}", arg.name, arg.protocol_type()))
                .collect::<String>();
            methods.push(format!(
                "fn {}(&self{parameters}) -> Result<{result_type}, JavaException> {{ {} {body} }}",
                operation.rust,
                locals.join(" "),
            ));
        }
        let target = emit::emit_type(&shared_storage_handle_rust_type(ty, ctx));
        let generics = if ty.type_params.is_empty() {
            String::new()
        } else {
            format!("<{}>", ty.type_params.join(", "))
        };
        let where_clause = if bounds.is_empty() {
            String::new()
        } else {
            format!(" where {}", bounds.join(", "))
        };
        Some(format!(
            "impl{generics} JavaCharset{}Callbacks for {target}{where_clause} {{\n{}\n}}",
            match kind {
                Kind::Encoder => "Encoder",
                Kind::Decoder => "Decoder",
            },
            methods.join("\n"),
        ))
    })
}
