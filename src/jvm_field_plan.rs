//! Exact original field selection into the JVM world. This is a member plan,
//! not an assignment-conversion or generic result-checkcast capability.
//! A genuine javac declared-storage view may forget captured generic detail
//! only when the attributed value is assignable to the declared field type and
//! their actual erasures are identical. The output is the declared storage view,
//! never an assertion that the two TYPE graphs are equivalent; every consumer
//! still needs its own original assignment/call/checkcast proof.
use super::*;
use crate::original_java_authority::{
    FieldConstantValue, FieldReceiverRole, FieldSiteKind, OriginalFieldSiteId,
    OriginalJavaTypeSelection, OriginalSelectedTypeOrigin, VerifiedFieldSelection,
};

#[derive(Debug, Clone)]
pub(crate) struct FieldPlan {
    key: FieldKey,
    logical_type: JavaType,
    receiver_role: FieldReceiverRole,
    original_site: OriginalFieldSiteId,
    receiver_span: Option<crate::diagnostics::Span>,
}
impl FieldPlan {
    pub(crate) fn key(&self) -> &FieldKey {
        &self.key
    }
    pub(crate) fn logical_type(&self) -> &JavaType {
        &self.logical_type
    }
    pub(crate) fn receiver_role(&self) -> FieldReceiverRole {
        self.receiver_role
    }
    pub(crate) fn original_site(&self) -> &OriginalFieldSiteId {
        &self.original_site
    }
    pub(crate) fn receiver_span(&self) -> Option<crate::diagnostics::Span> {
        self.receiver_span
    }
}
fn field_frontier(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_field_selection", detail)
}
fn constant_value(value: &FieldConstantValue) -> ConstantValue {
    match value {
        FieldConstantValue::Boolean(value) => ConstantValue::Integer(i32::from(*value)),
        FieldConstantValue::Byte(value) => ConstantValue::Integer(i32::from(*value)),
        FieldConstantValue::Short(value) => ConstantValue::Integer(i32::from(*value)),
        FieldConstantValue::Char(value) => ConstantValue::Integer(i32::from(*value)),
        FieldConstantValue::Int(value) => ConstantValue::Integer(*value),
        FieldConstantValue::Long(value) => ConstantValue::Long(*value),
        FieldConstantValue::FloatBits(value) => ConstantValue::FloatBits(*value),
        FieldConstantValue::DoubleBits(value) => ConstantValue::DoubleBits(*value),
        FieldConstantValue::String(value) => ConstantValue::String(value.clone()),
    }
}
impl MetadataCensus {
    fn selected_source_field(
        &self,
        selected: VerifiedFieldSelection<'_>,
    ) -> Result<FieldKey, Frontier> {
        let owner = selected
            .target_source_owner()
            .ok_or_else(|| field_frontier("selected Source owner has no exact declaration"))?;
        let declaration = selected
            .target_source_declaration()
            .ok_or_else(|| field_frontier("selected Source field has no exact declaration"))?;
        let class = self.source(owner).ok_or_else(|| {
            field_frontier("selected Source owner is outside expected definitions")
        })?;
        if class.key.binary_name().as_deref() != Some(selected.target_binary_owner())
            || class.key.module() != selected.target_module()
        {
            return Err(field_frontier(
                "selected Source owner identity differs from expected definition",
            ));
        }
        let mut rows = class
            .fields
            .iter()
            .filter(|(_, key)| key.original.as_ref() == Some(declaration));
        let (_, key) = rows.next().ok_or_else(|| field_frontier("selected field is absent from exact Source field census (including unsupported enum identity)"))?;
        if rows.next().is_some() {
            return Err(field_frontier("ambiguous selected Source field"));
        }
        let constant = selected.constant_value().map(constant_value);
        if key.name() != selected.name()
            || key.descriptor() != selected.declared_erasure_descriptor()
            || key.is_static() != selected.is_static()
            || key.is_final() != selected.is_final()
            || key.is_volatile() != selected.is_volatile()
            || key.constant() != constant.as_ref()
        {
            return Err(field_frontier(
                "selected Source field descriptor/flags/ConstantValue differ from expected bytes",
            ));
        }
        Ok(key.clone())
    }
}
fn current_source_type(
    program: &Program,
    declaration: &OriginalDeclarationId,
) -> Result<JavaType, Frontier> {
    fn visit<'a>(types: &'a [TypeDecl], id: &OriginalDeclarationId, out: &mut Vec<&'a FieldDecl>) {
        for owner in types {
            for member in &owner.members {
                match member {
                    Member::Field(field)
                        if field
                            .original_type_use
                            .as_ref()
                            .is_some_and(|u| u.declaration() == id) =>
                    {
                        out.push(field)
                    }
                    Member::Type(child) => visit(std::slice::from_ref(child), id, out),
                    _ => {}
                }
            }
        }
    }
    let mut rows = vec![];
    visit(&program.types, declaration, &mut rows);
    let [field] = rows.as_slice() else {
        return Err(field_frontier(
            "selected Source field has no unique current logical declaration",
        ));
    };
    Ok(field.ty.clone())
}
pub(super) fn graph_type(
    graph: &OriginalJavaTypeSelection,
    census: &MetadataCensus,
) -> Result<JavaType, Frontier> {
    Ok(match graph {
        OriginalJavaTypeSelection::Primitive(name) => JavaType::Primitive(match name.as_str() {
            "boolean" => PrimitiveType::Boolean,
            "byte" => PrimitiveType::Byte,
            "short" => PrimitiveType::Short,
            "char" => PrimitiveType::Char,
            "int" => PrimitiveType::Int,
            "long" => PrimitiveType::Long,
            "float" => PrimitiveType::Float,
            "double" => PrimitiveType::Double,
            _ => return Err(field_frontier("unknown selected primitive field graph")),
        }),
        OriginalJavaTypeSelection::Array(element) => {
            JavaType::Array(Box::new(graph_type(element, census)?))
        }
        OriginalJavaTypeSelection::Declared {
            binary_name,
            module: _,
            origin,
            arguments,
            ..
        } => {
            if *origin == OriginalSelectedTypeOrigin::Source {
                let mut rows = census.classes.iter().filter(|class| {
                    class.key.binary_name().as_deref() == Some(binary_name.as_str())
                });
                if rows.next().is_none() || rows.next().is_some() {
                    return Err(field_frontier(
                        "field type graph Source class lacks unique expected definition",
                    ));
                }
            }
            if graph.is_jdk_string() {
                JavaType::String
            } else {
                JavaType::Named {
                    name: binary_name.clone(),
                    args: arguments
                        .iter()
                        .map(|arg| graph_type(arg, census))
                        .collect::<Result<_, _>>()?,
                }
            }
        }
        OriginalJavaTypeSelection::Wildcard { upper, lower } => {
            if upper.is_some() && lower.is_some() {
                return Err(field_frontier("field type wildcard has both bounds"));
            }
            JavaType::Wildcard(if let Some(lower) = lower {
                Some(WildcardBound::Super(Box::new(graph_type(lower, census)?)))
            } else if let Some(upper) = upper {
                Some(WildcardBound::Extends(Box::new(graph_type(upper, census)?)))
            } else {
                None
            })
        }
        _ => {
            return Err(Frontier::new(
                "jvm_field_conversion",
                "field type variable/capture/void needs separate logical-type proof",
            ))
        }
    })
}
fn check_receiver(expr: &Expr, selected: VerifiedFieldSelection<'_>) -> Result<(), Frontier> {
    use FieldReceiverRole::*;
    match (
        expr,
        selected.original_site().kind(),
        selected.receiver_role(),
    ) {
        (Expr::Var(_, _), FieldSiteKind::Name, Implicit) => Ok(()),
        (Expr::FieldAccess(receiver, _, _), FieldSiteKind::Name, Implicit)
            if matches!(receiver.as_ref(), Expr::This) =>
        {
            Ok(())
        }
        (Expr::FieldAccess(_, _, _), FieldSiteKind::Field, Type | Package | Value)
            if selected.receiver_span().is_some() =>
        {
            Ok(())
        }
        (_, _, Super) => Err(Frontier::new(
            "jvm_field_super",
            "super field receiver lowering remains explicit frontier",
        )),
        _ => Err(field_frontier(
            "current field receiver shape disagrees with exact original qualifier role",
        )),
    }
}

pub(super) fn selected_field(
    input: &BodyInput<'_>,
    expr: &Expr,
) -> Result<Option<FieldPlan>, Frontier> {
    let origin = match expr {
        Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => origin,
        _ => return Ok(None),
    };
    let Some(site) = origin.original_site() else {
        return Ok(None);
    };
    let selection = if let Some(queries) = input.queries {
        queries.field_selection(input.unit, input.context, site)?
    } else {
        input.environment.field_selection(input.unit, input.context, site)?
    };
    let Some(selected) = selection
    else {
        return Ok(None);
    };
    // This new field tier consumes current logical FieldDecl types. The raw
    // parser alone cannot distinguish native String from a SOURCE shadow or
    // publish canonical generic qualification. Legacy own-field raw lowering
    // remains separate; a selected field needs the genuine prepared certificate.
    if input.provenance.is_none() {
        return Err(Frontier::new(
            "jvm_field_preparation",
            "selected field logical type requires canonical prepared-program provenance",
        ));
    }
    validate_body_provenance(input)?;
    if selected.context() != input.context
        || selected.caller_binary_owner()
            != input
                .owner
                .source_names
                .as_ref()
                .ok_or_else(|| field_frontier("current caller lacks Source identity"))?
                .binary
    {
        return Err(field_frontier(
            "selected original caller differs from current body owner/context",
        ));
    }
    check_receiver(expr, selected)?;
    if selected.is_volatile() {
        return Err(Frontier::new(
            "jvm_volatile_field",
            "JNI field access Java volatile ordering has not been established",
        ));
    }
    if selected.declared_erasure_descriptor() != selected.use_erasure_descriptor()
        || selected.declared_type() != selected.use_type()
            && !selected.can_view_as_declared_storage()
    {
        return Err(Frontier::new(
            "jvm_field_conversion",
            "field read lacks same-erasure declared-storage view; exact consumer checkcast/conversion remains required",
        ));
    }
    let (key, logical_type) = match selected.target_origin() {
        "SOURCE_DECLARED" => {
            let key = input.census.selected_source_field(selected)?;
            let ty = current_source_type(
                input.program,
                selected
                    .target_source_declaration()
                    .ok_or_else(|| field_frontier("Source field identity absent"))?,
            )?;
            (key, ty)
        }
        "CLASS" => {
            if selected.target_source_owner().is_some()
                || selected.target_source_declaration().is_some()
            {
                return Err(field_frontier(
                    "platform selection has conflicting Source provenance",
                ));
            }
            (
                FieldKey {
                    owner: ClassKey::platform(
                        selected.target_binary_owner(),
                        selected.target_module(),
                    ),
                    name: selected.name().into(),
                    descriptor: selected.declared_erasure_descriptor().into(),
                    is_static: selected.is_static(),
                    is_final: selected.is_final(),
                    is_volatile: false,
                    original: None,
                    constant: selected.constant_value().map(constant_value),
                },
                graph_type(selected.declared_type(), input.census)?,
            )
        }
        _ => {
            return Err(field_frontier(
                "selected Source field declaration is unpositioned",
            ))
        }
    };
    if !matches!(
        key.value_type()?,
        ValueType::Primitive(PrimitiveType::Int | PrimitiveType::Boolean | PrimitiveType::Char)
            | ValueType::Reference(_)
    ) {
        return Err(Frontier::new(
            "jvm_field_lane",
            "selected field lane is outside checked I/Z/C/reference runtime",
        ));
    }
    Ok(Some(FieldPlan {
        key,
        logical_type,
        receiver_role: selected.receiver_role(),
        original_site: site.clone(),
        receiver_span: selected.receiver_span(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constant_values_preserve_char_boolean_and_utf16_payloads() {
        assert_eq!(
            constant_value(&FieldConstantValue::Char(0xd800)),
            ConstantValue::Integer(0xd800)
        );
        assert_eq!(
            constant_value(&FieldConstantValue::Boolean(true)),
            ConstantValue::Integer(1)
        );
        assert_eq!(
            constant_value(&FieldConstantValue::String(vec![65, 0xd800, 66])),
            ConstantValue::String(vec![65, 0xd800, 66])
        );
        assert_eq!(
            constant_value(&FieldConstantValue::FloatBits(0x80000000)),
            ConstantValue::FloatBits(0x80000000)
        );
    }
}
