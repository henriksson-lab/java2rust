use crate::facts::{ExternalFieldFact, ExternalLibraryMode, FactSet};
use crate::java_ir::{Expr, JavaType};
use crate::rust_ir::RustType;
use crate::shape_projection::project_java_value_shape;
use crate::slot_shape::{OwnershipShape, RustSlotShape, ViewShape};
use crate::types::{
    ArrayLengthDimension, TypeEnv, array_length_dimension, infer_member_access_type,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberAccessOp {
    LenAsI32,
    Array2RowsAsI32,
    Array2ColsAsI32,
    StaticConstant {
        owner: String,
    },
    /// A mapped immutable value need not be a Rust associated constant (e.g.
    /// an arbitrary-precision value requiring allocation). Its external pack
    /// owns the Rust construction expression as well as its declared type.
    MappedStaticValue {
        rust_value: String,
    },
    RustField {
        rust_name: String,
    },
    /// A Java public field whose runtime carrier keeps mutable object state
    /// behind shared identity.  Reading it must take a snapshot through an
    /// accessor rather than exposing a stale Rust struct field.
    RustGetter {
        rust_name: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaMemberAccessKind {
    ArrayLength,
    StaticConstant,
    InstanceField,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaMemberAccessPolicy {
    member: String,
    java_ty: JavaType,
    kind: JavaMemberAccessKind,
}

impl JavaMemberAccessPolicy {
    pub fn new(member: impl Into<String>, java_ty: JavaType, kind: JavaMemberAccessKind) -> Self {
        Self {
            member: member.into(),
            java_ty,
            kind,
        }
    }

    pub fn member(&self) -> &str {
        &self.member
    }

    pub fn java_ty(&self) -> &JavaType {
        &self.java_ty
    }

    pub fn kind(&self) -> JavaMemberAccessKind {
        self.kind
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberAccessPlan {
    member: String,
    java_ty: JavaType,
    shape: RustSlotShape,
    op: MemberAccessOp,
}

impl MemberAccessPlan {
    pub fn new(
        member: impl Into<String>,
        java_ty: JavaType,
        shape: RustSlotShape,
        op: MemberAccessOp,
    ) -> Self {
        Self {
            member: member.into(),
            java_ty,
            shape,
            op,
        }
    }

    pub fn member(&self) -> &str {
        &self.member
    }

    pub fn java_ty(&self) -> &JavaType {
        &self.java_ty
    }

    pub fn shape(&self) -> &RustSlotShape {
        &self.shape
    }

    pub fn op(&self) -> &MemberAccessOp {
        &self.op
    }
}

pub fn java_member_access_policy_with_facts(
    receiver: &Expr,
    member: &str,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaMemberAccessPolicy> {
    if member != "length" {
        if (is_static_constant_member(member) || receiver_is_static_type_name(receiver))
            && let Some(java_ty) = external_static_constant_type(receiver, member, facts)
        {
            return Some(JavaMemberAccessPolicy::new(
                member,
                java_ty,
                JavaMemberAccessKind::StaticConstant,
            ));
        }
        if is_static_constant_member(member)
            && static_constant_owner(receiver, member, env).is_some()
        {
            return Some(JavaMemberAccessPolicy::new(
                member,
                infer_member_access_type(receiver, member, env)
                    .unwrap_or_else(|| JavaType::Unknown(member.to_string())),
                JavaMemberAccessKind::StaticConstant,
            ));
        }
        if let Some(java_ty) = external_instance_field_type(receiver, member, env, facts) {
            return Some(JavaMemberAccessPolicy::new(
                member,
                java_ty,
                JavaMemberAccessKind::InstanceField,
            ));
        }
        if let Some(java_ty) = infer_member_access_type(receiver, member, env) {
            return Some(JavaMemberAccessPolicy::new(
                member,
                java_ty,
                JavaMemberAccessKind::InstanceField,
            ));
        }
        if matches!(receiver, Expr::This)
            && let Some(java_ty) = env
                .field_type(member)
                .or_else(|| env.field_type(&crate::parser::to_snake_case(member)))
        {
            return Some(JavaMemberAccessPolicy::new(
                member,
                java_ty.clone(),
                JavaMemberAccessKind::InstanceField,
            ));
        }
        return None;
    }
    let java_ty = infer_member_access_type(receiver, member, env)?;
    Some(JavaMemberAccessPolicy::new(
        member,
        java_ty,
        JavaMemberAccessKind::ArrayLength,
    ))
}

fn external_instance_field_type(
    receiver: &Expr,
    member: &str,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    let receiver_ty = crate::types::infer_expr_type(receiver, env);
    let receiver_name = crate::stdlib::external_named_receiver_owner_key(&receiver_ty)?;
    external_field_fact_for_owner(&receiver_name, member, facts)
        .filter(|fact| fact.field_kind == crate::facts::ExternalFieldKind::InstanceField)
        .and_then(|fact| fact.field_type)
}

fn receiver_is_static_type_name(receiver: &Expr) -> bool {
    matches!(receiver, Expr::Var(owner, _) if owner.chars().next().is_some_and(|ch| ch.is_ascii_uppercase()))
}

pub fn plan_member_access_with_facts(
    receiver: &Expr,
    member: &str,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<MemberAccessPlan> {
    if let Some(value) = crate::call_plan::selected_calendar_field_constant(receiver, member, env, facts)
        && facts.external_field_for("java.util.Calendar", member).is_none()
        && facts.external_field_value_for("java.util.Calendar", member).is_none()
        && crate::native_operation_backend::default_owner("java.util.Calendar", facts)
    {
        let java_ty = JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
        let shape = member_access_shape(JavaMemberAccessKind::StaticConstant, java_ty.clone());
        return Some(MemberAccessPlan::new(
            member,
            java_ty,
            shape,
            MemberAccessOp::MappedStaticValue { rust_value: value.to_string() },
        ));
    }
    let policy = java_member_access_policy_with_facts(receiver, member, env, facts)?;
    let op = match policy.kind() {
        JavaMemberAccessKind::ArrayLength => array_length_member_access_op(receiver, env),
        JavaMemberAccessKind::StaticConstant => {
            if let Some(rust_value) = mapped_static_value(receiver, member, env, facts) {
                MemberAccessOp::MappedStaticValue { rust_value }
            } else {
                MemberAccessOp::StaticConstant {
                    owner: external_static_constant_rust_owner(
                        receiver,
                        policy.member(),
                        policy.java_ty(),
                        facts,
                    )
                    .or_else(|| static_constant_owner(receiver, policy.member(), env))?,
                }
            }
        }
        JavaMemberAccessKind::InstanceField => {
            let rust_name = crate::parser::to_snake_case(policy.member());
            if runtime_backed_instance_field_uses_getter(receiver, policy.member(), env) {
                MemberAccessOp::RustGetter { rust_name }
            } else {
                MemberAccessOp::RustField { rust_name }
            }
        }
    };
    let shape = member_access_shape(policy.kind(), policy.java_ty().clone());
    Some(MemberAccessPlan::new(
        policy.member(),
        policy.java_ty().clone(),
        shape,
        op,
    ))
}

fn mapped_static_value(
    receiver: &Expr,
    member: &str,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<String> {
    let owner = static_receiver_java_name(receiver)?;
    let owner = env.static_type_alias(&owner).unwrap_or(&owner);
    if crate::call_plan::java_type_owner_is_parsed_source(owner, env, facts)
        || !external_type_is_rust_crate_mapped(owner, facts)
        || matches!(receiver, Expr::Var(name, _) if env.local_type(name).is_some() || env.field_type(name).is_some())
    {
        return None;
    }
    let field = external_field_fact_for_owner(owner, member, facts)?;
    if field.field_kind != crate::facts::ExternalFieldKind::StaticFinal {
        return None;
    }
    facts
        .external_field_value_for(owner, member)
        .cloned()
        .or_else(|| {
            (!facts.disable_builtin_external_packs)
                .then(|| crate::external_packs::external_field_value_for(owner, member))
                .flatten()
        })
        .map(|value| value.rust_value)
}

fn runtime_backed_instance_field_uses_getter(receiver: &Expr, member: &str, env: &TypeEnv) -> bool {
    let receiver_ty = crate::types::infer_expr_type(receiver, env);
    let Some(owner) = crate::stdlib::external_named_receiver_owner_key(&receiver_ty) else {
        return false;
    };
    crate::stdlib::canonical_external_receiver_type_key(&owner) == "StreamTokenizer"
        && matches!(member, "ttype" | "sval" | "nval")
}

fn array_length_member_access_op(receiver: &Expr, env: &TypeEnv) -> MemberAccessOp {
    match array_length_dimension(receiver, env) {
        ArrayLengthDimension::Rows => MemberAccessOp::Array2RowsAsI32,
        ArrayLengthDimension::Columns => MemberAccessOp::Array2ColsAsI32,
        ArrayLengthDimension::Linear => MemberAccessOp::LenAsI32,
    }
}

fn member_access_shape(kind: JavaMemberAccessKind, java_ty: JavaType) -> RustSlotShape {
    let mut shape = project_java_value_shape(None, java_ty);
    if kind == JavaMemberAccessKind::StaticConstant && shape.java_ty == JavaType::String {
        shape.ownership = OwnershipShape::SharedBorrow;
        shape.view = ViewShape::Str;
    }
    shape
}

fn static_constant_owner(receiver: &Expr, member: &str, env: &TypeEnv) -> Option<String> {
    let owner = match receiver {
        Expr::Var(owner, _) => owner,
        Expr::FieldAccess(_, _, _) => {
            let owner = static_receiver_java_name(receiver)?;
            return Some(crate::java_naming::rust_name_for_java_named_type(&owner));
        }
        _ => return None,
    };
    let upper_camel_owner = owner
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_uppercase());
    if env.local_type(owner).is_some() || (!upper_camel_owner && env.field_type(owner).is_some()) {
        return None;
    }
    let member_alias = crate::parser::to_snake_case(member);
    if env.type_field_type(owner, member).is_some()
        || env.type_field_type(owner, &member_alias).is_some()
    {
        // A source type's simple emitted identity takes precedence over an
        // import alias carrying its package-qualified Java name.  Rendering
        // that alias through the external-name mangler would duplicate package
        // segments such as `jaligner.matrix.Matrix` ->
        // `JalignerMatrixMatrix` even though the emitted declaration is
        // `Matrix`.
        Some(crate::java_naming::rust_name_for_java_named_type(owner))
    } else if let Some(alias) = env.static_type_alias(owner) {
        let canonical = crate::stdlib::canonical_external_receiver_type_key(alias);
        Some(crate::java_naming::rust_name_for_java_named_type(
            &canonical,
        ))
    } else if source_type_static_field_exists(owner, member, env) {
        Some(crate::java_naming::rust_name_for_java_named_type(owner))
    } else if known_builtin_static_constant_owner(owner) {
        Some(crate::java_naming::rust_name_for_java_named_type(owner))
    } else if owner.contains('_') || owner.chars().all(|ch| ch.is_ascii_lowercase()) {
        let canonical = crate::stdlib::canonical_external_receiver_type_key(owner);
        (canonical != owner.as_str() || known_builtin_static_constant_owner(&canonical))
            .then(|| crate::java_naming::rust_name_for_java_named_type(&canonical))
    } else {
        None
    }
}

fn source_type_static_field_exists(owner: &str, member: &str, env: &TypeEnv) -> bool {
    let member_alias = crate::parser::to_snake_case(member);
    env.type_field_type(owner, member).is_some()
        || env.type_field_type(owner, &member_alias).is_some()
        || env
            .static_type_alias(owner)
            .is_some_and(|alias| env.type_field_type(alias, member).is_some())
        || env
            .static_type_alias(owner)
            .is_some_and(|alias| env.type_field_type(alias, &member_alias).is_some())
}

fn known_builtin_static_constant_owner(owner: &str) -> bool {
    matches!(
        crate::stdlib::canonical_external_receiver_type_key(owner).as_str(),
        "Arrays"
            | "Collections"
            | "Collectors"
            | "Constants"
            | "Files"
            | "GATKVCFConstants"
            | "Integer"
            | "Math"
            | "Objects"
            | "StrictMath"
            | "System"
            | "Thread"
            | "VCFConstants"
    )
}

fn static_constant_rust_owner_from_name(owner: &str) -> Option<String> {
    if owner
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_uppercase())
    {
        Some(owner.to_string())
    } else if owner.contains('_') || owner.chars().all(|ch| ch.is_ascii_lowercase()) {
        Some(upper_camel_from_snake(owner))
    } else {
        None
    }
}

fn external_static_constant_type(
    receiver: &Expr,
    member: &str,
    facts: &FactSet,
) -> Option<JavaType> {
    let receiver_name = static_receiver_java_name(receiver)?;
    external_field_type_for_owner(&receiver_name, member, facts)
}

fn external_static_constant_rust_owner(
    receiver: &Expr,
    member: &str,
    field_ty: &JavaType,
    facts: &FactSet,
) -> Option<String> {
    let receiver_name = static_receiver_java_name(receiver)?;
    if let Some(owner) =
        external_field_fact_for_owner(&receiver_name, member, facts).and_then(|fact| {
            external_crate_mapped_type_owner(fact.field.type_name(), facts).or_else(|| {
                if facts.disable_builtin_external_packs {
                    return None;
                }
                builtin_external_crate_mapped_type_owner(fact.field.type_name())
            })
        })
    {
        return Some(owner);
    }
    if external_type_is_rust_crate_mapped(&receiver_name, facts)
        || java_type_is_rust_crate_mapped(field_ty, facts)
    {
        if let RustType::Named(owner) =
            crate::slot_render::rust_type_for_java_type_with_facts(field_ty, facts)
        {
            return Some(owner);
        }
    }
    if let Some(fact) = external_field_fact_for_owner(&receiver_name, member, facts) {
        return static_constant_rust_owner_from_name(
            &crate::java_naming::rust_name_for_java_named_type(fact.field.type_name()),
        );
    }
    if external_field_type_for_owner(&receiver_name, member, facts).is_some() {
        return static_constant_rust_owner_from_name(&receiver_name);
    }
    None
}

fn external_field_fact_for_owner(
    owner: &str,
    field: &str,
    facts: &FactSet,
) -> Option<ExternalFieldFact> {
    facts.external_field_for(owner, field).cloned().or_else(|| {
        (!facts.disable_builtin_external_packs)
            .then(|| crate::external_packs::external_field_for(owner, field))
            .flatten()
    })
}

pub(crate) fn external_field_type_for_owner(
    owner: &str,
    field: &str,
    facts: &FactSet,
) -> Option<JavaType> {
    external_field_fact_for_owner(owner, field, facts)
        .and_then(|fact| fact.field_type)
        .or_else(|| {
            let receiver_type = JavaType::Named {
                name: owner.to_string(),
                args: Vec::new(),
            };
            crate::stdlib::known_external_field_type_for_receiver(&receiver_type, field)
        })
}

fn external_crate_mapped_type_owner(type_name: &str, facts: &FactSet) -> Option<String> {
    let pack = facts.external_library_pack_for_type(type_name)?;
    external_crate_mapped_type_owner_from_pack(
        type_name,
        facts.external_crate_rust_type_name_for(type_name),
        pack.rust_target.as_deref(),
        pack.mode,
    )
}

fn builtin_external_crate_mapped_type_owner(type_name: &str) -> Option<String> {
    let pack = crate::external_packs::external_library_pack_for_type(type_name)?;
    external_crate_mapped_type_owner_from_pack(
        type_name,
        None,
        pack.rust_target.as_deref(),
        pack.mode,
    )
}

fn external_crate_mapped_type_owner_from_pack(
    type_name: &str,
    rust_type_name: Option<&str>,
    rust_target: Option<&str>,
    mode: ExternalLibraryMode,
) -> Option<String> {
    if mode != ExternalLibraryMode::RustCrateMapping {
        return None;
    }
    let crate_name = rust_target?;
    let rust_type_name = rust_type_name.map(str::to_string).unwrap_or_else(|| {
        crate::java_naming::rust_name_for_java_named_type(
            type_name.rsplit('.').next().unwrap_or(type_name),
        )
    });
    Some(format!("{crate_name}::{rust_type_name}"))
}

fn external_type_is_rust_crate_mapped(type_name: &str, facts: &FactSet) -> bool {
    if facts
        .external_library_pack_for_type(type_name)
        .is_some_and(|pack| pack.mode == ExternalLibraryMode::RustCrateMapping)
    {
        return true;
    }
    !facts.disable_builtin_external_packs
        && crate::external_packs::external_library_pack_for_type(type_name)
            .is_some_and(|pack| pack.mode == ExternalLibraryMode::RustCrateMapping)
}

fn java_type_is_rust_crate_mapped(java_ty: &JavaType, facts: &FactSet) -> bool {
    match java_ty {
        JavaType::Nullable(inner) => java_type_is_rust_crate_mapped(inner, facts),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            external_type_is_rust_crate_mapped(name, facts)
        }
        _ => false,
    }
}

fn static_receiver_java_name(receiver: &Expr) -> Option<String> {
    match receiver {
        Expr::Var(name, _) => Some(crate::stdlib::canonical_external_receiver_type_key(name)),
        Expr::FieldAccess(inner, field, _) => {
            Some(format!("{}.{}", static_receiver_java_name(inner)?, field))
        }
        _ => None,
    }
}

fn is_static_constant_member(member: &str) -> bool {
    member
        .chars()
        .any(|ch| ch == '_' || ch.is_ascii_uppercase())
        && member
            .chars()
            .all(|ch| ch == '_' || ch.is_ascii_uppercase() || ch.is_ascii_digit())
}

fn upper_camel_from_snake(name: &str) -> String {
    let mut out = String::new();
    let mut capitalize = true;
    for ch in name.chars() {
        if ch == '_' {
            capitalize = true;
        } else if capitalize {
            out.extend(ch.to_uppercase());
            capitalize = false;
        } else {
            out.push(ch);
        }
    }
    out
}
