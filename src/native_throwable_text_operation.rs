//! Finite native Throwable text operations. Logical selection and physical
//! execution remain separate: a slot name alone grants neither native ownership
//! nor a SOURCE executable endpoint.
use crate::facts::NullabilityState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeThrowableTextSlot {
    ToString,
    GetLocalizedMessage,
    GetMessage,
}
impl NativeThrowableTextSlot {
    pub(crate) fn from_java_name(name: &str) -> Option<Self> {
        match name {
            "toString" => Some(Self::ToString),
            "getLocalizedMessage" => Some(Self::GetLocalizedMessage),
            "getMessage" => Some(Self::GetMessage),
            _ => None,
        }
    }
    pub(crate) fn java_name(self) -> &'static str {
        match self {
            Self::ToString => "toString",
            Self::GetLocalizedMessage => "getLocalizedMessage",
            Self::GetMessage => "getMessage",
        }
    }
    pub(crate) fn rust_name(self) -> &'static str {
        match self {
            Self::ToString => "to_string",
            Self::GetLocalizedMessage => "get_localized_message",
            Self::GetMessage => "get_message",
        }
    }
    pub(crate) fn checked_helper(self, lexical_native_body: bool) -> &'static str {
        match (self, lexical_native_body) {
            (Self::ToString, false) => "to_string_result",
            (Self::GetLocalizedMessage, false) => "get_localized_message_result",
            (Self::GetMessage, false) => "get_message_result",
            (Self::ToString, true) => "base_to_string_result",
            (Self::GetLocalizedMessage, true) => "base_get_localized_message_result",
            (Self::GetMessage, true) => "base_get_message_result",
        }
    }
    pub(crate) fn result_nullability(self, lexical_native_body: bool) -> NullabilityState {
        if self == Self::ToString && lexical_native_body {
            NullabilityState::DefinitelyNonNull
        } else {
            // Every virtual slot can invoke a known SOURCE method returning
            // null. The native message getters themselves are nullable too.
            NullabilityState::MaybeNull
        }
    }
    pub(crate) fn default_native_backend(self, facts: &crate::facts::FactSet) -> bool {
        crate::native_operation_backend::default_owner("java.lang.Throwable", facts)
            && crate::native_operation_backend::default_member(
                "java.lang.Throwable",
                self.java_name(),
                0,
                &[],
                facts,
            )
            && crate::native_jdk_string::owner(
                &crate::java_ir::JavaType::Named {
                    name: "java.lang.String".into(),
                    args: vec![],
                },
                &crate::effective_facts::EffectiveFacts::new(facts),
            )
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_body_and_virtual_slot_have_distinct_nullability_and_dispatch() {
        for (name, slot) in [
            ("toString", NativeThrowableTextSlot::ToString),
            (
                "getLocalizedMessage",
                NativeThrowableTextSlot::GetLocalizedMessage,
            ),
            ("getMessage", NativeThrowableTextSlot::GetMessage),
        ] {
            assert_eq!(NativeThrowableTextSlot::from_java_name(name), Some(slot));
            assert_eq!(slot.java_name(), name);
            assert_eq!(slot.result_nullability(false), NullabilityState::MaybeNull);
            assert_ne!(slot.checked_helper(false), slot.checked_helper(true));
            assert!(slot.checked_helper(true).starts_with("base_"));
        }
        assert_eq!(
            NativeThrowableTextSlot::ToString.result_nullability(true),
            NullabilityState::DefinitelyNonNull
        );
        assert_eq!(
            NativeThrowableTextSlot::GetLocalizedMessage.result_nullability(true),
            NullabilityState::MaybeNull
        );
        assert_eq!(
            NativeThrowableTextSlot::GetMessage.result_nullability(true),
            NullabilityState::MaybeNull
        );
        for ordinary in ["to_string", "get_message", "getMessage1", "GETMESSAGE"] {
            assert_eq!(NativeThrowableTextSlot::from_java_name(ordinary), None);
        }
    }
}

/// Conservative storage demand only. Executable lowering independently joins
/// the original selected declaration, current body and actual owning endpoint.
pub(crate) fn current_receiver_needs_owner(
    expr: &crate::java_ir::Expr,
    facts: &crate::facts::FactSet,
) -> bool {
    matches!(expr, crate::java_ir::Expr::Call { receiver, .. }
        if matches!(receiver.as_deref(), None | Some(crate::java_ir::Expr::This | crate::java_ir::Expr::Super)))
        && crate::resolve::resolved_native_throwable_text_operation(expr, facts).is_some()
}
