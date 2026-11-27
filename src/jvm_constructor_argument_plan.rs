//! Exact original constructor-chain operand conversions and pre-initialization frames.
use super::*;
use crate::original_java_authority::{ConstructorEdgeKind, FieldReceiverRole};

#[derive(Debug)]
pub(super) struct ConstructorArgumentPlan {
    result: JavaType,
    conversion: CallArgumentConversion,
    declared_descriptor: String,
}
impl ConstructorArgumentPlan {
    pub(super) fn result_type(&self) -> &JavaType {
        &self.result
    }
    pub(super) fn declared_descriptor(&self) -> &str {
        &self.declared_descriptor
    }
    pub(super) fn conversion(&self) -> &CallArgumentConversion {
        &self.conversion
    }
}
fn fail(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_constructor_argument", detail)
}
fn transport_type(descriptor: &str) -> Result<JavaType, Frontier> {
    let physical = classfile::field_descriptor(descriptor)?;
    if !physical.supported() {
        return Err(fail("unsupported constructor argument ABI"));
    }
    match physical {
        ValueType::Primitive(value) => Ok(JavaType::Primitive(value)),
        ValueType::Reference(value) => {
            if let Some(inner) = value.strip_prefix('[') {
                // An array header is a reference even when its element has no scalar JNI lane.
                fn element(value: &str) -> Result<JavaType, Frontier> {
                    if let Some(inner) = value.strip_prefix('[') {
                        return Ok(JavaType::Array(Box::new(element(inner)?)));
                    }
                    match classfile::field_descriptor(value)? {
                        ValueType::Primitive(value) => Ok(JavaType::Primitive(value)),
                        ValueType::Reference(value) => named(&value),
                        _ => Err(fail("void constructor argument component")),
                    }
                }
                return Ok(JavaType::Array(Box::new(element(inner)?)));
            }
            named(&value)
        }
        _ => Err(fail("void constructor argument")),
    }
}
fn named(value: &str) -> Result<JavaType, Frontier> {
    let binary = value
        .strip_prefix('L')
        .and_then(|value| value.strip_suffix(';'))
        .ok_or_else(|| fail("invalid constructor argument reference descriptor"))?;
    Ok(if binary == "java/lang/String" {
        JavaType::String
    } else {
        JavaType::Named {
            name: binary.replace('/', "."),
            args: vec![],
        }
    })
}
pub(super) fn plan(input: &BodyInput<'_>) -> Result<Option<ConstructorArgumentPlan>, Frontier> {
    let BodyFragment::ConstructorArgument {
        constructor,
        chain_kind,
        argument_index,
        value,
    } = input.fragment
    else {
        return Ok(None);
    };
    let original_owner = owner_id(input.owner)?;
    let caller = constructor
        .original_type_context
        .as_ref()
        .and_then(|index| index.named_declaration_at(constructor.span, "constructor_declaration"))
        .filter(|id| id.is_direct_constructor_of(original_owner))
        .ok_or_else(|| fail("constructor argument has no original caller identity"))?;
    let kind = match chain_kind {
        ConstructorInvocationKind::This => ConstructorEdgeKind::This,
        ConstructorInvocationKind::Super => ConstructorEdgeKind::Super,
    };
    let receipt = if let Some(queries) = input.queries {
        queries.constructor_chain_argument(input.unit, caller, kind, argument_index)?
    } else {
        input
            .environment
            .constructor_chain_argument(input.unit, caller, kind, argument_index)?
    }
    .ok_or_else(|| fail("missing genuine original constructor argument adaptation"))?;
    if let Some(frontier) = receipt.frontier() {
        return Err(fail(frontier));
    }
    if !receipt.frame_readonly() {
        return Err(fail(
            "constructor parameter writes require a shared state frame",
        ));
    }
    let phases = crate::constructor_plan::constructor_phases(input.owner, constructor)
        .map_err(|error| fail(format!("{error:?}")))?;
    let crate::constructor_plan::ConstructorChainEntry::Explicit {
        kind: actual_kind,
        args,
        ..
    } = phases.chain
    else {
        return Err(fail("missing original explicit constructor chain"));
    };
    if actual_kind != chain_kind
        || args.len() != receipt.argument_count()
        || argument_index != receipt.argument_index()
        || receipt.chain_kind() != kind
        || !args
            .get(argument_index)
            .is_some_and(|actual| std::ptr::eq(actual, value))
        || receipt.caller() != caller
        || receipt.target().caller_owner() != owner_id(input.owner)?
    {
        return Err(fail(
            "constructor argument differs from exact original caller/index/frame",
        ));
    }
    let declared = classfile::method_descriptor(receipt.declared_erasure_descriptor())?;
    if declared.result() != &ValueType::Void || declared.parameters().len() != args.len() {
        return Err(fail(
            "constructor varargs/hidden argument transport requires a separate plan",
        ));
    }
    let expected = &declared.parameters()[argument_index];
    let conversion = receipt
        .conversion()
        .ok_or_else(|| fail("missing constructor argument conversion"))?;
    if conversion.argument_index() != argument_index {
        return Err(fail("constructor argument conversion index differs"));
    }
    let conversion = plan_argument_conversion(conversion, expected)?;
    let result = transport_type(receipt.formal_descriptor())?;
    Ok(Some(ConstructorArgumentPlan {
        result,
        conversion,
        declared_descriptor: receipt.declared_erasure_descriptor().into(),
    }))
}
/// Static members and genuine other-object receivers remain legal. No operation
/// may consult the instance that Java has not initialized or exposed yet.
pub(super) fn check_receiver(route: &Route) -> Result<(), Frontier> {
    let uninitialized = match route {
        Route::Planned(Operation::This) => true,
        Route::Planned(Operation::Field(field)) => !field.is_static(),
        Route::Planned(Operation::SelectedField(field)) => {
            !field.key().is_static()
                && matches!(
                    field.receiver_role(),
                    FieldReceiverRole::Implicit | FieldReceiverRole::Super
                )
        }
        Route::Planned(Operation::Call(call)) => {
            call.member().mode() != InvocationMode::Static
                && matches!(
                    call.receiver_role(),
                    ReceiverRole::None | ReceiverRole::Super
                )
        }
        _ => false,
    };
    if uninitialized {
        Err(fail(
            "pre-this argument requires the uninitialized current receiver",
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn invocation(mode: InvocationMode, receiver_role: ReceiverRole) -> Route {
        let value = ValueType::Primitive(PrimitiveType::Int);
        Route::Planned(Operation::Call(CallPlan {
            member: MemberKey {
                owner: ClassKey::platform("java.lang.Integer", "java.base"),
                name: "intValue".into(),
                descriptor: "()I".into(),
                mode,
                source_declaration: None,
                public_interface: None,
                source_reference: None,
            },
            receiver_role,
            parameters: vec![],
            result: value.clone(),
            raw_result: value,
            reference_helpers: vec![],
            completed_string: false,
            conversions: vec![],
            expanded: None,
        }))
    }
    #[test]
    fn pre_this_frame_rejects_explicit_implicit_and_super_instance_dependencies() {
        assert!(check_receiver(&Route::Planned(Operation::This)).is_err());
        for role in [ReceiverRole::None, ReceiverRole::Super] {
            assert!(check_receiver(&invocation(InvocationMode::Virtual, role)).is_err());
        }
        // These are policy inputs, not original invocation receipts or grants.
        assert!(
            check_receiver(&invocation(
                InvocationMode::Virtual,
                ReceiverRole::Expression
            ))
            .is_ok()
        );
        assert!(check_receiver(&invocation(InvocationMode::Static, ReceiverRole::None)).is_ok());
        assert!(check_receiver(&invocation(InvocationMode::Static, ReceiverRole::Type)).is_ok());
    }
    #[test]
    fn constructor_argument_transport_preserves_array_reference_and_scalar_families() {
        assert_eq!(
            transport_type("Ljava/lang/String;").unwrap(),
            JavaType::String
        );
        assert_eq!(
            transport_type("[D").unwrap(),
            JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Double)))
        );
        assert_eq!(
            transport_type("[[Ljava/lang/String;").unwrap(),
            JavaType::Array(Box::new(JavaType::Array(Box::new(JavaType::String))))
        );
        assert_eq!(
            transport_type("Z").unwrap(),
            JavaType::Primitive(PrimitiveType::Boolean)
        );
        for unsupported in ["V", "D", "F", "J", "Ljava/lang/String", "[[V"] {
            assert!(transport_type(unsupported).is_err(), "{unsupported}");
        }
    }
}
