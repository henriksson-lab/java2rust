//! Native coder root schemas. Type/access membership never grants a Charset
//! factory, a protected constructor, or a SOURCE adapter export.
use crate::{
    facts::{
        CallableKind, FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness,
    },
    java_ir::{JavaType, PrimitiveType},
    rust_ir::RustType,
    slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
    types::TypeEnv,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Encoder,
    Decoder,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Recipe {
    kind: Kind,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharsetReferenceWitness {
    factories: bool,
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct Operation {
    pub java: &'static str,
    pub rust: &'static str,
    pub descriptor: &'static str,
    pub checked: bool,
    pub nullable: bool,
}
impl Kind {
    pub(crate) const ALL: [Self; 2] = [Self::Encoder, Self::Decoder];
    pub(crate) fn owner(self) -> &'static str {
        match self {
            Self::Encoder => "java.nio.charset.CharsetEncoder",
            Self::Decoder => "java.nio.charset.CharsetDecoder",
        }
    }
    pub(crate) fn short(self) -> &'static str {
        match self {
            Self::Encoder => "CharsetEncoder",
            Self::Decoder => "CharsetDecoder",
        }
    }
    pub(crate) fn physical(self, sync: bool) -> &'static str {
        match (self, sync) {
            (Self::Encoder, false) => "JavaLocalCharsetEncoder",
            (Self::Encoder, true) => "JavaSyncCharsetEncoder",
            (Self::Decoder, false) => "JavaLocalCharsetDecoder",
            (Self::Decoder, true) => "JavaSyncCharsetDecoder",
        }
    }
    pub(crate) fn java_type(self) -> JavaType {
        JavaType::Named {
            name: self.owner().into(),
            args: vec![],
        }
    }
    pub(crate) fn operations(self) -> Vec<Operation> {
        let mut result = vec![
            Operation {
                java: "charset",
                rust: "charset",
                descriptor: "()Ljava/nio/charset/Charset;",
                checked: false,
                nullable: true,
            },
            Operation {
                java: "malformedInputAction",
                rust: "malformed_input_action",
                descriptor: "()Ljava/nio/charset/CodingErrorAction;",
                checked: true,
                nullable: true,
            },
            Operation {
                java: "unmappableCharacterAction",
                rust: "unmappable_character_action",
                descriptor: "()Ljava/nio/charset/CodingErrorAction;",
                checked: true,
                nullable: true,
            },
        ];
        let extra: &[(&str, &str, &str, bool, bool)] = match self {
            Self::Encoder => &[
                (
                    "averageBytesPerChar",
                    "average_bytes_per_char",
                    "()F",
                    false,
                    false,
                ),
                ("maxBytesPerChar", "max_bytes_per_char", "()F", false, false),
                ("replacement", "replacement", "()[B", true, false),
                (
                    "replaceWith",
                    "replace_with",
                    "([B)Ljava/nio/charset/CharsetEncoder;",
                    true,
                    false,
                ),
                (
                    "onMalformedInput",
                    "on_malformed_input",
                    "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetEncoder;",
                    true,
                    false,
                ),
                (
                    "onUnmappableCharacter",
                    "on_unmappable_character",
                    "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetEncoder;",
                    true,
                    false,
                ),
                (
                    "reset",
                    "reset",
                    "()Ljava/nio/charset/CharsetEncoder;",
                    true,
                    false,
                ),
                (
                    "encode",
                    "encode",
                    "(Ljava/nio/CharBuffer;Ljava/nio/ByteBuffer;Z)Ljava/nio/charset/CoderResult;",
                    true,
                    false,
                ),
                (
                    "encode",
                    "encode_buffer",
                    "(Ljava/nio/CharBuffer;)Ljava/nio/ByteBuffer;",
                    true,
                    false,
                ),
                (
                    "flush",
                    "flush",
                    "(Ljava/nio/ByteBuffer;)Ljava/nio/charset/CoderResult;",
                    true,
                    false,
                ),
                (
                    "isLegalReplacement",
                    "is_legal_replacement",
                    "([B)Z",
                    true,
                    false,
                ),
                ("canEncode", "can_encode_char", "(C)Z", true, false),
                (
                    "canEncode",
                    "can_encode_sequence",
                    "(Ljava/lang/CharSequence;)Z",
                    true,
                    false,
                ),
            ],
            Self::Decoder => &[
                (
                    "averageCharsPerByte",
                    "average_chars_per_byte",
                    "()F",
                    false,
                    false,
                ),
                ("maxCharsPerByte", "max_chars_per_byte", "()F", false, false),
                (
                    "replacement",
                    "replacement",
                    "()Ljava/lang/String;",
                    false,
                    true,
                ),
                (
                    "replaceWith",
                    "replace_with",
                    "(Ljava/lang/String;)Ljava/nio/charset/CharsetDecoder;",
                    true,
                    false,
                ),
                (
                    "onMalformedInput",
                    "on_malformed_input",
                    "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetDecoder;",
                    true,
                    false,
                ),
                (
                    "onUnmappableCharacter",
                    "on_unmappable_character",
                    "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetDecoder;",
                    true,
                    false,
                ),
                (
                    "reset",
                    "reset",
                    "()Ljava/nio/charset/CharsetDecoder;",
                    true,
                    false,
                ),
                (
                    "decode",
                    "decode",
                    "(Ljava/nio/ByteBuffer;Ljava/nio/CharBuffer;Z)Ljava/nio/charset/CoderResult;",
                    true,
                    false,
                ),
                (
                    "decode",
                    "decode_buffer",
                    "(Ljava/nio/ByteBuffer;)Ljava/nio/CharBuffer;",
                    true,
                    false,
                ),
                (
                    "flush",
                    "flush",
                    "(Ljava/nio/CharBuffer;)Ljava/nio/charset/CoderResult;",
                    true,
                    false,
                ),
                ("isAutoDetecting", "is_auto_detecting", "()Z", true, false),
                (
                    "isCharsetDetected",
                    "is_charset_detected",
                    "()Z",
                    true,
                    false,
                ),
                (
                    "detectedCharset",
                    "detected_charset",
                    "()Ljava/nio/charset/Charset;",
                    true,
                    true,
                ),
            ],
        };
        for &(java, rust, descriptor, checked, nullable) in extra {
            result.push(Operation {
                java,
                rust,
                descriptor,
                checked,
                nullable,
            });
        }
        result
    }
    pub(crate) fn operation(self, name: &str, descriptor: &str) -> Option<Operation> {
        self.operations().into_iter().find(|op| {
            crate::parser::to_snake_case(op.java) == crate::parser::to_snake_case(name)
                && op.descriptor == descriptor
        })
    }
}
fn descriptor_type(bytes: &[u8], at: &mut usize) -> JavaType {
    let byte = bytes[*at];
    *at += 1;
    match byte {
        b'V' => JavaType::Void,
        b'Z' => JavaType::Primitive(PrimitiveType::Boolean),
        b'C' => JavaType::Primitive(PrimitiveType::Char),
        b'F' => JavaType::Primitive(PrimitiveType::Float),
        b'B' => JavaType::Primitive(PrimitiveType::Byte),
        b'[' => JavaType::Array(Box::new(descriptor_type(bytes, at))),
        b'L' => {
            let start = *at;
            while bytes[*at] != b';' {
                *at += 1;
            }
            let name = std::str::from_utf8(&bytes[start..*at])
                .unwrap()
                .replace('/', ".");
            *at += 1;
            if name == "java.lang.String" {
                JavaType::String
            } else {
                JavaType::Named { name, args: vec![] }
            }
        }
        _ => unreachable!("private coder operation descriptor"),
    }
}
impl Operation {
    pub(crate) fn params(self) -> Vec<JavaType> {
        let bytes = self.descriptor.as_bytes();
        let mut at = 1;
        let mut result = vec![];
        while bytes[at] != b')' {
            result.push(descriptor_type(bytes, &mut at));
        }
        result
    }
    pub(crate) fn returned(self) -> JavaType {
        let mut at = self.descriptor.find(')').unwrap() + 1;
        descriptor_type(self.descriptor.as_bytes(), &mut at)
    }
    pub(crate) fn args(self) -> Vec<FacadeSlot> {
        self.params()
            .iter()
            .map(|ty| match ty {
                JavaType::Primitive(_) => FacadeSlot::Owned,
                JavaType::Named { name, .. }
                    if matches!(
                        name.as_str(),
                        "java.nio.CharBuffer" | "java.nio.ByteBuffer" | "java.lang.CharSequence"
                    ) =>
                {
                    FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed))
                }
                JavaType::Array(_) => FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed)),
                _ => FacadeSlot::Optional(Box::new(FacadeSlot::Owned)),
            })
            .collect()
    }
    pub(crate) fn return_slot(self) -> FacadeSlot {
        if self.nullable {
            FacadeSlot::Optional(Box::new(FacadeSlot::Owned))
        } else {
            FacadeSlot::Owned
        }
    }
}
/// Native result placement belongs to the result ABI, not the receiver's
/// internal state. Only fluent roots/access views transport the coder domain.
pub(crate) fn operation_result_allocation(
    kind: Kind,
    op: Operation,
    receiver: crate::storage_strategy::StoragePlacement,
) -> crate::storage_strategy::StoragePlacement {
    if matches!(op.java, "charset" | "detectedCharset")
        || self::kind(
            match op.returned() {
                JavaType::Named { name, .. } => name,
                _ => String::new(),
            }
            .as_str(),
        ) == Some(kind)
    {
        receiver
    } else if kind == Kind::Encoder && op.java == "replacement" {
        crate::storage_strategy::StoragePlacement::new(true, true, true)
    } else {
        Default::default()
    }
}
pub(crate) fn kind(owner: &str) -> Option<Kind> {
    Kind::ALL
        .into_iter()
        .find(|kind| owner == kind.owner() || owner == kind.short())
}
impl Recipe {
    pub(crate) fn kind(self) -> Kind {
        self.kind
    }
    pub(crate) fn owner(self) -> &'static str {
        self.kind.owner()
    }
    pub(crate) fn physical(self, sync: bool) -> &'static str {
        self.kind.physical(sync)
    }
    pub(crate) fn current(self, facts: &FactSet) -> bool {
        selected(self.owner(), facts) == Some(self)
    }
}
pub(crate) fn selected(owner: &str, facts: &FactSet) -> Option<Recipe> {
    if !facts.java_string_identity_representation {
        return None;
    }
    selected_logical_schema(owner, facts)
}
// Resolution precedes physical String/header selection. This proves only the
// current Java result schema; runtime slots must still use selected().
pub(crate) fn selected_logical_schema(owner: &str, facts: &FactSet) -> Option<Recipe> {
    let kind = kind(owner)?;
    if !crate::native_operation_backend::default_owner(owner, facts)
        || !crate::native_operation_backend::default_owner(kind.owner(), facts)
    {
        return None;
    }
    if !facts.external_crate_type_mapping_facts.iter().any(|row| {
        row.type_name == kind.owner()
            && row.rust_type_name == kind.physical(false)
            && row.provenance == FactProvenance::BuiltinExternalModel
    }) {
        return None;
    }
    let index = facts.external_lookup_index();
    for op in kind.operations() {
        let params = op.params();
        let effect = index.external_api_effect_for_call(Some(kind.owner()), op.java, &params)?;
        if effect.provenance != FactProvenance::BuiltinExternalModel
            || effect.return_type.as_ref() != Some(&op.returned())
            || effect.return_nullability
                != if op.nullable {
                    crate::facts::NullabilityState::MaybeNull
                } else {
                    crate::facts::NullabilityState::DefinitelyNonNull
                }
        {
            return None;
        }
        if !crate::native_operation_backend::default_member(
            kind.owner(),
            op.java,
            params.len(),
            &params,
            facts,
        ) {
            return None;
        }
        let abi =
            facts.facade_abi_for_external_call(kind.owner(), op.java, params.len(), &params)?;
        if abi.provenance != FactProvenance::BuiltinExternalModel
            || abi.key.kind() != CallableKind::Method
            || abi.key.staticness() != Staticness::Instance
            || abi.key.owner_type() != kind.owner()
            || abi.key.arity() != params.len()
            || abi.receiver != ReceiverAbi::BorrowedSelf
            || abi.rust_path != format!("{}::{}", kind.physical(false), op.rust)
            || abi.args != op.args()
            || abi.return_slot != op.return_slot()
            || abi.result
                != if op.checked {
                    ResultAbi::ResultWrapped
                } else {
                    ResultAbi::Plain
                }
            || abi.borrow_source.is_some()
            || abi.borrowed_return_recovery.is_some()
        {
            return None;
        }
    }
    Some(Recipe { kind })
}
pub(crate) fn selected_in_env(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> Option<Recipe> {
    selected_in_env_with(ty, env, facts, selected)
}
fn selected_in_env_with(
    ty: &JavaType,
    env: &TypeEnv,
    facts: &FactSet,
    select: fn(&str, &FactSet) -> Option<Recipe>,
) -> Option<Recipe> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return None;
    };
    let prefix = name.split('.').next()?;
    if !args.is_empty()
        || env.is_type_parameter_name(name)
        || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
    {
        return None;
    }
    let scope = env.scoped_type_prefix_bindings();
    if name.contains('.') && scope.is_some_and(|s| s.get(prefix).is_some()) {
        return None;
    }
    let scoped = scope.and_then(|s| s.get(name));
    if scoped.is_some_and(|s| s.is_none()) {
        return None;
    }
    let owner = env
        .static_type_alias(name)
        .or_else(|| scoped.flatten())
        .unwrap_or(name);
    if scoped.is_some_and(|s| s.as_deref() != Some(owner)) {
        return None;
    }
    select(owner, facts)
}
/// A null literal has no exact external fact key. Select its logical result
/// only through one compatible descriptor of the current native provider.
/// This does not publish an executable METHOD or an original-body permission.
pub(crate) fn null_argument_return_type(
    receiver: &JavaType,
    name: &str,
    actual: &[JavaType],
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    if !actual.iter().any(crate::resolve::is_null_type) {
        return None;
    }
    let recipe = selected_in_env_with(receiver, env, facts, selected_logical_schema)?;
    let mut candidates = recipe.kind.operations().into_iter().filter(|op| {
        if crate::parser::to_snake_case(op.java) != crate::parser::to_snake_case(name) {
            return false;
        }
        let formal = op.params();
        formal.len() == actual.len()
            && formal.iter().zip(actual).all(|(formal, actual)| {
                if crate::resolve::is_null_type(actual) {
                    matches!(
                        formal,
                        JavaType::Array(_) | JavaType::Named { .. } | JavaType::String
                    )
                } else {
                    crate::facts::type_pattern_matches_external_java_type(
                        &crate::facts::type_pattern_for_external_java_type(formal),
                        actual,
                    )
                }
            })
    });
    let selected = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    // The logical selector independently checks every declared effect and ABI,
    // including effective overrides, result schema and checked completion.
    Some(selected.returned())
}
/// A logical result contract only. Executable lowering independently requires
/// the exact original METHOD and current emitting frame.
pub(crate) fn charset_access_operation(
    receiver: &JavaType,
    name: &str,
    arity: usize,
    resolved: Option<&crate::java_ir::ResolvedCall>,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<CharsetReferenceWitness> {
    if arity != 0 {
        return None;
    }
    let recipe = selected_in_env(receiver, env, facts)?;
    let op = recipe.kind.operations().into_iter().find(|op| {
        matches!(op.java, "charset" | "detectedCharset")
            && crate::parser::to_snake_case(op.java) == crate::parser::to_snake_case(name)
    })?;
    if let Some(call) = resolved {
        if !call.invocation_is_consistent()
            || call.kind != crate::java_ir::CallKind::Instance
            || selected(&call.declaring_type, facts) != Some(recipe)
            || crate::parser::to_snake_case(&call.rust_name)
                != crate::parser::to_snake_case(op.java)
            || !call.arg_target_types.is_empty()
            || crate::types::without_nullable(&call.return_type) != &op.returned()
        {
            return None;
        }
    }
    CharsetReferenceWitness::selected(facts)
}
impl CharsetReferenceWitness {
    pub(crate) fn selected(facts: &FactSet) -> Option<Self> {
        crate::native_charset_original_provider::selected("java.nio.charset.Charset", facts)?;
        Some(Self { factories: false })
    }
    pub(crate) fn with_factories(facts: &FactSet) -> Option<Self> {
        Self::selected(facts)?;
        Kind::ALL.into_iter().try_for_each(|kind| {
            selected_logical_schema(kind.owner(), facts).map(|_| ())
        })?;
        Some(Self { factories: true })
    }
    pub(crate) fn has_factory_view(&self) -> bool {
        self.factories
    }
    pub(crate) fn physical_name(&self, sync: bool) -> &'static str {
        match (self.factories, sync) {
            (false, false) => "JavaLocalCharset",
            (false, true) => "JavaSyncCharset",
            (true, false) => "JavaLocalCharsetWithFactories",
            (true, true) => "JavaSyncCharsetWithFactories",
        }
    }
    pub(crate) fn current(&self, facts: &FactSet) -> bool {
        let current = if self.factories { Self::with_factories(facts) } else { Self::selected(facts) };
        current.is_some()
    }
}
pub(crate) fn slot_rust_type(shape: &RustSlotShape, facts: &FactSet) -> Option<RustType> {
    let java = shape
        .optional_element_type()
        .unwrap_or_else(|| shape.java_ty.clone());
    let JavaType::Named { name, args } = &java else {
        return None;
    };
    let kind = kind(name)?;
    if !args.is_empty()
        || crate::effective_facts::EffectiveFacts::new(facts)
            .parsed_source_controls_native_carrier(&java)
    {
        return None;
    }
    let recipe = selected(name, facts)?;
    if shape
        .nominal_java_ty
        .as_ref()
        .is_some_and(|nominal| selected_in_env(nominal, &TypeEnv::default(), facts) != Some(recipe))
        || shape.view != ViewShape::Native
        || shape.dispatch != DispatchShape::Concrete
        || !shape.nested_native_allocations.is_empty()
        || !shape.nested_collection_views.is_empty()
        || shape.erased_reference_storage.paths().next().is_some()
    {
        return Some(RustType::Raw(
            "compile_error!(\"native coder root lost its complete physical header schema\")".into(),
        ));
    }
    let value = RustType::Named(recipe.physical(shape.native_allocation.sync()).into());
    let nullable = shape.optional_element_type().is_some();
    let value = if nullable {
        RustType::Option(Box::new(value))
    } else {
        value
    };
    Some(match shape.ownership {
        OwnershipShape::Owned | OwnershipShape::CopyValue => value,
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow => {
            if nullable && shape.borrow_target == crate::slot_shape::BorrowTarget::Payload {
                let RustType::Option(inner) = value else {
                    unreachable!()
                };
                RustType::Option(Box::new(RustType::Ref {
                    mutable: shape.ownership == OwnershipShape::MutableBorrow,
                    lifetime: None,
                    inner,
                }))
            } else {
                RustType::Ref {
                    mutable: shape.ownership == OwnershipShape::MutableBorrow,
                    lifetime: None,
                    inner: Box::new(value),
                }
            }
        }
    })
}

/// Access-only Charset view produced by a genuine coder operation. It is not
/// an incremental factory or SOURCE adapter permission.
pub(crate) fn charset_reference_slot_rust_type(
    shape: &RustSlotShape,
    facts: &FactSet,
) -> Option<RustType> {
    let ViewShape::NativeCharsetReference(witness) = &shape.view else {
        return None;
    };
    let logical = |ty: &JavaType| matches!(crate::types::without_nullable(ty),JavaType::Named{name,args}if args.is_empty()&&matches!(name.as_str(),"Charset"|"java.nio.charset.Charset"));
    if !witness.current(facts)
        || !logical(&shape.java_ty)
        || crate::effective_facts::EffectiveFacts::new(facts)
            .parsed_source_controls_native_carrier(crate::types::without_nullable(&shape.java_ty))
        || shape.nominal_java_ty.as_ref().is_some_and(|ty| {
            crate::effective_facts::EffectiveFacts::new(facts)
                .parsed_source_controls_native_carrier(crate::types::without_nullable(ty))
        })
        || shape
            .nominal_java_ty
            .as_ref()
            .is_some_and(|ty| !logical(ty))
        || shape.dispatch != DispatchShape::Concrete
        || !shape.nested_native_allocations.is_empty()
        || !shape.nested_collection_views.is_empty()
        || shape.erased_reference_storage.paths().next().is_some()
    {
        return Some(RustType::Raw(
            "compile_error!(\"native Charset access view lost its current root schema\")".into(),
        ));
    }
    let value = RustType::Named(witness.physical_name(shape.native_allocation.sync()).into());
    let nullable = shape.optional_element_type().is_some();
    let value = if nullable {
        RustType::Option(Box::new(value))
    } else {
        value
    };
    Some(match shape.ownership {
        OwnershipShape::Owned | OwnershipShape::CopyValue => value,
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow => {
            if nullable && shape.borrow_target == crate::slot_shape::BorrowTarget::Payload {
                let RustType::Option(inner) = value else {
                    unreachable!()
                };
                RustType::Option(Box::new(RustType::Ref {
                    mutable: shape.ownership == OwnershipShape::MutableBorrow,
                    lifetime: None,
                    inner,
                }))
            } else {
                RustType::Ref {
                    mutable: shape.ownership == OwnershipShape::MutableBorrow,
                    lifetime: None,
                    inner: Box::new(value),
                }
            }
        }
    })
}
