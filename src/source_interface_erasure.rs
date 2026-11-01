//! Positive typed-interface erasure. This does not prove negative membership.
//! Scratch implementation; requires the published nongeneric capability catalog.
use crate::facts::FactSet;
use crate::rust_ir::{RustExpr, RustExprShape, RustStmt, RustType};
use crate::slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, RustSlotShape};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InterfaceHeaderCopy {
    Boxed,
    Reference { rust_type: String },
}
impl InterfaceHeaderCopy {
    fn expression(&self, value: &str) -> String {
        match self {
            Self::Boxed => format!("({value}).clone_box()"),
            Self::Reference { rust_type } => {
                format!("<{rust_type} as std::clone::Clone>::clone(&({value}))")
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterfaceParentCapture {
    pub rust_type: String,
    pub adapter_function: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInterfaceErasurePlan {
    pub owned_rust_type: String,
    pub copy: InterfaceHeaderCopy,
    pub parents: Vec<InterfaceParentCapture>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TypedInterfaceErasure {
    NotApplicable,
    Admitted(SourceInterfaceErasurePlan),
}

/// Outer Nullable is handled by the ordinary optional conversion planner.
/// A published entry proves declaration arity; args=[] alone is NOT proof.
pub(crate) fn plan(
    actual: &RustSlotShape,
    target: &RustSlotShape,
    facts: &FactSet,
) -> TypedInterfaceErasure {
    use TypedInterfaceErasure::*;
    if target.dispatch != DispatchShape::ErasedObject
        || target.ownership != OwnershipShape::Owned
        || actual.optional_element_type().is_some()
    {
        return NotApplicable;
    }
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = BorrowTarget::Carrier;
    if let DispatchShape::DynTrait { trait_name } = &owned.dispatch {
        owned.dispatch = DispatchShape::BoxedDynTrait {
            trait_name: trait_name.clone(),
        };
    }
    if !matches!(
        owned.dispatch,
        DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { .. }
    ) {
        return NotApplicable;
    }
    let Some(catalog) = crate::source_interface_projection::selected_capability_plan(&owned, facts)
    else {
        // The old erasure remains available, but does not invent a capability.
        return NotApplicable;
    };
    if actual.native_allocation.sync()
        || target.native_allocation.sync()
        || matches!(
            owned.dispatch,
            DispatchShape::ReferenceDynTrait { sync: true, .. }
        )
    {
        return NotApplicable; // positive-only slice has no Sync attachment proof
    }
    if catalog.canonical_copy_contract.is_none() {
        return NotApplicable; // typed source-interface lacks finalized canonical header-copy proof
    }
    if !catalog.parents_complete {
        return NotApplicable; // typed source-interface capability lacks a proven parent adapter
    }
    let copy = match &owned.dispatch {
        DispatchShape::BoxedDynTrait { .. } => InterfaceHeaderCopy::Boxed,
        DispatchShape::ReferenceDynTrait { .. } => InterfaceHeaderCopy::Reference {
            rust_type: catalog.owned_rust_type.clone(),
        },
        _ => unreachable!(),
    };
    let mut parents = Vec::new();
    for parent in &catalog.parents {
        let Some(parent_catalog) =
            crate::source_interface_projection::selected_capability_plan(&parent.target, facts)
        else {
            return NotApplicable; // typed source-interface ancestor has no published physical owner
        };
        if parent_catalog.canonical_copy_contract.is_none() {
            return NotApplicable; // typed source-interface parent lacks canonical header-copy proof
        }
        // The registered adapter currently returns an owned boxed parent.
        if !matches!(parent.target.dispatch, DispatchShape::BoxedDynTrait { .. }) {
            return NotApplicable; // typed source-interface ancestor needs a reference-wrapper adapter
        }
        parents.push(InterfaceParentCapture {
            rust_type: parent_catalog.owned_rust_type.clone(),
            adapter_function: parent.adapter_function.clone(),
        });
    }
    Admitted(SourceInterfaceErasurePlan {
        owned_rust_type: catalog.owned_rust_type.clone(),
        copy,
        parents,
    })
}

/// Every fresh binding is scoped inside this expression. Input evaluation and
/// original clone_any happen once, before any factory can escape. Factories
/// capture canonical typed headers, never the newly constructed erased header.
/// String construction here represents a fixed compiler template; no Java text
/// is used as an admission proof or parsed to discover effects.
pub(crate) fn emit(expr: RustExpr, plan: &SourceInterfaceErasurePlan) -> RustExpr {
    let propagated = crate::coercion::expr_is_result_propagated(&expr);
    let recovered = crate::coercion::rust_expr_is_result_panic_recovered(&expr);
    // Keep the input AST structured: Try/operand effects remain inspectable.
    let source = match &plan.copy {
        InterfaceHeaderCopy::Boxed => RustExpr::MethodCall {
            receiver: Box::new(RustExpr::Grouped(Box::new(expr))),
            method: "clone_box".into(),
            args: vec![],
        },
        InterfaceHeaderCopy::Reference { rust_type } => RustExpr::Call {
            function: Box::new(RustExpr::Raw(format!(
                "<{rust_type} as std::clone::Clone>::clone"
            ))),
            args: vec![RustExpr::Unary {
                op: "&".into(),
                expr: Box::new(RustExpr::Grouped(Box::new(expr))),
            }],
        },
    };
    let source_binding = RustStmt::Let {
        mutable: false,
        name: "__java_cap_source".into(),
        ty: Some(RustType::Named(plan.owned_rust_type.clone())),
        value: Some(source),
    };
    let mut body = "{ let mut __java_cap_header = JavaErasedValue::from_boxed_object(__java_cap_source.clone_any()); ".to_string();
    for (index, parent) in plan.parents.iter().enumerate() {
        let adapter = parent.adapter_function.join("::");
        let copy = plan.copy.expression("__java_cap_source");
        body.push_str(&format!(
            "let __java_cap_parent_{index}: {} = {adapter}({copy}); __java_cap_header = __java_cap_header.with_source_interface_projection::<{}, _>(move || __java_cap_parent_{index}.clone_box()); ",
            parent.rust_type, parent.rust_type,
        ));
    }
    let copy = plan.copy.expression("__java_cap_source");
    body.push_str(&format!(
        "Box::new(__java_cap_header.with_source_interface_projection::<{}, _>(move || {})) as Box<dyn std::any::Any> }}",
        plan.owned_rust_type, copy,
    ));
    let value = RustExpr::Block {
        stmts: vec![source_binding],
        tail: Some(Box::new(RustExpr::Raw(body))),
    };
    if propagated {
        RustExpr::shaped(RustExprShape::ResultPropagated, value)
    } else if recovered {
        RustExpr::shaped(RustExprShape::ResultPanicRecovered, value)
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> SourceInterfaceErasurePlan {
        SourceInterfaceErasurePlan {
            owned_rust_type: "Box<dyn Child>".into(),
            copy: InterfaceHeaderCopy::Boxed,
            parents: vec![InterfaceParentCapture {
                rust_type: "Box<dyn Parent>".into(),
                adapter_function: vec![
                    "std".into(),
                    "convert".into(),
                    "Into::<Box<dyn Parent>>".into(),
                    "into".into(),
                ],
            }],
        }
    }
    #[test]
    fn typed_interface_erasure_evaluates_once_and_captures_original_views() {
        let output = crate::emit::emit_expr(&emit(RustExpr::Raw("produce()?".into()), &plan()));
        assert_eq!(output.matches("produce()").count(), 1);
        assert_eq!(output.matches(".clone_any()").count(), 1);
        assert!(output.contains("Into::<Box<dyn Parent>>::into"));
        assert!(output.contains("move || __java_cap_parent_0.clone_box()"));
        assert!(output.contains("move || (__java_cap_source).clone_box()"));
        assert!(!output.contains("move || __java_cap_header"));
    }
    #[test]
    fn typed_interface_erasure_preserves_terminal_result_discharge_only() {
        for marker in [
            RustExprShape::ResultPropagated,
            RustExprShape::ResultPanicRecovered,
        ] {
            let expr = RustExpr::shaped(marker, RustExpr::Raw("produce()".into()));
            assert_eq!(emit(expr, &plan()).recorded_shape(), Some(marker));
        }
        assert_eq!(
            emit(RustExpr::Raw("produce()?".into()), &plan()).recorded_shape(),
            None
        );
    }
    #[test]
    fn typed_interface_erasure_keeps_operand_try_in_structured_initializer() {
        let original = RustExpr::Try(Box::new(RustExpr::Call {
            function: Box::new(RustExpr::Var("produce".into())),
            args: vec![],
        }));
        let result = emit(original, &plan());
        let RustExpr::Block { stmts, .. } = result else {
            panic!("unmarked input yields structured block")
        };
        let RustStmt::Let {
            value: Some(RustExpr::MethodCall {
                receiver, method, ..
            }),
            ..
        } = &stmts[0]
        else {
            panic!("source is staged by canonical clone_box")
        };
        assert_eq!(method, "clone_box");
        assert!(
            matches!(receiver.as_ref(),RustExpr::Grouped(inner) if matches!(inner.as_ref(),RustExpr::Try(_)))
        );
    }
    #[test]
    fn typed_interface_erasure_reference_copy_names_the_owned_wrapper() {
        let reference = SourceInterfaceErasurePlan {
            owned_rust_type: "__JavaReferenceProvider".into(),
            copy: InterfaceHeaderCopy::Reference {
                rust_type: "__JavaReferenceProvider".into(),
            },
            parents: vec![],
        };
        let output = crate::emit::emit_expr(&emit(RustExpr::Var("borrowed".into()), &reference));
        assert!(
            output.contains("<__JavaReferenceProvider as std::clone::Clone>::clone(&(borrowed))")
        );
        assert_eq!(output.matches("borrowed").count(), 1);
    }
    // Positive/stale-publication/missing-copy/ancestry admission is tested by
    // source_interface_projection's REAL publish pipeline and whole-source
    // compiler-producer emission contracts. Never manufacture a plan Vec or
    // digest string here: neither proves PublishedSourceInterfaceContext.
}
