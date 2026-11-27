use super::*;
#[test]
fn explicit_operator_helpers_require_catalog_kind_and_exact_static_abi() {
    for kind in [HelperOperation::CheckCast, HelperOperation::InstanceOf] {
        assert!(
            validate_operator_helper_abi(InvocationMode::Static, kind.descriptor(), kind).is_ok()
        );
        for mode in [
            InvocationMode::Virtual,
            InvocationMode::Special,
            InvocationMode::Interface,
            InvocationMode::Constructor,
        ] {
            assert!(validate_operator_helper_abi(mode, kind.descriptor(), kind).is_err());
        }
    }
    assert!(
        validate_operator_helper_abi(
            InvocationMode::Static,
            HelperOperation::CheckCast.descriptor(),
            HelperOperation::InstanceOf
        )
        .is_err()
    );
    assert!(
        validate_operator_helper_abi(
            InvocationMode::Static,
            HelperOperation::InstanceOf.descriptor(),
            HelperOperation::CheckCast
        )
        .is_err()
    );
    assert!(
        validate_result_helper_abi(
            InvocationMode::Static,
            HelperOperation::InstanceOf.descriptor()
        )
        .is_err(),
        "result-use completion remains cast-only"
    );
}
