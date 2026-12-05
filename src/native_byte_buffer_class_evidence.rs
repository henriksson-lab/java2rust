//! Positive runtime class evidence for the selected native ByteBuffer carrier.
//! This grants neither an original-reference provider nor class loading,
//! initialization, identity, equality/hash or complete ancestry authority.
use crate::effective_facts::EffectiveFacts;
use crate::facts::{
    CallableKind, FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness,
};
use crate::java_ir::JavaType;

const OWNER: &str = "java.nio.ByteBuffer";

pub(crate) fn selected(facts: &FactSet) -> bool {
    let java = JavaType::Named {
        name: OWNER.into(),
        args: Vec::new(),
    };
    if !crate::native_operation_backend::default_owner(OWNER, facts)
        || !EffectiveFacts::new(facts).native_shared_reference_carrier(&java)
        || !crate::native_operation_backend::default_member(OWNER, "remaining", 0, &[], facts)
    {
        return false;
    }
    // The broad native clone list alone cannot certify this concrete carrier.
    // Replay a current executable builtin declaration. Qualified lookup can
    // select its imported family row; only that exact owner alias is allowed.
    let Some(abi) = facts.facade_abi_for_external_call(OWNER, "remaining", 0, &[]) else {
        return false;
    };
    abi.provenance == FactProvenance::BuiltinExternalModel
        && matches!(abi.key.owner_type(), OWNER | "ByteBuffer")
        && abi.key.kind() == CallableKind::Method
        && matches!(
            abi.key.staticness(),
            Staticness::Instance | Staticness::Unknown
        )
        && abi.key.member_name() == "remaining"
        && abi.key.params().is_empty()
        && abi.rust_path == "JavaNioByteBuffer::remaining"
        && abi.receiver == ReceiverAbi::BorrowedSelf
        && abi.args.is_empty()
        && abi.return_slot == FacadeSlot::Owned
        && abi.result == ResultAbi::Plain
        && abi.borrow_source.is_none()
        && abi.borrowed_return_recovery.is_none()
}

/// The platform recipe, not class support by itself, defines JavaNioByteBuffer.
/// Reading its actual native state identifies one of its four concrete JDK
/// classes without invoking Java/user operations or claiming reference identity.
pub(crate) fn downcast_support(facts: &FactSet, platform_runtime: bool) -> String {
    if !platform_runtime || !selected(facts) {
        return String::new();
    }
    r#"
    if let Some(value) = value.downcast_ref::<JavaNioByteBuffer>() {
        return Some(JavaClass::<()>::literal(value.runtime_class_name()));
    }
"#
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builtin() -> FactSet {
        crate::stdlib::rust_stdlib_signature_facts()
    }

    #[test]
    fn current_native_buffer_class_read_requires_the_actual_platform_recipe() {
        let facts = builtin();
        assert!(selected(&facts));
        let text = downcast_support(&facts, true);
        assert!(text.contains("downcast_ref::<JavaNioByteBuffer>()"));
        assert!(text.contains("JavaClass::<()>::literal(value.runtime_class_name())"));
        assert!(
            !text.contains("from_native_reference")
                && !text.contains("java_provider_runtime_class")
        );
        assert!(
            downcast_support(&facts, false).is_empty(),
            "standalone/Number-only support must not reference an undefined platform carrier"
        );
    }

    #[test]
    fn buffer_class_read_refuses_missing_or_nonexecutable_abi_authority() {
        assert!(!selected(&FactSet::default()));
        let facts = builtin();
        let mut missing = facts.clone();
        missing.facade_abi_facts.retain(|row| {
            !matches!(row.key.owner_type(), OWNER | "ByteBuffer")
                || row.key.member_name() != "remaining"
        });
        assert!(!selected(&missing));
        for receiver in [
            ReceiverAbi::FreeFunction,
            ReceiverAbi::AssociatedFunction,
            ReceiverAbi::OwnedSelf,
        ] {
            let mut changed = facts.clone();
            for row in changed.facade_abi_facts.iter_mut().filter(|row| {
                matches!(row.key.owner_type(), OWNER | "ByteBuffer")
                    && row.key.member_name() == "remaining"
            }) {
                row.receiver = receiver;
            }
            assert!(
                !selected(&changed),
                "an unrelated Rust receiver ABI is not native class evidence: {receiver:?}"
            );
        }
        let mut changed = facts;
        for row in changed.facade_abi_facts.iter_mut().filter(|row| {
            matches!(row.key.owner_type(), OWNER | "ByteBuffer")
                && row.key.member_name() == "remaining"
        }) {
            row.result = ResultAbi::OptionWrapped;
        }
        assert!(!selected(&changed));
    }

    #[test]
    fn buffer_class_read_refuses_source_and_selected_foreign_backends() {
        let facts = builtin();
        let parsed = crate::parser::parse_java_source("package java.nio; class ByteBuffer {}");
        let mut source = facts.clone();
        source.extend_from(crate::resolve::declaration_facts_from_program(
            &parsed.program,
        ));
        assert!(!selected(&source));
        assert!(downcast_support(&source, true).is_empty());
        // The shared default-owner veto is deliberately conservative about
        // imported family aliases. This evidence helper must not bypass it
        // merely because the requested spelling is qualified.
        let short = crate::parser::parse_java_source("class ByteBuffer {}");
        let mut source_short = facts.clone();
        source_short.extend_from(crate::resolve::declaration_facts_from_program(
            &short.program,
        ));
        assert!(!crate::native_operation_backend::default_owner(
            OWNER,
            &source_short
        ));
        assert!(!selected(&source_short));
        for spelling in ["SelectedBuffer", "JavaNioByteBuffer"] {
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: OWNER.into(),
                    rust_type_name: spelling.into(),
                    reference_identity_method: None,
                    provenance: FactProvenance::UserOverride,
                },
            );
            assert!(
                !selected(&changed),
                "same Rust spelling is still a selected backend: {spelling}"
            );
            assert!(downcast_support(&changed, true).is_empty());
        }
        let mut changed = facts.clone();
        let mut replacement = changed
            .facade_abi_for_external_call(OWNER, "remaining", 0, &[])
            .unwrap()
            .clone();
        replacement.provenance = FactProvenance::UserOverride;
        changed.facade_abi_facts.push(replacement);
        assert!(
            !selected(&changed),
            "a same-path selected member is not builtin authority"
        );
        assert!(downcast_support(&changed, true).is_empty());
    }
}
