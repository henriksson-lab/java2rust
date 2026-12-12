use std::collections::{HashMap, HashSet};

use crate::binding_id::{BindingId, BindingKind};
use crate::facts::{ExternalFactLookupIndex, FactSet};
use crate::java_ir::{
    Expr, JavaType, Member, MethodDecl, Modifier, Param, Program, Stmt, TypeDecl,
};
use crate::representation::RepresentationPlan;
use crate::shape_projection::{
    borrowed_string_content_shape, indexed_assignment_shape_with_facts,
    indexed_read_shape_for_access_with_facts,
    project_java_value_shape as project_java_value_shape_with_representations,
};
use crate::signature::{
    ConstructorSignaturePlan, LocalPlan, MethodSignaturePlan, ParamPlan, SignaturePlan,
};
use crate::slot_shape::{OwnershipShape, RustSlotShape, ViewShape};
use crate::types::{TypeEnv, infer_expr_type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImmutableCollectionViewMutationProfile {
    Empty,
    NonEmpty,
}

#[cfg(test)]
mod source_binding_alias_contracts {
    use super::*;

    fn local_id(name: &str, ordinal: usize) -> BindingId {
        BindingId::new(BindingKind::Local, name, ordinal)
    }
    fn slot(ty: PrimitiveType) -> RustSlotShape {
        RustSlotShape::for_storage(JavaType::Primitive(ty))
    }
    use crate::java_ir::PrimitiveType;

    #[test]
    fn parameter_source_keys_keep_shapes_ids_and_access_names_in_both_orders() {
        for declaration in ["int read_pos, long ReadPos", "long ReadPos, int read_pos"] {
            let parsed = crate::parser::parse_java_source(&format!("class Parameters {{ void call({declaration}) {{}} }}"));
            assert!(!parsed.diagnostics.has_errors());
            let Member::Method(method) = &parsed.program.types[0].members[0] else { unreachable!() };
            let mut params = method.params.clone();
            for (index, param) in params.iter_mut().enumerate() {
                param.binding = Some(BindingId::new(BindingKind::Param, &param.source_name, index));
            }
            let plans = params.iter().map(|param| ParamPlan::new(
                param.name.clone(), param.ty.clone(), false, RustSlotShape::for_storage(param.ty.clone()), false,
            )).collect::<Vec<_>>();
            let mut env = ShapeEnv::new();
            insert_param_shapes(&mut env, &params, &plans);
            for param in &params {
                assert_eq!(env.local_shape(&param.source_name).unwrap().java_ty, param.ty, "{declaration}");
                assert_eq!(env.binding_id(&param.source_name), param.binding.as_ref(), "{declaration}");
                assert_eq!(env.binding_access_name(&param.source_name), Some(if param.source_name == "ReadPos" {
                    "__java_value_ReadPos"
                } else { "read_pos" }), "{declaration}");
            }
            assert_ne!(env.binding_id("ReadPos"), env.binding_id("read_pos"));
        }

        let parsed = crate::parser::parse_java_source("class Names { int self__=7; void call(int self) {} }");
        assert!(!parsed.diagnostics.has_errors());
        let Member::Field(field) = &parsed.program.types[0].members[0] else { unreachable!() };
        let Member::Method(method) = &parsed.program.types[0].members[1] else { unreachable!() };
        let mut params = method.params.clone();
        params[0].binding = Some(BindingId::new(BindingKind::Param, "self", 0));
        let plans = vec![ParamPlan::new(params[0].name.clone(), params[0].ty.clone(), false,
            slot(PrimitiveType::Int), false)];
        let mut env = ShapeEnv::new();
        env.insert_field_shape(field.name.clone(), slot(PrimitiveType::Int));
        let field_id = env.binding_id(&field.name).unwrap().clone();
        insert_param_shapes(&mut env, &params, &plans);
        assert_eq!(env.binding_access_name("self"), Some("self__"));
        assert_eq!(env.binding_id("self__"), Some(&field_id), "a Rust access alias is not a Java parameter declaration");
        assert_eq!(env.binding_access_name("self__"), None);
        assert!(env.local_shape("self__").is_none());
        assert_eq!(env.field_shape("self__").unwrap().java_ty, JavaType::Primitive(PrimitiveType::Int));

        let names = crate::java_naming::source_binding_rust_names(["self", "self__"]);
        assert_ne!(names["self"], names["self__"], "one callable naming plan covers signature and later local declarations");
        let mut env = ShapeEnv::new();
        insert_param_shapes_with_access_names(&mut env, &params, &plans, &names);
        let param_id = env.binding_id("self").unwrap().clone();
        assert!(env.insert_source_local_shape_with_access_name_java_type_and_binding(
            "self__".into(), "self__".into(), names["self__"].clone(), slot(PrimitiveType::Int),
            JavaType::Primitive(PrimitiveType::Int), Some(local_id("self__", 0)),
        ));
        assert_eq!(env.binding_access_name("self"), Some(names["self"].as_str()));
        assert_eq!(env.binding_id("self"), Some(&param_id));
    }

    #[test]
    fn sequential_source_locals_preserve_other_bindings_fields_reservations_and_block_scopes() {
        let integer = JavaType::Primitive(PrimitiveType::Int);
        let long = JavaType::Primitive(PrimitiveType::Long);
        let outer_id = local_id("read_pos", 0);
        let inner_id = local_id("ReadPos", 1);
        let mut outer = ShapeEnv::new();
        assert!(outer.insert_source_local_shape_with_access_name_java_type_and_binding(
            "read_pos".into(), "read_pos".into(), "read_pos".into(), slot(PrimitiveType::Int), integer.clone(), Some(outer_id.clone()),
        ));
        let mut inner = outer.clone();
        // Initializers see the old scope; declaration registration is explicit
        // and sequential, not a prebinding of the whole nested block.
        assert!(inner.local_shape("ReadPos").is_none());
        assert_eq!(inner.local_type("read_pos"), Some(&integer));
        assert!(!inner.insert_source_local_shape_with_access_name_java_type_and_binding(
            "ReadPos".into(), "read_pos".into(), "__java_value_ReadPos".into(), slot(PrimitiveType::Long), long.clone(), Some(inner_id.clone()),
        ));
        assert_eq!(inner.local_shape("read_pos").unwrap().java_ty, integer);
        assert_eq!(inner.binding_id("read_pos"), Some(&outer_id));
        assert_eq!(inner.binding_access_name("read_pos"), Some("read_pos"));
        assert_eq!(inner.local_shape("ReadPos").unwrap().java_ty, long);
        assert_eq!(inner.binding_id("ReadPos"), Some(&inner_id));
        assert_eq!(inner.binding_access_name("ReadPos"), Some("__java_value_ReadPos"));
        assert!(outer.local_shape("ReadPos").is_none());
        assert_eq!(outer.binding_id("read_pos"), Some(&outer_id));

        let mut field_scope = ShapeEnv::new();
        field_scope.insert_field_shape("read_pos", slot(PrimitiveType::Int));
        let field_id = field_scope.binding_id("read_pos").unwrap().clone();
        assert!(!field_scope.insert_source_local_shape_with_access_name_java_type_and_binding(
            "ReadPos".into(), "read_pos".into(), "__java_value_ReadPos".into(), slot(PrimitiveType::Long), long.clone(), Some(inner_id.clone()),
        ));
        assert!(field_scope.local_shape("read_pos").is_none());
        assert_eq!(field_scope.field_shape("read_pos").unwrap().java_ty, integer);
        assert_eq!(field_scope.binding_id("read_pos"), Some(&field_id));

        let mut future = ShapeEnv::new();
        future.insert_binding_access_name("read_pos", "read_pos");
        assert!(!future.insert_source_local_shape_with_access_name_java_type_and_binding(
            "ReadPos".into(), "read_pos".into(), "__java_value_ReadPos".into(), slot(PrimitiveType::Long), long.clone(), Some(inner_id.clone()),
        ));
        assert!(future.local_shape("read_pos").is_none());
        assert!(future.insert_source_local_shape_with_access_name_java_type_and_binding(
            "read_pos".into(), "read_pos".into(), "read_pos".into(), slot(PrimitiveType::Int), integer, Some(outer_id),
        ));
        assert_eq!(future.binding_id("ReadPos"), Some(&inner_id));

        let mut same = ShapeEnv::new();
        same.insert_local_shape_with_java_type_and_binding("read_pos", slot(PrimitiveType::Int),
            JavaType::Primitive(PrimitiveType::Int), Some(inner_id.clone()));
        assert!(same.insert_source_local_shape_with_access_name_java_type_and_binding(
            "ReadPos".into(), "read_pos".into(), "__java_value_ReadPos".into(), slot(PrimitiveType::Long), long, Some(inner_id.clone()),
        ));
        assert_eq!(same.binding_id("read_pos"), Some(&inner_id));
        assert_eq!(same.local_shape("read_pos").unwrap().java_ty, JavaType::Primitive(PrimitiveType::Long));
    }
}

#[derive(Debug, Clone, Default)]
pub struct ShapeEnv {
    types: TypeEnv,
    field_materialization_errors: Vec<String>,
    rejected_field_initializer_scope: bool,
    local_shapes: HashMap<String, RustSlotShape>,
    field_shapes: HashMap<String, RustSlotShape>,
    static_field_names: HashMap<String, String>,
    static_field_access_names: HashMap<String, String>,
    static_field_owners: HashMap<String, String>,
    ambiguous_static_field_owners: HashSet<String>,
    static_storage_field_names: HashMap<String, String>,
    static_storage_field_access_names: HashMap<String, String>,
    /// Declaring type of each static-storage field, so a reference from a
    /// *nested* class qualifies the accessor with the class that owns it
    /// instead of assuming `Self`
    /// ([0037](../claude_audits/done/0037-nested-class-outer-static-read-is-capture.md)).
    static_storage_field_owners: HashMap<String, String>,
    /// Bare static names shared by more than one source type have no global
    /// owner.  Recording the last declaration made lowering depend on batch
    /// order and could redirect `logger` (or any repeated field) to a peer.
    ambiguous_static_storage_field_owners: HashSet<String>,
    /// The type whose members this environment was built for, when known.
    current_type: Option<String>,
    type_static_storage_field_names: HashMap<(String, String), String>,
    type_static_storage_field_access_names: HashMap<(String, String), String>,
    instance_field_access_names: HashMap<String, String>,
    instance_field_names: HashSet<String>,
    binding_access_names: HashMap<String, String>,
    binding_ids: HashMap<String, BindingId>,
    binding_occurrences: HashMap<(BindingKind, String), usize>,
    proven_non_null_locals: HashSet<BindingId>,
    native_plain_object_locals: HashSet<BindingId>,
    projected_comparator_locals: HashMap<BindingId, crate::original_java_authority::OriginalDeclarationId>,
    /// Synthetic locals that preserve a Java constructor argument evaluated
    /// once and then read more than once by a flattened constructor body.
    /// Ordinary callable liveness cannot mention these post-analysis names,
    /// so owned slot lowering must conservatively retain the staged value.
    repeated_materialized_argument_locals: HashSet<BindingId>,
    map_key_set_view_receivers: HashMap<String, Expr>,
    map_key_set_view_receivers_by_binding: HashMap<BindingId, Expr>,
    map_values_view_receivers: HashMap<String, Expr>,
    map_values_view_receivers_by_binding: HashMap<BindingId, Expr>,
    map_entry_set_view_receivers: HashMap<String, Expr>,
    map_entry_set_view_receivers_by_binding: HashMap<BindingId, Expr>,
    map_entry_value_receivers: HashMap<String, Expr>,
    map_entry_value_receivers_by_binding: HashMap<BindingId, Expr>,
    shared_native_map_locals: HashSet<BindingId>,
    shared_native_map_fields: HashSet<String>,
    live_native_map_entry_locals: HashSet<BindingId>,
    native_map_entry_tuple_locals: HashSet<BindingId>,
    unmodifiable_collection_view_sources: HashMap<String, Expr>,
    unmodifiable_collection_view_sources_by_binding: HashMap<BindingId, Expr>,
    immutable_collection_view_locals: HashMap<String, ImmutableCollectionViewMutationProfile>,
    immutable_collection_view_locals_by_binding:
        HashMap<BindingId, ImmutableCollectionViewMutationProfile>,
    fixed_size_list_view_args: HashMap<String, Vec<Expr>>,
    fixed_size_list_view_args_by_binding: HashMap<BindingId, Vec<Expr>>,
    simple_map_entry_values: HashMap<String, (Expr, Expr)>,
    simple_map_entry_values_by_binding: HashMap<BindingId, (Expr, Expr)>,
    simple_immutable_map_entry_locals: HashSet<String>,
    simple_immutable_map_entry_locals_by_binding: HashSet<BindingId>,
    nested_array2_locals: HashSet<String>,
    nested_array2_locals_by_binding: HashSet<BindingId>,
    /// A nonescaping Java row local represented by its already-evaluated row
    /// index. Element reads and writes project through the owning ndarray,
    /// avoiding a Rust borrow whose lifetime would otherwise span unrelated
    /// accesses to the same matrix.
    array_row_projection_owners: HashMap<String, Expr>,
    array_row_projection_owners_by_binding: HashMap<BindingId, Expr>,
}

impl ShapeEnv {
    pub(crate) fn field_materialization_errors(&self) -> &[String] {
        &self.field_materialization_errors
    }
    pub(crate) fn record_field_materialization_error(&mut self, reason:String) {
        self.field_materialization_errors.push(reason);
    }
    pub fn new() -> Self {
        Self::default()
    }

    pub fn type_env(&self) -> &TypeEnv {
        &self.types
    }

    pub(crate) fn set_source_emission(
        &mut self,
        plan: std::sync::Arc<crate::source_emission::SourceEmissionPlan>,
    ) {
        self.types.set_source_emission(plan);
    }

    pub(crate) fn mark_shared_native_map_local(&mut self, name: &str) {
        if let Some(binding) = self.binding_ids.get(name) {
            self.shared_native_map_locals.insert(binding.clone());
        }
    }

    pub(crate) fn is_shared_native_map_local(&self, name: &str) -> bool {
        self.binding_ids
            .get(name)
            .is_some_and(|binding| self.shared_native_map_locals.contains(binding))
    }

    pub(crate) fn mark_shared_native_map_field(&mut self, name: impl Into<String>) {
        self.shared_native_map_fields.insert(name.into());
    }

    pub(crate) fn is_shared_native_map_field(&self, name: &str) -> bool {
        self.shared_native_map_fields.contains(name)
            || self
                .instance_field_access_name(name)
                .is_some_and(|access| self.shared_native_map_fields.contains(access))
    }

    pub(crate) fn mark_live_native_map_entry_local(&mut self, name: &str) {
        if let Some(binding) = self.binding_ids.get(name) {
            self.native_map_entry_tuple_locals.remove(binding);
            self.live_native_map_entry_locals.insert(binding.clone());
        }
    }

    pub(crate) fn is_live_native_map_entry_local(&self, name: &str) -> bool {
        self.binding_ids
            .get(name)
            .is_some_and(|binding| self.live_native_map_entry_locals.contains(binding))
    }

    pub(crate) fn mark_native_map_entry_tuple_local(&mut self, name: &str) {
        if let Some(binding) = self.binding_ids.get(name) {
            self.live_native_map_entry_locals.remove(binding);
            self.native_map_entry_tuple_locals.insert(binding.clone());
        }
    }

    pub(crate) fn insert_map_key_set_view_receiver(
        &mut self,
        name: impl Into<String>,
        receiver: Expr,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.map_key_set_view_receivers_by_binding
                .insert(binding, receiver);
        } else {
            self.map_key_set_view_receivers.insert(name, receiver);
        }
    }

    pub(crate) fn insert_map_values_view_receiver(
        &mut self,
        name: impl Into<String>,
        receiver: Expr,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.map_values_view_receivers_by_binding
                .insert(binding, receiver);
        } else {
            self.map_values_view_receivers.insert(name, receiver);
        }
    }

    pub(crate) fn insert_map_entry_set_view_receiver(
        &mut self,
        name: impl Into<String>,
        receiver: Expr,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.map_entry_set_view_receivers_by_binding
                .insert(binding, receiver);
        } else {
            self.map_entry_set_view_receivers.insert(name, receiver);
        }
    }

    pub(crate) fn insert_map_entry_value_receiver(
        &mut self,
        name: impl Into<String>,
        receiver: Expr,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.map_entry_value_receivers_by_binding
                .insert(binding, receiver);
        } else {
            self.map_entry_value_receivers.insert(name, receiver);
        }
    }

    pub(crate) fn insert_unmodifiable_collection_view_source(
        &mut self,
        name: impl Into<String>,
        source: Expr,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.unmodifiable_collection_view_sources_by_binding
                .insert(binding, source);
        } else {
            self.unmodifiable_collection_view_sources
                .insert(name, source);
        }
    }

    pub(crate) fn insert_fixed_size_list_view_args(
        &mut self,
        name: impl Into<String>,
        args: Vec<Expr>,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.fixed_size_list_view_args_by_binding
                .insert(binding, args);
        } else {
            self.fixed_size_list_view_args.insert(name, args);
        }
    }

    pub(crate) fn insert_immutable_collection_view_local(
        &mut self,
        name: impl Into<String>,
        profile: ImmutableCollectionViewMutationProfile,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.immutable_collection_view_locals_by_binding
                .insert(binding, profile);
        }
        self.immutable_collection_view_locals.insert(name, profile);
    }

    pub(crate) fn insert_simple_map_entry_value(
        &mut self,
        name: impl Into<String>,
        key: Expr,
        value: Expr,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.simple_map_entry_values_by_binding
                .insert(binding, (key, value));
        } else {
            self.simple_map_entry_values.insert(name, (key, value));
        }
    }

    pub(crate) fn forget_simple_map_entry_value(&mut self, name: &str) {
        if let Some(binding) = self.binding_ids.get(name) {
            self.simple_map_entry_values_by_binding.remove(binding);
            self.simple_immutable_map_entry_locals_by_binding
                .remove(binding);
        }
        self.simple_map_entry_values.remove(name);
        self.simple_immutable_map_entry_locals.remove(name);
    }

    pub(crate) fn insert_simple_immutable_map_entry_local(&mut self, name: impl Into<String>) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.simple_immutable_map_entry_locals_by_binding
                .insert(binding);
        } else {
            self.simple_immutable_map_entry_locals.insert(name);
        }
    }

    pub(crate) fn simple_map_entry_local_is_immutable(&self, name: &str) -> bool {
        if let Some(binding) = self.binding_ids.get(name) {
            return self
                .simple_immutable_map_entry_locals_by_binding
                .contains(binding);
        }
        self.simple_immutable_map_entry_locals.contains(name)
    }

    pub(crate) fn forget_map_entry_value_receiver(&mut self, name: &str) {
        if let Some(binding) = self.binding_ids.get(name) {
            self.map_entry_value_receivers_by_binding.remove(binding);
        }
        self.map_entry_value_receivers.remove(name);
    }

    pub(crate) fn insert_nested_array2_local(&mut self, name: impl Into<String>) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.nested_array2_locals_by_binding.insert(binding);
        } else {
            self.nested_array2_locals.insert(name);
        }
    }

    pub(crate) fn local_uses_nested_array2_slice(&self, name: &str) -> bool {
        if let Some(binding) = self.binding_ids.get(name) {
            return self.nested_array2_locals_by_binding.contains(binding);
        }
        self.nested_array2_locals.contains(name)
    }

    pub(crate) fn insert_array_row_projection_owner(
        &mut self,
        name: impl Into<String>,
        owner: Expr,
    ) {
        let name = name.into();
        if let Some(binding) = self.binding_ids.get(&name).cloned() {
            self.array_row_projection_owners_by_binding
                .insert(binding, owner);
        } else {
            self.array_row_projection_owners.insert(name, owner);
        }
    }

    pub(crate) fn array_row_projection_owner(&self, name: &str) -> Option<&Expr> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self.array_row_projection_owners_by_binding.get(binding);
        }
        self.array_row_projection_owners.get(name)
    }

    fn clear_local_side_facts(&mut self, name: &str) {
        if let Some(binding) = self.binding_ids.get(name) {
            self.proven_non_null_locals.remove(binding);
            self.native_plain_object_locals.remove(binding);
            self.native_map_entry_tuple_locals.remove(binding);
            self.repeated_materialized_argument_locals.remove(binding);
            self.map_key_set_view_receivers_by_binding.remove(binding);
            self.map_values_view_receivers_by_binding.remove(binding);
            self.map_entry_set_view_receivers_by_binding.remove(binding);
            self.map_entry_value_receivers_by_binding.remove(binding);
            self.unmodifiable_collection_view_sources_by_binding
                .remove(binding);
            self.immutable_collection_view_locals_by_binding
                .remove(binding);
            self.fixed_size_list_view_args_by_binding.remove(binding);
            self.simple_map_entry_values_by_binding.remove(binding);
            self.simple_immutable_map_entry_locals_by_binding
                .remove(binding);
            self.nested_array2_locals_by_binding.remove(binding);
            self.array_row_projection_owners_by_binding.remove(binding);
        }
        self.map_key_set_view_receivers.remove(name);
        self.map_values_view_receivers.remove(name);
        self.map_entry_set_view_receivers.remove(name);
        self.map_entry_value_receivers.remove(name);
        self.unmodifiable_collection_view_sources.remove(name);
        self.immutable_collection_view_locals.remove(name);
        self.fixed_size_list_view_args.remove(name);
        self.simple_map_entry_values.remove(name);
        self.simple_immutable_map_entry_locals.remove(name);
        self.nested_array2_locals.remove(name);
        self.array_row_projection_owners.remove(name);
    }

    fn clear_local_side_facts_for_access_name(&mut self, name: &str, access_name: &str) {
        self.clear_local_side_facts(name);
        if access_name != name
            && self.source_compatibility_alias_available(access_name, self.binding_id(name))
        {
            self.clear_local_side_facts(access_name);
        }
    }

    pub(crate) fn map_key_set_view_receiver(&self, name: &str) -> Option<&Expr> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self.map_key_set_view_receivers_by_binding.get(binding);
        }
        self.map_key_set_view_receivers.get(name)
    }

    pub(crate) fn map_values_view_receiver(&self, name: &str) -> Option<&Expr> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self.map_values_view_receivers_by_binding.get(binding);
        }
        self.map_values_view_receivers.get(name)
    }

    pub(crate) fn map_entry_set_view_receiver(&self, name: &str) -> Option<&Expr> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self.map_entry_set_view_receivers_by_binding.get(binding);
        }
        self.map_entry_set_view_receivers.get(name)
    }

    pub(crate) fn map_entry_value_receiver(&self, name: &str) -> Option<&Expr> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self.map_entry_value_receivers_by_binding.get(binding);
        }
        self.map_entry_value_receivers.get(name)
    }

    pub(crate) fn unmodifiable_collection_view_source(&self, name: &str) -> Option<&Expr> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self
                .unmodifiable_collection_view_sources_by_binding
                .get(binding);
        }
        self.unmodifiable_collection_view_sources.get(name)
    }

    pub(crate) fn fixed_size_list_view_args(&self, name: &str) -> Option<&[Expr]> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self
                .fixed_size_list_view_args_by_binding
                .get(binding)
                .map(Vec::as_slice);
        }
        self.fixed_size_list_view_args.get(name).map(Vec::as_slice)
    }

    pub(crate) fn immutable_collection_view_local(
        &self,
        name: &str,
    ) -> Option<ImmutableCollectionViewMutationProfile> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self
                .immutable_collection_view_locals_by_binding
                .get(binding)
                .copied();
        }
        self.immutable_collection_view_locals.get(name).copied()
    }

    pub(crate) fn simple_map_entry_value(&self, name: &str) -> Option<(&Expr, &Expr)> {
        if let Some(binding) = self.binding_ids.get(name) {
            return self
                .simple_map_entry_values_by_binding
                .get(binding)
                .map(|(key, value)| (key, value));
        }
        self.simple_map_entry_values
            .get(name)
            .map(|(key, value)| (key, value))
    }

    pub fn insert_local(&mut self, name: impl Into<String>, ty: JavaType) {
        let name = name.into();
        self.clear_local_side_facts(&name);
        self.local_shapes
            .insert(name.clone(), RustSlotShape::for_storage(ty.clone()));
        self.types.insert_local(name.clone(), ty);
        self.bind_name(BindingKind::Local, name);
    }

    pub(crate) fn mark_callable_local(&mut self, name: impl Into<String>) {
        self.types.mark_callable_local(name);
    }

    pub(crate) fn mark_comparator_object_local(&mut self, name: impl Into<String>) {
        self.types.mark_comparator_object_local(name);
    }

    pub(crate) fn mark_comparator_object_field(&mut self, name: impl Into<String>) {
        self.types.mark_comparator_object_field(name);
    }

    pub fn insert_field(&mut self, name: impl Into<String>, ty: JavaType) {
        let name = name.into();
        self.field_shapes
            .insert(name.clone(), RustSlotShape::for_storage(ty.clone()));
        self.types.insert_field(name.clone(), ty);
        self.instance_field_names
            .insert(crate::parser::to_snake_case(&name));
        self.bind_name(BindingKind::Field, name);
    }

    pub fn insert_local_shape(&mut self, name: impl Into<String>, shape: RustSlotShape) {
        let name = name.into();
        self.clear_local_side_facts(&name);
        self.types.insert_local(name.clone(), shape.java_ty.clone());
        self.local_shapes.insert(name.clone(), shape);
        self.bind_name(BindingKind::Local, name);
    }

    pub fn insert_local_shape_with_java_type(
        &mut self,
        name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let name = name.into();
        self.clear_local_side_facts(&name);
        self.types.insert_local(name.clone(), java_ty);
        self.local_shapes.insert(name.clone(), shape);
        self.bind_name(BindingKind::Local, name);
    }

    pub fn insert_local_shape_with_java_type_and_binding(
        &mut self,
        name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
        binding: Option<BindingId>,
    ) {
        let name = name.into();
        self.clear_local_side_facts(&name);
        self.types.insert_local(name.clone(), java_ty);
        self.local_shapes.insert(name.clone(), shape);
        if let Some(binding) = binding {
            self.binding_ids.insert(name, binding);
        } else {
            self.bind_name(BindingKind::Local, name);
        }
    }

    pub(crate) fn insert_local_shape_with_access_name_and_java_type(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        self.clear_local_side_facts_for_access_name(&name, &access_name);
        self.insert_local_shape_with_java_type(name.clone(), shape, java_ty);
        self.record_binding_access_names(&name, &access_name);
    }

    pub(crate) fn insert_local_shape_with_access_name_java_type_and_binding(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
        binding: Option<BindingId>,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        self.clear_local_side_facts_for_access_name(&name, &access_name);
        self.insert_local_shape_with_java_type_and_binding(
            name.clone(),
            shape,
            java_ty,
            binding.clone(),
        );
        self.bind_access_name_alias(&name, &access_name, binding);
        self.record_binding_access_names(&name, &access_name);
    }

    /// Register a declaration after its initializer has been lowered. The
    /// source spelling owns the binding; the parser's compatibility key must
    /// never replace another source local, parameter, field or reserved name.
    pub(crate) fn insert_source_local_shape_with_access_name_java_type_and_binding(
        &mut self,
        source_name: String,
        parser_name: String,
        access_name: String,
        shape: RustSlotShape,
        java_ty: JavaType,
        binding: Option<BindingId>,
    ) -> bool {
        let same_name = parser_name == source_name;
        let install_alias = !same_name
            && self.source_compatibility_alias_available(&parser_name, binding.as_ref());
        self.insert_local_shape_with_access_name_java_type_and_binding(
            source_name.clone(), access_name.clone(), shape.clone(), java_ty.clone(), binding,
        );
        if install_alias {
            let binding = self.binding_id(&source_name).cloned();
            self.insert_local_shape_with_access_name_java_type_and_binding(
                parser_name, access_name, shape, java_ty, binding,
            );
        }
        same_name || install_alias
    }

    fn source_compatibility_alias_available(&self, alias: &str, binding: Option<&BindingId>) -> bool {
        if let Some(existing) = self.binding_id(alias) {
            return binding.is_some_and(|binding| existing == binding);
        }
        !self.local_shapes.contains_key(alias)
            && !self.field_shapes.contains_key(alias)
            && self.types.local_type(alias).is_none()
            && self.types.field_type_exact(alias).is_none()
            && self.types.static_member_import_owner(alias).is_none()
            && !self.binding_access_names.contains_key(alias)
            && !self.instance_field_names.contains(alias)
            && !self.static_field_names.contains_key(alias)
            && !self.static_storage_field_names.contains_key(alias)
            && !self.ambiguous_static_field_owners.contains(alias)
            && !self.ambiguous_static_storage_field_owners.contains(alias)
    }

    pub fn insert_param_shape_with_java_type(
        &mut self,
        name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let name = name.into();
        self.types.insert_param(name.clone(), java_ty);
        self.local_shapes.insert(name.clone(), shape);
        self.bind_name(BindingKind::Param, name);
    }

    pub fn insert_param_shape_with_java_type_and_binding(
        &mut self,
        name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
        binding: Option<BindingId>,
    ) {
        let name = name.into();
        self.types.insert_param(name.clone(), java_ty);
        self.local_shapes.insert(name.clone(), shape);
        if let Some(binding) = binding {
            self.binding_ids.insert(name, binding);
        } else {
            self.bind_name(BindingKind::Param, name);
        }
    }

    pub(crate) fn insert_param_shape_with_access_name_and_java_type(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        self.insert_param_shape_with_java_type(name.clone(), shape, java_ty);
        self.record_binding_access_names(&name, &access_name);
    }

    pub(crate) fn insert_param_shape_with_access_name_java_type_and_binding(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
        binding: Option<BindingId>,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        self.insert_param_shape_with_java_type_and_binding(
            name.clone(),
            shape,
            java_ty,
            binding.clone(),
        );
        self.bind_access_name_alias(&name, &access_name, binding);
        self.record_binding_access_names(&name, &access_name);
    }

    pub(crate) fn insert_loop_variable_shape_with_access_name_and_binding(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        binding: Option<BindingId>,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        self.clear_local_side_facts_for_access_name(&name, &access_name);
        self.types.insert_local(name.clone(), shape.java_ty.clone());
        self.local_shapes.insert(name.clone(), shape);
        if let Some(binding) = binding {
            self.binding_ids.insert(name.clone(), binding.clone());
            self.bind_access_name_alias(&name, &access_name, Some(binding));
        } else {
            self.bind_name(BindingKind::LoopVariable, name.clone());
        }
        self.record_binding_access_names(&name, &access_name);
    }

    fn bind_access_name_alias(
        &mut self,
        name: &str,
        access_name: &str,
        binding: Option<BindingId>,
    ) {
        if name != access_name
            && let Some(binding) = binding
            && self.source_compatibility_alias_available(access_name, Some(&binding))
        {
            self.binding_ids.insert(access_name.to_string(), binding);
        }
    }

    fn record_binding_access_names(&mut self, name: &str, access_name: &str) {
        let alias_available = name == access_name
            || self.source_compatibility_alias_available(access_name, self.binding_id(name));
        self.binding_access_names.insert(name.to_string(), access_name.to_string());
        if alias_available {
            self.binding_access_names.insert(access_name.to_string(), access_name.to_string());
        }
    }

    fn insert_catch_param_with_binding(
        &mut self,
        name: impl Into<String>,
        ty: JavaType,
        binding: Option<BindingId>,
    ) {
        let name = name.into();
        self.clear_local_side_facts(&name);
        self.local_shapes
            .insert(name.clone(), RustSlotShape::for_storage(ty.clone()));
        self.types.insert_local(name.clone(), ty);
        if let Some(binding) = binding {
            self.binding_ids.insert(name, binding);
        } else {
            self.bind_name(BindingKind::CatchParam, name);
        }
    }

    pub(crate) fn insert_catch_param_with_access_name_and_binding(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        ty: JavaType,
        binding: Option<BindingId>,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        self.clear_local_side_facts_for_access_name(&name, &access_name);
        self.insert_catch_param_with_binding(name.clone(), ty, binding.clone());
        self.bind_access_name_alias(&name, &access_name, binding);
        self.record_binding_access_names(&name, &access_name);
    }

    /// A matched SOURCE catch materializes an actual owning header before its
    /// Java body runs. Preserve that physical shape separately from the Java
    /// declaration and retain the original catch binding/access-name identity.
    pub(crate) fn insert_catch_param_shape_with_access_name_java_type_and_binding(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
        binding: Option<BindingId>,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        self.clear_local_side_facts_for_access_name(&name, &access_name);
        self.insert_catch_param_with_binding(name.clone(), java_ty, binding.clone());
        self.local_shapes.insert(name.clone(), shape);
        // TypeEnv normalizes a Rust raw identifier to the same Java local.
        // Its own just-inserted type is not a competing declaration. Publish
        // that exact access spelling under the same catch ID, while retaining
        // the generic collision veto for any independently bound access name.
        let raw_same_name = access_name.strip_prefix("r#") == Some(name.as_str())
            || name.strip_prefix("r#") == Some(access_name.as_str());
        if raw_same_name && self.binding_id(&access_name).is_none()
            && let Some(actual_binding) = self.binding_id(&name).cloned()
        {
            self.binding_ids.insert(access_name.clone(), actual_binding);
        }
        self.bind_access_name_alias(&name, &access_name, binding);
        self.record_binding_access_names(&name, &access_name);
    }

    pub(crate) fn set_scoped_type_prefix_bindings(&mut self,bindings:std::sync::Arc<crate::resolve::ScopedTypePrefixBindings>){self.types.set_scoped_type_prefix_bindings(bindings);}
    pub(crate) fn note_local_type_prefix(&mut self,local:&crate::java_ir::TypeDecl){self.types.note_local_type_prefix(local);}
    pub(crate) fn install_active_local_type(&mut self,binding:crate::resolve::ActiveLocalTypeBinding){self.types.install_active_local_type(binding);}
    pub(crate) fn set_callable_type_scope_span(&mut self,span:Option<(usize,usize)>){self.types.set_callable_type_scope_span(span);}


    pub fn insert_static_type_alias(
        &mut self,
        alias: impl Into<String>,
        type_name: impl Into<String>,
    ) {
        self.types.insert_static_type_alias(alias, type_name);
    }

    pub fn insert_static_type_alias_if_absent(
        &mut self,
        alias: impl Into<String>,
        type_name: impl Into<String>,
    ) {
        self.types
            .insert_static_type_alias_if_absent(alias, type_name);
    }

    pub fn insert_static_member_import(
        &mut self,
        member: impl Into<String>,
        owner_type: impl Into<String>,
    ) {
        self.types.insert_static_member_import(member, owner_type);
    }

    pub fn insert_type_param_bound(&mut self, name: impl Into<String>, bound: JavaType) {
        self.types.insert_type_param_bound(name, bound);
    }

    pub(crate) fn insert_type_param_declaration(
        &mut self,
        name: impl Into<String>,
        bound: Option<JavaType>,
    ) {
        self.types.insert_type_param_declaration(name, bound);
    }

    pub fn insert_field_shape(&mut self, name: impl Into<String>, shape: RustSlotShape) {
        let name = name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.types.insert_field(name.clone(), shape.java_ty.clone());
        self.field_shapes.insert(name.clone(), shape.clone());
        self.instance_field_names.insert(name.clone());
        if alias != name {
            if self.types.field_type(&alias).is_none() {
                self.types
                    .insert_field(alias.clone(), shape.java_ty.clone());
            }
            self.field_shapes.entry(alias.clone()).or_insert(shape);
            self.instance_field_names.insert(alias.clone());
        }
        let binding = self.bind_name(BindingKind::Field, name.clone());
        let alias = crate::parser::to_snake_case(&name);
        if alias != name {
            self.binding_ids.entry(alias).or_insert(binding);
        }
    }

    /// Enclosing instance members are lexically visible only when this class
    /// has no field of its own with that spelling. Locals remain independent:
    /// a constructor parameter must not hide a field in initializer scope.
    pub(crate) fn seed_lexical_outer_instance_fields(&mut self, outer: &Self) {
        for name in &outer.instance_field_names {
            if self.types.field_type_exact(name).is_none()
                && let Some(shape) = outer.field_shapes.get(name)
            {
                self.insert_field_shape(name.clone(), shape.clone());
            }
        }
    }

    fn insert_field_shape_with_access_name(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.insert_field_shape(name.clone(), shape);
        self.instance_field_access_names
            .insert(name.clone(), access_name.clone());
        if alias != name {
            self.instance_field_access_names
                .entry(alias.clone())
                .or_insert(access_name.clone());
        }
        self.instance_field_access_names
            .insert(access_name.clone(), access_name);
    }

    pub(crate) fn insert_field_shape_with_access_name_and_java_type(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.insert_field_shape_with_access_name(name.clone(), access_name, shape);
        self.types.insert_field(name, java_ty.clone());
        if self.types.field_type(&alias).is_none() {
            self.types.insert_field(alias, java_ty);
        }
    }

    pub fn insert_type_field_shape(
        &mut self,
        type_name: impl Into<String>,
        field_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let type_name = type_name.into();
        let field_name = field_name.into();
        let type_name_alias = crate::parser::to_snake_case(&type_name);
        let alias = crate::parser::to_snake_case(&field_name);
        self.types
            .insert_type_field(type_name.clone(), field_name.clone(), shape.java_ty.clone());
        self.types
            .insert_type_field(type_name.clone(), alias.clone(), shape.java_ty.clone());
        if type_name_alias != type_name {
            self.types.insert_type_field(
                type_name_alias.clone(),
                field_name,
                shape.java_ty.clone(),
            );
            self.types
                .insert_type_field(type_name_alias, alias, shape.java_ty.clone());
        }
    }

    pub fn insert_type_field_shape_with_java_type(
        &mut self,
        type_name: impl Into<String>,
        field_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let type_name = type_name.into();
        let field_name = field_name.into();
        let type_name_alias = crate::parser::to_snake_case(&type_name);
        let field_alias = crate::parser::to_snake_case(&field_name);
        self.insert_type_field_shape(type_name.clone(), field_name.clone(), shape);
        self.types
            .insert_type_field(type_name.clone(), field_name.clone(), java_ty.clone());
        self.types
            .insert_type_field(type_name.clone(), field_alias.clone(), java_ty.clone());
        if type_name_alias != type_name {
            self.types
                .insert_type_field(type_name_alias.clone(), field_name, java_ty.clone());
            self.types
                .insert_type_field(type_name_alias, field_alias, java_ty);
        }
    }

    pub(crate) fn insert_type_static_storage_field_shape_with_access_name(
        &mut self,
        type_name: impl Into<String>,
        field_name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let type_name = type_name.into();
        let field_name = field_name.into();
        let access_name = access_name.into();
        let type_name_alias = crate::parser::to_snake_case(&type_name);
        let alias = crate::parser::to_snake_case(&field_name);
        self.insert_type_field_shape(type_name.clone(), field_name.clone(), shape);
        self.type_static_storage_field_names
            .insert((type_name.clone(), field_name.clone()), field_name.clone());
        self.type_static_storage_field_names
            .entry((type_name.clone(), alias.clone()))
            .or_insert_with(|| field_name.clone());
        if type_name_alias != type_name {
            self.type_static_storage_field_names.insert(
                (type_name_alias.clone(), field_name.clone()),
                field_name.clone(),
            );
            self.type_static_storage_field_names
                .entry((type_name_alias, alias))
                .or_insert_with(|| field_name.clone());
        }
        self.type_static_storage_field_access_names
            .insert((type_name.clone(), field_name.clone()), access_name.clone());
        self.type_static_storage_field_access_names.insert(
            (crate::parser::to_snake_case(&type_name), field_name.clone()),
            access_name.clone(),
        );
        for key in [
            (type_name.clone(), crate::parser::to_snake_case(&field_name)),
            (
                crate::parser::to_snake_case(&type_name),
                crate::parser::to_snake_case(&field_name),
            ),
        ] {
            self.type_static_storage_field_access_names
                .entry(key)
                .or_insert_with(|| access_name.clone());
        }
    }

    fn insert_type_static_storage_field_shape_with_access_name_and_java_type(
        &mut self,
        type_name: impl Into<String>,
        field_name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let type_name = type_name.into();
        let field_name = field_name.into();
        let type_name_alias = crate::parser::to_snake_case(&type_name);
        let field_alias = crate::parser::to_snake_case(&field_name);
        self.insert_type_static_storage_field_shape_with_access_name(
            type_name.clone(),
            field_name.clone(),
            access_name,
            shape,
        );
        self.types
            .insert_type_field(type_name.clone(), field_name.clone(), java_ty.clone());
        self.types
            .insert_type_field(type_name.clone(), field_alias.clone(), java_ty.clone());
        if type_name_alias != type_name {
            self.types
                .insert_type_field(type_name_alias.clone(), field_name, java_ty.clone());
            self.types
                .insert_type_field(type_name_alias, field_alias, java_ty);
        }
    }

    pub fn insert_static_field_shape(&mut self, name: impl Into<String>, shape: RustSlotShape) {
        let name = name.into();
        self.insert_static_field_shape_with_access_name(name.clone(), name, shape);
    }

    fn insert_static_field_shape_with_access_name(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        let shape = if matches!(shape.java_ty, JavaType::String) {
            borrowed_string_content_shape()
        } else {
            shape
        };
        let alias = crate::parser::to_snake_case(&name);
        self.types.insert_field(name.clone(), shape.java_ty.clone());
        self.field_shapes.insert(name.clone(), shape.clone());
        self.types
            .insert_field(alias.clone(), shape.java_ty.clone());
        self.field_shapes.insert(alias.clone(), shape);
        let binding = self.bind_name(BindingKind::StaticField, name.clone());
        self.publish_binding(alias.clone(), binding);
        self.static_field_names.insert(name.clone(), name.clone());
        self.static_field_names
            .entry(alias.clone())
            .or_insert_with(|| name.clone());
        self.static_field_access_names
            .insert(name.clone(), access_name.clone());
        self.static_field_access_names
            .entry(alias)
            .or_insert(access_name);
    }

    fn insert_static_field_shape_with_access_name_and_java_type(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let name = name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.insert_static_field_shape_with_access_name(name.clone(), access_name, shape);
        self.types.insert_field(name, java_ty.clone());
        self.types.insert_field(alias, java_ty);
    }

    pub(crate) fn insert_static_field_shape_for_owner_with_access_name(
        &mut self,
        owner: impl Into<String>,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let owner = owner.into();
        let name = name.into();
        let access_name = access_name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.insert_static_field_shape_with_access_name(name.clone(), access_name.clone(), shape);
        self.record_static_field_owner(name, &owner);
        self.record_static_field_owner(access_name, &owner);
        self.record_static_field_owner(alias, &owner);
    }

    pub(crate) fn insert_preferred_static_field_shape_for_owner_with_access_name(
        &mut self,
        owner: impl Into<String>,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let owner = owner.into();
        let name = name.into();
        let access_name = access_name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.insert_static_field_shape_with_access_name(name.clone(), access_name.clone(), shape);
        for key in [name, access_name, alias] {
            // A source-summary copy can omit the initializer that proves a
            // `static final` field is emitted as an associated const. In that
            // case contextual seeding tentatively indexes the same bare name
            // as lazy static storage. The primary declaration is
            // authoritative: remove that stale bare storage route so slot
            // planning agrees with `lower_bare_name` and the emitted `&str`
            // constant ABI.
            self.static_storage_field_names.remove(&key);
            self.static_storage_field_access_names.remove(&key);
            self.static_storage_field_owners.remove(&key);
            self.ambiguous_static_storage_field_owners.remove(&key);
            self.ambiguous_static_field_owners.remove(&key);
            self.static_field_owners.insert(key, owner.clone());
        }
    }

    fn record_static_field_owner(&mut self, name: String, owner: &str) {
        if self.ambiguous_static_field_owners.contains(&name) {
            return;
        }
        match self.static_field_owners.get(&name) {
            Some(existing) if existing != owner => {
                self.static_field_owners.remove(&name);
                self.ambiguous_static_field_owners.insert(name);
            }
            Some(_) => {}
            None => {
                self.static_field_owners.insert(name, owner.to_string());
            }
        }
    }

    fn insert_static_storage_field_shape_with_access_name(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.types.insert_field(name.clone(), shape.java_ty.clone());
        self.field_shapes.insert(name.clone(), shape.clone());
        self.types
            .insert_field(alias.clone(), shape.java_ty.clone());
        self.field_shapes.insert(alias.clone(), shape);
        let binding = self.bind_name(BindingKind::StaticField, name.clone());
        self.publish_binding(alias.clone(), binding);
        self.static_storage_field_names
            .insert(name.clone(), name.clone());
        self.static_storage_field_names
            .entry(alias.clone())
            .or_insert_with(|| name.clone());
        self.static_storage_field_access_names
            .insert(name.clone(), access_name.clone());
        self.static_storage_field_access_names
            .entry(alias)
            .or_insert(access_name);
    }

    pub(crate) fn insert_static_storage_field_shape_owned_by_with_access_name(
        &mut self,
        owner: &str,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.insert_static_storage_field_shape_with_access_name(
            name.clone(),
            access_name.clone(),
            shape,
        );
        self.record_static_storage_field_owner(name, owner);
        self.record_static_storage_field_owner(access_name, owner);
        self.record_static_storage_field_owner(alias, owner);
    }

    pub(crate) fn insert_preferred_static_storage_field_shape_owned_by_with_access_name(
        &mut self,
        owner: &str,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
    ) {
        let name = name.into();
        let access_name = access_name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.insert_static_storage_field_shape_with_access_name(
            name.clone(),
            access_name.clone(),
            shape,
        );
        for key in [name, access_name, alias] {
            self.ambiguous_static_storage_field_owners.remove(&key);
            self.static_storage_field_owners
                .insert(key, owner.to_string());
        }
    }

    fn record_static_storage_field_owner(&mut self, name: String, owner: &str) {
        if self.ambiguous_static_storage_field_owners.contains(&name) {
            return;
        }
        match self.static_storage_field_owners.get(&name) {
            Some(existing) if existing != owner => {
                self.static_storage_field_owners.remove(&name);
                self.ambiguous_static_storage_field_owners.insert(name);
            }
            Some(_) => {}
            None => {
                self.static_storage_field_owners
                    .insert(name, owner.to_string());
            }
        }
    }

    /// The type declaring the static-storage field `name`, if known.
    pub fn static_storage_field_owner(&self, name: &str) -> Option<&str> {
        self.static_storage_field_owners
            .get(name)
            .map(String::as_str)
    }

    /// Records the type this environment lowers members of.
    pub fn set_current_type(&mut self, name: impl Into<String>) {
        self.current_type = Some(name.into());
    }

    pub(crate) fn bind_this_type(&mut self, ty: &TypeDecl) {
        self.types.bind_this_type(ty);
    }

    /// The source type whose lexical member scope this environment models.
    pub(crate) fn current_type(&self) -> Option<&str> {
        self.current_type.as_deref()
    }

    /// The Rust type to qualify an unqualified static-storage read with, or
    /// `None` when `Self` is right.
    ///
    /// A nested class's environment also carries the enclosing class's statics
    /// (they are in scope in Java), so `Self` names the wrong type whenever the
    /// declaring type is not the one being lowered
    /// ([0037](../claude_audits/done/0037-nested-class-outer-static-read-is-capture.md)).
    pub fn static_storage_accessor_qualifier(&self, name: &str) -> Option<String> {
        let owner = self.static_storage_field_owners.get(name)?;
        let current = self.current_type.as_ref()?;
        if owner == current {
            return None;
        }
        // The current type declaring it under its own key wins over a stale
        // cross-type record, whichever order the two seedings ran in.
        if self
            .type_static_storage_field_names
            .contains_key(&(current.clone(), name.to_string()))
        {
            return None;
        }
        Some(crate::java_naming::rust_name_for_java_named_type(owner))
    }

    fn insert_static_storage_field_shape_with_access_name_and_java_type(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
        shape: RustSlotShape,
        java_ty: JavaType,
    ) {
        let name = name.into();
        let alias = crate::parser::to_snake_case(&name);
        self.insert_static_storage_field_shape_with_access_name(name.clone(), access_name, shape);
        self.types.insert_field(name, java_ty.clone());
        self.types.insert_field(alias, java_ty);
    }

    pub fn binding_id(&self, name: &str) -> Option<&BindingId> {
        self.binding_ids.get(name)
    }

    pub(crate) fn mark_projected_comparator_local(
        &mut self, binding: &BindingId, method: &crate::original_java_authority::OriginalDeclarationId,
    ) {
        self.projected_comparator_locals.insert(binding.clone(), method.clone());
    }

    pub(crate) fn is_projected_comparator_local(
        &self, name: &str, method: &crate::original_java_authority::OriginalDeclarationId,
    ) -> bool {
        self.binding_id(name).and_then(|binding| self.projected_comparator_locals.get(binding)) == Some(method)
    }

    pub(crate) fn mark_native_plain_object_local(&mut self, name: &str) {
        if let Some(binding) = self.binding_ids.get(name) {
            self.native_plain_object_locals.insert(binding.clone());
        }
    }

    pub(crate) fn local_has_native_plain_object(&self, name: &str) -> bool {
        self.binding_ids.get(name)
            .is_some_and(|binding| self.native_plain_object_locals.contains(binding))
    }

    pub(crate) fn set_local_proven_non_null(&mut self, name: &str, proven_non_null: bool) {
        let Some(binding) = self.binding_ids.get(name) else {
            return;
        };
        if proven_non_null {
            self.proven_non_null_locals.insert(binding.clone());
        } else {
            self.proven_non_null_locals.remove(binding);
        }
    }

    pub(crate) fn local_is_proven_non_null(&self, name: &str) -> bool {
        self.binding_ids
            .get(name)
            .is_some_and(|binding| self.proven_non_null_locals.contains(binding))
    }

    pub(crate) fn mark_repeated_materialized_argument_local(&mut self, name: &str) {
        if let Some(binding) = self.binding_ids.get(name) {
            self.repeated_materialized_argument_locals
                .insert(binding.clone());
        }
    }

    pub(crate) fn is_repeated_materialized_argument_local(&self, name: &str) -> bool {
        self.binding_ids
            .get(name)
            .is_some_and(|binding| self.repeated_materialized_argument_locals.contains(binding))
    }

    fn bind_name(&mut self, kind: BindingKind, name: String) -> BindingId {
        let key = (kind, name.clone());
        let occurrence = self.binding_occurrences.entry(key).or_insert(0);
        let id = BindingId::new(kind, name.clone(), *occurrence);
        *occurrence += 1;
        self.publish_binding(name, id.clone());
        id
    }

    /// Field metadata is also seeded after callable parameters and locals.
    /// Keep those lexical declarations authoritative for a bare Java name;
    /// the independently stored field/owner maps still serve qualified access.
    fn publish_binding(&mut self, name: String, binding: BindingId) {
        if matches!(binding.kind(), BindingKind::Field | BindingKind::StaticField)
            && self.binding_ids.get(&name).is_some_and(|existing| matches!(existing.kind(),
                BindingKind::Param | BindingKind::Local | BindingKind::CatchParam | BindingKind::LoopVariable))
        {
            return;
        }
        self.binding_ids.insert(name, binding);
    }

    pub fn local_type(&self, name: &str) -> Option<&JavaType> {
        self.types.local_type(name)
    }

    /// Retain qualified member catalogs without copying a caller's lexical
    /// fields, imports, locals, aliases, binders or value side facts.
    pub(crate) fn inherit_qualified_field_catalog(&mut self, source: &Self) {
        self.types.inherit_qualified_field_catalog(&source.types);
        for (key,value) in &source.type_static_storage_field_names { self.type_static_storage_field_names.entry(key.clone()).or_insert_with(||value.clone()); }
        for (key,value) in &source.type_static_storage_field_access_names { self.type_static_storage_field_access_names.entry(key.clone()).or_insert_with(||value.clone()); }
    }
    pub(crate) fn reject_field_initializer_scope(&mut self) { self.rejected_field_initializer_scope=true; }
    pub(crate) fn field_initializer_scope_rejected(&self)->bool { self.rejected_field_initializer_scope }

    pub(crate) fn without_local_scope(&self) -> Self {
        let mut env = self.clone();
        for name in self.local_shapes.keys() {
            env.clear_local_side_facts(name);
        }
        env.local_shapes.clear();
        env.binding_ids.clear();
        env.binding_access_names.clear();
        env.types.clear_local_scope();
        env
    }

    pub(crate) fn fresh_local_name(&self, base: &str) -> String {
        let occupied = self
            .local_shapes
            .keys()
            .chain(self.binding_access_names.values())
            .cloned()
            .collect();
        crate::java_naming::allocate_rust_ident(base, &occupied)
    }

    pub(crate) fn insert_binding_access_name(
        &mut self,
        name: impl Into<String>,
        access_name: impl Into<String>,
    ) {
        self.binding_access_names
            .insert(name.into(), access_name.into());
    }

    pub fn binding_access_name(&self, name: &str) -> Option<&str> {
        self.binding_access_names.get(name).map(String::as_str)
    }

    pub fn field_type(&self, name: &str) -> Option<&JavaType> {
        self.types.field_type(name).or_else(|| {
            name.strip_prefix("this.")
                .and_then(|name| self.types.field_type(name))
        })
    }

    pub fn local_shape(&self, name: &str) -> Option<&RustSlotShape> {
        self.local_shapes.get(name)
    }

    /// Replace only the Rust storage shape of an existing local/parameter.
    ///
    /// Emission may refine a solved source parameter ABI to a retained shared
    /// handle.  Body lowering must see that same shape without disturbing the
    /// Java declared type, binding identity, or collision-safe access name.
    pub(crate) fn replace_local_shape_if_present(&mut self, name: &str, shape: RustSlotShape) {
        if let Some(existing) = self.local_shapes.get_mut(name) {
            *existing = shape;
        }
    }

    /// Local bindings available at the current lowering site. Anonymous-object
    /// lowering uses this to materialize captured outer values as adapter
    /// fields instead of leaving generated trait methods to capture a function
    /// environment.
    pub(crate) fn local_shapes(&self) -> impl Iterator<Item = (&str, &RustSlotShape)> {
        self.local_shapes
            .iter()
            .map(|(name, shape)| (name.as_str(), shape))
    }

    pub fn field_shape(&self, name: &str) -> Option<&RustSlotShape> {
        let plain = name.strip_prefix("this.").unwrap_or(name);
        self.field_shapes.get(plain).or_else(|| {
            // Match TypeEnv's lexical lookup: preserved source spellings need
            // exact bindings in the storage index as well as the type index.
            if crate::java_naming::java_name_part_looks_like_type(plain) {
                return None;
            }
            let alias = crate::parser::to_snake_case(plain);
            (alias != plain)
                .then(|| self.field_shapes.get(&alias))
                .flatten()
        })
    }

    pub fn is_static_field(&self, name: &str) -> bool {
        !self.bare_name_is_local(name)
            && (self.static_field_names.contains_key(name)
                || self.static_storage_field_names.contains_key(name))
    }

    pub fn is_instance_field(&self, name: &str) -> bool {
        self.instance_field_names.contains(name)
    }

    pub fn instance_field_access_name(&self, name: &str) -> Option<&str> {
        self.instance_field_access_names
            .get(name)
            .map(String::as_str)
    }

    pub fn static_field_access_name(&self, name: &str) -> Option<&str> {
        if self.bare_name_is_local(name) {
            return None;
        }
        self.static_field_access_names.get(name).map(String::as_str)
    }

    pub fn static_field_access_owner(&self, name: &str) -> Option<&str> {
        self.static_field_owners.get(name).map(String::as_str)
    }

    pub fn static_storage_field_access_name(&self, name: &str) -> Option<&str> {
        if self.bare_name_is_local(name) {
            return None;
        }
        self.static_storage_field_access_names
            .get(name)
            .map(String::as_str)
    }

    /// Whether an unqualified Java name resolves to a local or parameter.
    ///
    /// Context programs index package fields under both their source spelling
    /// and their Rust access spelling so qualified and inherited lookup can
    /// reuse one environment.  Those indexes must not outrank a lexical local:
    /// Java resolves a bare `g` to the local even when a package sibling has a
    /// static field or enum constant `G` whose Rust alias is also `g`.
    fn bare_name_is_local(&self, name: &str) -> bool {
        self.local_type(name).is_some() || {
            let alias = crate::parser::to_snake_case(name);
            alias != name && self.local_type(&alias).is_some()
        }
    }

    pub fn static_storage_field_semantic_name(&self, name: &str) -> Option<&str> {
        if self.bare_name_is_local(name) {
            return None;
        }
        self.static_storage_field_names
            .get(name)
            .map(String::as_str)
    }

    pub fn type_static_storage_field_access_name(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&str> {
        let alias = crate::parser::to_snake_case(field_name);
        [
            (type_name.to_string(), field_name.to_string()),
            (type_name.to_string(), alias.clone()),
            (
                crate::parser::to_snake_case(type_name),
                field_name.to_string(),
            ),
            (crate::parser::to_snake_case(type_name), alias),
        ]
        .into_iter()
        .find_map(|key| {
            self.type_static_storage_field_access_names
                .get(&key)
                .map(String::as_str)
        })
    }
}

fn is_this_expr(expr: &Expr) -> bool {
    matches!(expr, Expr::This) || matches!(expr, Expr::Var(name, _) if name == "this")
}

fn java_type_erased_occurrence_key(ty: &JavaType) -> String {
    match ty {
        JavaType::Nullable(inner) => java_type_erased_occurrence_key(inner),
        JavaType::Void => "void".to_string(),
        JavaType::Primitive(primitive) => format!("primitive:{primitive:?}"),
        JavaType::String => "String".to_string(),
        JavaType::Array(inner) => format!("array:{}", java_type_erased_occurrence_key(inner)),
        JavaType::Intersection(bounds) => bounds
            .iter()
            .map(java_type_erased_occurrence_key)
            .collect::<Vec<_>>()
            .join(" & "),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            format!(
                "named:{}",
                crate::stdlib::canonical_external_receiver_type_key(name)
            )
        }
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound))) => {
            format!("? extends {}", java_type_erased_occurrence_key(bound))
        }
        JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) => {
            format!("? super {}", java_type_erased_occurrence_key(bound))
        }
        JavaType::Wildcard(None) => "?".to_string(),
    }
}

fn java_types_have_same_erased_occurrence_identity(
    plan_ty: &JavaType,
    declared_ty: &JavaType,
) -> bool {
    plan_ty == declared_ty
        || java_type_erased_occurrence_key(plan_ty) == java_type_erased_occurrence_key(declared_ty)
}

fn local_plan_matches_declared_type(local: &LocalPlan, declared_ty: &JavaType) -> bool {
    java_types_have_same_erased_occurrence_identity(local.java_ty(), declared_ty)
        || java_types_have_same_erased_occurrence_identity(&local.shape().java_ty, declared_ty)
        // A storage qualifier can change both physical LocalPlan types. The
        // exact original declaration is still evidence for this occurrence
        // when the added shell is proven synthetic, not a genuine Optional.
        || (crate::shape_projection::has_synthetic_outer_optional(local.shape())
            && local.shape().nominal_java_type() == declared_ty)
}

fn unique_local_plan_for_declared_type<'a>(
    locals: &'a [LocalPlan],
    name: &str,
    declared_ty: &JavaType,
) -> Option<&'a LocalPlan> {
    let exact_matches = locals
        .iter()
        .filter(|local| {
            local.source_name() == name && local_plan_matches_declared_type(local, declared_ty)
        })
        .collect::<Vec<_>>();
    if exact_matches.is_empty() {
        return None;
    }
    match exact_matches.as_slice() {
        [local] => Some(*local),
        _ => None,
    }
}

pub(crate) fn idless_compatibility_local_plan_for_declared_type<'a>(
    locals: &'a [LocalPlan],
    name: &str,
    declared_ty: &JavaType,
) -> Option<&'a LocalPlan> {
    unique_local_plan_for_declared_type(locals, name, declared_ty)
}

pub(crate) fn fallback_local_shape_from_declared_type(ty: &JavaType) -> RustSlotShape {
    RustSlotShape::conservative(ty.clone())
}

/// Read-only original-unit import lookup. The lowerer supplies its existing
/// per-program cache; shape inference never borrows a different unit's imports.
pub(crate) trait NativeTypeImportProvider: std::fmt::Debug {
    fn imports(&self, source: NativeTypeImportSource<'_>) -> Option<Vec<crate::java_ir::ImportDecl>>;
}
#[derive(Debug, Clone, Copy)]
pub(crate) enum NativeTypeImportSource<'a> {
    Callable(&'a std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>),
    Declaration(&'a crate::original_java_authority::OriginalDeclarationId),
    Primary(&'a Program),
    Initializer(crate::original_java_authority::CurrentInitializerTypeScope<'a>),
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct NativeTypeScope<'a> {
    pub(crate) lexical_owner: &'a str,
    pub(crate) physical_owner: &'a str,
    pub(crate) source: NativeTypeImportSource<'a>,
    pub(crate) provider: &'a dyn NativeTypeImportProvider,
}
impl NativeTypeScope<'_> {
    pub(crate) fn imports(self) -> Option<Vec<crate::java_ir::ImportDecl>> {
        self.provider.imports(self.source)
    }
    pub(crate) fn initializer_owner(self,receiver:&Expr)->Option<Option<String>> {
        match self.source {NativeTypeImportSource::Initializer(scope)=>Some(scope.selected_owner(receiver)),_=>None}
    }

}

#[derive(Debug, Clone, Copy, Default)]
pub struct ExprShapeContext<'a> {
    signatures: Option<&'a SignaturePlan>,
    representations: Option<&'a RepresentationPlan>,
    facts: Option<&'a FactSet>,
    external_index: Option<&'a ExternalFactLookupIndex<'a>>,
    source_symbols: Option<&'a crate::resolve::SourceSymbols>,
    current_type: Option<&'a str>,
    native_type_scope: Option<NativeTypeScope<'a>>,
    source_program: Option<&'a Program>,
    solved_locals: Option<&'a [LocalPlan]>,
}

impl<'a> ExprShapeContext<'a> {
    pub fn new(
        signatures: Option<&'a SignaturePlan>,
        representations: Option<&'a RepresentationPlan>,
        facts: Option<&'a FactSet>,
    ) -> Self {
        Self {
            signatures,
            representations,
            facts,
            external_index: None,
            source_symbols: None,
            current_type: None,
            native_type_scope: None,
            source_program: None,
            solved_locals: None,
        }
    }

    /// Reuse the batch lowerer's per-file external-fact index. Expression
    /// shape inference is called many times while lowering one statement; an
    /// index built independently by every call turns nested expressions into
    /// repeated whole-fact-set work.
    pub fn with_external_index(mut self, external_index: &'a ExternalFactLookupIndex<'a>) -> Self {
        self.external_index = Some(external_index);
        self
    }

    pub(crate) fn with_source_context(
        mut self,
        symbols: &'a crate::resolve::SourceSymbols,
        current_type: Option<&'a str>,
    ) -> Self {
        self.source_symbols = Some(symbols);
        self.current_type = current_type;
        self
    }

    pub(crate) fn with_source_program(mut self, program: &'a Program) -> Self {
        self.source_program = Some(program); self
    }

    pub(crate) fn with_solved_locals(mut self, locals: &'a [LocalPlan]) -> Self {
        self.solved_locals = Some(locals);
        self
    }

    pub(crate) fn with_native_type_scope(mut self, scope: Option<NativeTypeScope<'a>>) -> Self {
        self.native_type_scope = scope;
        self
    }

    pub fn signatures(self) -> Option<&'a SignaturePlan> {
        self.signatures
    }

    pub fn representations(self) -> Option<&'a RepresentationPlan> {
        self.representations
    }

    pub fn facts(self) -> Option<&'a FactSet> {
        self.facts
    }

    pub(crate) fn external_index(self) -> Option<&'a ExternalFactLookupIndex<'a>> {
        self.external_index
    }

    pub(crate) fn source_symbols(self) -> Option<&'a crate::resolve::SourceSymbols> {
        self.source_symbols
    }

    pub(crate) fn current_type(self) -> Option<&'a str> {
        self.current_type
    }
}

pub fn infer_expr_shape(expr: &Expr, env: &ShapeEnv) -> RustSlotShape {
    infer_expr_shape_with_context(expr, env, ExprShapeContext::default())
}

pub fn infer_assignment_target_shape_with_context(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    match expr {
        Expr::Var(name, _) => env
            .local_shape(name)
            .cloned()
            .or_else(|| env.field_shape(name).cloned()),
        Expr::FieldAccess(receiver, field, _) if is_this_expr(receiver) => {
            env.field_shape(field).cloned()
        }
        Expr::FieldAccess(receiver, field, _) => infer_field_access_shape(receiver, field, env, ctx),
        Expr::ArrayAccess(array, _) if matches!(array.as_ref(), Expr::ArrayAccess(_, _)) => {
            infer_indexed_assignment_target_shape(array, env, ctx)
        }
        Expr::ArrayAccess(array, _) => infer_indexed_assignment_target_shape(array, env, ctx),
        _ => None,
    }
}

pub fn infer_expr_shape_with_context(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> RustSlotShape {
    if let Some(external_index) = ctx.external_index {
        return infer_expr_shape_with_context_and_external_index(
            expr,
            env,
            ctx,
            Some(external_index),
        );
    }
    let external_index = ctx.facts.map(FactSet::external_lookup_index);
    infer_expr_shape_with_context_and_external_index(expr, env, ctx, external_index.as_ref())
}

/// Physical tuple components are loans of the map's stored key/value carrier.
/// Admission comes from native-map iteration, not the spelling `Entry`.
pub(crate) fn native_map_entry_accessor_shape(
    receiver: &Expr,
    name: &str,
    env: &ShapeEnv,
) -> Option<(usize, RustSlotShape)> {
    let Expr::Var(name_of_entry, _) = receiver else {
        return None;
    };
    let binding = env.binding_ids.get(name_of_entry)?;
    if !env.native_map_entry_tuple_locals.contains(binding) {
        return None;
    }
    let index = crate::call_plan::native_map_entry_accessor_index(name)?;
    let parent = env.local_shape(name_of_entry)?;
    let child = RustSlotShape::native_child_type_at_path(&parent.java_ty, &[index])?;
    let mut shape = crate::shape_projection::borrowed_sequence_element_shape(
        crate::types::generic_read_type_preserving_optional(&child),
    );
    shape.inherit_native_collection_child(parent, index);
    Some((index, shape))
}

/// Bounded physical preflight for an inline cursor factory. Its nominal
/// descriptor may be unavailable (List.listIterator) or lack a stored header.
/// Plan the selected operation from the actual backing value before reading
/// the child, without recursively inferring unrelated call prefixes.
pub(crate) fn native_collection_cursor_factory_shape(expr:&Expr,env:&ShapeEnv,ctx:ExprShapeContext<'_>)->Option<RustSlotShape>{
    let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr else{return None;};
    if !(matches!(name.as_str(),"iterator")&&args.is_empty()
        || matches!(name.as_str(),"listIterator"|"list_iterator")&&args.len()<=1){return None;}
    let parent=infer_expr_shape_with_context(receiver,env,ctx);
    selected_native_collection_cursor_factory_shape(receiver,name,args,resolved.as_ref(),&parent,env,ctx)
}

/// A checked reference-stream cursor retains the complete yielded-value slot.
/// Its nominal Iterator<T> alone cannot recover nullable/canonical SOURCE
/// headers carried by an inline stream producer.
pub(crate) fn native_stream_iterator_shape(
    expr: &Expr, env: &ShapeEnv, ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return None; };
    if name != "iterator" || !args.is_empty() { return None; }
    let facts = ctx.facts?;
    let crate::call_plan::CallTargetPlan::NativeJavaInstance {
        method: crate::call_plan::NativeJavaInstanceMethod::StreamIterator, ..
    } = crate::call_plan::plan_call_target_with_facts_and_arity(
        Some(receiver), name, 0, resolved.as_ref(), facts, env.type_env(),
    ) else { return None; };
    let parent = infer_expr_shape_with_context(receiver, env, ctx);
    let child = crate::shape_projection::native_collection_stored_child_shape(
        &parent, 0, facts, ctx.representations?,
    )?;
    Some(native_cursor_shape_with_element("java.util.Iterator", child))
}

// Both the READ preflight and ordinary native-call producer must use this
// selected boundary. Otherwise a declined preflight can re-enter through
// ordinary receiver inference and inherit a custom factory's source schema.
fn selected_native_collection_cursor_factory_shape(
    receiver:&Expr,name:&str,args:&[Expr],resolved:Option<&crate::java_ir::ResolvedCall>,
    parent:&RustSlotShape,env:&ShapeEnv,ctx:ExprShapeContext<'_>,
)->Option<RustSlotShape>{
    use crate::facts::FactProvenance as P;
    let facts=ctx.facts?;let representations=ctx.representations?;
    if resolved.is_some_and(|call|crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,env.type_env(),facts)){return None;}
    let JavaType::Named{name:owner,..}=crate::types::without_nullable(&parent.java_ty)else{return None;};
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    if env.type_env().is_type_parameter_name(owner)
        ||crate::call_plan::java_type_owner_is_parsed_source(owner,env.type_env(),facts)
        ||!effective.allows_platform_hierarchy_fallback(owner)
        ||crate::native_jdk_string::replacement_backend_selected(owner,&effective){return None;}
    let owned_index;
    let index=match ctx.external_index {Some(index)=>index,None=>{owned_index=facts.external_lookup_index();&owned_index}};
    let overriding=|provenance|matches!(provenance,P::UserOverride|P::ExternalLibraryPack|P::ParsedSource);
    if crate::call_plan::facade_abi_for_receiver_call(receiver,name,args,facts,index,env.type_env())
        .is_some_and(|row|overriding(row.provenance)){return None;}
    let arg_types=args.iter().map(|arg|infer_expr_type(arg,env.type_env())).collect::<Vec<_>>();
    if facts.external_rust_result_for_receiver(Some(owner),name,Some(args.len())).is_some_and(|row|overriding(row.provenance))
        ||facts.external_rust_return_type_for_receiver(Some(owner),name,Some(args.len())).is_some_and(|row|overriding(row.provenance))
        ||facts.external_crate_api_mapping_for_receiver(owner,name,Some(args.len())).is_some_and(|row|overriding(row.provenance))
        ||facts.external_api_effect_for_call(Some(owner),name,&arg_types).is_some_and(|row|overriding(row.provenance)){return None;}
    let crate::call_plan::CallExprPlan::Target(crate::call_plan::CallTargetPlan::NativeCollectionMethod{method,..})=
        crate::call_plan::plan_call_expr_with_external_index(Some(receiver),name,args,resolved,facts,index,env.type_env()) else{return None;};
    crate::shape_projection::retained_native_collection_cursor_shape(parent,method,facts,representations)
}

/// Selected native cursor READ identity. Enumeration is a fixed JDK read
/// protocol too; its successful value is its actual stored child, not a fresh
/// Object inferred from an existential Java declaration.
pub(crate) fn native_cursor_read_child_for_type(
    receiver: &Expr, name: &str, args: &[Expr], resolved: Option<&crate::java_ir::ResolvedCall>,
    receiver_ty: &JavaType, types: &TypeEnv, facts: &FactSet,
) -> Option<JavaType> {
    use crate::facts::FactProvenance as P;
    if !args.is_empty() { return None; }
    let JavaType::Named { name: owner, args: children } = crate::types::without_nullable(receiver_ty) else { return None; };
    let family = match owner.as_str() {
        "Iterator" | "java.util.Iterator" | "JavaIterator" => "java.util.Iterator",
        "ListIterator" | "java.util.ListIterator" | "JavaListIterator" => "java.util.ListIterator",
        "Enumeration" | "java.util.Enumeration" => "java.util.Enumeration",
        _ => return None,
    };
    let selected = types.static_type_alias(owner).unwrap_or(owner);
    let same_family = |candidate: &str| match family {
        "java.util.Iterator" => matches!(candidate,"Iterator"|"java.util.Iterator"|"JavaIterator"),
        "java.util.ListIterator" => matches!(candidate,"ListIterator"|"java.util.ListIterator"|"JavaListIterator"|"Iterator"|"java.util.Iterator"),
        _ => matches!(candidate,"Enumeration"|"java.util.Enumeration"),
    };
    if children.len()!=1 || !same_family(selected) || types.is_type_parameter_name(owner)
        || types.local_type_prefix_blocks(owner.split('.').next().unwrap_or(owner))
        || crate::call_plan::java_type_owner_is_parsed_source(owner,types,facts)
        || resolved.is_some_and(|call|call.kind!=crate::java_ir::CallKind::Instance
            || !same_family(&call.declaring_type)
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,types,facts))
    { return None; }
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    let override_fact=|p|matches!(p,P::UserOverride|P::ExternalLibraryPack|P::ParsedSource);
    for owner in [owner.as_str(),family] {
        if !effective.allows_platform_hierarchy_fallback(owner)
            || crate::native_jdk_string::replacement_backend_selected(owner,&effective)
            || facts.facade_abi_for_external_call(owner,name,0,&[]).is_some_and(|row|override_fact(row.provenance))
            || facts.external_rust_result_for_receiver(Some(owner),name,Some(0)).is_some_and(|row|override_fact(row.provenance))
            || facts.external_rust_return_type_for_receiver(Some(owner),name,Some(0)).is_some_and(|row|override_fact(row.provenance))
            || facts.external_crate_api_mapping_for_receiver(owner,name,Some(0)).is_some_and(|row|override_fact(row.provenance))
            || facts.external_api_effect_for_call(Some(owner),name,&[]).is_some_and(|row|override_fact(row.provenance))
        { return None; }
    }
    let index=facts.external_lookup_index();
    if crate::call_plan::facade_abi_for_receiver_call(receiver,name,args,facts,&index,types)
        .is_some_and(|row|override_fact(row.provenance)) { return None; }
    if family=="java.util.Enumeration" {
        if !matches!(name,"nextElement"|"next_element") { return None; }
        let read = crate::types::generic_read_type_preserving_optional(&children[0]);
        let nullable = crate::types::nullable_element_type(&read);
        let required = nullable.as_ref().unwrap_or(&read);
        let read = if matches!(required,JavaType::Wildcard(None)|JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(_)))) {
            JavaType::Named{name:"java.lang.Object".into(),args:vec![]}
        } else { required.clone() };
        return Some(if nullable.is_some(){crate::types::nullable_java_type(read)}else{read});
    }
    crate::call_plan::native_cursor_returned_child(receiver_ty,name,0,types,facts)
}

/// Physical result of selected native protocols whose getter discharges its
/// lookup/iteration failure before returning the stored Java value. Keep a
/// nullable stored value distinct from that discharged lookup carrier.
pub(crate) fn native_stored_call_result_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else {
        return None;
    };
    let facts = ctx.facts?;
    if resolved.as_ref().is_some_and(|call| crate::call_plan::java_type_owner_is_parsed_source(
        &call.declaring_type, env.type_env(), facts,
    )) { return None; }
    if args.is_empty()
        && let Some((_, shape)) = native_map_entry_accessor_shape(receiver, name, env)
    {
        return Some(shape);
    }
    // This preflight uses only the receiver declaration; ordinary/non-native
    // calls must not recursively infer every prefix twice.
    let materialized = native_stream_iterator_shape(receiver, env, ctx)
        .or_else(|| native_collection_cursor_factory_shape(receiver, env, ctx))
        .or_else(|| native_stream_materialized_collection_shape(receiver, env, ctx))
        .or_else(|| {
            let Expr::Var(name, _) = receiver.as_ref() else { return None; };
            let shape = env.local_shape(name)?;
            let JavaType::Named { name: owner, args: parameters } = crate::types::without_nullable(shape.nominal_java_type()) else { return None; };
            (parameters.is_empty() && matches!(owner.as_str(), "Iterator" | "java.util.Iterator")
                && native_cursor_read_child_for_type(receiver, name, args, resolved.as_ref(),
                    &shape.java_ty, env.type_env(), facts).is_some()).then(|| shape.clone())
        });
    let nominal = materialized.as_ref().map(|shape| shape.java_ty.clone())
        .unwrap_or_else(|| infer_expr_type(receiver, env.type_env()));
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if materialized.is_none() && effective.parsed_source_controls_native_carrier(&nominal) { return None; }
    let cursor = native_cursor_read_child_for_type(receiver, name, args, resolved.as_ref(),
        &nominal, env.type_env(), facts,
    ).is_some();
    let collection = crate::call_plan::plan_native_collection_receiver_call_for_type(
        receiver, name, Some(args), &nominal, env.type_env(),
    ).is_some_and(|target| matches!(target,
        crate::call_plan::CallTargetPlan::NativeCollectionMethod { method, .. }
            if method.result_child().is_some()));
    if !cursor && !collection { return None; }
    let representations = ctx.representations?;
    let parent = materialized.unwrap_or_else(|| infer_expr_shape_with_context(receiver, env, ctx));
    if let Some(read) = native_cursor_read_child_for_type(receiver, name, args, resolved.as_ref(),
        &parent.java_ty, env.type_env(), facts,
    ) {
        let mut child = crate::shape_projection::native_collection_stored_child_shape(
            &parent, 0, facts, representations,
        )?;
        if matches!(crate::types::without_nullable(&child.java_ty),JavaType::Wildcard(None)|JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(_)))) {
            child.java_ty = read;
        }
        child.ownership = crate::slot_shape::OwnershipShape::Owned;
        child.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        return Some(child);
    }
    let crate::call_plan::CallTargetPlan::NativeCollectionMethod { method, .. } =
        crate::call_plan::plan_native_collection_receiver_call_for_type(
            receiver, name, Some(args), &parent.java_ty, env.type_env(),
        )? else { return None; };
    if method == crate::call_plan::NativeCollectionMethod::ListGet {
        // A selected checked Vec/list get discharges the index lookup before
        // its successful stored value is staged. The stored value itself may
        // still be an Option; preserve that genuine Java null domain exactly.
        let mut child = crate::shape_projection::native_collection_stored_child_shape(
            &parent, 0, facts, representations,
        )?;
        child.ownership = crate::slot_shape::OwnershipShape::Owned;
        child.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        return Some(child);
    }
    crate::shape_projection::retained_native_collection_result_shape(
        &parent, method, facts, representations,
    )
}

// These are producer descriptors, not arity-only external facade summaries.
// Explicit source/user contracts continue through the ordinary shape planner.
fn native_stream_shape_contract_overridden(owner: &str, method: &str, arity: usize, facts: &FactSet) -> bool {
    use crate::facts::FactProvenance as P;
    let same_owner = |candidate: &str| candidate == owner
        || (crate::call_plan::native_static_owner_matches(candidate,
            &crate::stdlib::canonical_external_receiver_type_key(owner)));
    facts.external_api_effect_facts.iter().any(|row| matches!(row.provenance,P::UserOverride|P::ParsedSource)
        && row.method_name == method && row.arg_count.is_none_or(|n|n==arity)
        && row.receiver_type.as_deref().is_none_or(same_owner))
        || facts.external_rust_return_type_facts.iter().any(|row| row.provenance==P::UserOverride
            && row.method_name==method && row.arg_count.is_none_or(|n|n==arity)
            && row.receiver_type.as_deref().is_none_or(same_owner))
        || facts.type_capability_overrides.iter().any(|row|row.provenance==P::UserOverride && same_owner(&row.type_name))
        || facts.owned_recovery_capability_facts.iter().any(|row|row.provenance==P::UserOverride && same_owner(&row.type_name))
        || facts.external_crate_type_mapping_facts.iter().any(|row|row.provenance==P::UserOverride && same_owner(&row.type_name))
        || facts.hierarchy_overrides.iter().any(|row|row.provenance==P::UserOverride && same_owner(&row.type_name))
}

fn selected_native_stream_factory_owner(receiver:&Expr,env:&ShapeEnv,ctx:ExprShapeContext<'_>)->Option<String>{
    let selected=if let (Some(symbols),Some(physical))=(ctx.source_symbols,ctx.current_type) {
        let scope=ctx.native_type_scope;
        let imports=match scope {Some(scope)=>Some(scope.imports()?),None=>None};
        if let Some(selected)=scope.and_then(|scope|scope.initializer_owner(receiver)){selected?}else{
            symbols.selected_type_expression_owner_in_declaring_scope(receiver,
                scope.map_or(physical,|scope|scope.lexical_owner),physical,env.type_env(),imports.as_deref().unwrap_or(&[]))?
        }
    }else{
        let written=match receiver{Expr::Var(name, _)=>name.clone(),
            receiver=>crate::stdlib::qualified_static_owner_java_name(receiver)?};
        let root=written.split('.').next()?;
        if env.type_env().local_type(root).is_some() || env.type_env().field_type(root).is_some()
            || env.type_env().is_type_parameter_name(root) {return None;}
        // Without a source scope, require an explicit alias or fully-qualified
        // Java spelling. A raw unknown leaf is not TYPE evidence.
        env.type_env().static_type_alias(&written).map(str::to_string)
            .or_else(||written.contains('.').then_some(written))?
    };
    Some(selected)
}

pub(crate) fn native_reference_stream_of_shape(expr:&Expr,env:&ShapeEnv,ctx:ExprShapeContext<'_>)->Option<RustSlotShape>{
    let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr else{return None;};
    if name!="of" || args.is_empty(){return None;}
    let facts=ctx.facts?;
    let owner=selected_native_stream_factory_owner(receiver,env,ctx)?;
    if !crate::call_plan::native_reference_stream_operation_backend(name,&crate::call_plan::native_reference_stream_argument_types(name,args,env.type_env()),facts)
        || !crate::call_plan::native_static_owner_matches(&owner,"Stream")
        || ctx.source_symbols.is_some_and(|symbols|symbols.has_source_type(&owner))
        || crate::call_plan::java_type_owner_is_parsed_source(&owner,env.type_env(),facts)
        || native_stream_shape_contract_overridden(&owner,name,args.len(),facts)
        || resolved.as_ref().is_some_and(|call|call.kind!=crate::java_ir::CallKind::Static
            || !crate::call_plan::native_static_owner_matches(&call.declaring_type,"Stream")) {return None;}
    let first=infer_expr_shape_with_context(&args[0],env,ctx);
    let child=if args.len()==1 && matches!(crate::types::without_nullable(&first.java_ty),JavaType::Array(_)) {
        crate::shape_projection::indexed_read_shape_for_access_with_effective_facts(&first,
            &crate::effective_facts::EffectiveFacts::new(facts))?
    }else{
        // Exact equal produced carriers need no guessed Java LUB or erased
        // payload. Heterogeneous factories retain their existing solver path.
        if args[1..].iter().any(|arg|infer_expr_shape_with_context(arg,env,ctx).java_ty!=first.java_ty){return None;}
        first
    };
    if matches!(crate::types::without_nullable(&child.java_ty),JavaType::Unknown(_)|JavaType::Void){return None;}
    Some(native_cursor_shape_with_element("java.util.stream.Stream",child))
}

pub(crate) fn native_array_stream_factory_shape(
    expr: &Expr, env: &ShapeEnv, ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call { receiver:Some(receiver),name,args,resolved,.. }=expr else{return None;};
    if name!="stream" || !matches!(args.len(),1|3) {return None;}
    let facts=ctx.facts?;
    if resolved.as_ref().is_some_and(|call| call.kind!=crate::java_ir::CallKind::Static
        || !crate::call_plan::native_static_owner_matches(&call.declaring_type,"Arrays")
        || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,env.type_env(),facts)) {return None;}
    let selected=selected_native_stream_factory_owner(receiver,env,ctx)?;
    if !crate::call_plan::native_static_owner_matches(&selected,"Arrays")
        // `selected` is already the lexical TYPE declaration identity. Do
        // not remap a real short source key through an unrelated env alias
        // before deciding whether the native factory owns this expression.
        || ctx.source_symbols.is_some_and(|symbols|symbols.has_source_type(&selected))
        || crate::call_plan::java_type_owner_is_parsed_source(&selected,env.type_env(),facts)
        || native_stream_shape_contract_overridden(&selected,name,args.len(),facts) {return None;}
    if args.len()==3 && args[1..].iter().any(|bound| !matches!(
        crate::types::without_nullable(&infer_expr_shape_with_context(bound,env,ctx).java_ty),
        JavaType::Primitive(crate::java_ir::PrimitiveType::Byte | crate::java_ir::PrimitiveType::Short
            | crate::java_ir::PrimitiveType::Char | crate::java_ir::PrimitiveType::Int))) {return None;}
    let parent=infer_expr_shape_with_context(&args[0],env,ctx);
    let JavaType::Array(component)=crate::types::without_nullable(&parent.java_ty) else{return None;};
    let owner=match component.as_ref(){
        JavaType::Primitive(crate::java_ir::PrimitiveType::Int)=>"java.util.stream.IntStream",
        JavaType::Primitive(crate::java_ir::PrimitiveType::Long)=>"java.util.stream.LongStream",
        JavaType::Primitive(crate::java_ir::PrimitiveType::Double)=>"java.util.stream.DoubleStream",
        JavaType::Primitive(_)|JavaType::Void=>return None,
        _=>"java.util.stream.Stream",
    };
    if native_stream_shape_contract_overridden(owner,name,args.len(),facts){return None;}
    if owner!="java.util.stream.Stream" {
        return Some(RustSlotShape::for_storage(JavaType::Named{name:owner.into(),args:Vec::new()}));
    }
    let mut child=crate::shape_projection::indexed_read_shape_for_access_with_effective_facts(
        &parent,&crate::effective_facts::EffectiveFacts::new(facts))?;
    // The source adapter copies each Java reference/header before delivery.
    child.ownership=crate::slot_shape::OwnershipShape::Owned;
    Some(native_cursor_shape_with_element(owner,child))
}

pub(crate) fn native_owned_stream_stage_shape(expr:&Expr,env:&ShapeEnv,ctx:ExprShapeContext<'_>)->Option<RustSlotShape>{
    let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr else{return None;};
    if !((matches!(name.as_str(),"map"|"filter"|"mapToInt"|"map_to_int"|"mapToLong"|"map_to_long"|"mapToDouble"|"map_to_double") && args.len()==1)
        || (name=="distinct" && args.is_empty())){return None;}
    let facts=ctx.facts?;
    if resolved.as_ref().is_some_and(|call|crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,env.type_env(),facts)){return None;}
    let mut parent=infer_expr_shape_with_context(receiver,env,ctx);
    let ty=crate::types::without_nullable(&parent.java_ty);
    let JavaType::Named{name:owner,..}=ty else{return None;};
    let primitive=crate::stdlib::primitive_stream_payload(owner);
    if (primitive.is_none() && crate::stdlib::canonical_external_receiver_type_key(owner)!="Stream")
        || crate::call_plan::java_type_owner_is_parsed_source(owner,env.type_env(),facts)
        || native_stream_shape_contract_overridden(owner,name,args.len(),facts){return None;}
    if !crate::call_plan::native_static_owner_matches(owner,
        &crate::stdlib::canonical_external_receiver_type_key(owner))
        || resolved.as_ref().is_some_and(|call|call.kind!=crate::java_ir::CallKind::Instance
            || !crate::call_plan::native_static_owner_matches(&call.declaring_type,
                &crate::stdlib::canonical_external_receiver_type_key(owner))) {return None;}
    if primitive.is_none()&&!crate::call_plan::native_reference_stream_operation_backend(name,&crate::call_plan::native_reference_stream_argument_types(name,args,env.type_env()),facts){return None;}
    if name=="distinct" && !crate::stream::native_integral_stream_type(ty){return None;}
    let result=match name.as_str(){
        "mapToInt"|"map_to_int"=>Some("java.util.stream.IntStream"),
        "mapToLong"|"map_to_long"=>Some("java.util.stream.LongStream"),
        "mapToDouble"|"map_to_double"=>Some("java.util.stream.DoubleStream"),
        "filter"|"distinct"=>None,
        "map" if primitive.is_some()=>None,
        "map" => {
            if !crate::call_plan::native_reference_stream_operation_backend(name,&crate::call_plan::native_reference_stream_argument_types(name,args,env.type_env()),facts){return None;}
            let input=crate::shape_projection::native_collection_stored_child_shape(&parent,0,facts,ctx.representations?)?;
            let child=single_input_callback_produced_shape(&args[0],&input,env,ctx)?;
            // A reference Stream remains a reference stream even when a
            // producer scalarizes the actual callback's logical boxed value.
            return Some(native_cursor_shape_with_element(owner,child));
        },
        _=>return None,
    };
    if let Some(owner)=result{
        if native_stream_shape_contract_overridden(owner,name,args.len(),facts){return None;}
        let output=JavaType::Primitive(crate::stdlib::primitive_stream_payload(owner)?);
        crate::stream::owned_stream_stage_callback_type(name,ty,&output)?;
        return Some(RustSlotShape::for_storage(JavaType::Named{name:owner.into(),args:Vec::new()}));
    }
    parent.java_ty=ty.clone();parent.ownership=crate::slot_shape::OwnershipShape::Owned;
    parent.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
    Some(parent)
}

/// The selected mapper's produced carrier, independent of a terminal's
/// destination. No destination array or expected result invents this shape.
pub(crate) fn single_input_callback_produced_shape(
    callback:&Expr,input:&RustSlotShape,env:&ShapeEnv,ctx:ExprShapeContext<'_>,
)->Option<RustSlotShape>{
    use crate::java_ir::LambdaBody;
    let facts=ctx.facts?;
    let mut output=match callback {
        Expr::Lambda{params,body, ..} if params.len()==1=>{
            let mut locals=env.clone();
            locals.insert_local_shape(params[0].name.clone(),input.clone());
            if params[0].source_name!=params[0].name {
                locals.insert_local_shape(params[0].source_name.clone(),input.clone());
            }
            match body {
                LambdaBody::Expr(value)=>infer_expr_shape_with_context(value,&locals,ctx),
                LambdaBody::Block(body)=>{
                    let [Stmt::Return(Some(value))]=body.statements.as_slice() else{return None;};
                    infer_expr_shape_with_context(value,&locals,ctx)
                }
            }
        },
        Expr::MethodReference{target,method,receiver, ..}=>{
            if method=="new" {
                let constructor=ctx.source_symbols?.constructor_reference_with_input_types(
                    target,&[input.nominal_java_type().clone()],ctx.current_type.unwrap_or_default(),env.type_env(),facts)?;
                value_shape_or_conservative(ctx,constructor.constructed_type)
            }else if let Some(call)=ctx.source_symbols.and_then(|symbols|
                crate::resolve::resolve_source_method_reference_with_receiver(target,receiver.as_deref(),method,
                    &[input.nominal_java_type().clone()],ctx.current_type.unwrap_or_default(),symbols,env.type_env(),facts)) {
                ctx.signatures.and_then(|signatures|resolved_call_return_shape_by_java_key(
                    &call,method,1,signatures,ctx.representations,ctx.facts))
                    .unwrap_or_else(||value_shape_or_conservative(ctx,call.return_type.clone()))
            }else{
                crate::method_reference_shape::infer_single_input_method_reference_output_shape_with_context(
                    target,method,input,env.type_env(),facts)?
            }
        },
        Expr::Cast{expr,..}=>return single_input_callback_produced_shape(expr,input,env,ctx),
        _=>return None,
    };
    if matches!(crate::types::without_nullable(&output.java_ty),JavaType::Unknown(_)|JavaType::Void){return None;}
    output.ownership=OwnershipShape::Owned;
    output.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
    Some(output)
}

fn infer_expr_shape_with_context_and_external_index(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
    external_index: Option<&ExternalFactLookupIndex<'_>>,
) -> RustSlotShape {
    if let Some(shape) = native_character_intrinsic_result_shape(expr, env, ctx) {
        return shape;
    }
    if let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr
        && matches!(name.as_str(), "charset" | "detectedCharset" | "detected_charset")
        && args.is_empty()
        && let Some(facts) = ctx.facts
        && !ctx.representations.is_some_and(|reps| reps.world_plan().is_jvm())
    {
        // Descend only into the receiver, never re-plan this call. This is a
        // retained access-header schema, not a Charset factory permission.
        let parent = infer_expr_shape_with_context_and_external_index(receiver, env, ctx, external_index);
        if let Some(witness) = crate::native_charset_coder_provider::charset_access_operation(
            parent.nominal_java_type(), name, args.len(), resolved.as_ref(), env.type_env(), facts,
        ) {
            let mut result = RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Named {
                name: "java.nio.charset.Charset".into(), args: vec![],
            }));
            result.view = ViewShape::NativeCharsetReference(Box::new(witness));
            result.native_allocation = parent.native_allocation;
            return result;
        }
    }
    if let Expr::Call { receiver: Some(receiver), .. } = expr
        && let (Some(facts), Some(representations), Some(owner)) =
            (ctx.facts, ctx.representations, ctx.current_type.or_else(|| env.current_type()))
        && let Some(operation) = facts.native_checked_tree_map_fields.selected_view(owner, expr, facts)
        && let Some(shape) = crate::shape_projection::checked_tree_collection_shape(
            &infer_expr_shape_with_context_and_external_index(receiver, env, ctx, external_index),
            operation, facts, representations,
        )
    {
        return shape;
    }
    if let Some(actual) = native_throwable_text_result_shape(expr, ctx) { return actual; }
    if let Some(actual) = native_throwable_accessor_result_shape(expr, env, ctx) { return actual; }
    if let Expr::Call { receiver: Some(receiver), name, args, .. } = expr
        && crate::native_spliterator_call::Operation::for_call(name, args.len()).is_some()
    {
        let receiver_shape = infer_expr_shape_with_context(receiver, env, ctx);
        if let Some(call) = crate::native_spliterator_call::SelectedNativeSpliteratorCall::select(
            expr, &receiver_shape, env, ctx,
        ) {
            return call.produced().clone();
        }
    }
    if let Some(birth) = crate::native_collection_stream_birth::SelectedCollectionStreamBirth::select(expr, env, ctx) {
        return birth.produced().clone();
    }

    if let Some(shape)=native_array_stream_factory_shape(expr,env,ctx)
        .or_else(||native_reference_stream_of_shape(expr,env,ctx))
        .or_else(||native_owned_stream_stage_shape(expr,env,ctx)) {return shape;}
    if let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr
        && matches!(name.as_str(), "get" | "getAsInt" | "getAsLong" | "getAsDouble") && args.is_empty()
        && let Some(facts) = ctx.facts
        && matches!(crate::call_plan::plan_call_target_with_facts_and_arity(
            Some(receiver), name, 0, resolved.as_ref(), facts, env.type_env(),
        ), crate::call_plan::CallTargetPlan::NativeJavaInstance {
            method: crate::call_plan::NativeJavaInstanceMethod::OptionalGet, ..
        })
        && let Some(shape) = native_optional_get_value_shape(receiver, env, ctx)
    { return shape; }
    if let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr
        && matches!(name.as_str(), "orElse" | "or_else") && args.len() == 1
        && let Some(facts) = ctx.facts
        && matches!(crate::call_plan::plan_call_target_with_facts_and_arity(
            Some(receiver), name, 1, resolved.as_ref(), facts, env.type_env(),
        ), crate::call_plan::CallTargetPlan::NativeJavaInstance {
            method: crate::call_plan::NativeJavaInstanceMethod::OptionalOrElse, ..
        })
        && let Some(shape) = native_optional_or_else_value_shape(receiver, &args[0], env, ctx)
    { return shape; }
    if let Some(shape) = native_reference_stream_extremum_result_shape(expr, env, ctx) {
        return shape;
    }
    if let Some(shape) = native_stored_call_result_shape(expr, env, ctx) {
        return shape;
    }
    if let Some(shape) = native_stream_iterator_shape(expr, env, ctx) {
        return shape;
    }
    if let Some(shape) = native_iterator_stream_factory_shape(expr, env, ctx) {
        return shape;
    }
    if let Some(shape) = native_stream_materialized_collection_shape(expr, env, ctx) {
        return shape;
    }
    if let Some(shape) = native_stream_transparent_stage_shape(expr, env, ctx) {
        return shape;
    }
    if let Some(shape) = native_enum_constants_result_shape(expr, env, ctx) {
        return shape;
    }
    if matches!(expr, Expr::This)
        && let Some(shape) = env.local_shape("this")
    {
        return shape.clone();
    }
    // Native append returns the same non-null builder allocation. Prove this
    // contract from the declared receiver before trying generic call planners:
    // those otherwise repeatedly infer every prefix of a fluent chain. Keep
    // resolved declarations and source/user-owned lookalikes authoritative.
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && name == "append"
        && args.len() == 1
        && let Some(facts) = ctx.facts
    {
        let actual = infer_expr_shape_with_context(receiver, env, ctx);
        if let Some(ty) = crate::java_append_plan::native_builder_receiver_type(receiver, env.type_env(), facts)
            .or_else(|| crate::java_append_plan::native_builder_receiver_type_from_java_type(
                actual.nominal_java_type(), env.type_env(), facts,
            ))
            && crate::effective_facts::EffectiveFacts::new(facts).native_text_reference_carrier(&ty)
        {
            let mut result = value_shape_or_conservative(ctx, ty);
            result.native_allocation = actual.native_allocation;
            result.nested_native_allocations = actual.nested_native_allocations;
            result.nested_collection_views = actual.nested_collection_views;
            return result;
        }
    }
    if let Some(facts) = ctx.facts
        && crate::java_append_plan::NativeAppendableOperation::for_call(expr, env.type_env(), facts).is_some()
    {
        return value_shape_or_conservative(ctx, crate::types::optional_java_type(JavaType::Named {
            name: "Appendable".into(), args: vec![],
        }));
    }
    if let Expr::Call { receiver: Some(receiver), name, args, .. } = expr
        && matches!(name.as_str(), "toString" | "to_string") && args.is_empty()
        && let Some(facts) = ctx.facts
        && crate::effective_facts::EffectiveFacts::new(facts).native_text_reference_carrier(&infer_expr_shape_with_context(receiver, env, ctx).java_ty)
    { return value_shape_or_conservative(ctx, JavaType::String); }
    if let Some(shape) = native_functional_call_result_shape(expr, env, ctx) {
        return shape;
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && args.is_empty()
        && let Some((_, shape)) = native_map_entry_accessor_shape(receiver, name, env)
    {
        return shape;
    }
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && args.is_empty()
        && let Some(index) = crate::call_plan::native_map_entry_accessor_index(name)
    {
        let parent =
            infer_expr_shape_with_context_and_external_index(receiver, env, ctx, external_index);
        if let Some(facts) = ctx.facts
            && crate::effective_facts::EffectiveFacts::new(facts)
                .native_map_entry_type_args(&parent.java_ty)
                .is_some()
            && let Some(child) = RustSlotShape::native_child_type_at_path(&parent.java_ty, &[index])
        {
            let mut shape = RustSlotShape::for_storage(
                crate::types::generic_read_type_preserving_optional(&child),
            );
            shape.inherit_native_collection_child(&parent, index);
            if shape.native_allocation.shared() || !shape.nested_native_allocations.is_empty() {
                return shape;
            }
        }
    }
    if matches!(expr, Expr::Ternary { .. } | Expr::Switch { .. })
        && let (Some(facts), Some(representations)) = (ctx.facts(), ctx.representations())
        && let Some(join) = crate::reference_aggregate_join::plan(
            expr,
            env.type_env(),
            facts,
            representations,
            |leaf| {
                Some(infer_expr_shape_with_context_and_external_index(
                    leaf,
                    env,
                    ctx,
                    external_index,
                ))
            },
        )
    {
        return join.owning_shape;
    }
    match expr {
        Expr::Literal(lit) => RustSlotShape::conservative(crate::types::literal_type(lit)),
        Expr::Var(name, _) => env
            .local_shape(name)
            .cloned()
            .or_else(|| {
                env.field_shape(name).cloned().map(|shape| {
                    if shape.java_ty == JavaType::String
                        && env.static_field_access_name(name).is_some()
                        && env.static_storage_field_access_name(name).is_none()
                        && ctx
                            .facts
                            .is_some_and(|facts| facts.java_string_identity_representation)
                    {
                        value_shape_or_conservative(ctx, JavaType::String)
                    } else {
                        shape
                    }
                })
            })
            .or_else(|| {
                let owner = env.type_env().static_member_import_owner(name)?;
                let receiver = Expr::Var(owner.to_string(), Default::default());
                infer_field_access_shape(&receiver, name, env, ctx)
                    .or_else(|| planned_member_access_shape(&receiver, name, env, ctx))
            })
            .unwrap_or_else(|| RustSlotShape::conservative(JavaType::Unknown(name.clone()))),
        Expr::FieldAccess(receiver, field, _) if is_this_expr(receiver) => env
            .field_shape(field)
            .cloned()
            .unwrap_or_else(|| RustSlotShape::conservative(infer_expr_type(expr, env.type_env()))),
        Expr::FieldAccess(receiver, field, _) => infer_field_access_shape(receiver, field, env, ctx)
            .or_else(|| planned_member_access_shape(receiver, field, env, ctx))
            .unwrap_or_else(|| RustSlotShape::conservative(infer_expr_type(expr, env.type_env()))),
        Expr::ArrayAccess(array, _) => infer_indexed_expr_shape(array, env, ctx, external_index),
        Expr::Binary {op:crate::java_ir::BinaryOp::CompoundAssign(_),left,..} => {
            let mut actual=infer_assignment_target_shape_with_context(left,env,ctx)
                .unwrap_or_else(||infer_expr_shape_with_context(left,env,ctx));
            actual.ownership=if matches!(actual.java_ty,JavaType::Primitive(_)){OwnershipShape::CopyValue}else{OwnershipShape::Owned};
            actual.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
            actual
        }
        Expr::Binary {
            op: crate::java_ir::BinaryOp::Assign,
            left,
            right,
        } => {
            if matches!(left.as_ref(), Expr::ArrayAccess(..)) {
                // Indexed assignment returns the converted RHS temporary,
                // not a read borrowing the stored element. The write-slot
                // projection carries its nullable/dispatch storage ABI.
                return infer_assignment_target_shape_with_context(left, env, ctx)
                    .unwrap_or_else(|| infer_expr_shape_with_context(left, env, ctx));
            }
            let target = infer_expr_shape_with_context(left, env, ctx);
            let value = infer_expr_shape_with_context(right, env, ctx);
            // Local assignment lowering deliberately keeps a proven-present
            // RHS outside nullable local storage and returns that reference.
            if target
                .optional_element_type()
                .is_some_and(|element| element == value.java_ty)
                && value.optional_element_type().is_none()
            {
                value
            } else {
                target
            }
        }
        Expr::Call {
            receiver,
            name,
            args,
            resolved: Some(call),
            ..
        } => {
            if ((args.is_empty() && matches!(name.as_str(), "toString" | "to_string"))
                || (args.len() == 1 && matches!(name.as_str(), "valueOf" | "value_of")))
                && let Some(shape) = native_java_call_expr_shape(
                    receiver.as_deref(),
                    name,
                    args,
                    Some(call),
                    env,
                    ctx,
                    external_index,
                )
                && shape.optional_element_type() == Some(JavaType::String)
            {
                // Open Object dispatch can invoke a nullable source override;
                // Object's nominal external String summary is not its ABI.
                return shape;
            }
            resolved_external_call_expr_shape(
                receiver.as_deref(),
                name,
                args.len(),
                call,
                env,
                ctx,
                external_index,
            )
            .or_else(|| {
                ctx.signatures.and_then(|signatures| {
                    // A resolved source declaration is authoritative.  Common
                    // names such as `getName` also exist on platform/external
                    // facades; consulting those models first can erase the
                    // source method's nullable carrier and make the emitted call
                    // type disagree with the slot planner. Conversely, a
                    // positively modelled external declaration owns its ABI even
                    // if the resolver attached a compatibility signature to it.
                    resolved_call_return_shape_by_java_key(
                        call,
                        name,
                        args.len(),
                        signatures,
                        ctx.representations,
                        ctx.facts,
                    )
                    .or_else(|| {
                        signatures
                            .method_return_shape_by_rust_name(&call.declaring_type, &call.rust_name)
                            .map(|shape| specialize_selected_call_return_shape(
                                call, &shape, ctx.representations, ctx.facts,
                            ))
                    })
                })
            })
            .or_else(|| {
                native_java_call_expr_shape(
                    receiver.as_deref(),
                    name,
                    args,
                    Some(call),
                    env,
                    ctx,
                    external_index,
                )
            })
            .or_else(|| external_call_expr_shape(receiver.as_deref(), name, args.len(), env, ctx))
            .or_else(|| borrowed_string_view_call_shape(receiver.as_deref(), name, args, env))
            .or_else(|| {
                java_string_runtime_call_expr_shape(receiver.as_deref(), name, args.len(), ctx)
            })
            .unwrap_or_else(|| {
                value_shape_or_conservative(ctx, infer_expr_type(expr, env.type_env()))
            })
        }
        Expr::Call {
            receiver,
            name,
            args,
            resolved: None,
            ..
        } => unresolved_source_call_expr_shape(
            receiver.as_deref(),
            name,
            args,
            env,
            ctx,
            external_index,
        )
        .or_else(|| {
            native_java_call_expr_shape(
                receiver.as_deref(),
                name,
                args,
                None,
                env,
                ctx,
                external_index,
            )
        })
        .or_else(|| external_call_expr_shape(receiver.as_deref(), name, args.len(), env, ctx))
        .or_else(|| borrowed_string_view_call_shape(receiver.as_deref(), name, args, env))
        .or_else(|| java_string_runtime_call_expr_shape(receiver.as_deref(), name, args.len(), ctx))
        .unwrap_or_else(|| value_shape_or_conservative(ctx, infer_expr_type(expr, env.type_env()))),
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            let then_shape = infer_expr_shape_with_context_and_external_index(
                then_expr,
                env,
                ctx,
                external_index,
            );
            let else_shape = infer_expr_shape_with_context_and_external_index(
                else_expr,
                env,
                ctx,
                external_index,
            );
            // Java's null type contributes nullability, not a fresh nominal
            // carrier. Retain the other branch's complete slot ABI (including
            // allocation and dispatch) and lift only its null representation.
            let nullable_branch = if crate::resolve::is_null_type(&then_shape.java_ty)
                && !crate::resolve::is_null_type(&else_shape.java_ty)
            {
                Some((&then_shape, &else_shape))
            } else if crate::resolve::is_null_type(&else_shape.java_ty)
                && !crate::resolve::is_null_type(&then_shape.java_ty)
            {
                Some((&else_shape, &then_shape))
            } else {
                None
            };
            if let Some((null, other)) = nullable_branch
                && !matches!(other.java_ty, JavaType::Primitive(_) | JavaType::Void)
            {
                let _ = null;
                crate::shape_projection::nullable_callback_result_shape(other)
            } else {
                value_shape_or_conservative(ctx, infer_expr_type(expr, env.type_env()))
            }
        }
        Expr::New { ty, resolved, .. } => {
            let mut shape = value_shape_or_conservative(
                ctx,
                resolved
                    .as_ref()
                    .map(|resolved| resolved.constructed_type.clone())
                    .unwrap_or_else(|| ty.clone()),
            );
            if let (Some(facts), Some(representations)) = (ctx.facts, ctx.representations) {
                crate::signature::project_semantic_hash_collection_view(
                    &mut shape,
                    &env.type_env().type_parameter_names(),
                    facts,
                    representations,
                );
            }
            shape
        }
        Expr::Cast { ty, expr, .. } => {
            let mut target = value_shape_or_conservative(ctx, ty.clone());
            if !matches!(ty, JavaType::Primitive(_) | JavaType::Void) {
                let actual = infer_expr_shape_with_context(expr, env, ctx);
                crate::shape_projection::preserve_reference_cast_nullability(&actual, &mut target);
                if let Some(facts) = ctx.facts() {
                    crate::shape_projection::preserve_erased_sequence_cast_domain(&actual, &mut target, facts);
                    crate::shape_projection::preserve_owned_interface_upcast(
                        &actual,
                        &mut target,
                        facts,
                    );
                    crate::shape_projection::project_native_iterable_list_view(
                        &actual,
                        &mut target,
                        facts,
                    );
                }
            }
            target
        }
        _ => value_shape_or_conservative(ctx, infer_expr_type(expr, env.type_env())),
    }
}

pub(crate) fn native_character_intrinsic_result_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    use crate::call_plan::{CallExprPlan, CallTargetPlan, NativeJavaStaticMethod};
    let Expr::Call { receiver, name, args, resolved, .. } = expr else { return None; };
    if !crate::call_plan::is_character_intrinsic_name(name) { return None; }
    let target = crate::call_plan::plan_call_expr(
        receiver.as_deref(), name, args, resolved.as_ref(), ctx.facts?, env.type_env(),
    );
    let CallExprPlan::Target(target @ CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::CharacterTransform { .. }
            | NativeJavaStaticMethod::CharacterPredicate { .. },
    }) = target else { return None; };
    crate::call_plan::native_java_call_lowered_type(&target).map(|result| result.into_slot_shape())
}

fn unresolved_source_call_expr_shape(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
    external_index: Option<&ExternalFactLookupIndex<'_>>,
) -> Option<RustSlotShape> {
    let signatures = ctx.signatures?;
    let owner = match receiver {
        Some(receiver) => {
            let shape = infer_expr_shape_with_context_and_external_index(
                receiver,
                env,
                ctx,
                external_index,
            );
            let ty = crate::types::optional_element_type(&shape.java_ty)
                .unwrap_or_else(|| shape.java_ty.clone());
            match ty {
                JavaType::Named { name, .. } | JavaType::Unknown(name) => name,
                _ => return None,
            }
        }
        None => env.current_type()?.to_string(),
    };
    let arg_types = args
        .iter()
        .map(|arg| infer_expr_type(arg, env.type_env()))
        .collect::<Vec<_>>();
    let qualified_owner = if !owner.contains('.') && !owner.contains('$') {
        env.current_type()
            .map(|current| format!("{current}.{owner}"))
    } else {
        None
    };
    std::iter::once(owner.as_str())
        .chain(qualified_owner.as_deref())
        .find_map(|owner| {
            signatures
                .method_signature_by_base_name_and_arg_types(owner, name, &arg_types)
                .or_else(|| {
                    signatures.method_signature_by_base_name_accepting_arity(
                        owner,
                        name,
                        args.len(),
                    )
                })
                .and_then(|(_, signature)| signature.return_shape().cloned())
        })
}

fn resolved_external_call_expr_shape(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    call: &crate::java_ir::ResolvedCall,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
    external_index: Option<&ExternalFactLookupIndex<'_>>,
) -> Option<RustSlotShape> {
    let facts = ctx.facts?;
    if crate::call_plan::java_type_owner_is_parsed_source(
        &call.declaring_type,
        env.type_env(),
        facts,
    ) {
        return None;
    }
    let effect = match external_index {
        Some(external_index) => external_index.external_api_effect_for_receiver_with_arity(
            Some(&call.declaring_type),
            name,
            Some(arg_count),
        ),
        None => facts.external_api_effect_for_receiver_with_arity(
            Some(&call.declaring_type),
            name,
            Some(arg_count),
        ),
    }?;
    if matches!(
        effect.provenance,
        crate::facts::FactProvenance::ParsedSource
            | crate::facts::FactProvenance::ConservativeFallback
    ) {
        return None;
    }
    external_call_expr_shape(receiver, name, arg_count, env, ctx)
}

fn resolved_call_return_shape_by_java_key(
    call: &crate::java_ir::ResolvedCall,
    source_name: &str,
    arg_count: usize,
    signatures: &SignaturePlan,
    representations: Option<&RepresentationPlan>,
    facts: Option<&FactSet>,
) -> Option<RustSlotShape> {
    if call.arg_target_types.len() != arg_count {
        return None;
    }
    let shape = signatures.resolved_source_method_return_shape(call, source_name)?;
    Some(specialize_selected_call_return_shape(call, &shape, representations, facts))
}

fn specialize_selected_call_return_shape(
    call: &crate::java_ir::ResolvedCall,
    shape: &RustSlotShape,
    representations: Option<&RepresentationPlan>,
    facts: Option<&FactSet>,
) -> RustSlotShape {
    if let Some(representations) = representations {
        match facts {
            Some(facts) => {
                let mut actual = crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
                    representations, facts, shape, &call.return_type,
                );
                if crate::effective_facts::EffectiveFacts::new(facts)
                    .native_erased_object_carrier(&actual.java_ty)
                {
                    representations.source_generic_allocations.project_instantiated_declared_slot(
                        &call.declaring_type, &shape.java_ty, &mut actual,
                    );
                }
                actual
            }
            None => crate::shape_projection::specialize_nominal_resolved_return_shape(
                representations, &shape, &call.return_type,
            ),
        }
    } else {
        crate::shape_projection::specialize_nominal_slot_shape_java_type(shape, &call.return_type)
    }
}

pub(crate) fn native_cursor_shape_with_element(owner:&str, child:RustSlotShape)->RustSlotShape {
    crate::shape_projection::native_cursor_shape_with_element(owner,child)
}

/// Reuse the selected stream producer's physical Optional payload. Nominal
/// Stream<Integer> metadata alone cannot recover a scalarized map's i32 slot.
/// The stream planner owns namespace/backend admission and exact stage types.
fn native_reference_stream_extremum_result_shape(
    expr: &Expr, env: &ShapeEnv, ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call { name, args, .. } = expr else { return None; };
    if !matches!(name.as_str(), "min" | "max") || args.len() != 1 { return None; }
    let plan = crate::stream::build_stream_plan_with_shape_context(expr, env, ctx, ctx.facts?)?;
    if !matches!(plan.terminal(), crate::stream::StreamTerminal::ComparatorExtremum { .. }) { return None; }
    Some(plan.actual().clone().into_slot_shape())
}

/// Optional.get clones the contained canonical Java reference. It returns an
/// owned value even when the immutable Optional container itself is borrowed.
pub(crate) fn native_optional_get_value_shape(
    receiver: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let parent = infer_expr_shape_with_context(receiver, env, ctx);
    native_optional_get_value_shape_from_container(&parent, ctx)
}

/// The materialized producer owns the physical payload, which can differ
/// from scalarized pre-lowering stream inference under the same Java T.
pub(crate) fn native_optional_get_value_shape_from_container(
    parent: &RustSlotShape, ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let mut genuine = parent.clone();
    if let Some(required) = crate::types::nullable_element_type(&genuine.java_ty) {
        genuine.java_ty = required;
    }
    let value = crate::conversion_plan::native_optional_payload_slot_shape_with_facts(&genuine, ctx.facts?)?;
    let mut value = if let Some(representations) = ctx.representations {
        crate::shape_projection::native_collection_storage_value_shape(value, ctx.facts?, representations)
    } else { value };
    // Reprojection selects dispatch but does not change get's result ABI.
    value.ownership = OwnershipShape::Owned;
    value.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    Some(value)
}

pub(crate) fn native_optional_or_else_value_shape(
    receiver: &Expr,
    fallback: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let parent = infer_expr_shape_with_context(receiver, env, ctx);
    native_optional_or_else_value_shape_from_container(&parent, fallback, env, ctx)
}

pub(crate) fn native_optional_or_else_value_shape_from_container(
    parent: &RustSlotShape, fallback: &Expr, env: &ShapeEnv, ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let mut value = native_optional_get_value_shape_from_container(parent, ctx)?;
    let fallback = infer_expr_shape_with_context(fallback, env, ctx);
    if crate::resolve::is_null_type(&fallback.java_ty)
        || crate::shape_projection::has_synthetic_outer_optional(&fallback)
    {
        value = crate::shape_projection::nullable_callback_result_shape(&value);
    }
    value.native_allocation = value.native_allocation.join(fallback.native_allocation);
    for (path, placement) in &fallback.nested_native_allocations {
        value.require_native_allocation_at(path, *placement);
    }
    value.inherit_nested_collection_views(&fallback);
    Some(value)
}

pub(crate) fn native_stream_transparent_stage_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return None; };
    if !matches!((name.as_str(), args.len()), ("limit" | "onClose" | "on_close", 1) | ("sequential", 0)) { return None; }
    let crate::call_plan::CallTargetPlan::NativeJavaInstance { method, .. } =
        crate::call_plan::plan_call_target_with_facts_and_arity(
            Some(receiver), name, args.len(), resolved.as_ref(), ctx.facts?, env.type_env(),
        ) else { return None; };
    if !matches!(method, crate::call_plan::NativeJavaInstanceMethod::StreamLimit
        | crate::call_plan::NativeJavaInstanceMethod::StreamSequential
        | crate::call_plan::NativeJavaInstanceMethod::ReferenceStreamOnClose) { return None; }
    let mut shape = infer_expr_shape_with_context(receiver, env, ctx);
    if let Some(payload) = shape.optional_element_type() { shape.java_ty = payload; }
    shape.ownership = OwnershipShape::Owned;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    Some(shape)
}

/// The checked retained stream terminal materializes its actual yielded
/// values. Compatibility collector signatures describe Java T, not a fresh
/// non-null carrier for those values.
pub(crate) fn native_stream_materialized_collection_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, .. } = expr else { return None; };
    if name != "collect" || args.len() != 1
        || !crate::stream::native_stored_stream_source(receiver, env.type_env(), ctx.facts?)
    { return None; }
    // This planner owns Collector/source/alias admission and is also the
    // emission producer. Reuse its selected terminal instead of matching a
    // source method or Collectors lookalike by name.
    let plan = crate::stream::build_stream_plan_with_shape_context(expr, env, ctx, ctx.facts?)?;
    let crate::stream::StreamTerminal::Collect(kind) = plan.terminal() else { return None; };
    let owner = match kind {
        crate::stdlib::JavaCollectionKind::List => "List",
        crate::stdlib::JavaCollectionKind::Set => "Set",
        crate::stdlib::JavaCollectionKind::SortedSet => "SortedSet",
        crate::stdlib::JavaCollectionKind::InsertionOrderedSet => "LinkedHashSet",
        _ => return None,
    };
    let actual = plan.actual().clone().into_slot_shape();
    let mut child = value_shape_or_conservative(ctx,
        RustSlotShape::native_child_type_at_path(&actual.java_ty, &[0])?);
    if plan.forwards_source_reference_domain() {
        let source = plan.source_element().shape();
        child.native_allocation = source.native_allocation;
        child.nested_native_allocations = source.nested_native_allocations.clone();
        child.nested_collection_views = source.nested_collection_views.clone();
        child.retain_nominal_java_type(source.nominal_java_type());
    } else {
        let parent = infer_expr_shape_with_context(receiver, env, ctx);
        if let Some(nominal) = RustSlotShape::nominal_child_type_at_path(parent.nominal_java_type(), &[0]) {
            child.retain_nominal_java_type(&nominal);
        }
    }
    let mut result = native_cursor_shape_with_element(owner, child);
    result.ownership = actual.ownership;
    result.borrow_target = actual.borrow_target;
    result.native_allocation = actual.native_allocation;
    result.dispatch = actual.dispatch;
    result.view = actual.view;
    Some(result)
}

/// Actual produced value of a zero-input Supplier, before a factory's
/// covariant result adaptation. Capture allocation belongs to the Supplier;
/// only its result child belongs to the generated stream.
pub(crate) fn native_stream_generate_supplier_result_shape(
    supplier: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    use crate::java_ir::{LambdaBody, Literal};
    let facts = ctx.facts?;
    if matches!(supplier, Expr::Literal(Literal::Null)) { return None; }
    let mut result = match supplier {
        Expr::MethodReference { target, method, receiver, ..} => {
            if method == "new" {
                let constructor = ctx.source_symbols?.constructor_reference_with_input_types(
                    target, &[], ctx.current_type.unwrap_or_default(), env.type_env(), facts,
                )?;
                return Some(value_shape_or_conservative(ctx, constructor.constructed_type));
            }
            let call = crate::resolve::resolve_source_method_reference_with_receiver(
                target, receiver.as_deref(), method, &[], ctx.current_type.unwrap_or_default(),
                ctx.source_symbols?, env.type_env(), facts,
            )?;
            ctx.signatures.and_then(|signatures| resolved_call_return_shape_by_java_key(
                &call, method, 0, signatures, ctx.representations, ctx.facts,
            )).unwrap_or_else(|| value_shape_or_conservative(ctx, call.return_type.clone()))
        },
        Expr::Lambda { params, body, ..} if params.is_empty() => match body {
            LambdaBody::Expr(value) => {
                if matches!(value.as_ref(), Expr::Literal(Literal::Null)) {
                    let object = value_shape_or_conservative(ctx, JavaType::Named {
                        name: "java.lang.Object".into(), args: Vec::new(),
                    });
                    crate::shape_projection::nullable_callback_result_shape(&object)
                } else { infer_expr_shape_with_context(value, env, ctx) }
            },
            LambdaBody::Block(block) => {
                let actual = native_supplier_block_result_shape(block, env, ctx)?;
                let nominal = crate::resolve::native_supplier_nominal_result_type(
                    supplier, ctx.current_type.unwrap_or_default(), ctx.source_symbols?,
                    env.type_env(), facts,
                )?;
                match ctx.representations {
                    Some(representations) => crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
                        representations, facts, &actual, &nominal,
                    ),
                    None => crate::shape_projection::specialize_nominal_slot_shape_java_type(&actual, &nominal),
                }
            },
        },
        Expr::Cast { ty, expr, .. } => {
            let sam = crate::effective_facts::EffectiveFacts::new(facts).native_functional_carrier(ty)?;
            if !sam.inputs().is_empty() || sam.method() != "get" { return None; }
            let JavaType::Named { args, .. } = ty else { return None; };
            let nominal = sam.return_type(args)?;
            let actual = native_stream_generate_supplier_result_shape(expr, env, ctx)
                .unwrap_or_else(|| value_shape_or_conservative(ctx, nominal.clone()));
            match ctx.representations {
                Some(representations) => crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
                    representations, facts, &actual, &nominal,
                ),
                None => crate::shape_projection::specialize_nominal_slot_shape_java_type(&actual, &nominal),
            }
        },
        _ => {
            let parent = infer_expr_shape_with_context(supplier, env, ctx);
            let parent_ty = parent.optional_element_type().unwrap_or_else(|| parent.java_ty.clone());
            if let Some(sam) = crate::effective_facts::EffectiveFacts::new(facts).native_functional_carrier(&parent_ty) {
                if !sam.inputs().is_empty() || sam.method() != "get" { return None; }
                let JavaType::Named { args, .. } = parent_ty else { return None; };
                let mut value = value_shape_or_conservative(ctx, sam.return_type(&args)?);
                crate::shape_projection::inherit_native_functional_value_domain(
                    &mut value, &parent, sam.returns()?,
                );
                value
            } else {
                let call = crate::resolve::resolve_source_call_with_types(
                    Some(supplier), "get", &[], ctx.current_type.unwrap_or_default(),
                    ctx.source_symbols?, env.type_env(), facts,
                )?;
                resolved_call_return_shape_by_java_key(
                    &call, "get", 0, ctx.signatures?, ctx.representations, ctx.facts,
                )?
            }
        },
    };
    result.ownership = OwnershipShape::Owned;
    result.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    Some(result)
}

fn native_supplier_block_result_shape(
    block: &crate::java_ir::Block,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    use crate::java_ir::{Literal, Stmt};
    let mut env = env.clone();
    let mut results = Vec::new();
    let mut has_null = false;
    for stmt in &block.statements {
        match stmt {
            Stmt::VarDecl { name, ty, initializer, .. } => {
                let shape = initializer.as_ref().map(|value| infer_expr_shape_with_context(value, &env, ctx))
                    .unwrap_or_else(|| value_shape_or_conservative(ctx, ty.clone()));
                env.insert_local_shape(name.clone(), shape);
            },
            Stmt::Return(Some(value)) if matches!(value, Expr::Literal(Literal::Null)) => has_null = true,
            Stmt::Return(Some(value)) => results.push(infer_expr_shape_with_context(value, &env, ctx)),
            Stmt::If { then_block, else_block, .. } => {
                if let Some(shape) = native_supplier_block_result_shape(then_block, &env, ctx) { results.push(shape); }
                if let Some(shape) = else_block.as_ref().and_then(|block| native_supplier_block_result_shape(block, &env, ctx)) { results.push(shape); }
            },
            Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. }
            | Stmt::While { body: block, .. } | Stmt::DoWhile { body: block, .. }
            | Stmt::For { body: block, .. } | Stmt::EnhancedFor { body: block, .. } => {
                if let Some(shape) = native_supplier_block_result_shape(block, &env, ctx) { results.push(shape); }
            },
            _ => {},
        }
    }
    let mut result = results.into_iter().reduce(|mut joined, value| {
        if value.optional_element_type().is_some()
            && value.java_ty != *value.nominal_java_type()
        { joined = crate::shape_projection::nullable_callback_result_shape(&joined); }
        joined.native_allocation = joined.native_allocation.join(value.native_allocation);
        for (path, placement) in &value.nested_native_allocations {
            joined.require_native_allocation_at(path, *placement);
        }
        joined.inherit_nested_collection_views(&value);
        joined
    }).unwrap_or_else(|| value_shape_or_conservative(ctx, JavaType::Named {
        name: "java.lang.Object".into(), args: Vec::new(),
    }));
    if has_null { result = crate::shape_projection::nullable_callback_result_shape(&result); }
    Some(result)
}

pub(crate) fn native_iterator_stream_factory_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    use crate::call_plan::{CallTargetPlan, NativeCollectionStaticMethod};
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    let facts = ctx.facts?;
    let CallTargetPlan::NativeCollectionStatic { method } =
        crate::call_plan::plan_native_collection_static_call(
            receiver.as_deref(),
            name,
            resolved.as_ref(),
            env.type_env(),
            facts,
        )?
    else {
        return None;
    };
    if let NativeCollectionStaticMethod::PrimitiveStreamGenerate { kind } = method {
        return (args.len() == 1).then(|| RustSlotShape::for_storage(JavaType::Named {
            name: format!("java.util.stream.{}", kind.java_name()),
            args: Vec::new(),
        }));
    }
    if method == NativeCollectionStaticMethod::StreamGenerate {
        if args.len() != 1 { return None; }
        let nominal_stream = if let Some(call) = resolved {
            call.return_type.clone()
        } else {
            crate::resolve::infer_source_expr_type_with_facts(
                expr, ctx.current_type.unwrap_or_default(), ctx.source_symbols?,
                env.type_env(), facts,
            )
        };
        let JavaType::Named { args: nominal_args, .. } = nominal_stream else { return None; };
        let nominal_child = nominal_args.first()?;
        let child = native_stream_generate_supplier_result_shape(&args[0], env, ctx)
            .map(|actual| match ctx.representations {
                Some(representations) => crate::shape_projection::specialize_nominal_resolved_return_shape_with_facts(
                    representations, facts, &actual, nominal_child,
                ),
                None => crate::shape_projection::specialize_nominal_slot_shape_java_type(
                    &actual, nominal_child,
                ),
            })
            .unwrap_or_else(|| value_shape_or_conservative(ctx, nominal_child.clone()));
        return Some(native_cursor_shape_with_element("java.util.stream.Stream", child));
    }
    let owner = match method {
        NativeCollectionStaticMethod::SpliteratorUnknownSize => "java.util.Spliterator",
        NativeCollectionStaticMethod::StreamFromSpliterator => "java.util.stream.Stream",
        _ => return None,
    };
    if args.len() != 2 {
        return None;
    }
    let parent = infer_expr_shape_with_context(&args[0], env, ctx);
    let child = if crate::effective_facts::EffectiveFacts::new(facts)
        .native_cursor_element_type(&parent.java_ty)
        .is_some()
    {
        let ty = RustSlotShape::native_child_type_at_path(&parent.java_ty, &[0])?;
        let mut child =
            crate::shape_projection::storage_shape_for_java_type(ctx.representations?, ty);
        child.inherit_native_collection_child(&parent, 0);
        child
    } else if method == NativeCollectionStaticMethod::SpliteratorUnknownSize {
        let call = crate::resolve::resolve_source_call_with_types(
            Some(&args[0]),
            "next",
            &[],
            ctx.current_type.unwrap_or_default(),
            ctx.source_symbols?,
            env.type_env(),
            facts,
        )?;
        resolved_call_return_shape_by_java_key(
            &call,
            "next",
            0,
            ctx.signatures?,
            ctx.representations,
            ctx.facts,
        )?
    } else {
        return None;
    };
    Some(native_cursor_shape_with_element(owner, child))
}

fn native_java_call_expr_shape(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    resolved: Option<&crate::java_ir::ResolvedCall>,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
    external_index: Option<&ExternalFactLookupIndex<'_>>,
) -> Option<RustSlotShape> {
    if args.is_empty() && matches!(name, "toString" | "to_string")
        && let (Some(receiver), Some(facts)) = (receiver, ctx.facts)
        && crate::effective_facts::EffectiveFacts::new(facts)
            .native_number_reference_carrier(&infer_expr_shape_with_context(receiver, env, ctx).java_ty)
    {
        return Some(value_shape_or_conservative(ctx, crate::types::optional_java_type(JavaType::String)));
    }
    if let Some(shape) =
        inherited_native_throwable_accessor_shape(receiver, name, args.len(), env, ctx)
    {
        // The source subclass embeds JavaException, not a foreign pack's
        // throwable value. Its physical accessor ABI precedes generic mapped
        // native-call result planning, after source signatures have won.
        return Some(shape);
    }
    let default_facts;
    let facts = match ctx.facts {
        Some(facts) => facts,
        None => {
            default_facts = FactSet::default();
            &default_facts
        }
    };
    // Overload result shapes must use the same typed operands as emission.
    // Arity alone selects Math.min/max's default int variant even for long
    // and double operands, which can erase an explicit narrowing cast later.
    let owned_index;
    let index = match external_index {
        Some(index) => index,
        None => {
            owned_index = facts.external_lookup_index();
            &owned_index
        }
    };
    let target = crate::call_plan::plan_call_target_with_external_index_and_args(
        receiver,
        name,
        args,
        resolved,
        facts,
        index,
        env.type_env(),
    );
    if matches!(&target, crate::call_plan::CallTargetPlan::NativeJavaStatic {
        method: crate::call_plan::NativeJavaStaticMethod::OptionalEmpty
            | crate::call_plan::NativeJavaStaticMethod::OptionalOf
            | crate::call_plan::NativeJavaStaticMethod::OptionalOfNullable,
    }) && let Some(call) = resolved
        && crate::stdlib::canonical_native_optional_payload_type(&call.return_type, facts).is_some()
    {
        // Factories create a required genuine container. Java null belongs to
        // ofNullable's input, never to its returned container.
        return Some(value_shape_or_conservative(ctx, call.return_type.clone()));
    }
    if matches!(&target, crate::call_plan::CallTargetPlan::NativeJavaStatic {
        method: crate::call_plan::NativeJavaStaticMethod::StringValueOf
            | crate::call_plan::NativeJavaStaticMethod::ObjectsToString,
    }) && args.len() == 1
        && crate::stdlib::string_value_of_has_open_object_result(&crate::types::infer_expr_type(&args[0], env.type_env()), facts)
    {
        return Some(value_shape_or_conservative(ctx, crate::types::optional_java_type(JavaType::String)));
    }
    if matches!(
        target,
        crate::call_plan::CallTargetPlan::NativeJavaStatic {
            method: crate::call_plan::NativeJavaStaticMethod::ObjectsToString,
        }
    ) && let [_, default] = args
        && (matches!(default, Expr::Literal(crate::java_ir::Literal::Null))
            || infer_expr_shape_with_context_and_external_index(default, env, ctx, external_index)
                .optional_element_type()
                .is_some())
    {
        return Some(RustSlotShape::for_storage(
            crate::types::optional_java_type(JavaType::String),
        ));
    }
    if let Some(index) = target.checked_identity_argument_index()
        && let Some(value) = args.get(index)
    {
        let value_shape =
            infer_expr_shape_with_context_and_external_index(value, env, ctx, external_index);
        if let Some(element_ty) = value_shape.optional_element_type()
            && crate::call_plan::checked_identity_argument_has_null_carrier(&value_shape, resolved)
        {
            // Remove only the Java-null carrier. Rebuilding a value shape
            // loses the loan, allocation and nested carrier contracts of the
            // very reference this checked identity returns.
            return Some(if let Some(facts) = ctx.facts {
                crate::conversion_plan::optional_element_slot_shape_with_facts(
                    &value_shape,
                    element_ty,
                    facts,
                )
            } else {
                crate::conversion_plan::optional_element_slot_shape(&value_shape, element_ty)
            });
        }
        return Some(value_shape);
    }
    if let crate::call_plan::CallTargetPlan::NativeCollectionMethod {
        receiver, method, ..
    } = &target
        && matches!(
            method,
            crate::call_plan::NativeCollectionMethod::MapKeys
                | crate::call_plan::NativeCollectionMethod::MapValues
        )
    {
        let parent =
            infer_expr_shape_with_context_and_external_index(receiver, env, ctx, external_index);
        if let Some(view) = crate::shape_projection::retained_native_map_view_result_shape(
            &parent, *method, facts,
        ) {
            return Some(view);
        }
    }

    if let crate::call_plan::CallTargetPlan::NativeCollectionMethod { receiver, method, .. } = &target
        && matches!(method, crate::call_plan::NativeCollectionMethod::Iterator | crate::call_plan::NativeCollectionMethod::ListIterator)
        && ctx.representations.is_some()
    {
        let parent=infer_expr_shape_with_context_and_external_index(receiver,env,ctx,external_index);
        // Do not fall through to a generic collection result after declining
        // its selected factory boundary; that would mint the same false ABI.
        return selected_native_collection_cursor_factory_shape(receiver,name,args,resolved,&parent,env,ctx);
    }
    if let crate::call_plan::CallTargetPlan::NativeCollectionMethod {
        receiver, method, ..
    } = &target
        && let Some(lowered) =
            crate::call_plan::native_collection_lowered_type(receiver, *method, env.type_env())
    {
        let mut shape = lowered.into_slot_shape();
        if let Some(child) = method.result_child() {
            let parent = infer_expr_shape_with_context_and_external_index(
                receiver,
                env,
                ctx,
                external_index,
            );
            if let Some(representations) = ctx.representations()
                && let Some(result) =
                    crate::shape_projection::retained_native_collection_result_shape(
                        &parent,
                        *method,
                        facts,
                        representations,
                    )
            {
                return Some(result);
            }
            shape.inherit_native_collection_child(&parent, child);
            if (parent.native_allocation.shared() || parent.view == crate::slot_shape::ViewShape::CheckedHashMap)
                && crate::effective_facts::EffectiveFacts::new(facts)
                    .retained_native_map_kind(&parent.java_ty)
                    .is_some()
                && matches!(
                    method,
                    crate::call_plan::NativeCollectionMethod::MapGet
                        | crate::call_plan::NativeCollectionMethod::MapInsert
                        | crate::call_plan::NativeCollectionMethod::MapPutIfAbsent
                        | crate::call_plan::NativeCollectionMethod::MapRemove
                )
                && let Some(value) =
                    RustSlotShape::native_child_type_at_path(&parent.java_ty, &[child])
            {
                shape.java_ty = if crate::types::optional_element_type(&value).is_some() {
                    value
                } else {
                    crate::types::optional_java_type(value)
                };
                shape.ownership = crate::slot_shape::OwnershipShape::Owned;
            }
            if shape.native_allocation.shared()
                && matches!(
                    method,
                    crate::call_plan::NativeCollectionMethod::ListGet
                        | crate::call_plan::NativeCollectionMethod::ListSet
                        | crate::call_plan::NativeCollectionMethod::ListRemoveIndex
                )
                && let Some(element) =
                    RustSlotShape::native_child_type_at_path(&parent.java_ty, &[child])
            {
                // Checked Java list access throws for an absent index. Its
                // successful value is the stored handle (possibly nullable),
                // not Rust Vec::get's additional Option<&payload> carrier.
                shape.java_ty = element;
                shape.ownership = crate::slot_shape::OwnershipShape::Owned;
            }
        }
        return Some(shape);
    }
    crate::call_plan::native_java_call_lowered_type(&target)
        .map(|lowered| lowered.into_slot_shape())
}

/// Reflection creates a fresh reference array with a runtime component class
/// more precise than its generic use-site view. Retain that allocation and
/// model the nullable result independently of receiver nullability.
pub(crate) fn native_enum_constants_result_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    let element = crate::call_plan::native_class_enum_constants_element(
        &infer_expr_type(receiver, env.type_env()),
        name,
        args.len(),
        env.type_env(),
        ctx.facts?,
    )?;
    let mut result = RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::Array(
        Box::new(element),
    )));
    result.require_native_allocation_at(
        &[],
        crate::storage_strategy::StoragePlacement::new(true, true, false),
    );
    Some(result)
}

/// Native SAM invocation uses the instantiated carrier's result contract,
/// not the resolver's nominal compatibility signature. In particular a
/// nullable result is independent of a nullable callback receiver.
/// Physical native view of a current selected SOURCE SAM declaration. This
/// uses solved invocation endpoints, never the destination's guessed children.
pub(crate) fn source_native_sam_view_shape(
    actual: &RustSlotShape,
    operation: &str,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let facts = ctx.facts?;
    let symbols = ctx.source_symbols?;
    let program = ctx.source_program?;
    if let JavaType::Named { name, .. } = crate::types::without_nullable(actual.nominal_java_type())
    {
        if env.type_env().is_type_parameter_name(name) {
            return None;
        }
    }
    let mut scope = Vec::new();
    if let Some(current) = ctx.current_type {
        if let Some(owner) =
            crate::inherited_members::find_type_decl_for_owner_context(program, current, current)
        {
            scope.extend(owner.type_params.clone());
        }
    }
    let selected = crate::source_native_sam_view::Selected::select(
        crate::types::without_nullable(actual.nominal_java_type()),
        program,
        symbols,
        facts,
        &scope,
    )?;
    if !matches!(
        selected.dispatch(operation),
        crate::source_native_sam_view::Dispatch::Default
    ) {
        return None;
    }
    let native = selected.declaring_parent_type(operation)?;
    let JavaType::Named { name: declaring_name, .. } = &native else { return None; };
    let declaring_owner = crate::stdlib::native_functional_owner(declaring_name);
    for owner in [declaring_name.as_str(), declaring_owner,
        &format!("java.util.function.{declaring_owner}")] {
        if !crate::native_operation_backend::default_owner(owner, facts)
            || !crate::native_operation_backend::default_member(owner, operation, 1, &[], facts) {
            return None;
        }
    }
    let call = selected.contract_call();
    let signatures = ctx.signatures?;
    let mut values = Vec::new();
    for index in 0..call.arg_target_types.len() {
        values.push(signatures.method_arg_shape_by_rust_name(
            &call.declaring_type,
            &call.rust_name,
            index,
        )?);
    }
    values
        .push(signatures.method_return_shape_by_rust_name(&call.declaring_type, &call.rust_name)?);
    let sam =
        crate::effective_facts::EffectiveFacts::new(facts).native_functional_carrier(&native)?;
    let mut shape = RustSlotShape::for_storage(native.clone());
    shape.nominal_java_ty = Some(native);
    shape.ownership = crate::slot_shape::OwnershipShape::Owned;
    shape.dispatch = crate::slot_shape::DispatchShape::Concrete;
    let mut roles = std::collections::HashMap::new();
    for (role, value) in sam
        .inputs()
        .iter()
        .copied()
        .chain(sam.returns())
        .zip(values)
    {
        let index = role.type_argument_index()?;
        if let Some(previous) = roles.insert(index, value.clone()) {
            if previous != value {
                return None;
            }
        }
        if let JavaType::Named { args, .. } = &mut shape.java_ty {
            *args.get_mut(index)? = value.java_ty.clone();
        }
        shape.require_native_allocation_at(&[index], value.native_allocation);
        for (path, placement) in &value.nested_native_allocations {
            let mut p = vec![index];
            p.extend(path);
            shape.require_native_allocation_at(&p, *placement);
        }
        for path in value.erased_reference_storage.paths() {
            let mut p = vec![index];
            p.extend(path);
            shape.erased_reference_storage.require_canonical_at(&p);
        }
        shape.inherit_nested_collection_views(&value);
    }
    if actual.optional_element_type().is_some() {
        shape.java_ty = crate::types::optional_java_type(shape.java_ty);
    }
    Some(shape)
}

/// The physical ABI of a literal generic composition operand and its product.
/// The query is shared with emission; a destination never supplies a carrier.
#[derive(Clone, Debug)]
pub(crate) struct LiteralCompositionShapes {
    pub argument: RustSlotShape,
    pub produced: RustSlotShape,
}

fn functional_role_shape(
    parent: &RustSlotShape,
    role: crate::stdlib::FunctionalTypeSource,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let (index, suffix) = role.type_argument_projection()?;
    let mut path = vec![index];
    path.extend_from_slice(suffix);
    let ty = RustSlotShape::native_child_type_at_path(&parent.java_ty, &path)?;
    let mut child = crate::shape_projection::storage_arg_shape_with_effective_facts(
        ty,
        &crate::effective_facts::EffectiveFacts::new(ctx.facts?),
    );
    crate::shape_projection::inherit_native_functional_value_domain(&mut child, parent, role);
    child.ownership = OwnershipShape::Owned;
    child.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    Some(child)
}

fn install_functional_child(parent: &mut RustSlotShape, index: usize, child: &RustSlotShape) {
    parent.require_native_allocation_at(&[index], child.native_allocation);
    for (path, placement) in &child.nested_native_allocations {
        let mut target = vec![index];
        target.extend(path);
        parent.require_native_allocation_at(&target, *placement);
    }
    for path in child.erased_reference_storage.paths() {
        let mut target = vec![index];
        target.extend(path);
        parent
            .erased_reference_storage
            .require_canonical_at(&target);
    }
    parent.inherit_nested_collection_views(child);
}

pub(crate) fn literal_generic_composition_shapes(
    callback: &Expr,
    receiver: &RustSlotShape,
    operation: crate::stdlib::NativeFunctionalComposition,
    contract: &crate::stdlib::NativeGenericCompositionContract,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<LiteralCompositionShapes> {
    use crate::java_ir::LambdaBody;
    let Expr::Lambda { params, body, .. } = callback else {
        return None;
    };
    let [param] = params.as_slice() else {
        return None;
    };
    let binding = param.binding.as_ref()?;
    let declared = param.ty.as_ref()?;
    let input = ctx
        .signatures?
        .local_shape_by_binding(ctx.solved_locals?, binding)?
        .clone();
    if crate::types::without_nullable(declared) != crate::types::without_nullable(&input.java_ty) {
        return None;
    }
    let receiver_ty = receiver
        .optional_element_type()
        .unwrap_or_else(|| receiver.java_ty.clone());
    let JavaType::Named {
        name: native_owner, ..
    } = &receiver_ty
    else {
        return None;
    };
    let method = if operation == crate::stdlib::NativeFunctionalComposition::Before {
        "compose"
    } else {
        "andThen"
    };
    for owner in [
        native_owner.clone(),
        format!(
            "java.util.function.{}",
            crate::stdlib::native_functional_owner(native_owner)
        ),
    ] {
        if env.type_env().is_type_parameter_name(&owner)
            || !crate::native_operation_backend::default_owner(&owner, ctx.facts?)
            || !crate::native_operation_backend::default_member(&owner, method, 1, &[], ctx.facts?)
        {
            return None;
        }
    }
    let sam = crate::effective_facts::EffectiveFacts::new(ctx.facts?)
        .native_functional_carrier(&receiver_ty)?;
    let required_output = if operation == crate::stdlib::NativeFunctionalComposition::Before {
        functional_role_shape(receiver, *sam.inputs().first()?, ctx)?
    } else {
        // The lambda receives the receiver's actual output. Its solved local
        // must describe that same allocation, independently of its return.
        let actual = functional_role_shape(receiver, sam.returns()?, ctx)?;
        if input.native_allocation != actual.native_allocation
            || input.nested_native_allocations != actual.nested_native_allocations
            || input.java_ty != actual.java_ty
        {
            return None;
        }
        actual
    };
    let mut locals = env.clone();
    locals.insert_param_shape_with_access_name_java_type_and_binding(
        param.source_name.clone(),
        param.name.clone(),
        input.clone(),
        input.java_ty.clone(),
        Some(binding.clone()),
    );
    if param.name != param.source_name {
        locals.insert_local_shape(param.name.clone(), input.clone());
    }
    let value = match body {
        LambdaBody::Expr(value) => value.as_ref(),
        LambdaBody::Block(block) => {
            let (last, prefix) = block.statements.split_last()?;
            for stmt in prefix {
                match stmt {
                    Stmt::Expr(_) | Stmt::Assign { .. } => {}
                    Stmt::VarDecl {
                        binding: Some(id),
                        name,
                        source_name,
                        ty,
                        ..
                    } => {
                        let shape = ctx
                            .signatures?
                            .local_shape_by_binding(ctx.solved_locals?, id)?
                            .clone();
                        if crate::types::without_nullable(ty)
                            != crate::types::without_nullable(&shape.java_ty)
                        {
                            return None;
                        }
                        locals.insert_param_shape_with_access_name_java_type_and_binding(
                            source_name.clone(),
                            name.clone(),
                            shape.clone(),
                            shape.java_ty.clone(),
                            Some(id.clone()),
                        );
                        if name != source_name {
                            locals.insert_local_shape(name.clone(), shape);
                        }
                    }
                    _ => return None,
                }
            }
            let Stmt::Return(Some(value)) = last else {
                return None;
            };
            value
        }
    };
    let mut output = infer_expr_shape_with_context(value, &locals, ctx);
    if operation == crate::stdlib::NativeFunctionalComposition::Before {
        if crate::types::without_nullable(&output.java_ty)
            != crate::types::without_nullable(&required_output.java_ty) { return None; }
        // Allocation selection is legal only at the actual fresh birth.
        // Existing aliases/calls retain their independently solved carrier.
        if matches!(value, Expr::ArrayCreation { .. })
            && crate::types::without_nullable(&output.java_ty)
                == crate::types::without_nullable(&required_output.java_ty)
        {
            output = required_output.clone();
        } else if output.native_allocation != required_output.native_allocation
            || output.nested_native_allocations != required_output.nested_native_allocations
        {
            return None;
        }
    }
    if matches!(
        crate::types::without_nullable(&output.java_ty),
        JavaType::Unknown(_) | JavaType::Void
    ) {
        return None;
    }
    let logical_argument = if operation == crate::stdlib::NativeFunctionalComposition::Before {
        contract.instantiate(declared).0
    } else {
        contract.instantiate(&output.java_ty).0
    };
    let mut argument = RustSlotShape::for_storage(logical_argument);
    if let JavaType::Named { args, .. } = &mut argument.java_ty {
        if args.len() != 2 {
            return None;
        }
        *args = vec![input.java_ty.clone(), output.java_ty.clone()];
    } else {
        return None;
    }
    install_functional_child(&mut argument, 0, &input);
    install_functional_child(&mut argument, 1, &output);
    let result_ty = contract.result_type_for_argument(&argument.java_ty)?;
    let mut produced = RustSlotShape::for_storage(result_ty);
    let result_sam = crate::effective_facts::EffectiveFacts::new(ctx.facts?)
        .native_functional_carrier(&produced.java_ty)?;
    if operation == crate::stdlib::NativeFunctionalComposition::Before {
        install_functional_child(&mut produced, 0, &input);
        let original_output = functional_role_shape(receiver, sam.returns()?, ctx)?;
        install_functional_child(
            &mut produced,
            result_sam.returns()?.type_argument_index()?,
            &original_output,
        );
    } else {
        for role in sam.inputs() {
            install_functional_child(
                &mut produced,
                role.type_argument_index()?,
                &functional_role_shape(receiver, *role, ctx)?,
            );
        }
        install_functional_child(
            &mut produced,
            result_sam.returns()?.type_argument_index()?,
            &output,
        );
    }
    Some(LiteralCompositionShapes { argument, produced })
}

pub(crate) fn native_functional_call_result_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    // A functional result is produced only by a supported default
    // composition or a modeled SAM invocation. Reject unrelated receiver
    // calls before exploring their prefixes, which may themselves be calls.
    if crate::stdlib::NativeFunctionalComposition::for_call(name, args.len()).is_none()
        && !crate::stdlib::possible_native_functional_invocation(name, args.len())
    {
        return None;
    }
    let facts = ctx.facts?;
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    // A compatibility getter may expose E/V rather than the stored callback
    // descriptor. Recover that descriptor only from a selected native stored
    // read; do not eagerly infer arbitrary non-SAM call chains.
    // A nested composition already publishes its physical product. Query
    // that strict AST subtree before nominal inference, which may still be
    // Unknown for inherited generic calls. This never evaluates the receiver.
    let receiver = if let Some(produced) = native_functional_call_result_shape(receiver, env, ctx) {
        produced
    } else if effective.native_functional_carrier(
        &infer_expr_type(receiver, env.type_env()),
    ).is_some() {
        infer_expr_shape_with_context(receiver, env, ctx)
    } else {
        native_stored_call_result_shape(receiver, env, ctx).or_else(|| {
            let actual=infer_expr_shape_with_context(receiver,env,ctx);
            source_native_sam_view_shape(&actual,name,env,ctx)
        })?
    };
    let ty = receiver
        .optional_element_type()
        .unwrap_or_else(|| receiver.java_ty.clone());
    let sam = effective.native_functional_carrier(&ty)?;
    if let Some(contract) =
        crate::stdlib::NativeGenericCompositionContract::for_call(&ty, name, args.len())
    {
        if matches!(&args[0], Expr::Lambda { .. }) {
            let operation = crate::stdlib::NativeFunctionalComposition::generic_for_call(
                match &ty { JavaType::Named { name, .. } => name, _ => return None }, name, args.len(),
            )?;
            return literal_generic_composition_shapes(&args[0], &receiver, operation, &contract, env, ctx)
                .map(|shapes| shapes.produced);
        }
        let argument = infer_expr_shape_with_context(&args[0], env, ctx);
        let argument_ty = argument
            .optional_element_type()
            .unwrap_or_else(|| argument.java_ty.clone());
        let result_ty = contract.result_type_for_argument(&argument_ty)?;
        let argument_sam = effective.native_functional_carrier(&argument_ty)?;
        let operation = crate::stdlib::NativeFunctionalComposition::generic_for_call(
            match &ty {
                JavaType::Named { name, .. } => name,
                _ => return None,
            },
            name,
            args.len(),
        )?;
        let mut result =
            crate::shape_projection::storage_arg_shape_with_effective_facts(result_ty, &effective);
        result.ownership = crate::slot_shape::OwnershipShape::Owned;
        result.dispatch = crate::slot_shape::DispatchShape::Concrete;
        let (inputs_parent, inputs_sam, output_parent, output_sam) =
            if operation == crate::stdlib::NativeFunctionalComposition::After {
                (&receiver, &sam, &argument, &argument_sam)
            } else {
                (&argument, &argument_sam, &receiver, &sam)
            };
        for (index, value) in inputs_sam
            .inputs()
            .iter()
            .copied()
            .chain(output_sam.returns())
            .enumerate()
        {
            let parent = if index < inputs_sam.inputs().len() {
                inputs_parent
            } else {
                output_parent
            };
            let (child_index, _) = value.type_argument_projection()?;
            let java_ty = crate::slot_shape::RustSlotShape::native_child_type_at_path(
                &parent.java_ty,
                &[child_index],
            )?;
            let mut child = crate::shape_projection::storage_arg_shape_with_effective_facts(
                java_ty, &effective,
            );
            crate::shape_projection::inherit_native_functional_value_domain(
                &mut child, parent, value,
            );
            result.inherit_nested_collection_views(&child);
            result.require_native_allocation_at(&[index], child.native_allocation);
            for (path, placement) in child.nested_native_allocations {
                let mut target = vec![index];
                target.extend(path);
                result.require_native_allocation_at(&target, placement);
            }
        }
        return Some(result);
    }
    if let JavaType::Named { name: owner, .. } = &ty
        && crate::stdlib::NativeFunctionalComposition::fixed_for_call(owner, name, args.len())
            .is_some()
    {
        // A factory method returns a new callback with the receiver's carrier
        // ABI, including synchronization. Source overrides may return null or
        // an existing operand, so keep the nullable value contract separate
        // from allocation identity.
        let mut result = receiver;
        result.java_ty = crate::types::optional_java_type(ty);
        result.ownership = crate::slot_shape::OwnershipShape::Owned;
        result.view = crate::slot_shape::ViewShape::Native;
        result.dispatch = crate::slot_shape::DispatchShape::Concrete;
        return Some(result);
    }
    if (name != sam.method() && *name != crate::parser::to_snake_case(sam.method()))
        || args.len() != sam.inputs().len()
    {
        return None;
    }
    let JavaType::Named { args, .. } = ty else {
        return None;
    };
    let mut result = crate::shape_projection::storage_arg_shape_with_effective_facts(
        sam.native_return_type(&args)?,
        &effective,
    );
    crate::shape_projection::inherit_native_functional_value_domain(
        &mut result,
        &receiver,
        sam.returns()?,
    );
    Some(result)
}

/// Finite original-selected text annotation, before stale facade nullability.
/// This logical result schema grants no current-body or executable endpoint
/// permission. Actual lowering independently replays those owning contracts.
pub(crate) fn native_throwable_text_result_shape(
    expr: &Expr,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let (slot, lexical) =
        crate::resolve::resolved_native_throwable_text_operation(expr, ctx.facts?)?;
    let java = if slot.result_nullability(lexical) == crate::facts::NullabilityState::MaybeNull {
        crate::types::optional_java_type(JavaType::String)
    } else {
        JavaType::String
    };
    Some(value_shape_or_conservative(ctx, java))
}

/// A default native Throwable accessor publishes the runtime's actual value
/// ABI before compatibility summaries inferred from downstream destinations.
/// An actual SOURCE declaration or selected replacement operation still wins.
pub(crate) fn native_throwable_accessor_result_shape(
    expr: &Expr, env: &ShapeEnv, ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, type_args, resolved, .. } = expr else { return None; };
    crate::stdlib::native_throwable_accessor_contract(name, args.len())?;
    if !type_args.is_empty() { return None; }
    let facts = ctx.facts?;
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let actual = infer_expr_shape_with_context(receiver, env, ctx);
    if !effective.native_throwable_reference_carrier(&actual.java_ty) { return None; }
    let JavaType::Named { name: receiver_owner, .. } = crate::types::without_nullable(&actual.java_ty) else { return None; };
    if env.type_env().is_type_parameter_name(receiver_owner) { return None; }
    // The existing default Throwable facade owns these zero-argument,
    // nongeneric members even when the resolver has no callable inventory
    // entry. Its immutable catalog/typed native receiver is not a fabricated
    // SelectedInvocation or a compatibility summary's inferred return type.
    let mut selected_owner = "java.lang.Throwable";
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance || !call.invocation_is_consistent()
            || !call.type_args.is_empty() || !call.arg_target_types.is_empty()
            || !effective.native_throwable_reference_carrier(&JavaType::Named { name: call.declaring_type.clone(), args: vec![] })
        { return None; }
        selected_owner = &call.declaring_type;
        if let Some(invocation) = &call.invocation {
            let declaration = &invocation.declaration;
            if !invocation.structurally_valid() || !invocation.pending_poly_arguments.is_empty()
                || !declaration.declared_params.is_empty() || !declaration.owner_type_params.is_empty()
                || !declaration.type_params.is_empty()
                || !(declaration.java_name == *name || crate::parser::to_snake_case(&declaration.java_name) == *name)
            { return None; }
        } else if call.rust_name != crate::parser::to_snake_case(name) { return None; }
    }
    let replaced = |provenance| provenance != crate::facts::FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(provenance)
            >= crate::effective_facts::fact_precedence_key(crate::facts::FactProvenance::BuiltinExternalModel);
    let rust_name = crate::parser::to_snake_case(name);
    for owner in [receiver_owner.as_str(), selected_owner, "java.lang.Throwable"] {
        for member in [name.as_str(), rust_name.as_str()] {
            if facts.facade_abi_for_external_call(owner, member, args.len(), &[]).is_some_and(|row| replaced(row.provenance))
                || facts.external_crate_api_mapping_for_receiver(owner, member, Some(args.len())).is_some_and(|row| replaced(row.provenance))
                || facts.external_rust_return_type_for_receiver(Some(owner), member, Some(args.len())).is_some_and(|row| replaced(row.provenance))
                || facts.external_rust_result_for_receiver(Some(owner), member, Some(args.len())).is_some_and(|row| replaced(row.provenance))
                || facts.external_api_effect_for_call(Some(owner), member, &[]).is_some_and(|row| replaced(row.provenance))
            { return None; }
        }
    }
    // The native catalog has no return binder. Its producer's schema,
    // including genuine nullable Throwable, cannot be specialized by a later
    // SOURCE destination inferred into a mutable compatibility summary.
    let mut shape = inherited_native_throwable_accessor_shape(Some(receiver), name, args.len(), env, ctx)?;
    // The selected java.base declaration's Throwable result is qualified,
    // independently of a lexical SOURCE class named Throwable.
    fn qualify(ty: &JavaType) -> JavaType {
        match ty {
            JavaType::Named { name, args } if name == "Throwable" && args.is_empty() =>
                JavaType::Named { name: "java.lang.Throwable".into(), args: vec![] },
            JavaType::Nullable(inner) => JavaType::Nullable(Box::new(qualify(inner))),
            JavaType::Array(inner) => JavaType::Array(Box::new(qualify(inner))),
            _ => ty.clone(),
        }
    }
    shape.java_ty = qualify(&shape.java_ty);
    shape.nominal_java_ty = shape.nominal_java_ty.as_ref().map(qualify);
    Some(shape)
}

fn inherited_native_throwable_accessor_shape(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let facts = ctx.facts?;
    // Source signature lookup precedes this fallback. An inherited runtime
    // accessor still owns its physical result contract even though the source
    // subclass's spelling is not itself a native Throwable name.
    if let Some(receiver) = receiver
        && let Some((return_ty, _)) =
            crate::stdlib::native_throwable_accessor_contract(name, arg_count)
    {
        // Accessors can be chained through another inherited accessor (for
        // example source.getCause().getMessage()). The solved producer result,
        // not nominal TypeEnv guessing, owns that receiver's logical carrier.
        let receiver_ty = infer_expr_shape_with_context(receiver, env, ctx).java_ty;
        let receiver_ty = crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
        let receiver_owner = crate::stdlib::external_api_method_receiver_owner_key(
            &receiver_ty,
            env.type_env(),
            name,
        );
        let explicit_contract = facts
            .external_api_effect_for_receiver_with_arity(
                receiver_owner.as_deref(),
                name,
                Some(arg_count),
            )
            .is_some_and(|effect| {
                matches!(
                    effect.provenance,
                    crate::facts::FactProvenance::ParsedSource
                        | crate::facts::FactProvenance::UserOverride
                )
            });
        if !explicit_contract {
            let effective = crate::effective_facts::EffectiveFacts::new(facts);
            if let Some(base) = receiver_owner
                .into_iter()
                .chain(
                    facts
                        .reachable_hierarchy_edges_for_type(&receiver_ty)
                        .into_iter()
                        .map(|edge| edge.super_name),
                )
                .find(|base| {
                    crate::stdlib::is_known_throwable_carrier_type(base)
                        && !effective.has_parsed_source_type_capability_for_name(base)
                })
            {
                return Some(
                    crate::call_plan::known_external_call_lowered_type(
                        Some(&base),
                        name,
                        arg_count,
                        return_ty,
                    )
                    .into_slot_shape(),
                );
            }
        }
    }
    None
}

fn external_call_expr_shape(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let facts = ctx.facts?;
    crate::call_plan::external_call_lowered_type(
        receiver,
        name,
        arg_count,
        facts,
        env.type_env(),
        None,
    )
    .map(|lowered| lowered.into_slot_shape())
}

fn java_string_runtime_call_expr_shape(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    receiver?;
    crate::stdlib::java_string_runtime_method_return_type(name, arg_count)
        .map(|java_ty| value_shape_or_conservative(ctx, java_ty))
}

fn borrowed_string_view_call_shape(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    env: &ShapeEnv,
) -> Option<RustSlotShape> {
    if !crate::stdlib::is_borrowed_string_view_method(name, args.len()) {
        return None;
    }
    let receiver = receiver?;
    let receiver_shape = infer_expr_shape(receiver, env);
    let receiver_ty = if matches!(receiver_shape.java_ty, JavaType::String) {
        receiver_shape.java_ty
    } else {
        infer_expr_type(receiver, env.type_env())
    };
    let effective_receiver_ty =
        crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
    if !matches!(effective_receiver_ty, JavaType::String) {
        return None;
    }
    Some(crate::shape_projection::borrowed_string_content_shape())
}

pub fn shape_env_for_type(ty: &TypeDecl, signatures: &SignaturePlan) -> ShapeEnv {
    shape_env_for_type_with_fields(ty, signatures, true)
}

/// Shared lexical field frame for lowering and callable capability analysis.
/// Flattened inherited slots retain the solver's physical carrier and name.
pub(crate) fn seed_inherited_instance_fields(
    env: &mut ShapeEnv,
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    program: &Program,
) {
    for inherited in crate::inherited_members::inherited_instance_fields_for_type(ty, program) {
        let field = inherited.field();
        let rust_name = inherited.rust_name();
        let shape = signatures.required_field_shape(&ty.name, rust_name);
        env.insert_type_field_shape(&ty.name, rust_name.to_string(), shape.clone());
        env.insert_field_shape(rust_name.to_string(), shape.clone());
        if rust_name == field.name {
            env.insert_type_field_shape(&ty.name, field.name.clone(), shape.clone());
            env.insert_field_shape(field.name.clone(), shape);
        }
    }
}

fn shape_env_for_type_with_fields(
    ty: &TypeDecl,
    signatures: &SignaturePlan,
    include_instance_fields: bool,
) -> ShapeEnv {
    let mut env = ShapeEnv::new();
    env.set_current_type(&ty.name);
    // A trait receiver is already the dispatch surface. Class methods can
    // instead hold a payload borrow or a canonical handle companion; until
    // that distinction is represented in this frame, a nominal class `this`
    // must not be mistaken for an Rc/Arc value by physical receiver lowering.
    if include_instance_fields && ty.kind == crate::java_ir::TypeKind::Interface {
        env.bind_this_type(ty);
    }
    seed_type_param_bounds(&mut env, &ty.type_params, &ty.type_param_bounds);
    let source_instance_field_rust_names = crate::java_naming::source_instance_field_rust_names(ty);
    let source_static_field_rust_names = crate::java_naming::source_static_field_rust_names(ty);
    for member in &ty.members {
        if let Member::Field(field) = member {
            let constant_materialization = match signatures.field_materialization(ty, field) {
                Ok(crate::signature::SignatureFieldMaterialization::Owned { materialization, .. }) =>
                    !matches!(materialization, crate::item_assembly::StaticFieldMaterialization::RuntimeStorage),
                Ok(crate::signature::SignatureFieldMaterialization::UnownedCompatibility) =>
                    crate::item_assembly::static_final_field_has_associated_const(ty, field),
                Err(reason) => {
                    env.field_materialization_errors.push(format!("{}::{}: {reason}", ty.name, field.name));
                    // Pending authority must not silently register this field
                    // as either a constant or an admitted runtime location.
                    continue;
                }
            };
            let shape = signatures.required_declared_field_shape(ty, field);
            let field_shape_java_ty = shape.java_ty.clone();
            let instance_access_name = source_instance_field_rust_names
                .get(&field.name)
                .cloned()
                .unwrap_or_else(|| field.name.clone());
            let static_access_name = source_static_field_rust_names
                .get(&field.name)
                .cloned()
                .unwrap_or_else(|| field.name.clone());
            if constant_materialization {
                env.insert_type_field_shape_with_java_type(
                    &ty.name,
                    field.name.clone(),
                    shape.clone(),
                    field.ty.clone(),
                );
                env.insert_static_field_shape_with_access_name_and_java_type(
                    field.name.clone(),
                    static_access_name.clone(),
                    shape,
                    field.ty.clone(),
                );
            } else if field.modifiers.contains(&Modifier::Static) {
                env.insert_type_static_storage_field_shape_with_access_name_and_java_type(
                    &ty.name,
                    field.name.clone(),
                    static_access_name.clone(),
                    shape.clone(),
                    field.ty.clone(),
                );
                env.insert_static_storage_field_shape_with_access_name_and_java_type(
                    field.name.clone(),
                    static_access_name.clone(),
                    shape,
                    field.ty.clone(),
                );
            } else if include_instance_fields {
                env.insert_type_field_shape_with_java_type(
                    &ty.name,
                    field.name.clone(),
                    shape.clone(),
                    field.ty.clone(),
                );
                env.insert_field_shape_with_access_name_and_java_type(
                    field.name.clone(),
                    instance_access_name.clone(),
                    shape,
                    field.ty.clone(),
                );
            } else {
                env.insert_type_field_shape_with_java_type(
                    &ty.name,
                    field.name.clone(),
                    shape,
                    field.ty.clone(),
                );
            }
            if field_shape_java_ty != field.ty
                && comparator_object_field_initializer(&field.ty, field.initializer.as_ref())
            {
                env.mark_comparator_object_field(field.name.clone());
                env.mark_comparator_object_field(static_access_name.clone());
                env.mark_comparator_object_field(instance_access_name.clone());
                env.mark_comparator_object_field(crate::parser::to_snake_case(&field.name));
            }
        }
    }
    env
}

fn comparator_object_field_initializer(declared_ty: &JavaType, initializer: Option<&Expr>) -> bool {
    java_type_is_comparator(declared_ty)
        && initializer.is_some_and(|initializer| match initializer {
            Expr::New { ty, body: None, .. } => !java_type_is_comparator(ty),
            Expr::Cast { ty, expr, .. } => {
                java_type_is_comparator(ty)
                    && matches!(
                        expr.as_ref(),
                        Expr::New {
                            ty,
                            body: None,
                            ..
                        } if !java_type_is_comparator(ty)
                    )
            }
            _ => false,
        })
}

fn java_type_is_comparator(ty: &JavaType) -> bool {
    match ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
            canonical
                .rsplit('.')
                .next()
                .is_some_and(|simple| simple == "Comparator")
        }
        _ => false,
    }
}

pub fn shape_env_for_constructor(
    ty: &TypeDecl,
    ctor: &crate::java_ir::ConstructorDecl,
    constructor_signature: &ConstructorSignaturePlan,
    signatures: &SignaturePlan,
) -> ShapeEnv {
    let mut env = shape_env_for_type(ty, signatures);
    insert_param_shapes(&mut env, &ctor.params, &constructor_signature.params());
    env
}

pub fn shape_env_for_method(
    ty: &TypeDecl,
    method: &MethodDecl,
    method_signature: &MethodSignaturePlan,
    signatures: &SignaturePlan,
) -> ShapeEnv {
    let mut env = if method.modifiers.contains(&Modifier::Static) {
        shape_env_for_type_with_fields(ty, signatures, false)
    } else {
        shape_env_for_type(ty, signatures)
    };
    if ty.kind == crate::java_ir::TypeKind::Enum && !method.modifiers.contains(&Modifier::Static) {
        env.bind_this_type(ty);
        // `this` cannot be shadowed by a Java local. Its physical method
        // receiver is a loan of the canonical singleton token, while enum
        // initialization frames still own their current-instance value.
        let mut receiver = RustSlotShape::for_storage(JavaType::Named {
            name: ty.name.clone(),
            args: Vec::new(),
        });
        receiver.ownership = crate::slot_shape::OwnershipShape::SharedBorrow;
        env.insert_local_shape("this", receiver);
    }
    seed_type_param_bounds(&mut env, &method.type_params, &method.type_param_bounds);
    insert_param_shapes(&mut env, &method.params, &method_signature.params());
    env
}

fn seed_type_param_bounds(
    env: &mut ShapeEnv,
    type_params: &[String],
    type_param_bounds: &[Option<JavaType>],
) {
    for (index, name) in type_params.iter().enumerate() {
        // Register unbounded binders as well: an unbounded method T shadows
        // an outer bounded T rather than inheriting its unrelated bound.
        env.insert_type_param_declaration(
            name.clone(),
            type_param_bounds.get(index).cloned().flatten(),
        );
    }
}

pub fn learn_stmt_shapes(
    stmt: &Stmt,
    env: &mut ShapeEnv,
    locals: &[LocalPlan],
    signatures: &SignaturePlan,
) {
    learn_stmt_shapes_with_context(stmt, env, locals, signatures, None)
}

/// Learn scoped bindings with the same representation projection used for
/// expression values when a whole-program context is available. Legacy callers
/// without that context retain their conservative fallback.
pub(crate) fn learn_stmt_shapes_with_context(
    stmt: &Stmt,
    env: &mut ShapeEnv,
    locals: &[LocalPlan],
    signatures: &SignaturePlan,
    ctx: Option<ExprShapeContext<'_>>,
) {
    let fallback = |ty: &JavaType| match ctx {
        Some(ctx) => {
            crate::shape_projection::project_java_value_shape(ctx.representations(), ty.clone())
        }
        None => fallback_local_shape_from_declared_type(ty),
    };
    match stmt {
        Stmt::VarDecl {
            ty,
            name,
            source_name,
            initializer,
            binding,
            is_final,
            ..
        } => {
            let access_name = env
                .binding_access_name(source_name)
                .map(str::to_string)
                .unwrap_or_else(|| name.clone());
            let local_plan =
                local_plan_for_declaration_shape(signatures, locals, binding.as_ref(), name, ty);
            let mut shape = local_plan
                .map(|plan| plan.shape().clone())
                .unwrap_or_else(|| fallback(ty));
            if let Some(ctx) = ctx
                && (*is_final || local_plan.is_some_and(|plan| !plan.binding_mutable()))
                && let Some(initializer) = initializer
                && let Some(facts) = ctx.facts()
            {
                let actual = infer_expr_shape_with_context(initializer, env, ctx);
                if crate::shape_projection::checked_tree_local_type_matches(ty, &actual, facts) {
                    shape = actual;
                }
            }
            let env_binding = binding
                .clone()
                .or_else(|| local_plan.map(|plan| plan.binding().clone()));
            env.insert_local_shape_with_access_name_java_type_and_binding(
                source_name.clone(),
                access_name.clone(),
                shape,
                ty.clone(),
                env_binding,
            );
            if let Some(receiver) = map_key_set_view_initializer_receiver(initializer.as_ref()) {
                env.insert_map_key_set_view_receiver(name.clone(), receiver.clone());
                if source_name != name {
                    env.insert_map_key_set_view_receiver(source_name.clone(), receiver.clone());
                }
                if access_name != *name && access_name != *source_name {
                    env.insert_map_key_set_view_receiver(access_name.clone(), receiver.clone());
                }
            }
            if let Some(receiver) = map_values_view_initializer_receiver(initializer.as_ref()) {
                env.insert_map_values_view_receiver(name.clone(), receiver.clone());
                if source_name != name {
                    env.insert_map_values_view_receiver(source_name.clone(), receiver.clone());
                }
                if access_name != *name && access_name != *source_name {
                    env.insert_map_values_view_receiver(access_name.clone(), receiver.clone());
                }
            }
            if let Some(receiver) = map_entry_set_view_initializer_receiver(initializer.as_ref()) {
                env.insert_map_entry_set_view_receiver(name.clone(), receiver.clone());
                if source_name != name {
                    env.insert_map_entry_set_view_receiver(source_name.clone(), receiver.clone());
                }
                if access_name != *name && access_name != *source_name {
                    env.insert_map_entry_set_view_receiver(access_name.clone(), receiver.clone());
                }
            }
            if let Some(receiver) = map_entry_value_initializer_receiver(initializer.as_ref(), env)
            {
                env.insert_map_entry_value_receiver(name.clone(), receiver.clone());
                if source_name != name {
                    env.insert_map_entry_value_receiver(source_name.clone(), receiver.clone());
                }
                if access_name != *name && access_name != *source_name {
                    env.insert_map_entry_value_receiver(access_name.clone(), receiver.clone());
                }
            }
            if let Some((key, value)) = initializer
                .as_ref()
                .and_then(simple_map_entry_constructor_args)
            {
                env.insert_simple_map_entry_value(name.clone(), key.clone(), value.clone());
                if initializer
                    .as_ref()
                    .is_some_and(simple_map_entry_constructor_is_immutable)
                {
                    env.insert_simple_immutable_map_entry_local(name.clone());
                }
                if source_name != name {
                    env.insert_simple_map_entry_value(
                        source_name.clone(),
                        key.clone(),
                        value.clone(),
                    );
                    if initializer
                        .as_ref()
                        .is_some_and(simple_map_entry_constructor_is_immutable)
                    {
                        env.insert_simple_immutable_map_entry_local(source_name.clone());
                    }
                }
                if access_name != *name && access_name != *source_name {
                    env.insert_simple_map_entry_value(
                        access_name.clone(),
                        key.clone(),
                        value.clone(),
                    );
                    if initializer
                        .as_ref()
                        .is_some_and(simple_map_entry_constructor_is_immutable)
                    {
                        env.insert_simple_immutable_map_entry_local(access_name.clone());
                    }
                }
            }
        }
        Stmt::For { init, .. } => {
            for stmt in init {
                learn_stmt_shapes(stmt, env, locals, signatures);
            }
        }
        Stmt::EnhancedFor {
            var_type,
            var_name,
            binding,
            ..
        } => {
            let local_plan = local_plan_for_declaration_shape(
                signatures,
                locals,
                binding.as_ref(),
                var_name,
                var_type,
            );
            let shape = local_plan
                .map(|plan| plan.shape().clone())
                .unwrap_or_else(|| fallback(var_type));
            let env_binding = binding
                .clone()
                .or_else(|| local_plan.map(|plan| plan.binding().clone()));
            env.insert_loop_variable_shape_with_access_name_and_binding(
                var_name.clone(),
                var_name.clone(),
                shape,
                env_binding,
            );
        }
        Stmt::Try {
            resources, body, ..
        } => {
            for resource in resources {
                learn_stmt_shapes(resource, env, locals, signatures);
            }
            for stmt in &body.statements {
                learn_stmt_shapes(stmt, env, locals, signatures);
            }
        }
        _ => {}
    }
}

fn map_key_set_view_initializer_receiver(initializer: Option<&Expr>) -> Option<&Expr> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = initializer?
    else {
        return None;
    };
    (args.is_empty() && matches!(name.as_str(), "keySet" | "key_set")).then_some(receiver.as_ref())
}

fn map_values_view_initializer_receiver(initializer: Option<&Expr>) -> Option<&Expr> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = initializer?
    else {
        return None;
    };
    (args.is_empty() && name == "values").then_some(receiver.as_ref())
}

fn map_entry_set_view_initializer_receiver(initializer: Option<&Expr>) -> Option<&Expr> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = initializer?
    else {
        return None;
    };
    (args.is_empty() && matches!(name.as_str(), "entrySet" | "entry_set"))
        .then_some(receiver.as_ref())
}

fn map_entry_value_initializer_receiver(
    initializer: Option<&Expr>,
    env: &ShapeEnv,
) -> Option<Expr> {
    if let Some(receiver) = map_entry_next_backing_receiver(initializer) {
        return Some(receiver.clone());
    }
    let Expr::Call {
        receiver: Some(iterator_expr),
        name: next_name,
        args: next_args,
        ..
    } = initializer?
    else {
        return None;
    };
    if next_name != "next" || !next_args.is_empty() {
        return None;
    }
    let Expr::Call {
        receiver: Some(entry_set_expr),
        name: iterator_name,
        args: iterator_args,
        ..
    } = iterator_expr.as_ref()
    else {
        return None;
    };
    if iterator_name != "iterator" || !iterator_args.is_empty() {
        return None;
    }
    let Expr::Var(local_name, _) = entry_set_expr.as_ref() else {
        return None;
    };
    env.map_entry_set_view_receiver(local_name).cloned()
}

fn map_entry_next_backing_receiver(receiver: Option<&Expr>) -> Option<&Expr> {
    let Expr::Call {
        receiver: Some(iterator_expr),
        name: next_name,
        args: next_args,
        ..
    } = receiver?
    else {
        return None;
    };
    if next_name != "next" || !next_args.is_empty() {
        return None;
    }
    let Expr::Call {
        receiver: Some(entry_set_expr),
        name: iterator_name,
        args: iterator_args,
        ..
    } = iterator_expr.as_ref()
    else {
        return None;
    };
    if iterator_name != "iterator" || !iterator_args.is_empty() {
        return None;
    }
    let Expr::Call {
        receiver: Some(map_receiver),
        name: entry_set_name,
        args: entry_set_args,
        ..
    } = entry_set_expr.as_ref()
    else {
        return None;
    };
    if !matches!(entry_set_name.as_str(), "entrySet" | "entry_set") || !entry_set_args.is_empty() {
        return None;
    }
    Some(map_receiver.as_ref())
}

fn simple_map_entry_constructor_args(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let Expr::New { ty, args, .. } = expr else {
        return None;
    };
    if !java_type_is_simple_map_entry(ty) || args.len() != 2 {
        return None;
    }
    Some((&args[0], &args[1]))
}

fn java_type_is_simple_map_entry(ty: &JavaType) -> bool {
    let JavaType::Named { name, .. } = ty else {
        return false;
    };
    matches!(
        name.rsplit('.').next().unwrap_or(name).trim(),
        "SimpleEntry" | "SimpleImmutableEntry"
    )
}

fn simple_map_entry_constructor_is_immutable(expr: &Expr) -> bool {
    let Expr::New { ty, args, .. } = expr else {
        return false;
    };
    args.len() == 2 && java_type_is_simple_immutable_map_entry(ty)
}

fn java_type_is_simple_immutable_map_entry(ty: &JavaType) -> bool {
    let JavaType::Named { name, .. } = ty else {
        return false;
    };
    name.rsplit('.').next().unwrap_or(name).trim() == "SimpleImmutableEntry"
}

fn local_plan_for_declaration_shape<'a>(
    signatures: &'a SignaturePlan,
    locals: &'a [LocalPlan],
    binding: Option<&crate::binding_id::BindingId>,
    name: &str,
    declared_ty: &JavaType,
) -> Option<&'a LocalPlan> {
    match binding {
        Some(binding) => signatures.local_plan_by_binding(locals, binding),
        None => unique_local_plan_for_declared_type(locals, name, declared_ty),
    }
}

#[cfg(test)]
fn local_shape_for_declared_type<'a>(
    locals: &'a [LocalPlan],
    name: &str,
    declared_ty: &JavaType,
) -> Option<&'a RustSlotShape> {
    unique_local_plan_for_declared_type(locals, name, declared_ty).map(|local| local.shape())
}

pub(crate) fn insert_param_shapes(
    env: &mut ShapeEnv,
    source_params: &[Param],
    params: &[ParamPlan],
) {
    let access_names = crate::java_naming::source_binding_rust_names(
        source_params.iter().map(|param| param.source_name.as_str()),
    );
    insert_param_shapes_with_access_names(env, source_params, params, &access_names);
}

/// Share a caller's naming-only callable plan between the signature and its
/// parameter environment. Local shapes still enter at their declarations.
pub(crate) fn insert_param_shapes_with_access_names(
    env: &mut ShapeEnv,
    source_params: &[Param],
    params: &[ParamPlan],
    access_names: &HashMap<String, String>,
) {
    let source_names = source_params.iter().map(|param| param.source_name.as_str())
        .collect::<HashSet<_>>();
    // Install all real source keys before compatibility aliases. Otherwise
    // `(int read_pos, long ReadPos)` lets the second parser key steal the first
    // parameter's shape, identity and emitted access name.
    for (source_param, param) in source_params.iter().zip(params.iter()) {
        let access_name = access_names
            .get(&source_param.source_name)
            .cloned()
            .unwrap_or_else(|| param.name().to_string());
        env.insert_param_shape_with_access_name_java_type_and_binding(
            source_param.source_name.clone(),
            access_name.clone(),
            param.shape().clone(),
            param.java_ty().clone(),
            source_param.binding.clone(),
        );
    }
    for (source_param, param) in source_params.iter().zip(params.iter()) {
        if param.name() != source_param.source_name
            && !source_names.contains(param.name())
            && env.source_compatibility_alias_available(param.name(), env.binding_id(&source_param.source_name))
        {
            let access_name = access_names.get(&source_param.source_name).cloned()
                .unwrap_or_else(|| param.name().to_string());
            let binding = env.binding_id(&source_param.source_name).cloned();
            env.insert_param_shape_with_access_name_java_type_and_binding(
                param.name().to_string(),
                access_name,
                param.shape().clone(),
                param.java_ty().clone(),
                binding,
            );
        }
    }
    for param in params.iter().skip(source_params.len()) {
        env.insert_param_shape_with_java_type(
            param.name().to_string(),
            param.shape().clone(),
            param.java_ty().clone(),
        );
    }
}

fn value_shape_or_conservative(ctx: ExprShapeContext<'_>, java_ty: JavaType) -> RustSlotShape {
    let mut shape = project_java_value_shape_with_representations(ctx.representations, java_ty);
    if ctx.facts.is_some_and(|facts| {
        crate::effective_facts::EffectiveFacts::new(facts)
            .native_collection_requires_runtime_policy(&shape.java_ty)
    }) {
        shape.native_allocation =
            shape
                .native_allocation
                .join(crate::storage_strategy::StoragePlacement::new(
                    true, true, false,
                ));
    }
    shape
}

fn infer_field_access_shape(
    receiver: &Expr,
    field: &str,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    if let Some(selected)=env.type_env().scoped_type_prefix_bindings()
        .and_then(|scope|scope.source_static_field(receiver,field,env.type_env())) {
        // Selection owns declaration identity; physical layout is solely the
        // exact solved field node. No native or same-leaf fallback follows.
        let Some(shape)=selected.storage_key_unique.then(||ctx.signatures.and_then(|plan|plan.exact_source_field_shape(&selected.declaring_owner,&selected.java_name))).flatten()else{
            // Analysis may run before solving. Preserve SOURCE logical identity;
            // emission rejects this exact missing-slot case before any projection.
            return Some(RustSlotShape::conservative(selected.java_type));
        };
        return Some(if shape.java_ty==JavaType::String && ctx.facts.is_some_and(|facts|facts.java_string_identity_representation){
            value_shape_or_conservative(ctx,JavaType::String)
        }else{field_access_shape_from_signature_shape(&shape)});
    }
    if let Some(ty)=ctx.facts.and_then(|facts|crate::call_plan::native_system_stream_field_type(receiver,field,env.type_env(),facts)) {
        return Some(value_shape_or_conservative(ctx,ty));
    }
    if let Some(shape) = source_java_enum_static_field_shape(receiver, field, env, ctx) {
        return Some(shape);
    }
    if let Expr::Var(owner, _) = receiver
        && env.local_type(owner).is_none()
        && env.field_type(owner).is_none()
        && let Some((declaring, name, _)) = ctx
            .source_symbols
            .and_then(|symbols| symbols.source_static_field_identity(owner, field))
        && let Some(shape) = ctx.signatures.and_then(|signatures| {
            signatures.field_shape(&declaring, &name).or_else(|| {
                signatures.field_shape(&declaring, &crate::parser::to_snake_case(&name))
            })
        })
    {
        // Qualified source imports keep the declaration's physical type.
        // Target slots must still perform char promotion and String-to-view
        // conversion, rather than treating the constant as the wanted type.
        return Some(
            if shape.java_ty == JavaType::String
                && ctx
                    .facts
                    .is_some_and(|facts| facts.java_string_identity_representation)
            {
                value_shape_or_conservative(ctx, JavaType::String)
            } else {
                field_access_shape_from_signature_shape(shape)
            },
        );
    }
    if let Some(shape) = static_storage_field_access_shape(receiver, field, env, ctx) {
        return Some(shape);
    }
    if let Some(signatures) = ctx.signatures
        && let Some(plan) = crate::member_access_plan::plan_member_access_with_facts(
            receiver,
            field,
            env.type_env(),
            ctx.facts.unwrap_or(&FactSet::default()),
        )
        && let crate::member_access_plan::MemberAccessOp::StaticConstant { owner } = plan.op()
    {
        if let Some(shape) = signatures
            .field_shape(&owner, field)
            .or_else(|| signatures.field_shape(&owner, &crate::parser::to_snake_case(field)))
        {
            return Some(
                if shape.java_ty == JavaType::String
                    && ctx
                        .facts
                        .is_some_and(|facts| facts.java_string_identity_representation)
                {
                    value_shape_or_conservative(ctx, JavaType::String)
                } else {
                    field_access_shape_from_signature_shape(shape)
                },
            );
        }
    }
    // The physical receiver may reify a Java wildcard as a captured binder.
    // Its stored fields use that binder too; substituting the nominal `?`
    // here invents an invariant Field<Object> instead of Field<Capture>.
    let receiver_ty = infer_expr_shape_with_context(receiver, env, ctx).java_ty;
    let receiver_ty = crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
    // A bounded parameter's fields use the declaring class's solved ABI, not
    // a fresh value shape inferred from the field's Java spelling. Retain the
    // complete shape (nullable child, allocation, dispatch and ownership), and
    // let the existing receiver-specialization path substitute bound arguments.
    let receiver_ty = env
        .type_env()
        .type_parameter_receiver_bound(&receiver_ty)
        .unwrap_or(receiver_ty);
    let name = match &receiver_ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => name,
        _ => return None,
    };
    if env.local_type(&name).is_some() || env.field_type(&name).is_some() {
        return None;
    }
    if let (Some(signatures), Some(symbols)) = (ctx.signatures, ctx.source_symbols)
        && let Some((owner, declared_name, specialized_type)) = symbols.source_field_identity_for_receiver(&receiver_ty, field)
        && let Some(shape) = signatures.field_shape(&owner, &declared_name)
            .or_else(|| signatures.field_shape(&owner, &crate::parser::to_snake_case(&declared_name)))
    {
        // The declaration owns storage; receiver specialization substitutes
        // generic arguments without inventing a child field or Object view.
        return Some(field_access_shape_from_signature_shape(&crate::shape_projection::specialize_slot_shape_java_type(shape, &specialized_type)));
    }
    ctx.signatures.and_then(|signatures| {
        signatures
            .field_shape_for_receiver_type(&receiver_ty, field)
            .or_else(|| {
                signatures.field_shape_for_receiver_type(
                    &receiver_ty,
                    &crate::parser::to_snake_case(field),
                )
            })
            .map(|shape| field_access_shape_from_signature_shape(&shape))
    })
}

fn static_storage_field_access_shape(
    receiver: &Expr,
    field: &str,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Var(receiver_name, _) = receiver else {
        return None;
    };
    if env.local_type(receiver_name).is_some() || env.field_type(receiver_name).is_some() {
        return None;
    }
    let signatures = ctx.signatures?;
    source_java_enum_static_field_owner_candidates(receiver_name, env)
        .into_iter()
        .find_map(|owner| {
            env.type_static_storage_field_access_name(&owner, field)?;
            signatures
                .field_shape(&owner, field)
                .or_else(|| signatures.field_shape(&owner, &crate::parser::to_snake_case(field)))
                .map(field_access_shape_from_signature_shape)
        })
}

fn source_java_enum_static_field_shape(
    receiver: &Expr,
    field: &str,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let Expr::Var(receiver_name, _) = receiver else {
        return None;
    };
    if env.local_type(receiver_name).is_some() || env.field_type(receiver_name).is_some() {
        return None;
    }
    let representations = ctx.representations?;
    source_java_enum_static_field_owner_candidates(receiver_name, env)
        .into_iter()
        .find_map(|owner| {
            representations
                .java_enum_variant_path_for_label(&owner, field)
                .map(|_| {
                    project_java_value_shape_with_representations(
                        Some(representations),
                        JavaType::Named {
                            name: owner,
                            args: Vec::new(),
                        },
                    )
                })
        })
}

fn source_java_enum_static_field_owner_candidates(
    receiver_name: &str,
    env: &ShapeEnv,
) -> Vec<String> {
    let mut candidates = Vec::new();
    if let Some(alias) = env.type_env().static_type_alias(receiver_name) {
        push_unique_type_name(&mut candidates, alias.to_string());
    }
    push_unique_type_name(&mut candidates, receiver_name.to_string());
    push_unique_type_name(
        &mut candidates,
        upper_camel_type_name_from_static_receiver(receiver_name),
    );
    candidates
}

fn push_unique_type_name(out: &mut Vec<String>, candidate: String) {
    if !candidate.is_empty() && !out.iter().any(|existing| existing == &candidate) {
        out.push(candidate);
    }
}

fn upper_camel_type_name_from_static_receiver(receiver_name: &str) -> String {
    receiver_name
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<String>()
}

fn field_access_shape_from_signature_shape(shape: &RustSlotShape) -> RustSlotShape {
    if matches!(shape.java_ty, JavaType::String) {
        borrowed_string_content_shape()
    } else {
        shape.clone()
    }
}

fn planned_member_access_shape(
    receiver: &Expr,
    field: &str,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    crate::member_access_plan::plan_member_access_with_facts(
        receiver,
        field,
        env.type_env(),
        ctx.facts.unwrap_or(&FactSet::default()),
    )
    .map(|plan| plan.shape().clone())
}

/// Select the inherited comparison of a concrete source enum, rather than a
/// similarly named source overload. The enum representation supplies canonical
/// declaration identity across imported and nested spellings. Shared by effect
/// planning and lowering so the null-check boundary cannot drift between them.
pub(crate) fn source_enum_comparison_operand_type(
    receiver: &Expr,
    name: &str,
    args: &[Expr],
    resolved: Option<&crate::java_ir::ResolvedCall>,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<JavaType> {
    if !matches!(name, "compareTo" | "compare_to") {
        return None;
    }
    let [argument] = args else { return None };
    let representations = ctx.representations()?;
    let enum_identity = |ty: &JavaType| {
        let payload = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        let JavaType::Named { name, .. } = payload else {
            return None;
        };
        let entry = representations.type_representation(&name)?;
        matches!(
            entry.representation(),
            crate::representation::ObjectRepresentation::JavaEnum { .. }
        )
        .then(|| entry.java_name().to_string())
    };
    let owner = enum_identity(&infer_expr_shape_with_context(receiver, env, ctx).java_ty)?;
    if let Some(call) = resolved
        && enum_identity(&JavaType::Named {
            name: call.declaring_type.clone(),
            args: vec![],
        })
        .as_deref()
            == Some(&owner)
        && let [formal] = call.arg_target_types.as_slice()
        && enum_identity(formal).as_deref() != Some(&owner)
    {
        return None;
    }
    if !matches!(argument, Expr::Literal(crate::java_ir::Literal::Null))
        && enum_identity(&infer_expr_shape_with_context(argument, env, ctx).java_ty).as_deref()
            != Some(&owner)
    {
        return None;
    }
    Some(JavaType::Named {
        name: owner,
        args: vec![],
    })
}

fn infer_indexed_expr_shape(
    array: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
    external_index: Option<&ExternalFactLookupIndex<'_>>,
) -> RustSlotShape {
    let array_shape =
        infer_expr_shape_with_context_and_external_index(array, env, ctx, external_index);
    let mut shape = indexed_read_shape_for_access_with_facts(
        &array_shape,
        ctx.facts.unwrap_or(&FactSet::default()),
    )
    .unwrap_or_else(|| {
        crate::shape_projection::indexed_read_shape_with_facts(
            &array_shape,
            ctx.facts.unwrap_or(&FactSet::default()),
        )
    });
    if let Expr::Cast { expr: original, .. } = array {
        crate::shape_projection::inherit_erased_array_element_domain(&mut shape,
            &infer_expr_shape_with_context(original, env, ctx),
            ctx.facts.unwrap_or(&FactSet::default()));
    }
    if let Some(representations) = ctx.representations {
        crate::shape_projection::apply_source_interface_reference_dispatch(
            &mut shape,
            representations,
        );
    }
    shape
}

fn infer_indexed_assignment_target_shape(
    array: &Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
) -> Option<RustSlotShape> {
    let mut shape = indexed_assignment_shape_with_facts(
        &infer_expr_shape_with_context(array, env, ctx),
        ctx.facts.unwrap_or(&FactSet::default()),
    )?;
    if let Expr::Cast { expr: original, .. } = array {
        crate::shape_projection::inherit_erased_array_element_domain(&mut shape,
            &infer_expr_shape_with_context(original, env, ctx),
            ctx.facts.unwrap_or(&FactSet::default()));
    }
    if let Some(representations)=ctx.representations{
        crate::shape_projection::apply_source_interface_reference_dispatch(&mut shape,representations);
    }
    Some(shape)
}

#[cfg(test)]
mod tests {
    fn nullable(ty: JavaType) -> JavaType { JavaType::Nullable(Box::new(ty)) }
    fn generic(owner: &str, args: Vec<JavaType>) -> JavaType {
        JavaType::Named { name: owner.into(), args }
    }

    #[test]
    fn native_optional_or_else_result_joins_fallback_null_without_peeling_genuine_optional() {
        let parse = crate::parser::parse_hierarchy_type;
        let facts = FactSet::default();
        let representations = RepresentationPlan::default();
        let mut env = ShapeEnv::new();
        let mut receiver = RustSlotShape::for_storage(nullable(parse("java.util.Optional<Value>")));
        receiver.retain_nominal_java_type(&parse("java.util.Optional<Value>"));
        env.insert_local_shape("option", receiver);
        env.insert_local_shape("required", RustSlotShape::for_storage(parse("Value")));
        let mut nullable_shape = RustSlotShape::for_storage(nullable(parse("Value")));
        nullable_shape.retain_nominal_java_type(&parse("Value"));
        env.insert_local_shape("nullable", nullable_shape);
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&facts));
        for (fallback, expected) in [("required", parse("Value")), ("nullable", nullable(parse("Value"))), ("null", nullable(parse("Value")))] {
            let expr = crate::parser::parse_expr(&format!("option.orElse({fallback})"));
            let result = infer_expr_shape_with_context(&expr, &env, ctx);
            assert_eq!(result.java_ty, expected, "{fallback}: {result:?}");
            assert_eq!(result.nominal_java_type(), &parse("Value"));
            assert_eq!(result.ownership, OwnershipShape::Owned);
        }
        env.insert_local_shape("nested", RustSlotShape::for_storage(parse(
            "java.util.Optional<java.util.Optional<Value>>",
        )));
        env.insert_local_shape("empty", RustSlotShape::for_storage(parse("java.util.Optional<Value>")));
        let result = infer_expr_shape_with_context(&crate::parser::parse_expr("nested.orElse(empty)"), &env, ctx);
        assert_eq!(result.java_ty, parse("java.util.Optional<Value>"));
        assert_eq!(result.nominal_java_type(), &parse("java.util.Optional<Value>"));
        assert!(!crate::shape_projection::has_synthetic_outer_optional(&result));
        let parsed = crate::parser::parse_java_source("class Optional<T> { T orElse(T value) { return value; } }");
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let shadow = ExprShapeContext::new(None, Some(&representations), Some(&resolved.facts));
        env.insert_local_shape("source", RustSlotShape::for_storage(parse("Optional<Value>")));
        assert!(native_optional_or_else_value_shape(&Expr::Var("source".into(), Default::default()),
            &Expr::Var("required".into(), Default::default()), &env, shadow).is_none());
    }

    #[test]
    fn generic_stream_inline_materialization_get_keeps_owned_nullable_child() {
        let parse = crate::parser::parse_hierarchy_type;
        let facts = FactSet::default();
        let representations = RepresentationPlan::default();
        let mut source = RustSlotShape::for_storage(generic("Stream", vec![nullable(parse("Value"))]));
        source.retain_nominal_java_type(&parse("Stream<Value>"));
        let mut env = ShapeEnv::new();
        env.insert_local_shape("stream", source);
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&facts));
        let collect = crate::parser::parse_expr("stream.limit(1).collect(Collectors.toList())");
        let collection = native_stream_materialized_collection_shape(&collect, &env, ctx).unwrap();
        assert_eq!(collection.java_ty, generic("List", vec![nullable(parse("Value"))]));
        assert_eq!(collection.nominal_java_type(), &parse("List<Value>"));
        let get = crate::parser::parse_expr("stream.limit(1).collect(Collectors.toList()).get(0)");
        let value = infer_expr_shape_with_context(&get, &env, ctx);
        assert_eq!(value.java_ty, nullable(parse("Value")));
        assert_eq!(value.nominal_java_type(), &parse("Value"));
        assert_eq!(value.ownership, OwnershipShape::Owned);
    }

    #[test]
    fn native_optional_get_borrowed_container_returns_owned_payload_after_outer_check() {
        let parse = crate::parser::parse_hierarchy_type;
        let facts = FactSet::default();
        let representations = RepresentationPlan::default();
        let mut parent = RustSlotShape::for_storage(nullable(parse("java.util.Optional<Value>")));
        parent.retain_nominal_java_type(&parse("java.util.Optional<Value>"));
        parent.ownership = OwnershipShape::SharedBorrow;
        parent.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        let mut env = ShapeEnv::new();
        env.insert_local_shape("option", parent);
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&facts));
        let get = crate::parser::parse_expr("option.get()");
        let value = infer_expr_shape_with_context(&get, &env, ctx);
        assert_eq!(value.java_ty, parse("Value"));
        assert_eq!(value.nominal_java_type(), &parse("Value"));
        assert_eq!(value.ownership, OwnershipShape::Owned);
        assert_eq!(value.borrow_target, crate::slot_shape::BorrowTarget::Carrier);
    }

    #[test]
    fn generic_stream_generate_result_shape_keeps_genuine_optional_and_result_domain() {
        use crate::java_ir::{CallKind, ResolvedCall};
        let parse = crate::parser::parse_hierarchy_type;
        let facts = FactSet::default();
        let representations = RepresentationPlan::default();
        let mut supplier = RustSlotShape::for_storage(generic("Supplier", vec![nullable(parse("java.util.Optional<Value>"))]));
        supplier.retain_nominal_java_type(&parse("Supplier<java.util.Optional<Value>>"));
        supplier.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
        let result_domain = crate::storage_strategy::StoragePlacement::new(true, false, false);
        supplier.require_native_allocation_at(&[0], result_domain);
        let mut env = ShapeEnv::new();
        env.insert_local_shape("supplier", supplier);
        let expr = Expr::Call { origin: Default::default(),
            receiver: Some(Box::new(Expr::Var("Stream".into(), Default::default()))), name: "generate".into(),
            type_args: vec![parse("java.util.Optional<Value>")], args: vec![Expr::Var("supplier".into(), Default::default())],
            resolved: Some(ResolvedCall {
                invocation: None,
                declaring_type: "java.util.stream.Stream".into(), rust_name: "generate".into(),
                kind: CallKind::Static, type_args: vec![parse("java.util.Optional<Value>")],
                return_type: parse("java.util.stream.Stream<java.util.Optional<Value>>"),
                arg_target_types: vec![parse("Supplier<? extends java.util.Optional<Value>>")],
                arg_coercions: Vec::new(),
            }),
        };
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&facts));
        let shape = native_iterator_stream_factory_shape(&expr, &env, ctx).unwrap();
        assert_eq!(shape.java_ty, generic("java.util.stream.Stream", vec![nullable(parse("java.util.Optional<Value>"))]));
        assert_eq!(shape.nominal_java_type(), &parse("java.util.stream.Stream<java.util.Optional<Value>>"));
        assert!(!shape.native_allocation.sync(), "captured owner does not own produced value domain");
        assert_eq!(shape.nested_native_allocations.iter().find(|(path, _)| path.as_slice() == [0]).map(|(_, value)| *value), Some(result_domain));
        let limited = Expr::Call { origin: Default::default(),
            receiver: Some(Box::new(expr)), name: "limit".into(), type_args: Vec::new(),
            args: vec![Expr::Literal(crate::java_ir::Literal::Long(2))], resolved: None,
        };
        let limited_shape = infer_expr_shape_with_context(&limited, &env, ctx);
        assert_eq!(limited_shape.java_ty, shape.java_ty);
        assert_eq!(limited_shape.nominal_java_type(), shape.nominal_java_type());
        let mut list = native_cursor_shape_with_element("List",
            native_stream_generate_supplier_result_shape(&Expr::Var("supplier".into(), Default::default()), &env, ctx).unwrap());
        list.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
        env.insert_local_shape("values", list);
        let get = Expr::Call { origin: Default::default(),
            receiver: Some(Box::new(Expr::Var("values".into(), Default::default()))), name: "get".into(),
            type_args: Vec::new(), args: vec![Expr::Literal(crate::java_ir::Literal::Int(0))], resolved: None,
        };
        let read = infer_expr_shape_with_context(&get, &env, ctx);
        assert_eq!(read.java_ty, nullable(parse("java.util.Optional<Value>")));
        assert_eq!(read.nominal_java_type(), &parse("java.util.Optional<Value>"));
    }

    #[test]
    fn generic_stream_generate_supplier_result_keeps_nested_callback_descriptor() {
        let parse = crate::parser::parse_hierarchy_type;
        let facts = FactSet::default();
        let representations = RepresentationPlan::default();
        let mut supplier = RustSlotShape::for_storage(generic("Supplier", vec![generic("Supplier", vec![nullable(parse("Integer"))])]));
        supplier.retain_nominal_java_type(&parse("Supplier<Supplier<Integer>>"));
        let mut env = ShapeEnv::new();
        env.insert_local_shape("supplier", supplier);
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&facts));
        let result = native_stream_generate_supplier_result_shape(&Expr::Var("supplier".into(), Default::default()), &env, ctx).unwrap();
        assert_eq!(result.java_ty, generic("Supplier", vec![nullable(parse("Integer"))]));
        assert_eq!(result.nominal_java_type(), &parse("Supplier<Integer>"));
        assert!(native_stream_generate_supplier_result_shape(
            &Expr::Literal(crate::java_ir::Literal::Null), &env, ctx,
        ).is_none(), "nullable supplier itself is independent of its produced value");
    }

    #[test]
    fn generic_stream_generate_known_null_conditional_wraps_genuine_optional_once() {
        let parse = crate::parser::parse_hierarchy_type;
        let mut env = ShapeEnv::new();
        env.insert_local_shape("empty", RustSlotShape::for_storage(parse("java.util.Optional<Value>")));
        let expr = Expr::Ternary {
            origin: Default::default(),
            condition: Box::new(Expr::Literal(crate::java_ir::Literal::Bool(true))),
            then_expr: Box::new(Expr::Literal(crate::java_ir::Literal::Null)),
            else_expr: Box::new(Expr::Var("empty".into(), Default::default())),
        };
        let facts = FactSet::default();
        let shape = infer_expr_shape_with_context(&expr, &env, ExprShapeContext::new(None, None, Some(&facts)));
        assert_eq!(shape.java_ty, nullable(parse("java.util.Optional<Value>")));
        assert_eq!(shape.nominal_java_type(), &parse("java.util.Optional<Value>"));
    }

    use super::*;
    use crate::java_ir::PrimitiveType;
    use crate::slot_shape::{DispatchShape, OwnershipShape};

    #[test]
    fn native_sam_stored_read_does_not_reinterpret_source_list_getter() {
        let parsed = crate::parser::parse_java_source(
            "class List<T> { int get(int index) { return 7; } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let parse = crate::parser::parse_hierarchy_type;
        let mut parent = RustSlotShape::for_storage(parse("List<ToIntFunction<Integer>>"));
        parent.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
        let mut env = ShapeEnv::new();
        env.insert_local_shape("values", parent);
        let representations = RepresentationPlan::default();
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&resolved.facts));
        assert!(native_stored_call_result_shape(
            &crate::parser::parse_expr("values.get(0)"), &env, ctx,
        ).is_none());
    }

    #[test]
    fn native_sam_stored_read_uses_successful_value_abi_not_lookup_option() {
        let parse = crate::parser::parse_hierarchy_type;
        let facts = FactSet::default();
        let representations = RepresentationPlan::default();
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&facts));
        for retained in [false, true] {
            for nullable_facade in [false, true] {
                let required_callback = generic("ToIntBiFunction", vec![parse("Child"), nullable(parse("Integer"))]);
                let callback = if nullable_facade { nullable(required_callback) } else { required_callback };
                let mut parent = RustSlotShape::for_storage(generic("List", vec![callback.clone()]));
                parent.retain_nominal_java_type(&parse("List<ToIntBiFunction<Child, Integer>>"));
                if retained {
                    parent.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
                }
                let mut env = ShapeEnv::new();
                env.insert_local_shape("values", parent);
                let mut get = crate::parser::parse_expr("values.get(0)");
                let Expr::Call { resolved, .. } = &mut get else { unreachable!(); };
                *resolved = Some(crate::java_ir::ResolvedCall {
                    invocation: None,
                    declaring_type: "java.util.List".into(), rust_name: "get".into(),
                    kind: crate::java_ir::CallKind::Instance, type_args: vec![],
                    return_type: JavaType::Unknown("E".into()),
                    arg_target_types: vec![parse("int")], arg_coercions: vec![],
                });
                let actual = native_stored_call_result_shape(&get, &env, ctx).unwrap();
                assert_eq!(actual.java_ty, callback);
                assert_eq!(actual.optional_element_type().is_some(), nullable_facade);
                assert_eq!(actual.nominal_java_type(), &parse("ToIntBiFunction<Child, Integer>"));
                assert_eq!(actual.ownership, crate::slot_shape::OwnershipShape::Owned);
                let invoke = Expr::Call { origin: Default::default(),
                    receiver: Some(Box::new(get)), name: "applyAsInt".into(),
                    args: vec![Expr::Var("child".into(), Default::default()), Expr::Literal(crate::java_ir::Literal::Null)],
                    type_args: vec![], resolved: None,
                };
                let result = native_functional_call_result_shape(&invoke, &env, ctx).unwrap();
                assert_eq!(result.java_ty, parse("int"));
            }
        }
    }

    #[test]
    fn native_sam_cursor_read_preserves_physical_child_and_nominal_descriptor() {
        let parse = crate::parser::parse_hierarchy_type;
        let mut parent = RustSlotShape::for_storage(generic("Iterator", vec![generic("ToIntBiFunction", vec![parse("Child"), nullable(parse("Integer"))])]));
        parent.retain_nominal_java_type(&parse("Iterator<ToIntBiFunction<Child, Integer>>"));
        let mut env = ShapeEnv::new();
        env.insert_local_shape("cursor", parent);
        let facts = FactSet::default();
        let representations = RepresentationPlan::default();
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&facts));
        let actual = native_stored_call_result_shape(
            &crate::parser::parse_expr("cursor.next()"), &env, ctx,
        ).unwrap();
        assert_eq!(actual.java_ty, generic("ToIntBiFunction", vec![parse("Child"), nullable(parse("Integer"))]));
        assert_eq!(actual.nominal_java_type(), &parse("ToIntBiFunction<Child, Integer>"));
        assert_eq!(actual.ownership, crate::slot_shape::OwnershipShape::Owned);
    }

    #[test]
    fn nominal_sam_descriptor_survives_cursor_result_wrapping() {
        let parse = crate::parser::parse_hierarchy_type;
        let physical = generic("ToIntBiFunction", vec![parse("Child"), nullable(parse("Integer"))]);
        let nominal = parse("ToIntBiFunction<Child, Integer>");
        for (owner, physical, nominal) in [
            ("Iterator", physical.clone(), nominal.clone()),
            ("Spliterator", generic("java.util.Optional", vec![physical]),
                generic("java.util.Optional", vec![nominal])),
        ] {
            let mut child = RustSlotShape::for_storage(physical.clone());
            child.retain_nominal_java_type(&nominal);
            child.ownership = crate::slot_shape::OwnershipShape::SharedBorrow;
            let result = native_cursor_shape_with_element(owner, child);
            assert_eq!(result.java_ty, generic(owner, vec![physical]));
            assert_eq!(result.nominal_java_type(), &generic(owner, vec![nominal]));
            assert_eq!(result.ownership, crate::slot_shape::OwnershipShape::Owned);
        }
    }

    #[test]
    fn imported_static_value_uses_member_shape_and_respects_lexical_shadows() {
        let parsed = crate::external_packs::parse_external_pack_manifest(
            "external-pack dep.widget example.Widget rust-crate-mapping mapped target=widget_runtime\nexternal-pack-field dep.widget example.Widget CURRENT mapped type=example.Widget value=widget_runtime::Widget::current()\n",
        );
        assert!(!parsed.diagnostics().has_errors());
        let mut env = ShapeEnv::new();
        env.insert_static_member_import("CURRENT", "example.Widget");
        let ctx = ExprShapeContext::new(None, None, Some(parsed.facts()));
        let imported = infer_expr_shape_with_context(&Expr::Var("CURRENT".into(), Default::default()), &env, ctx);
        let qualified = infer_expr_shape_with_context(
            &Expr::FieldAccess(
                Box::new(Expr::Var("example.Widget".into(), Default::default())),
                "CURRENT".into(), Default::default(),
            ),
            &env,
            ctx,
        );
        assert_eq!(imported, qualified);
        assert!(!matches!(imported.java_ty, JavaType::Unknown(_)));
        let field = RustSlotShape::for_storage(JavaType::String);
        env.insert_field_shape("CURRENT", field.clone());
        assert_eq!(
            infer_expr_shape_with_context(&Expr::Var("CURRENT".into(), Default::default()), &env, ctx),
            field
        );
        let local = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
        env.insert_local_shape("CURRENT", local.clone());
        assert_eq!(
            infer_expr_shape_with_context(&Expr::Var("CURRENT".into(), Default::default()), &env, ctx),
            local
        );
    }

    #[test]
    fn null_ternary_preserves_the_other_branchs_allocation_and_dispatch() {
        let mut native =
            RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("List<List<String>>"));
        let placement = crate::storage_strategy::StoragePlacement::new(true, true, false);
        native.require_native_allocation_at(&[], placement);
        native.require_native_allocation_at(&[0], placement);
        let mut nominal = RustSlotShape::for_storage(JavaType::Named {
            name: "Node".into(),
            args: Vec::new(),
        });
        nominal.dispatch = DispatchShape::ClosedEnum {
            enum_name: "NodeValue".into(),
        };
        nominal.view = crate::slot_shape::ViewShape::EnumView;
        for original in [native, nominal] {
            let mut env = ShapeEnv::new();
            env.insert_local_shape("value", original.clone());
            for null_first in [false, true] {
                let null = Expr::Literal(crate::java_ir::Literal::Null);
                let value = Expr::Var("value".into(), Default::default());
                let (then_expr, else_expr) = if null_first {
                    (null, value)
                } else {
                    (value, null)
                };
                let conditional = Expr::Ternary {
                    origin: Default::default(),
                    condition: Box::new(Expr::Literal(crate::java_ir::Literal::Bool(true))),
                    then_expr: Box::new(then_expr),
                    else_expr: Box::new(else_expr),
                };
                let mut expected = original.clone();
                expected.java_ty = crate::types::optional_java_type(expected.java_ty);
                expected.retain_nominal_java_type(original.nominal_java_type());
                assert_eq!(infer_expr_shape(&conditional, &env), expected);
            }
        }
    }

    #[test]
    fn bound_field_access_reuses_specialized_declaring_slot_for_reads_and_writes() {
        let parsed = crate::parser::parse_java_source(
            r#"
class BoundFieldVertex {}
class BoundFieldHolder<T> { T item; java.util.List<T> items; }
class BoundFieldUse<E extends BoundFieldHolder<BoundFieldVertex>> {}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors());
        let facts = FactSet::default();
        let semantic =
            crate::semantic_analysis::analyze_program(&resolved.program, &resolved.facts, &facts);
        let representations =
            crate::representation::plan_representations(&resolved.program, &semantic.facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &representations,
            &semantic.usage,
            &semantic.facts,
        );
        let bound = crate::parser::parse_hierarchy_type("BoundFieldHolder<BoundFieldVertex>");
        let mut env = ShapeEnv::new();
        env.insert_type_param_bound("E", bound.clone());
        env.insert_local("receiver", JavaType::Unknown("E".into()));
        let ctx = ExprShapeContext::new(
            Some(&signatures),
            Some(&representations),
            Some(&semantic.facts),
        );
        for field in ["item", "items"] {
            let expected = signatures
                .field_shape_for_receiver_type(&bound, field)
                .unwrap();
            let access = Expr::FieldAccess(Box::new(Expr::Var("receiver".into(), Default::default())), field.into(), Default::default());
            assert_eq!(infer_expr_shape_with_context(&access, &env, ctx), expected);
            assert_eq!(
                infer_assignment_target_shape_with_context(&access, &env, ctx),
                Some(expected),
            );
        }

        let captured = crate::parser::parse_hierarchy_type("BoundFieldHolder<Capture>");
        env.insert_type_param_bound(
            "Capture",
            crate::parser::parse_hierarchy_type("BoundFieldVertex"),
        );
        env.insert_local_shape_with_java_type(
            "captured",
            RustSlotShape::for_storage(captured.clone()),
            crate::parser::parse_hierarchy_type("BoundFieldHolder<?>"),
        );
        for field in ["item", "items"] {
            let access = Expr::FieldAccess(Box::new(Expr::Var("captured".into(), Default::default())), field.into(), Default::default());
            let expected = signatures
                .field_shape_for_receiver_type(&captured, field)
                .unwrap();
            assert_eq!(infer_expr_shape_with_context(&access, &env, ctx), expected);
            assert_eq!(
                infer_assignment_target_shape_with_context(&access, &env, ctx),
                Some(expected)
            );
        }
    }

    #[test]
    fn reference_array_assignment_results_use_owned_storage_not_indexed_reads() {
        let mut env = ShapeEnv::new();
        env.insert_local("items", JavaType::Array(Box::new(JavaType::String)));
        let target = Expr::ArrayAccess(
            Box::new(Expr::Var("items".to_string(), Default::default())),
            Box::new(Expr::Literal(crate::java_ir::Literal::Int(0))),
        );
        assert_eq!(
            infer_expr_shape(&target, &env).ownership,
            OwnershipShape::SharedBorrow
        );
        assert_eq!(
            crate::conversion_plan::assignment_statement_plan_for_target(
                &target,
                &Expr::Literal(crate::java_ir::Literal::Null),
                &env,
                ExprShapeContext::default(),
            ),
            crate::conversion_plan::AssignmentStatementPlan::AssignValue,
        );
        for value in [
            Expr::Literal(crate::java_ir::Literal::Null),
            Expr::Literal(crate::java_ir::Literal::String("present".to_string())),
        ] {
            let assignment = Expr::Binary {
                op: crate::java_ir::BinaryOp::Assign,
                left: Box::new(target.clone()),
                right: Box::new(value),
            };
            let actual = infer_expr_shape(&assignment, &env);
            assert_eq!(actual.ownership, OwnershipShape::Owned);
            assert_eq!(actual.optional_element_type(), Some(JavaType::String));
        }
    }

    #[test]
    fn native_entry_components_require_tuple_proof_and_keep_child_storage() {
        let mut env = ShapeEnv::new();
        let mut entry = crate::shape_projection::borrowed_sequence_element_shape(
            crate::parser::parse_hierarchy_type("java.util.Map.Entry<String, List<String>>"),
        );
        entry.require_native_allocation_at(
            &[1],
            crate::storage_strategy::StoragePlacement::new(true, true, false),
        );
        env.insert_local_shape("entry", entry.clone());
        let receiver = Expr::Var("entry".into(), Default::default());
        assert!(native_map_entry_accessor_shape(&receiver, "getValue", &env).is_none());
        env.mark_native_map_entry_tuple_local("entry");
        let (index, value) = native_map_entry_accessor_shape(&receiver, "getValue", &env).unwrap();
        assert_eq!(index, 1);
        assert!(value.native_allocation.shared());
        assert_eq!(value.ownership, OwnershipShape::SharedBorrow);
        assert_eq!(
            native_map_entry_accessor_shape(&receiver, "getKey", &env)
                .unwrap()
                .0,
            0
        );
        let expression = crate::parser::parse_expr(
            "entry.getValue().stream().collect(Collectors.joining(\",\"))",
        );
        let facts = FactSet::default();
        let plan = crate::stream::build_stream_plan_with_shape_context(
            &expression,
            &env,
            ExprShapeContext::new(None, None, Some(&facts)),
            &facts,
        )
        .unwrap();
        assert_eq!(
            plan.source().iteration(),
            crate::stream::StreamSourceIteration::Borrowed,
            "method syntax must not make a physical entry-field loan owned"
        );
        env.mark_live_native_map_entry_local("entry");
        assert!(native_map_entry_accessor_shape(&receiver, "getValue", &env).is_none());
        env.mark_native_map_entry_tuple_local("entry");
        env.insert_local_shape("entry", entry);
        assert!(
            native_map_entry_accessor_shape(&receiver, "getValue", &env).is_none(),
            "shadowing must discard the physical tuple proof"
        );
    }

    fn int_plan_with_ownership(ownership: OwnershipShape) -> LocalPlan {
        let java_ty = JavaType::Primitive(PrimitiveType::Int);
        let mut shape = RustSlotShape::conservative(java_ty.clone());
        shape.ownership = ownership;
        LocalPlan::new(
            crate::binding_id::BindingId::compatibility_local("value"),
            "value".to_string(),
            java_ty,
            shape,
            false,
        )
    }

    #[test]
    fn unique_idless_local_plan_match_is_still_accepted() {
        let plans = vec![int_plan_with_ownership(OwnershipShape::Owned)];
        let java_ty = JavaType::Primitive(PrimitiveType::Int);

        assert_eq!(
            idless_compatibility_local_plan_for_declared_type(&plans, "value", &java_ty)
                .map(|plan| plan.shape().ownership),
            Some(OwnershipShape::Owned)
        );
    }

    #[test]
    fn ambiguous_same_name_same_type_idless_local_plan_fails_closed() {
        let plans = vec![
            int_plan_with_ownership(OwnershipShape::Owned),
            int_plan_with_ownership(OwnershipShape::SharedBorrow),
        ];
        let java_ty = JavaType::Primitive(PrimitiveType::Int);

        assert!(
            idless_compatibility_local_plan_for_declared_type(&plans, "value", &java_ty).is_none(),
            "id-less same-name/same-type declarations must fail closed instead of selecting by traversal order"
        );
    }

    fn erased_object_plan_with_ownership(ownership: OwnershipShape) -> LocalPlan {
        let java_ty = JavaType::Unknown("Object".to_string());
        let mut shape = RustSlotShape::conservative(java_ty.clone());
        shape.ownership = ownership;
        shape.dispatch = DispatchShape::ErasedObject;
        LocalPlan::new(
            crate::binding_id::BindingId::compatibility_local("value"),
            "value".to_string(),
            java_ty,
            shape,
            false,
        )
    }

    #[test]
    fn ambiguous_erased_object_idless_local_plan_lookup_fails_closed() {
        let plans = vec![
            erased_object_plan_with_ownership(OwnershipShape::Owned),
            erased_object_plan_with_ownership(OwnershipShape::SharedBorrow),
        ];
        let declared_ty = JavaType::Unknown("Object".to_string());

        assert!(
            idless_compatibility_local_plan_for_declared_type(&plans, "value", &declared_ty)
                .is_none(),
            "ambiguous erased-object compatibility plans must fail closed"
        );
    }

    #[test]
    fn mixed_erased_object_idless_local_plan_lookup_fails_closed() {
        let declared_ty = JavaType::Unknown("Object".to_string());
        let mut concrete_shape = RustSlotShape::conservative(JavaType::String);
        concrete_shape.ownership = OwnershipShape::Owned;
        let plans = vec![
            erased_object_plan_with_ownership(OwnershipShape::Owned),
            LocalPlan::new(
                crate::binding_id::BindingId::compatibility_local("value"),
                "value".to_string(),
                declared_ty.clone(),
                concrete_shape,
                false,
            ),
        ];

        assert!(
            idless_compatibility_local_plan_for_declared_type(&plans, "value", &declared_ty)
                .is_none(),
            "mixed Object compatibility plans must fail closed instead of selecting the only erased boundary"
        );
    }

    #[test]
    fn local_plan_type_mismatch_does_not_fall_back_by_name() {
        let string_ty = JavaType::String;
        let mut string_shape = RustSlotShape::conservative(string_ty.clone());
        string_shape.ownership = OwnershipShape::Owned;
        let plan = LocalPlan::new(
            crate::binding_id::BindingId::compatibility_local("value"),
            "value".to_string(),
            string_ty,
            string_shape,
            false,
        );
        let plans = vec![plan];

        assert!(
            idless_compatibility_local_plan_for_declared_type(
                &plans,
                "value",
                &JavaType::Primitive(PrimitiveType::Boolean),
            )
            .is_none(),
            "id-less compatibility lookup must not reuse a same-name plan with a different declared type"
        );
    }

    #[test]
    fn nullable_local_declaration_lookup_preserves_solved_array_carrier() {
        let parsed = crate::parser::parse_java_source(r#"
            class HeaderFlow {
                String[] source() { return null; }
                String[] copy() {
                    String[] source = source();
                    String[] target = null;
                    if (source != null) target = source;
                    return target;
                }
            }
        "#);
        let facts = FactSet::default();
        let usage = crate::usage::analyze_usage(&parsed.program);
        let representations = crate::representation::plan_representations(&parsed.program, &facts);
        let signatures = crate::signature::solve_signatures_with_facts(
            &parsed.program, &representations, &usage, &facts,
        );
        let owner = &parsed.program.types[0];
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "copy" => Some(method), _ => None,
        }).unwrap();
        let declaration = method.body.as_ref().unwrap().statements.iter().find_map(|stmt| match stmt {
            Stmt::VarDecl { name, ty, binding: None, .. } if name == "target" => Some(ty),
            _ => None,
        }).unwrap();
        let local = idless_compatibility_local_plan_for_declared_type(
            signatures.method_local_shapes_or_empty(owner, method), "target", declaration,
        ).expect("id-less declaration retains solved synthetic-null carrier");
        assert!(local.shape().optional_element_type().is_some());
        assert_eq!(local.shape().nominal_java_type(), declaration);
    }

    #[test]
    fn nullable_local_nominal_lookup_keeps_occurrence_and_source_owner_guards() {
        let declared = crate::parser::parse_hierarchy_type("q.Item[]");
        let mut shape = RustSlotShape::for_storage(crate::types::optional_java_type(declared.clone()));
        shape.retain_nominal_java_type(&declared);
        let nullable = LocalPlan::new(
            BindingId::new(BindingKind::Local, "value", 0), "value".into(),
            shape.java_ty.clone(), shape, true,
        );
        assert!(idless_compatibility_local_plan_for_declared_type(
            std::slice::from_ref(&nullable), "value", &declared,
        ).is_some());
        assert!(idless_compatibility_local_plan_for_declared_type(
            std::slice::from_ref(&nullable), "value", &crate::parser::parse_hierarchy_type("r.Item[]"),
        ).is_none(), "same-leaf source owner is not declaration identity");
        let required = LocalPlan::new(
            BindingId::new(BindingKind::Local, "value", 1), "value".into(), declared.clone(),
            RustSlotShape::for_storage(declared.clone()), false,
        );
        assert!(idless_compatibility_local_plan_for_declared_type(
            &[nullable, required], "value", &declared,
        ).is_none(), "nullable and required occurrences are still ambiguous without BindingId");
        let genuine = crate::parser::parse_hierarchy_type("java.util.Optional<String>");
        let genuine_plan = LocalPlan::new(
            BindingId::new(BindingKind::Local, "value", 0), "value".into(), genuine.clone(),
            RustSlotShape::for_storage(genuine), false,
        );
        assert!(idless_compatibility_local_plan_for_declared_type(
            &[genuine_plan], "value", &JavaType::String,
        ).is_none(), "genuine Java Optional must not be treated as a storage shell");
    }

    #[test]
    fn local_shape_type_mismatch_does_not_fall_back_by_name() {
        let string_ty = JavaType::String;
        let mut string_shape = RustSlotShape::conservative(string_ty.clone());
        string_shape.ownership = OwnershipShape::Owned;
        let plans = vec![LocalPlan::new(
            crate::binding_id::BindingId::compatibility_local("value"),
            "value".to_string(),
            string_ty,
            string_shape,
            false,
        )];

        assert!(
            local_shape_for_declared_type(
                &plans,
                "value",
                &JavaType::Primitive(PrimitiveType::Boolean),
            )
            .is_none(),
            "shape learning must not reuse a same-name shape with a different declared type"
        );
    }

    #[test]
    fn ambiguous_same_name_same_type_idless_local_shape_fails_closed() {
        let plans = vec![
            int_plan_with_ownership(OwnershipShape::Owned),
            int_plan_with_ownership(OwnershipShape::SharedBorrow),
        ];
        let java_ty = JavaType::Primitive(PrimitiveType::Int);

        assert!(
            local_shape_for_declared_type(&plans, "value", &java_ty).is_none(),
            "id-less shape learning must fail closed instead of selecting the first duplicate plan"
        );
    }

    #[test]
    fn local_plan_type_match_accepts_concrete_shape_over_erased_carrier() {
        let declared_ty = JavaType::Named {
            name: "FeatureReader".to_string(),
            args: vec![JavaType::String],
        };
        let mut concrete_shape = RustSlotShape::conservative(JavaType::Named {
            name: "FeatureReader".to_string(),
            args: Vec::new(),
        });
        concrete_shape.ownership = OwnershipShape::Owned;
        let plans = vec![LocalPlan::new(
            crate::binding_id::BindingId::compatibility_local("reader"),
            "reader".to_string(),
            JavaType::Unknown("Object".to_string()),
            concrete_shape,
            false,
        )];

        assert!(
            idless_compatibility_local_plan_for_declared_type(&plans, "reader", &declared_ty)
                .is_some(),
            "erased carriers may still have a concrete solved shape matching the declared type"
        );
    }

    #[test]
    fn bound_var_decl_shape_learning_does_not_fall_back_by_name() {
        let java_ty = JavaType::Primitive(PrimitiveType::Int);
        let mut planned_shape = RustSlotShape::conservative(java_ty.clone());
        planned_shape.ownership = OwnershipShape::SharedBorrow;
        let plans = vec![LocalPlan::new(
            BindingId::new(BindingKind::Local, "value".to_string(), 0),
            "value".to_string(),
            java_ty.clone(),
            planned_shape,
            false,
        )];
        let stmt = Stmt::VarDecl {
                original_span: Default::default(),
            ty: java_ty.clone(),
            name: "value".to_string(),
            source_name: "value".to_string(),
            initializer: None,
            binding: Some(BindingId::new(BindingKind::Local, "value".to_string(), 1)),
            is_final: false,
        };
        let mut env = ShapeEnv::new();

        learn_stmt_shapes(&stmt, &mut env, &plans, &SignaturePlan::default());

        assert_ne!(
            env.local_shape("value").map(|shape| shape.ownership),
            Some(OwnershipShape::SharedBorrow),
            "bound declarations must fail closed instead of borrowing a same-name local's shape"
        );
    }

    #[test]
    fn bound_enhanced_for_shape_learning_does_not_fall_back_by_name() {
        let java_ty = JavaType::Primitive(PrimitiveType::Int);
        let mut planned_shape = RustSlotShape::conservative(java_ty.clone());
        planned_shape.ownership = OwnershipShape::SharedBorrow;
        let plans = vec![LocalPlan::new(
            BindingId::new(BindingKind::Local, "item".to_string(), 0),
            "item".to_string(),
            java_ty.clone(),
            planned_shape,
            false,
        )];
        let stmt = Stmt::EnhancedFor {
            origin: Default::default(),
            var_type: java_ty.clone(),
            var_name: "item".to_string(),
            source_var_name: "item".to_string(),
            iterable: Expr::Var("items".to_string(), Default::default()),
            body: crate::java_ir::Block::default(),
            label: None,
            binding: Some(BindingId::new(BindingKind::Local, "item".to_string(), 1)),
        };
        let mut env = ShapeEnv::new();

        learn_stmt_shapes(&stmt, &mut env, &plans, &SignaturePlan::default());

        assert_ne!(
            env.local_shape("item").map(|shape| shape.ownership),
            Some(OwnershipShape::SharedBorrow),
            "bound enhanced-for variables must not inherit a same-name local's shape"
        );
    }

    #[test]
    fn idless_var_decl_shape_learning_preserves_selected_compatibility_binding() {
        let java_ty = JavaType::String;
        let selected_binding = BindingId::new(BindingKind::Local, "value".to_string(), 7);
        let plans = vec![LocalPlan::new(
            selected_binding.clone(),
            "value".to_string(),
            java_ty.clone(),
            RustSlotShape::for_storage(java_ty.clone()),
            false,
        )];
        let stmt = Stmt::VarDecl {
                original_span: Default::default(),
            ty: java_ty,
            name: "value".to_string(),
            source_name: "value".to_string(),
            initializer: Some(Expr::Literal(crate::java_ir::Literal::String(
                "x".to_string(),
            ))),
            binding: None,
            is_final: false,
        };
        let mut env = ShapeEnv::new();

        learn_stmt_shapes(&stmt, &mut env, &plans, &SignaturePlan::default());

        assert_eq!(env.binding_id("value"), Some(&selected_binding));
    }

    #[test]
    fn bound_var_decl_shape_learning_preserves_keyword_access_name_binding() {
        let java_ty = JavaType::String;
        let binding = BindingId::new(BindingKind::Local, "self".to_string(), 0);
        let plans = vec![LocalPlan::new(
            binding.clone(),
            "self__".to_string(),
            java_ty.clone(),
            RustSlotShape::for_storage(java_ty.clone()),
            false,
        )];
        let stmt = Stmt::VarDecl {
                original_span: Default::default(),
            ty: java_ty,
            name: "self__".to_string(),
            source_name: "self".to_string(),
            initializer: Some(Expr::Literal(crate::java_ir::Literal::String(
                "x".to_string(),
            ))),
            binding: Some(binding.clone()),
            is_final: false,
        };
        let mut env = ShapeEnv::new();

        learn_stmt_shapes(&stmt, &mut env, &plans, &SignaturePlan::default());

        assert_eq!(env.binding_id("self"), Some(&binding));
        assert_eq!(env.binding_id("self__"), Some(&binding));
        assert!(env.local_shape("self").is_some());
    }

    #[test]
    fn idless_enhanced_for_shape_learning_preserves_selected_compatibility_binding() {
        let java_ty = JavaType::String;
        let selected_binding = BindingId::new(BindingKind::LoopVariable, "item".to_string(), 4);
        let plans = vec![LocalPlan::new(
            selected_binding.clone(),
            "item".to_string(),
            java_ty.clone(),
            RustSlotShape::for_storage(java_ty.clone()),
            false,
        )];
        let stmt = Stmt::EnhancedFor {
            origin: Default::default(),
            var_type: java_ty,
            var_name: "item".to_string(),
            source_var_name: "item".to_string(),
            iterable: Expr::Var("items".to_string(), Default::default()),
            body: crate::java_ir::Block::default(),
            label: None,
            binding: None,
        };
        let mut env = ShapeEnv::new();

        learn_stmt_shapes(&stmt, &mut env, &plans, &SignaturePlan::default());

        assert_eq!(env.binding_id("item"), Some(&selected_binding));
    }

    #[test]
    fn bound_map_view_facts_do_not_fall_back_to_same_name_local() {
        let mut env = ShapeEnv::new();
        let first = BindingId::new(BindingKind::Local, "entries".to_string(), 0);
        let second = BindingId::new(BindingKind::Local, "entries".to_string(), 1);
        let shape = RustSlotShape::for_storage(JavaType::Named {
            name: "java.util.Set".to_string(),
            args: vec![],
        });

        env.insert_local_shape_with_java_type_and_binding(
            "entries",
            shape.clone(),
            shape.java_ty.clone(),
            Some(first),
        );
        env.insert_map_entry_set_view_receiver("entries", Expr::Var("first_map".to_string(), Default::default()));
        assert_eq!(
            env.map_entry_set_view_receiver("entries"),
            Some(&Expr::Var("first_map".to_string(), Default::default()))
        );

        env.insert_local_shape_with_java_type_and_binding(
            "entries",
            shape.clone(),
            shape.java_ty.clone(),
            Some(second),
        );

        assert_eq!(
            env.map_entry_set_view_receiver("entries"),
            None,
            "a same-name redeclaration must not inherit the previous binding's map-entry view"
        );
    }

    #[test]
    fn bound_collection_view_facts_do_not_survive_same_name_redeclaration() {
        let mut env = ShapeEnv::new();
        let first = BindingId::new(BindingKind::Local, "view".to_string(), 0);
        let second = BindingId::new(BindingKind::Local, "view".to_string(), 1);
        let shape = RustSlotShape::for_storage(JavaType::Named {
            name: "java.util.List".to_string(),
            args: vec![JavaType::String],
        });

        env.insert_local_shape_with_java_type_and_binding(
            "view",
            shape.clone(),
            shape.java_ty.clone(),
            Some(first),
        );
        env.insert_unmodifiable_collection_view_source("view", Expr::Var("values".to_string(), Default::default()));
        env.insert_fixed_size_list_view_args("view", vec![Expr::Var("value".to_string(), Default::default())]);
        env.insert_immutable_collection_view_local(
            "view",
            ImmutableCollectionViewMutationProfile::Empty,
        );
        assert_eq!(
            env.unmodifiable_collection_view_source("view"),
            Some(&Expr::Var("values".to_string(), Default::default()))
        );
        assert_eq!(
            env.fixed_size_list_view_args("view"),
            Some(&[Expr::Var("value".to_string(), Default::default())][..])
        );
        assert_eq!(
            env.immutable_collection_view_local("view"),
            Some(ImmutableCollectionViewMutationProfile::Empty)
        );

        env.insert_local_shape_with_java_type_and_binding(
            "view",
            shape.clone(),
            shape.java_ty.clone(),
            Some(second),
        );

        assert_eq!(env.unmodifiable_collection_view_source("view"), None);
        assert_eq!(env.fixed_size_list_view_args("view"), None);
        assert_eq!(env.immutable_collection_view_local("view"), None);
    }

    #[test]
    fn map_view_shape_learning_preserves_access_name_alias() {
        fn view_decl(name: &str) -> Stmt {
            Stmt::VarDecl {
                original_span: Default::default(),
                ty: JavaType::Named {
                    name: "java.util.Collection".to_string(),
                    args: Vec::new(),
                },
                name: "self".to_string(),
                source_name: "self".to_string(),
                initializer: Some(Expr::Call { origin: Default::default(),
                    type_args: Vec::new(),
                    receiver: Some(Box::new(Expr::Var("map".to_string(), Default::default()))),
                    name: name.to_string(),
                    args: Vec::new(),
                    resolved: None,
                }),
                binding: None,
                is_final: false,
            }
        }

        let mut key_env = ShapeEnv::new();
        key_env.insert_binding_access_name("self", "self__");
        learn_stmt_shapes(
            &view_decl("keySet"),
            &mut key_env,
            &[],
            &SignaturePlan::default(),
        );
        assert_eq!(
            key_env.map_key_set_view_receiver("self__"),
            Some(&Expr::Var("map".to_string(), Default::default()))
        );

        let mut values_env = ShapeEnv::new();
        values_env.insert_binding_access_name("self", "self__");
        learn_stmt_shapes(
            &view_decl("values"),
            &mut values_env,
            &[],
            &SignaturePlan::default(),
        );
        assert_eq!(
            values_env.map_values_view_receiver("self__"),
            Some(&Expr::Var("map".to_string(), Default::default()))
        );

        let mut entries_env = ShapeEnv::new();
        entries_env.insert_binding_access_name("self", "self__");
        learn_stmt_shapes(
            &view_decl("entrySet"),
            &mut entries_env,
            &[],
            &SignaturePlan::default(),
        );
        assert_eq!(
            entries_env.map_entry_set_view_receiver("self__"),
            Some(&Expr::Var("map".to_string(), Default::default()))
        );
    }

    #[test]
    fn map_entry_shape_learning_preserves_access_name_alias() {
        let mut env = ShapeEnv::new();
        env.insert_binding_access_name("self", "self__");
        env.insert_local("map", JavaType::Unknown("Map".to_string()));

        let entry_binding = BindingId::new(BindingKind::Local, "self".to_string(), 0);
        let entry_decl = Stmt::VarDecl {
                original_span: Default::default(),
            ty: JavaType::Named {
                name: "java.util.Map.Entry".to_string(),
                args: vec![JavaType::String, JavaType::String],
            },
            name: "self".to_string(),
            source_name: "self".to_string(),
            initializer: Some(crate::parser::parse_expr(
                "map.entrySet().iterator().next()",
            )),
            binding: Some(entry_binding),
            is_final: false,
        };

        learn_stmt_shapes(&entry_decl, &mut env, &[], &SignaturePlan::default());

        assert_eq!(
            env.map_entry_value_receiver("self__"),
            Some(&Expr::Var("map".to_string(), Default::default()))
        );

        let simple_binding = BindingId::new(BindingKind::Local, "entry".to_string(), 0);
        env.insert_binding_access_name("entry", "entry__");
        let simple_decl = Stmt::VarDecl {
                original_span: Default::default(),
            ty: JavaType::Named {
                name: "java.util.Map.Entry".to_string(),
                args: vec![JavaType::String, JavaType::String],
            },
            name: "entry".to_string(),
            source_name: "entry".to_string(),
            initializer: Some(crate::parser::parse_expr(
                "new java.util.AbstractMap.SimpleEntry(\"a\", \"1\")",
            )),
            binding: Some(simple_binding),
            is_final: false,
        };

        learn_stmt_shapes(&simple_decl, &mut env, &[], &SignaturePlan::default());

        let (key, value) = env
            .simple_map_entry_value("entry__")
            .expect("simple-entry constructor facts should be available by access name");
        assert_eq!(
            key,
            &Expr::Literal(crate::java_ir::Literal::String("a".to_string()))
        );
        assert_eq!(
            value,
            &Expr::Literal(crate::java_ir::Literal::String("1".to_string()))
        );
    }

    #[test]
    fn bound_local_env_insert_preserves_resolver_binding_id() {
        let mut env = ShapeEnv::new();
        let binding = BindingId::new(BindingKind::Local, "value".to_string(), 1);
        env.insert_local_shape_with_java_type_and_binding(
            "value",
            RustSlotShape::for_storage(JavaType::String),
            JavaType::String,
            Some(binding.clone()),
        );

        assert_eq!(env.binding_id("value"), Some(&binding));
    }

    #[test]
    fn bound_local_env_insert_preserves_resolver_binding_id_for_access_name() {
        let mut env = ShapeEnv::new();
        let binding = BindingId::new(BindingKind::Local, "self".to_string(), 1);
        env.insert_local_shape_with_access_name_java_type_and_binding(
            "self",
            "self__",
            RustSlotShape::for_storage(JavaType::String),
            JavaType::String,
            Some(binding.clone()),
        );

        assert_eq!(env.binding_id("self"), Some(&binding));
        assert_eq!(env.binding_id("self__"), Some(&binding));
    }

    #[test]
    fn bound_param_env_insert_preserves_resolver_binding_id() {
        let mut env = ShapeEnv::new();
        let binding = BindingId::new(BindingKind::Param, "value".to_string(), 1);
        env.insert_param_shape_with_access_name_java_type_and_binding(
            "value",
            "value",
            RustSlotShape::for_storage(JavaType::String),
            JavaType::String,
            Some(binding.clone()),
        );

        assert_eq!(env.binding_id("value"), Some(&binding));
    }

    #[test]
    fn bound_param_env_insert_preserves_resolver_binding_id_for_access_name() {
        let mut env = ShapeEnv::new();
        let binding = BindingId::new(BindingKind::Param, "type".to_string(), 1);
        env.insert_param_shape_with_access_name_java_type_and_binding(
            "type",
            "r#type",
            RustSlotShape::for_storage(JavaType::String),
            JavaType::String,
            Some(binding.clone()),
        );

        assert_eq!(env.binding_id("type"), Some(&binding));
        assert_eq!(env.binding_id("r#type"), Some(&binding));
    }

    #[test]
    fn bound_loop_variable_env_insert_preserves_resolver_binding_id() {
        let mut env = ShapeEnv::new();
        let binding = BindingId::new(BindingKind::LoopVariable, "item".to_string(), 1);
        env.insert_loop_variable_shape_with_access_name_and_binding(
            "item",
            "item",
            RustSlotShape::for_storage(JavaType::String),
            Some(binding.clone()),
        );

        assert_eq!(env.binding_id("item"), Some(&binding));
    }

    #[test]
    fn bound_loop_variable_env_insert_preserves_resolver_binding_id_for_access_name() {
        let mut env = ShapeEnv::new();
        let binding = BindingId::new(BindingKind::LoopVariable, "crate".to_string(), 1);
        env.insert_loop_variable_shape_with_access_name_and_binding(
            "crate",
            "crate__",
            RustSlotShape::for_storage(JavaType::String),
            Some(binding.clone()),
        );

        assert_eq!(env.binding_id("crate"), Some(&binding));
        assert_eq!(env.binding_id("crate__"), Some(&binding));
    }

    #[test]
    fn loop_variable_insert_clears_shadowed_collection_side_facts() {
        let mut env = ShapeEnv::new();
        env.insert_map_key_set_view_receiver("crate", Expr::Var("source".to_string(), Default::default()));
        env.insert_map_values_view_receiver("crate__", Expr::Var("access".to_string(), Default::default()));
        env.insert_unmodifiable_collection_view_source("crate", Expr::Var("values".to_string(), Default::default()));
        env.insert_nested_array2_local("crate__");

        env.insert_loop_variable_shape_with_access_name_and_binding(
            "crate",
            "crate__",
            RustSlotShape::for_storage(JavaType::String),
            None,
        );

        assert_eq!(env.map_key_set_view_receiver("crate"), None);
        assert_eq!(env.map_values_view_receiver("crate__"), None);
        assert_eq!(env.unmodifiable_collection_view_source("crate"), None);
        assert!(!env.local_uses_nested_array2_slice("crate__"));
    }

    #[test]
    fn bound_catch_param_env_insert_preserves_resolver_binding_id() {
        let mut env = ShapeEnv::new();
        let binding = BindingId::new(BindingKind::CatchParam, "ex".to_string(), 1);
        env.insert_catch_param_with_binding(
            "ex",
            JavaType::Named {
                name: "JavaException".to_string(),
                args: Vec::new(),
            },
            Some(binding.clone()),
        );

        assert_eq!(env.binding_id("ex"), Some(&binding));
    }

    #[test]
    fn bound_catch_param_env_insert_preserves_resolver_binding_id_for_access_name() {
        let mut env = ShapeEnv::new();
        let binding = BindingId::new(BindingKind::CatchParam, "type".to_string(), 1);
        env.insert_catch_param_with_access_name_and_binding(
            "type",
            "type__",
            JavaType::Named {
                name: "JavaException".to_string(),
                args: Vec::new(),
            },
            Some(binding.clone()),
        );

        assert_eq!(env.binding_id("type"), Some(&binding));
        assert_eq!(env.binding_id("type__"), Some(&binding));
        assert_eq!(env.binding_access_name("type"), Some("type__"));
    }

    #[test]
    fn catch_param_insert_clears_shadowed_collection_side_facts() {
        let mut env = ShapeEnv::new();
        env.insert_map_entry_set_view_receiver("type", Expr::Var("entries".to_string(), Default::default()));
        env.insert_map_entry_value_receiver("type__", Expr::Var("entry".to_string(), Default::default()));
        env.insert_simple_map_entry_value(
            "type",
            Expr::Literal(crate::java_ir::Literal::String("k".to_string())),
            Expr::Literal(crate::java_ir::Literal::String("v".to_string())),
        );
        env.insert_immutable_collection_view_local(
            "type__",
            ImmutableCollectionViewMutationProfile::Empty,
        );

        env.insert_catch_param_with_access_name_and_binding(
            "type",
            "type__",
            JavaType::Named {
                name: "JavaException".to_string(),
                args: Vec::new(),
            },
            None,
        );

        assert_eq!(env.map_entry_set_view_receiver("type"), None);
        assert_eq!(env.map_entry_value_receiver("type__"), None);
        assert_eq!(env.simple_map_entry_value("type"), None);
        assert_eq!(env.immutable_collection_view_local("type__"), None);
    }
}

#[cfg(test)]
mod inline_cursor_physical_shape_contracts {
 use super::*;
 #[test]
 fn stream_iterator_keeps_the_complete_inline_and_named_item_slot(){
  let facts=crate::stdlib::rust_stdlib_signature_facts();
  let reps=RepresentationPlan::default();
  for nullable in [false,true] {
   let mut child=RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.lang.Object[]"));
   if nullable {child.java_ty=crate::types::nullable_java_type(child.java_ty);}
   child.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,false);
   child.erased_reference_storage.require_canonical_at(&[0]);
   let stream=native_cursor_shape_with_element("java.util.stream.Stream",child);
   let mut env=ShapeEnv::new();env.insert_local_shape("stream",stream.clone());
   let ctx=ExprShapeContext::new(None,Some(&reps),Some(&facts));
   let factory=crate::parser::parse_expr("stream.iterator()");
   let iterator=native_stream_iterator_shape(&factory,&env,ctx).expect("selected native stream iterator");
   let expected=crate::shape_projection::native_collection_stored_child_shape(&stream,0,&facts,&reps).unwrap();
   assert_eq!(crate::shape_projection::native_collection_stored_child_shape(&iterator,0,&facts,&reps).unwrap(),expected);
   env.insert_local_shape("cursor",iterator);
   let mut read_expected=expected;
   // READ returns the owning stored header rather than a payload loan.
   read_expected.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
   for spelling in ["stream.iterator().next()","cursor.next()"] {
    let value=native_stored_call_result_shape(&crate::parser::parse_expr(spelling),&env,ctx).unwrap();
    assert_eq!(value,read_expected,"{spelling}");
   }
  }
 }

 #[test]
 fn stream_iterator_shape_does_not_borrow_source_binder_or_replacement_authority(){
  let facts=crate::stdlib::rust_stdlib_signature_facts();let reps=RepresentationPlan::default();
  let mut env=ShapeEnv::new();
  env.insert_local_shape("stream",RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.util.stream.Stream<java.lang.Object>")));
  let expr=crate::parser::parse_expr("stream.iterator()");
  assert!(native_stream_iterator_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&facts))).is_some());
  let mut replaced=facts.clone();
  replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
   type_name:"java.util.stream.Stream".into(),rust_type_name:"JavaStream".into(),reference_identity_method:None,
   provenance:crate::facts::FactProvenance::UserOverride,
  });
  assert!(native_stream_iterator_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&replaced))).is_none());
  env.insert_type_param_declaration("java",None);
  assert!(native_stream_iterator_shape(&expr,&env,ExprShapeContext::new(None,Some(&reps),Some(&facts))).is_none());
  let parsed=crate::parser::parse_java_source("class Stream<T>{ Stream<T> iterator(){return this;} }");
  let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
  let mut shadow=ShapeEnv::new();shadow.insert_local_shape("stream",RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("Stream<java.lang.Object>")));
  assert!(native_stream_iterator_shape(&expr,&shadow,ExprShapeContext::new(None,Some(&reps),Some(&resolved.facts))).is_none());
 }

 #[test]fn inline_cursor_physical_shape_matches_bound_cursor_next_and_previous(){
  let facts=FactSet::default();let reps=RepresentationPlan::default();let mut env=ShapeEnv::new();
  let mut collection=RustSlotShape::for_storage(JavaType::Named{name:"java.util.List".into(),args:vec![crate::types::nullable_java_type(JavaType::Named{name:"java.lang.Object".into(),args:vec![]})]});
  collection.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,false);collection.erased_reference_storage.require_canonical_at(&[0]);env.insert_local_shape("values",collection);
  let ctx=ExprShapeContext::new(None,Some(&reps),Some(&facts));
  for(factory,operation)in [("iterator","next"),("listIterator","previous")]{
   let factory=crate::parser::parse_expr(&format!("values.{factory}()"));let cursor=infer_expr_shape_with_context(&factory,&env,ctx);
   assert_eq!(cursor.erased_reference_storage.at(&[0]),crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader);
   env.insert_local_shape("cursor",cursor);
   let inline=Expr::Call{ origin: Default::default(),receiver:Some(Box::new(factory)),name:operation.into(),type_args:vec![],args:vec![],resolved:None};
   let bound=crate::parser::parse_expr(&format!("cursor.{operation}()"));
   let inline=native_stored_call_result_shape(&inline,&env,ctx).unwrap();let bound=native_stored_call_result_shape(&bound,&env,ctx).unwrap();
   assert_eq!(inline,bound);assert!(crate::erased_reference_storage::canonical_header_slot(&inline,&facts));
  }
 }
}

#[cfg(test)]
mod field_binding_publication_contracts {
    use super::*;
    use crate::java_ir::PrimitiveType;

    #[test]
    fn field_seeding_preserves_lexical_binding_names_and_qualified_fields() {
        for kind in [BindingKind::Param,BindingKind::Local,BindingKind::CatchParam,BindingKind::LoopVariable] {
            for api in 0..4 {
                let mut env=ShapeEnv::new();
                let binding=BindingId::new(kind,"valueList",3);
                let java=if kind==BindingKind::CatchParam {JavaType::Named{name:"java.lang.Exception".into(),args:vec![]}}
                    else {JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int)))};
                let shape=RustSlotShape::for_storage(java.clone());
                match kind {
                    BindingKind::Param=>env.insert_param_shape_with_access_name_java_type_and_binding("valueList","value_list",shape,java,Some(binding.clone())),
                    BindingKind::Local=>env.insert_local_shape_with_access_name_java_type_and_binding("valueList","value_list",shape,java,Some(binding.clone())),
                    BindingKind::CatchParam=>env.insert_catch_param_with_access_name_and_binding("valueList","value_list",java,Some(binding.clone())),
                    BindingKind::LoopVariable=>env.insert_loop_variable_shape_with_access_name_and_binding("valueList","value_list",shape,Some(binding.clone())),
                    _=>unreachable!(),
                }
                let lexical=env.local_shape("valueList").unwrap().clone();
                let declared=env.local_type("valueList").unwrap().clone();
                let field=RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Long));
                env.insert_type_field_shape("FieldOwner","valueList",field.clone());
                match api {
                    0=>env.insert_field("valueList",field.java_ty.clone()),
                    1=>env.insert_field_shape("valueList",field.clone()),
                    2=>env.insert_static_field_shape("valueList",field.clone()),
                    3=>env.insert_preferred_static_storage_field_shape_owned_by_with_access_name("FieldOwner","valueList","value_list",field.clone()),
                    _=>unreachable!(),
                }
                for name in ["valueList","value_list"] {
                    assert_eq!(env.binding_id(name),Some(&binding),"field API{api} must preserve actual {kind:?} identity and its wire alias");
                    assert_eq!(env.binding_access_name(name),Some("value_list"));
                }
                assert_eq!(env.local_shape("valueList"),Some(&lexical));
                assert_eq!(env.local_type("valueList"),Some(&declared));
                assert_eq!(env.field_shape("this.valueList"),Some(&field),"explicit instance-member metadata remains independently available");
                assert_eq!(env.type_env().type_field_type("FieldOwner","valueList"),Some(&field.java_ty),"qualified type-member metadata survives local shadowing");
                if api==3 {assert_eq!(env.static_storage_field_owner("valueList"),Some("FieldOwner"));}
            }
        }
        let mut unshadowed=ShapeEnv::new();
        unshadowed.insert_static_field_shape("valueList",RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Long)));
        assert_eq!(unshadowed.binding_id("valueList").unwrap().kind(),BindingKind::StaticField);
        assert_eq!(unshadowed.binding_id("value_list"),unshadowed.binding_id("valueList"));
        let output=crate::translate_source("class FieldBindingLookup {static long valueList=9;long instance=7;static long qualified(int[] valueList){valueList[0]+=1;return FieldBindingLookup.valueList;}long read(int instance){return this.instance;}}");
        assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
        let owner=output.rust.split("impl FieldBindingLookup {").nth(1).expect("actual source owner");
        let method=|name:&str| owner.split(&format!("pub fn {name}")).nth(1).expect("actual source method").split("\n    pub fn ").next().unwrap();
        let qualified=method("qualified");assert!(!qualified.contains("compile_error!"),"{qualified}");
        assert!(qualified.contains("__static_value_list"),"a qualified field is independent of the same-named array parameter: {qualified}");
        assert!(method("read").contains("self.instance"),"explicit this-field must not become the shadowing parameter: {}",method("read"));
    }
}

#[cfg(test)]
#[path = "expr_shape_source_result_tests.rs"]
mod source_result_header_contracts;

#[cfg(test)]
mod comparator_optional_producer_contracts {
    use super::*;
    #[test]
    fn mapped_reference_extremum_consumer_keeps_physical_scalar_payload() {
        let facts = FactSet::default();
        let mut env = ShapeEnv::new();
        env.insert_local("values", JavaType::Named { name: "java.util.List".into(), args: vec![JavaType::String] });
        let expression = crate::parser::parse_expr("values.stream().map(text -> text.length()).max(Integer::compareTo)");
        let context = ExprShapeContext::new(None, None, Some(&facts));
        let producer = native_reference_stream_extremum_result_shape(&expression, &env, context)
            .expect("selected native mapped reference-stream producer");
        assert!(matches!(&producer.java_ty, JavaType::Named { name, args }
            if name == "java.util.Optional" && args == &[JavaType::Primitive(crate::java_ir::PrimitiveType::Int)]), "{producer:?}");
        assert_eq!(producer.nominal_java_type(), &JavaType::Named {
            name: "java.util.Optional".into(), args: vec![JavaType::Named {
                name: "java.lang.Integer".into(), args: vec![],
            }],
        }, "reference-stream result keeps its Java boxed descriptor separately from the physical scalar");
        let value = native_optional_get_value_shape(&expression, &env, context).unwrap();
        assert_eq!(value.java_ty, JavaType::Primitive(crate::java_ir::PrimitiveType::Int),
            "the actual mapper yields a scalar; nominal Integer metadata cannot replace it with a boxed payload");
        assert_eq!(value.ownership, OwnershipShape::Owned);
    }
    #[test]
    fn source_or_primitive_extremum_cannot_publish_reference_optional_payload() {
        let facts = FactSet::default();
        for owner in ["example.Stream", "java.util.stream.IntStream"] {
            let mut env = ShapeEnv::new();
            env.insert_local("values", JavaType::Named { name: owner.into(), args: vec![] });
            let expression = crate::parser::parse_expr("values.max(Integer::compareTo)");
            assert!(native_reference_stream_extremum_result_shape(&expression, &env,
                ExprShapeContext::new(None, None, Some(&facts))).is_none(), "{owner}");
        }
    }
}
