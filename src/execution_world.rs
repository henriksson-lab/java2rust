//! Physical reference-world selection, made before native AST preparation.
//! This is a projection plan only: it grants no JVM execution/member authority.
use crate::{
    java_ir::{JavaType, Program},
    slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ExecutionWorld {
    #[default]
    Native,
    Jvm,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldPlan {
    world: ExecutionWorld,
    raw_source_sha256: Vec<String>,
}
impl WorldPlan {
    /// Exact raw snapshots prevent selecting JVM after lossy native Optional /
    /// facade preparation. These syntax hashes are not original-Java authority.
    pub fn for_raw_units(
        world: ExecutionWorld,
        units: &[(&Program, &str)],
    ) -> Result<Self, String> {
        if world == ExecutionWorld::Native {
            return Ok(Self::default());
        }
        if units.is_empty() {
            return Err("JVM physical world needs a raw source census".into());
        }
        let mut hashes = Vec::new();
        for (program, source) in units {
            // Accept only one complete genuine raw parser image. JVM policy
            // stamps value origins; Native policy preserves legacy AST equality.
            // Neither image permits already-normalized or hybrid metadata.
            if crate::parser::parse_exact_original(source, program).is_none() {
                return Err(
                    "JVM world must be selected before native type/Optional preparation".into(),
                );
            }
            hashes.push(format!("{:x}", Sha256::digest(source.as_bytes())));
        }
        Ok(Self {
            world,
            raw_source_sha256: hashes,
        })
    }
    pub fn world(&self) -> ExecutionWorld {
        self.world
    }
    pub fn is_jvm(&self) -> bool {
        self.world == ExecutionWorld::Jvm
    }
    pub fn raw_source_sha256(&self) -> &[String] {
        &self.raw_source_sha256
    }
    /// Future JVM preparation entries must carry this same upfront choice.
    /// Optional<T> is an actual JVM object, never Nullable<T>'s payload.
    pub(crate) fn normalize_units(&self, units: &mut [&mut Program]) {
        if !self.is_jvm() {
            crate::resolve::normalize_native_optional_units(units);
        }
    }
    pub fn project_slot(&self, shape: &RustSlotShape) -> RustSlotShape {
        if !self.is_jvm() || !is_java_reference(&shape.java_ty) {
            return shape.clone();
        }
        let mut projected = shape.clone();
        projected.dispatch = DispatchShape::JvmReference;
        projected.ownership = OwnershipShape::Owned;
        projected.borrow_target = BorrowTarget::Carrier;
        projected.view = ViewShape::Native;
        projected.native_allocation = Default::default();
        projected.nested_native_allocations.clear();
        projected.nested_collection_views.clear();
        projected.erased_reference_storage = Default::default();
        projected
    }
}
pub(crate) fn is_java_reference(ty: &JavaType) -> bool {
    match ty {
        JavaType::Void | JavaType::Primitive(_) => false,
        JavaType::Nullable(inner) => is_java_reference(inner),
        _ => true,
    }
}
pub(crate) fn jvm_reference_rust_type() -> crate::rust_ir::RustType {
    crate::rust_ir::RustType::Option(Box::new(crate::rust_ir::RustType::Named(
        "java2rust_jvm::JavaRef<'world>".into(),
    )))
}
#[cfg(test)]
#[path = "execution_world_tests.rs"]
mod tests;
