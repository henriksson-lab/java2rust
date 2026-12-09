//! Physical native Charset leaf producers, distinct from owning root slots.
//! Exact current FIELD/METHOD selection plus the default executable recipe is
//! required. Neither a type spelling nor a requested destination mints a leaf.
use crate::{
    facts::{CallableKind, FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness},
    java_ir::JavaType,
    original_java_authority::{InvocationMode, OriginalCallSiteId, OriginalFieldSiteId},
    original_string_type_binding::{PreparedCurrentFieldSelection, PreparedCurrentMethodSelection},
    rust_ir::RustType,
    slot_shape::{OwnershipShape, RustSlotShape, ViewShape},
};

const CHARSET: &str = "java.nio.charset.Charset";
const CONSTANTS: &str = "java.nio.charset.StandardCharsets";
const DESCRIPTOR: &str = "Ljava/nio/charset/Charset;";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Producer {
    Constant { name: String, site: OriginalFieldSiteId },
    Method { name: String, site: OriginalCallSiteId },
}

/// Private construction keeps this physical leaf separate from an arbitrary
/// logical Charset. A later root-wrapper migration must explicitly convert it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltinProducerWitness { producer: Producer }

fn owner_is_current(facts: &FactSet) -> bool {
    crate::native_operation_backend::default_owner(CHARSET, facts)
        && crate::native_charset_original_provider::selected(CHARSET, facts).is_some()
}
fn constant_is_current(name: &str, facts: &FactSet) -> bool {
    if !matches!(name, "US_ASCII" | "ISO_8859_1" | "UTF_8" | "UTF_16BE" | "UTF_16LE" | "UTF_16")
        || !owner_is_current(facts)
        || !crate::native_operation_backend::default_owner(CONSTANTS, facts)
    { return false; }
    let controls = |key: &crate::facts::FieldKey| {
        crate::facts::external_type_name_matches(key.type_name(), CONSTANTS)
            && crate::stdlib::canonical_external_field_name(key.field_name()) == name
    };
    !facts.external_field_facts.iter().any(|row|
        row.provenance != FactProvenance::BuiltinExternalModel && controls(&row.field))
        && !facts.external_field_value_facts.iter().any(|row|
            row.provenance != FactProvenance::BuiltinExternalModel && controls(&row.field))
        && !facts.unsupported_external_field_facts.iter().any(|row| controls(&row.field))
}
fn method_is_current(name: &str, facts: &FactSet) -> bool {
    let (arity, rust, result, args) = match name {
        "forName" => (1, "JavaNioCharsetCharset::for_name", ResultAbi::ResultWrapped,
            vec![FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed))]),
        "defaultCharset" => (0, "JavaNioCharsetCharset::default_charset", ResultAbi::Plain, vec![]),
        _ => return false,
    };
    if !owner_is_current(facts) || !crate::native_operation_backend::default_member(CHARSET, name, arity,
        &if arity == 1 { vec![JavaType::String] } else { vec![] }, facts)
    { return false; }
    let Some(abi) = facts.facade_abi_facts.iter().rev().find(|row|
        row.key.owner_type() == CHARSET && row.key.member_name() == name && row.key.arity() == arity)
    else { return false; };
    abi.provenance == FactProvenance::BuiltinExternalModel
        && abi.key.kind() == CallableKind::Method
        && matches!(abi.key.staticness(), Staticness::Static | Staticness::Unknown)
        && abi.rust_path == rust && abi.receiver == ReceiverAbi::AssociatedFunction
        && abi.args == args && abi.return_slot == FacadeSlot::Owned && abi.result == result
        && abi.borrow_source.is_none() && abi.borrowed_return_recovery.is_none()
}

impl BuiltinProducerWitness {
    pub(crate) fn from_field(current: &PreparedCurrentFieldSelection<'_>, facts: &FactSet) -> Option<Self> {
        let selected = current.original_selection();
        if selected.target_binary_owner() != CONSTANTS || selected.target_canonical_owner() != CONSTANTS
            || selected.target_origin() != "CLASS" || selected.target_module() != "java.base"
            || selected.target_source_owner().is_some() || selected.target_source_declaration().is_some()
            || !selected.is_static() || !selected.is_final()
            || !selected.modifiers().iter().any(|flag| flag == "PUBLIC")
            || selected.declared_erasure_descriptor() != DESCRIPTOR
            || selected.use_erasure_descriptor() != DESCRIPTOR
            || !constant_is_current(selected.name(), facts)
        { return None; }
        Some(Self { producer: Producer::Constant { name: selected.name().into(), site: selected.original_site().clone() } })
    }
    pub(crate) fn from_method(current: &PreparedCurrentMethodSelection<'_>, facts: &FactSet) -> Option<Self> {
        let selected = current.original_selection();
        let descriptor = match selected.java_name() {
            "forName" => "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
            "defaultCharset" => "()Ljava/nio/charset/Charset;",
            _ => return None,
        };
        if selected.target_binary_owner() != CHARSET || selected.target_origin() != "CLASS"
            || selected.target_module() != "java.base" || selected.target_source_owner().is_some()
            || selected.target_source_declaration().is_some() || selected.invocation_mode() != InvocationMode::Static
            || selected.declared_erasure_descriptor() != descriptor || selected.instantiated_descriptor() != descriptor
            || selected.invocation_result_descriptor() != DESCRIPTOR
            || !selected.modifiers().iter().any(|flag| flag == "PUBLIC")
            || !selected.modifiers().iter().any(|flag| flag == "STATIC")
            || !method_is_current(selected.java_name(), facts)
        { return None; }
        Some(Self { producer: Producer::Method { name: selected.java_name().into(), site: selected.original_site().clone() } })
    }
    /// The six explicit standard constants have FIELD provenance. The native
    /// process default has its own METHOD provenance.
    pub(crate) fn standard_constant_name(&self, facts: &FactSet) -> Option<&str> {
        if !self.current(facts) { return None; }
        match &self.producer {
            Producer::Constant { name, .. } => Some(name),
            Producer::Method { .. } => None,
        }
    }

    pub(crate) fn is_default_charset_method(&self, facts: &FactSet) -> bool {
        matches!(&self.producer, Producer::Method { name, .. } if name == "defaultCharset")
            && self.current(facts)
    }

    pub(crate) fn current(&self, facts: &FactSet) -> bool {
        match &self.producer {
            Producer::Constant { name, .. } => constant_is_current(name, facts),
            Producer::Method { name, .. } => method_is_current(name, facts),
        }
    }
    pub(crate) fn shape(self) -> RustSlotShape {
        let mut shape = RustSlotShape::for_storage(JavaType::Named { name: CHARSET.into(), args: vec![] });
        shape.ownership = OwnershipShape::Owned;
        shape.view = ViewShape::NativeCharsetBuiltin(Box::new(self));
        shape
    }
}

pub(crate) fn slot_rust_type(shape: &RustSlotShape, facts: &FactSet) -> Option<RustType> {
    let ViewShape::NativeCharsetBuiltin(witness) = &shape.view else { return None; };
    let logical = |ty: &JavaType| matches!(ty, JavaType::Named { name, args }
        if args.is_empty() && matches!(name.as_str(), "Charset" | CHARSET));
    let valid = shape.dispatch == crate::slot_shape::DispatchShape::Concrete
        && logical(&shape.java_ty) && shape.nominal_java_ty.as_ref().is_none_or(logical)
        && !shape.native_allocation.shared() && !shape.native_allocation.interior_mutable()
        && shape.nested_native_allocations.is_empty() && shape.nested_collection_views.is_empty()
        && shape.erased_reference_storage.paths().next().is_none()
        && witness.current(facts);
    if !valid { return Some(RustType::Raw("compile_error!(\"native Charset builtin producer lost its current physical recipe\")".into())); }
    let leaf = RustType::Named("JavaNioCharsetCharset".into());
    Some(match shape.ownership {
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow => RustType::Ref {
            mutable: shape.ownership == OwnershipShape::MutableBorrow, lifetime: None, inner: Box::new(leaf),
        },
        _ => leaf,
    })
}
