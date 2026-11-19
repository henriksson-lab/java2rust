//! Canonical erased-reference ABI is independent of native retention placement.
//! A demand never serves as proof that an opaque Object producer is canonical.
use crate::java_ir::JavaType;
use crate::original_java_authority::{OriginalDeclarationId, OriginalTypeUseId, VerifiedTypeUse};
use crate::slot_shape::RustSlotShape;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ErasedReferenceLayout {
    #[default]
    LegacyOpaque,
    CanonicalHeader,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ErasedReferenceStorage {
    canonical_paths: Vec<Vec<usize>>,
}
impl ErasedReferenceStorage {
    pub fn at(&self, path: &[usize]) -> ErasedReferenceLayout {
        if self.canonical_paths.iter().any(|p| p == path) {
            ErasedReferenceLayout::CanonicalHeader
        } else {
            ErasedReferenceLayout::LegacyOpaque
        }
    }
    pub fn paths(&self) -> impl Iterator<Item = &[usize]> {
        self.canonical_paths.iter().map(Vec::as_slice)
    }
    pub(crate) fn has_nested(&self) -> bool {
        self.canonical_paths.iter().any(|p| !p.is_empty())
    }
    pub(crate) fn root_only(&self) -> Self {
        Self {
            canonical_paths: self
                .canonical_paths
                .iter()
                .filter(|p| p.is_empty())
                .cloned()
                .collect(),
        }
    }
    pub(crate) fn join(&mut self, other: &Self) {
        for path in &other.canonical_paths {
            self.insert(path)
        }
    }
    pub(crate) fn require_canonical_at(&mut self, path: &[usize]) {
        self.insert(path)
    }
    fn insert(&mut self, path: &[usize]) {
        if self.at(path) == ErasedReferenceLayout::LegacyOpaque {
            self.canonical_paths.push(path.to_vec());
            self.canonical_paths.sort();
        }
    }
    pub(crate) fn child(&self, index: usize) -> Self {
        Self {
            canonical_paths: self
                .canonical_paths
                .iter()
                .filter_map(|p| p.strip_prefix(&[index]).map(<[usize]>::to_vec))
                .collect(),
        }
    }
    pub(crate) fn prefix(&self, prefix: &[usize]) -> Self {
        Self {
            canonical_paths: self
                .canonical_paths
                .iter()
                .map(|p| prefix.iter().chain(p).copied().collect())
                .collect(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeRawCollectionOwner {
    List,
    Collection,
    ArrayList,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedRawCollectionDeclaration {
    use_binding: VerifiedTypeUse,
    owner: NativeRawCollectionOwner,
}
impl VerifiedRawCollectionDeclaration {
    pub fn from_owned_binding(binding: &VerifiedTypeUse) -> Option<Self> {
        let owner = match binding.selected_type() {
            "DECLARED[java.util.List;module=java.base;origin=CLASS;args=[]]" => {
                NativeRawCollectionOwner::List
            }
            "DECLARED[java.util.Collection;module=java.base;origin=CLASS;args=[]]" => {
                NativeRawCollectionOwner::Collection
            }
            "DECLARED[java.util.ArrayList;module=java.base;origin=CLASS;args=[]]" => {
                NativeRawCollectionOwner::ArrayList
            }
            _ => return None,
        };
        Some(Self {
            use_binding: binding.clone(),
            owner,
        })
    }
    pub fn origin(&self) -> &OriginalDeclarationId {
        self.use_binding.original().declaration()
    }
    /// Exact original TYPE-use role, range and parameter ordinal. The enclosing
    /// declaration alone cannot distinguish two raw parameters of one method.
    pub(crate) fn type_use_origin(&self) -> &OriginalTypeUseId {
        self.use_binding.original()
    }
    pub fn native_owner(&self) -> NativeRawCollectionOwner {
        self.owner
    }
    /// Physical storage only; original Java raw descriptor remains nominal.
    /// Never call this for a NewClass diamond or a same-spelled unproved type.
    pub(crate) fn materialize(
        &self,
        origin: &OriginalDeclarationId,
        declared: &RustSlotShape,
    ) -> Result<RustSlotShape, &'static str> {
        if self.origin() != origin {
            return Err("raw collection declaration identity mismatch");
        }
        let base = crate::types::without_nullable(&declared.java_ty);
        let JavaType::Named { name, args } = base else {
            return Err("raw declaration is not a named collection");
        };
        let aliases: &[&str] = match self.owner {
            NativeRawCollectionOwner::List => &["List", "java.util.List"],
            NativeRawCollectionOwner::Collection => &["Collection", "java.util.Collection"],
            NativeRawCollectionOwner::ArrayList => &["ArrayList", "java.util.ArrayList"],
        };
        if !aliases.contains(&name.as_str()) {
            return Err("resolved raw declaration owner mismatch");
        }
        let object = crate::types::nullable_java_type(JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        });
        if args.as_slice() == [object]
            && matches!(crate::types::without_nullable(declared.nominal_java_type()),JavaType::Named{args,..}if args.is_empty())
        {
            let mut shape = declared.clone();
            shape.erased_reference_storage.insert(&[0]);
            return Ok(shape);
        }
        if !args.is_empty() {
            return Err("raw schema does not replace declared type arguments");
        }
        let nominal = declared.nominal_java_type().clone();
        let physical = JavaType::Named {
            name: match self.owner {
                NativeRawCollectionOwner::List => "java.util.List",
                NativeRawCollectionOwner::Collection => "java.util.Collection",
                NativeRawCollectionOwner::ArrayList => "java.util.ArrayList",
            }
            .into(),
            args: vec![crate::types::nullable_java_type(JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            })],
        };
        let mut shape = declared.clone();
        shape.java_ty = if matches!(declared.java_ty, JavaType::Nullable(_)) {
            crate::types::nullable_java_type(physical)
        } else {
            physical
        };
        shape.retain_nominal_java_type(&nominal);
        shape.erased_reference_storage.insert(&[0]);
        Ok(shape)
    }
}

/// The operation plan earns this receipt from an actual typed source/native
/// original-header protocol. It is never inferred from Shared or Box<dyn Any>.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CanonicalProducerReceipt {
    TypedLocalHeader,
    TypedSyncHeader,
    ExistingLocalHeader,
    ExistingSyncHeader,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeaderProducerPlan {
    PreserveLegacy,
    CanonicalLocal,
    CanonicalSync,
    LocalizeSync,
    NeedsCanonicalIngress,
    NeedsSynchronizedProducer,
}
pub(crate) fn producer_plan(
    target: ErasedReferenceLayout,
    synchronized: bool,
    receipt: Option<CanonicalProducerReceipt>,
) -> HeaderProducerPlan {
    use CanonicalProducerReceipt::*;
    use HeaderProducerPlan::*;
    if target == ErasedReferenceLayout::LegacyOpaque && !synchronized {
        return PreserveLegacy;
    }
    match (synchronized, receipt) {
        (false, Some(TypedLocalHeader | ExistingLocalHeader)) => CanonicalLocal,
        (false, Some(TypedSyncHeader | ExistingSyncHeader)) => LocalizeSync,
        (true, Some(TypedSyncHeader | ExistingSyncHeader)) => CanonicalSync,
        (true, Some(TypedLocalHeader | ExistingLocalHeader)) => NeedsSynchronizedProducer,
        (_, None) => NeedsCanonicalIngress,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_erased_storage_join_is_finite_and_child_projection_is_exact() {
        let mut a = ErasedReferenceStorage::default();
        a.insert(&[0, 1]);
        a.insert(&[1]);
        let b = a.clone();
        a.join(&b);
        assert_eq!(a, b);
        assert_eq!(a.child(0).at(&[1]), ErasedReferenceLayout::CanonicalHeader);
        assert_eq!(a.child(0).at(&[]), ErasedReferenceLayout::LegacyOpaque);
        assert_eq!(a.child(1).at(&[]), ErasedReferenceLayout::CanonicalHeader);
        assert_eq!(
            a.child(0).prefix(&[0]).paths().collect::<Vec<_>>(),
            vec![&[0, 1][..]]
        );
    }
    #[test]
    fn canonical_erased_storage_demand_does_not_create_receipt_or_sync_upgrade() {
        use CanonicalProducerReceipt::*;
        use HeaderProducerPlan::*;
        assert_eq!(
            producer_plan(ErasedReferenceLayout::CanonicalHeader, false, None),
            NeedsCanonicalIngress
        );
        for r in [TypedLocalHeader, ExistingLocalHeader] {
            assert_eq!(
                producer_plan(ErasedReferenceLayout::CanonicalHeader, true, Some(r)),
                NeedsSynchronizedProducer
            );
        }
        for r in [TypedSyncHeader, ExistingSyncHeader] {
            assert_eq!(
                producer_plan(ErasedReferenceLayout::CanonicalHeader, false, Some(r)),
                LocalizeSync
            );
            assert_eq!(
                producer_plan(ErasedReferenceLayout::CanonicalHeader, true, Some(r)),
                CanonicalSync
            );
        }
    }
}

#[cfg(test)]
mod rendered_abi_tests {
    use super::*;
    fn object() -> RustSlotShape {
        RustSlotShape::for_storage(JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        })
    }
    fn render(shape: &RustSlotShape) -> String {
        crate::emit::emit_type(
            &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                shape,
                &Default::default(),
                &Default::default(),
            ),
        )
    }
    #[test]
    fn canonical_erased_storage_actual_renderer_distinguishes_legacy_shared_and_header() {
        let mut shape = object();
        let legacy = render(&shape);
        shape.native_allocation =
            crate::storage_strategy::StoragePlacement::new(true, false, false);
        assert_eq!(render(&shape), legacy);
        assert!(legacy.contains("Box<dyn"));
        shape.erased_reference_storage.insert(&[]);
        assert_eq!(render(&shape), "JavaErasedValue");
        shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
        assert_eq!(render(&shape), "JavaSyncErasedReference");
    }
    #[test]
    fn canonical_erased_storage_actual_renderer_preserves_nullable_carrier_borrow() {
        let mut shape = object();
        shape.java_ty = crate::types::nullable_java_type(shape.java_ty);
        shape.erased_reference_storage.insert(&[]);
        assert_eq!(render(&shape), "Option<JavaErasedValue>");
        shape.ownership = crate::slot_shape::OwnershipShape::SharedBorrow;
        assert_eq!(render(&shape), "Option<&JavaErasedValue>");
        shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        assert_eq!(render(&shape), "&Option<JavaErasedValue>");
    }
}

/// One immutable source-storage index per usage analysis. Resolution keeps
/// original Java descriptors; only this physical-storage channel is enriched.
#[derive(Debug, Clone, Default)]
pub(crate) struct RawStorageIndex {
    // Parameter ordinals are finite; MAX/ MAX-1 tag field/return roles.
    // Constructor keys contain `:` (impossible in a Java method name).
    stored_type_uses: std::collections::HashMap<(String, String, usize), (OriginalTypeUseId, JavaType)>,
    fields: std::collections::HashMap<(String, String), JavaType>,
    returns: std::collections::HashMap<(String, String), JavaType>,
    params: std::collections::HashMap<(String, String, usize), JavaType>,
    constructor_params: std::collections::HashMap<(String, String, usize), JavaType>,
}
impl RawStorageIndex {
    pub(crate) fn new(program: &crate::java_ir::Program, facts: &crate::facts::FactSet) -> Self {
        let mut index = Self::default();
        if facts.original_raw_collection_context.is_none() {
            return index;
        }
        fn walk(
            ty: &crate::java_ir::TypeDecl,
            facts: &crate::facts::FactSet,
            index: &mut RawStorageIndex,
        ) {
            for member in &ty.members {
                match member {
                    crate::java_ir::Member::Field(field) => {
                        if let Some(origin) = &field.original_type_use {
                            index.stored_type_uses.insert((ty.name.clone(), field.name.clone(), usize::MAX), (origin.clone(), field.ty.clone()));
                        }
                        if let Some(physical) = physical_type_for_origin(
                            field.original_type_use.as_ref(),
                            &field.ty,
                            facts,
                        ) {
                            index
                                .fields
                                .insert((ty.name.clone(), field.name.clone()), physical);
                        }
                    }
                    crate::java_ir::Member::Method(method) => {
                        let name = crate::java_signature::source_method_rust_name(method);
                        if let Some(origin) = method.original_type_context.as_ref().and_then(|c| c.return_at(method.span)) {
                            index.stored_type_uses.insert((ty.name.clone(), name.clone(), usize::MAX-1), (origin.clone(), method.return_type.clone()));
                        }
                        for (n, param) in method.params.iter().enumerate() {
                            if let Some(origin) = method.original_type_context.as_ref().and_then(|c| c.parameter_at(method.span, n)) {
                                index.stored_type_uses.insert((ty.name.clone(), name.clone(), n), (origin.clone(), param.ty.clone()));
                            }
                        }
                        if let Some(origin) = method
                            .original_type_context
                            .as_ref()
                            .and_then(|c| c.return_at(method.span))
                            && let Some(physical) =
                                physical_type_for_origin(Some(origin), &method.return_type, facts)
                        {
                            index
                                .returns
                                .insert((ty.name.clone(), name.clone()), physical);
                        }
                        for (n, param) in method.params.iter().enumerate() {
                            if let Some(origin) = method
                                .original_type_context
                                .as_ref()
                                .and_then(|c| c.parameter_at(method.span, n))
                                && let Some(physical) =
                                    physical_type_for_origin(Some(origin), &param.ty, facts)
                            {
                                index
                                    .params
                                    .insert((ty.name.clone(), name.clone(), n), physical);
                            }
                        }
                    }
                    crate::java_ir::Member::Constructor(ctor) => {
                        let name = ctor.rust_name.clone().unwrap_or_else(|| "new".into());
                        for (n, param) in ctor.params.iter().enumerate() {
                            if let Some(origin) = ctor.original_type_context.as_ref().and_then(|c| c.parameter_at(ctor.span, n)) {
                                index.stored_type_uses.insert((ty.name.clone(), format!("@ctor:{name}"), n), (origin.clone(), param.ty.clone()));
                            }
                        }
                        for (n, param) in ctor.params.iter().enumerate() {
                            if let Some(origin) = ctor
                                .original_type_context
                                .as_ref()
                                .and_then(|c| c.parameter_at(ctor.span, n))
                                && let Some(physical) =
                                    physical_type_for_origin(Some(origin), &param.ty, facts)
                            {
                                index
                                    .constructor_params
                                    .insert((ty.name.clone(), name.clone(), n), physical);
                            }
                        }
                    }
                    crate::java_ir::Member::Type(child) => walk(child, facts, index),
                    _ => {}
                }
            }
        }
        for ty in &program.types {
            walk(ty, facts, &mut index);
        }
        index
    }
    pub(crate) fn stored_erased_read(&self, owner: &str, member: &str, position: usize, path: &[usize], facts: &crate::facts::FactSet) -> Option<JavaType> {
        let (origin, root) = self.stored_type_uses.get(&(owner.into(), member.into(), position))?;
        verified_native_erased_stored_read(origin, root, path, facts)
    }
    pub(crate) fn field(&self, owner: &str, name: &str) -> Option<JavaType> {
        self.fields.get(&(owner.into(), name.into())).cloned()
    }
    pub(crate) fn result(&self, call: &crate::java_ir::ResolvedCall) -> Option<JavaType> {
        self.returns
            .get(&(call.declaring_type.clone(), call.rust_name.clone()))
            .cloned()
    }
    pub(crate) fn param(&self, owner: &str, name: &str, index: usize) -> Option<JavaType> {
        self.params
            .get(&(owner.into(), name.into(), index))
            .cloned()
    }
    pub(crate) fn constructor_param(
        &self,
        owner: &str,
        name: &str,
        index: usize,
    ) -> Option<JavaType> {
        self.constructor_params
            .get(&(owner.into(), name.into(), index))
            .cloned()
    }
}

pub(crate) fn physical_type_for_origin(
    origin: Option<&crate::original_java_authority::OriginalTypeUseId>,
    declared: &JavaType,
    facts: &crate::facts::FactSet,
) -> Option<JavaType> {
    let receipt = facts
        .original_raw_collection_context
        .as_ref()?
        .declaration(origin?)?;
    receipt
        .materialize(
            receipt.origin(),
            &RustSlotShape::for_storage(declared.clone()),
        )
        .ok()
        .map(|shape| shape.java_ty)
}

pub(crate) fn canonical_header_slot(shape: &RustSlotShape, facts: &crate::facts::FactSet) -> bool {
    crate::effective_facts::EffectiveFacts::new(facts).native_erased_object_carrier(&shape.java_ty)
        && (shape.native_allocation.sync()
            || shape.erased_reference_storage.at(&[]) == ErasedReferenceLayout::CanonicalHeader)
}

#[cfg(test)]
mod canonical_erased_conversion_tests {
    use super::*;
    use crate::conversion_plan::{
        DispatchCoercionPolicy, OwnershipCoercionPolicy, dispatch_coercion_policy_with_facts,
        ownership_coercion_policy,
    };
    use crate::slot_shape::{BorrowTarget, OwnershipShape};
    #[test]
    fn canonical_erased_storage_never_upgrades_legacy_any_or_local_shared_demand() {
        let facts = crate::facts::FactSet::default();
        let mut legacy = RustSlotShape::for_storage(JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        });
        let mut canonical = legacy.clone();
        canonical.erased_reference_storage.require_canonical_at(&[]);
        assert!(matches!(
            dispatch_coercion_policy_with_facts(&legacy, &canonical, &facts),
            DispatchCoercionPolicy::Unsupported { .. }
        ));
        legacy.native_allocation =
            crate::storage_strategy::StoragePlacement::new(true, false, false);
        assert!(matches!(
            dispatch_coercion_policy_with_facts(&legacy, &canonical, &facts),
            DispatchCoercionPolicy::Unsupported { .. }
        ));
        assert_eq!(
            dispatch_coercion_policy_with_facts(&canonical, &legacy, &facts),
            DispatchCoercionPolicy::BoxCanonicalErasedHeader
        );
        assert!(!canonical_header_slot(
            &RustSlotShape::for_storage(JavaType::Primitive(crate::java_ir::PrimitiveType::Int)),
            &facts
        ));
    }
    #[test]
    fn canonical_erased_storage_borrow_recovery_clones_the_header_and_preserves_null_shell() {
        let facts = crate::facts::FactSet::default();
        for nullable in [false, true] {
            let ty = JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![],
            };
            let mut owned = RustSlotShape::for_storage(if nullable {
                crate::types::nullable_java_type(ty)
            } else {
                ty
            });
            owned.erased_reference_storage.require_canonical_at(&[]);
            for mutable in [false, true] {
                let mut borrowed = owned.clone();
                borrowed.borrow_target = BorrowTarget::Carrier;
                borrowed.ownership = if mutable {
                    OwnershipShape::MutableBorrow
                } else {
                    OwnershipShape::SharedBorrow
                };
                assert!(matches!(
                    ownership_coercion_policy(&borrowed, &owned, &facts),
                    OwnershipCoercionPolicy::RecoverOwnedWithClone {
                        policy:
                            crate::conversion_plan::CloneRecoveryPolicy::ProvenCloneCapability { .. }
                    }
                ));
                assert_eq!(
                    borrowed.erased_reference_storage,
                    owned.erased_reference_storage
                );
            }
        }
    }
}

/// A physical erased READ of one selected native stored child, not a Java
/// wildcard substitution or a permission to write arbitrary values through it.
pub(crate) fn verified_native_erased_stored_read(
    origin: &OriginalTypeUseId, root: &JavaType, path: &[usize], facts: &crate::facts::FactSet,
) -> Option<JavaType> {
    if path.is_empty() || !facts.original_raw_collection_context.as_ref()?.native_erased_read_at(origin, path) { return None; }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let mut current = root.clone();
    for index in path {
        let parent = crate::types::optional_element_type(&current).unwrap_or(current);
        let stored = matches!(parent, JavaType::Array(_))
            || effective.retained_native_container_kind(&parent).is_some()
            || effective.native_iterable_element_type(&parent).is_some()
            || effective.native_cursor_element_type(&parent).is_some()
            || effective.native_map_entry_type_args(&parent).is_some();
        if !stored || effective.has_parsed_source_definition(&parent) { return None; }
        if let JavaType::Named { name, .. } = &parent {
            if effective.external_rust_crate_mapping_pack_for_type(name).is_some()
                || facts.external_crate_type_mapping_for(name).is_some_and(|f| f.provenance != crate::facts::FactProvenance::BuiltinExternalModel)
            { return None; }
        }
        current = if matches!(parent, JavaType::Array(_)) {
            RustSlotShape::native_child_type_at_path(&parent, &[*index])?
        } else { crate::shape_projection::native_protocol_child_java_type(&parent, *index, &effective)? };
    }
    effective.native_erased_object_carrier(&current).then_some(current)
}
