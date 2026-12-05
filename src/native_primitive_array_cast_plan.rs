//! The selected native primitive-array cast operation, shared by effect
//! planning and emission. This is separate from generic slot coercion: a
//! missing nominal Vec target there cannot make this checked operation total.
use crate::{
    facts::FactSet,
    java_ir::JavaType,
    representation::RepresentationPlan,
    slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativePrimitiveArrayCastPlan {
    descriptor: &'static str,
    owner: RustSlotShape,
    produced: RustSlotShape,
}

impl NativePrimitiveArrayCastPlan {
    pub(crate) fn select(
        actual: &RustSlotShape,
        target: &JavaType,
        facts: &FactSet,
        representations: &RepresentationPlan,
    ) -> Option<Self> {
        if representations.world_plan().is_jvm() {
            return None;
        }
        // This is the original source cast target, not a receiving slot's
        // nullable transport or a genuine Optional/reference-array schema.
        let JavaType::Array(element) = target else {
            return None;
        };
        if !matches!(element.as_ref(), JavaType::Primitive(_)) {
            return None;
        }
        let placement = representations.canonical_native_primitive_array_allocation(target)?;
        let descriptor = crate::native_primitive_array_policy::descriptor(target)?;
        if !representations.canonical_native_primitive_array_descriptor(descriptor)
            || !crate::effective_facts::EffectiveFacts::new(facts)
                .native_erased_object_carrier(&actual.java_ty)
        {
            return None;
        }
        let mut owner =
            crate::shape_projection::storage_shape_for_java_type(representations, target.clone());
        owner.native_allocation = placement;
        owner.ownership = OwnershipShape::Owned;
        owner.borrow_target = BorrowTarget::Carrier;
        owner.view = ViewShape::Native;
        owner.dispatch = DispatchShape::Concrete;
        let mut produced = owner.clone();
        produced.java_ty = crate::types::optional_java_type(target.clone());
        Some(Self {
            descriptor,
            owner,
            produced,
        })
    }

    pub(crate) fn descriptor(&self) -> &str {
        self.descriptor
    }

    pub(crate) fn owner(&self) -> &RustSlotShape {
        &self.owner
    }

    pub(crate) fn produced(&self) -> &RustSlotShape {
        &self.produced
    }
}

#[cfg(test)]
mod contracts {
    use super::*;

    const CAST_PACKET: &str = r#"
        class Host {
            static boolean[] booleans(Object value) { return (boolean[]) value; }
            static byte[] bytes(Object value) { return (byte[]) value; }
            static short[] shorts(Object value) { return (short[]) value; }
            static char[] chars(Object value) { return (char[]) value; }
            static int[] ints(Object value) { return (int[]) value; }
            static long[] longs(Object value) { return (long[]) value; }
            static float[] floats(Object value) { return (float[]) value; }
            static double[] doubles(Object value) { return (double[]) value; }
        }
    "#;

    fn representations(source: &str) -> (RepresentationPlan, FactSet) {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        (
            crate::representation::plan_representations(&resolved.program, &resolved.facts),
            resolved.facts,
        )
    }

    fn object(nullable: bool, qualified: bool) -> RustSlotShape {
        let ty = crate::parser::parse_type(if qualified {
            "java.lang.Object"
        } else {
            "Object"
        });
        RustSlotShape::for_storage(if nullable {
            crate::types::optional_java_type(ty)
        } else {
            ty
        })
    }

    #[test]
    fn original_cast_packet_selects_all_eight_checked_owner_and_nullable_result_contracts() {
        let (representations, facts) = representations(CAST_PACKET);
        for (target, descriptor) in [
            ("boolean[]", "[Z"),
            ("byte[]", "[B"),
            ("short[]", "[S"),
            ("char[]", "[C"),
            ("int[]", "[I"),
            ("long[]", "[J"),
            ("float[]", "[F"),
            ("double[]", "[D"),
        ] {
            let target = crate::parser::parse_type(target);
            for nullable in [false, true] {
                for qualified in [false, true] {
                    let plan = NativePrimitiveArrayCastPlan::select(
                        &object(nullable, qualified),
                        &target,
                        &facts,
                        &representations,
                    )
                    .expect("actual source cast selected its canonical array class");
                    assert_eq!(plan.descriptor(), descriptor);
                    let mut expected = crate::shape_projection::storage_shape_for_java_type(
                        &representations,
                        target.clone(),
                    );
                    expected.native_allocation =
                        crate::storage_strategy::StoragePlacement::new(true, true, true);
                    expected.ownership = OwnershipShape::Owned;
                    expected.borrow_target = BorrowTarget::Carrier;
                    expected.view = ViewShape::Native;
                    expected.dispatch = DispatchShape::Concrete;
                    assert_eq!(plan.owner(), &expected);
                    expected.java_ty = crate::types::optional_java_type(target.clone());
                    assert_eq!(plan.produced(), &expected);
                }
            }
        }
    }

    #[test]
    fn declaration_only_arrays_and_jvm_layout_never_select_the_native_operation() {
        let target = crate::parser::parse_type("byte[]");
        let (plain, plain_facts) =
            representations("class Host { byte[] identity(byte[] value) { return value; } }");
        assert!(
            plain
                .canonical_native_primitive_array_allocation(&target)
                .is_none()
        );
        assert!(
            NativePrimitiveArrayCastPlan::select(
                &object(true, false),
                &target,
                &plain_facts,
                &plain
            )
            .is_none()
        );
        let (native, facts) = representations(CAST_PACKET);
        let raw = crate::parser::parse_java_source(CAST_PACKET);
        let world = crate::execution_world::WorldPlan::for_raw_units(
            crate::execution_world::ExecutionWorld::Jvm,
            &[(&raw.program, CAST_PACKET)],
        )
        .expect("world selected on its actual raw source packet");
        let jvm = native.with_world_plan(world);
        assert!(
            NativePrimitiveArrayCastPlan::select(&object(false, true), &target, &facts, &jvm)
                .is_none()
        );
    }

    #[test]
    fn source_object_foreign_operands_and_other_cast_families_do_not_borrow_the_operation() {
        let (representations, facts) = representations(CAST_PACKET);
        let target = crate::parser::parse_type("byte[]");
        for operand in [
            "foreign.Object",
            "byte[]",
            "char[]",
            "String",
            "int",
            "java.util.Optional<Object>",
        ] {
            let actual = RustSlotShape::for_storage(crate::parser::parse_type(operand));
            assert!(
                NativePrimitiveArrayCastPlan::select(&actual, &target, &facts, &representations)
                    .is_none(),
                "operand {operand}"
            );
        }
        for target in [
            "Object[]",
            "String[]",
            "byte[][]",
            "T[]",
            "int",
            "void",
            "java.util.Optional<byte[]>",
        ] {
            let target = crate::parser::parse_type(target);
            assert!(
                NativePrimitiveArrayCastPlan::select(
                    &object(true, false),
                    &target,
                    &facts,
                    &representations
                )
                .is_none(),
                "target {target:?}"
            );
        }
        let nullable_target = crate::types::optional_java_type(target.clone());
        assert!(
            NativePrimitiveArrayCastPlan::select(
                &object(true, false),
                &nullable_target,
                &facts,
                &representations
            )
            .is_none()
        );
        // Keep the real canonical cast descriptor, then revoke only native
        // Object authority with an actual parsed SOURCE declaration.
        let parsed = crate::parser::parse_java_source("class Object {}");
        let mut shadowed = facts;
        shadowed.extend_from(crate::resolve::declaration_facts_from_program(
            &parsed.program,
        ));
        assert!(
            representations
                .canonical_native_primitive_array_allocation(&target)
                .is_some()
        );
        assert!(
            NativePrimitiveArrayCastPlan::select(
                &object(true, false),
                &target,
                &shadowed,
                &representations
            )
            .is_none()
        );
    }
}
