//! Primitive conditional typing before overload selection and physical lowering.
//! This is Java arithmetic syntax, not an original-member/execution capability.
use crate::java_ir::{Expr, JavaType, Literal, PrimitiveType, UnaryOp};
use crate::source_constant_values::{ConstantScope, ConstantValue, fold_constant_expr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PrimitiveConditionalPlan {
    result: PrimitiveType,
    yes: PrimitiveType,
    no: PrimitiveType,
}
impl PrimitiveConditionalPlan {
    pub(crate) fn result(&self) -> PrimitiveType {
        self.result
    }
    pub(crate) fn then_type(&self) -> PrimitiveType {
        self.yes
    }
    pub(crate) fn else_type(&self) -> PrimitiveType {
        self.no
    }
}

// The existing value folder selects only one conditional arm. It is not a
// proof that all expressions in that conditional are constant expressions.
// Check every child (including both dead/live arms) and its fold independently;
// names, calls, updates and reference operations never supply constant authority.
// This intentionally proves only a closed subset: named constants and a
// conditional with a nonfoldable dead subexpression (for example 1 / 0) do
// not receive int-constant narrowing here, even if javac can establish the
// complete conditional's constant value. They retain numeric promotion.
fn closed_constant(expr: &Expr, scope: &ConstantScope) -> Option<ConstantValue> {
    match expr {
        Expr::Literal(
            Literal::Bool(_)
            | Literal::Int(_)
            | Literal::Long(_)
            | Literal::Float(_)
            | Literal::Double(_)
            | Literal::Char(_)
            | Literal::CharUtf16(_),
        ) => {}
        Expr::Unary {
            op: UnaryOp::Pos | UnaryOp::Neg | UnaryOp::BitNot | UnaryOp::Not,
            expr,
        } => {
            closed_constant(expr, scope)?;
        }
        Expr::Binary { op, left, right } if !op.is_assignment() => {
            closed_constant(left, scope)?;
            closed_constant(right, scope)?;
        }
        Expr::Cast {
            ty: JavaType::Primitive(_),
            expr,
            ..
        } => {
            closed_constant(expr, scope)?;
        }
        Expr::Ternary {
            condition,
            then_expr,
            else_expr,
            ..
        } => {
            closed_constant(condition, scope)?;
            closed_constant(then_expr, scope)?;
            closed_constant(else_expr, scope)?;
        }
        _ => return None,
    }
    fold_constant_expr(expr, scope)
}
fn int_constant_fits(expr: &Expr, target: PrimitiveType) -> bool {
    let Some(ConstantValue::Int(value)) = closed_constant(expr, &ConstantScope::new()) else {
        return false;
    };
    match target {
        PrimitiveType::Byte => i8::try_from(value).is_ok(),
        PrimitiveType::Short => i16::try_from(value).is_ok(),
        PrimitiveType::Char => u16::try_from(value).is_ok(),
        _ => false,
    }
}

/// JLS primitive conditional identity, B/S special case, and representable
/// closed int-constant narrowing precede ordinary binary numeric promotion.
/// Unsupported named constants remain outside this syntax-only proof.
pub(crate) fn plan(
    yes_expr: &Expr,
    yes: PrimitiveType,
    no_expr: &Expr,
    no: PrimitiveType,
) -> Option<PrimitiveConditionalPlan> {
    use PrimitiveType::*;
    let result = if yes == no {
        yes
    } else if yes == Boolean || no == Boolean {
        return None;
    } else if matches!((yes, no), (Byte, Short) | (Short, Byte)) {
        Short
    } else if matches!(yes, Byte | Short | Char) && no == Int && int_constant_fits(no_expr, yes) {
        yes
    } else if matches!(no, Byte | Short | Char) && yes == Int && int_constant_fits(yes_expr, no) {
        no
    } else if yes == Double || no == Double {
        Double
    } else if yes == Float || no == Float {
        Float
    } else if yes == Long || no == Long {
        Long
    } else {
        Int
    };
    Some(PrimitiveConditionalPlan { result, yes, no })
}

/// The caller retains its existing reference/common-type path. Mixed primitive
/// Boolean/numeric arms are invalid, and must not gain a numeric fallback.
pub(crate) fn result_type(
    yes_expr: &Expr,
    yes: &JavaType,
    no_expr: &Expr,
    no: &JavaType,
) -> Option<JavaType> {
    let (JavaType::Primitive(yes), JavaType::Primitive(no)) = (yes, no) else {
        return None;
    };
    Some(
        plan(yes_expr, *yes, no_expr, *no)
            .map(|plan| JavaType::Primitive(plan.result()))
            .unwrap_or_else(|| JavaType::Unknown("incompatible primitive conditional arms".into())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn variable() -> Expr {
        Expr::Var("value".into(), Default::default())
    }
    fn result(ty: PrimitiveType, text: &str) -> PrimitiveType {
        plan(
            &variable(),
            ty,
            &crate::parser::parse_expr(text),
            PrimitiveType::Int,
        )
        .unwrap()
        .result()
    }
    #[test]
    fn conditional_int_constants_observe_signed_byte_short_and_unsigned_char_bounds() {
        use PrimitiveType::*;
        for (small, text, expected) in [
            (Byte, "-129", Int),
            (Byte, "-128", Byte),
            (Byte, "127", Byte),
            (Byte, "128", Int),
            (Short, "-32769", Int),
            (Short, "-32768", Short),
            (Short, "32767", Short),
            (Short, "32768", Int),
            (Char, "-1", Int),
            (Char, "0", Char),
            (Char, "1", Char),
            (Char, "65535", Char),
            (Char, "65536", Int),
        ] {
            assert_eq!(result(small, text), expected, "{small:?} / {text}");
            let constant = crate::parser::parse_expr(text);
            assert_eq!(
                plan(&constant, Int, &variable(), small).unwrap().result(),
                expected,
                "reversed {small:?} / {text}"
            );
        }
    }
    #[test]
    fn conditional_constant_proof_folds_whole_closed_trees_without_name_or_dead_call_authority() {
        use PrimitiveType::*;
        for text in ["+1", "1+2", "(int)(char)65", "true ? 1 : 2"] {
            assert_eq!(result(Char, text), Char, "{text}");
        }
        for text in [
            "input",
            "Other.LIMIT",
            "dynamic()",
            "false ? dynamic() : 1",
            "true ? 1 : dynamic()",
            "2147483647+1",
            "0xffffffff",
        ] {
            assert_eq!(result(Char, text), Int, "{text}");
        }
        // The constant folder itself chooses the dead-call conditional's 1;
        // our whole-tree proof must reject that apparent value as authority.
        let trap = crate::parser::parse_expr("false ? dynamic() : 1");
        assert!(matches!(
            fold_constant_expr(&trap, &ConstantScope::new()),
            Some(ConstantValue::Int(1))
        ));
        assert!(closed_constant(&trap, &ConstantScope::new()).is_none());
    }
    #[test]
    fn conditional_primitive_families_keep_boolean_identity_and_java_numeric_promotion() {
        use PrimitiveType::*;
        for (yes, no, expected) in [
            (Byte, Short, Short),
            (Short, Byte, Short),
            (Char, Char, Char),
            (Byte, Char, Int),
            (Short, Char, Int),
            (Char, Long, Long),
            (Int, Float, Float),
            (Float, Double, Double),
            (Boolean, Boolean, Boolean),
        ] {
            let recipe = plan(&variable(), yes, &variable(), no).unwrap();
            assert_eq!(recipe.result(), expected);
            assert_eq!(recipe.then_type(), yes);
            assert_eq!(recipe.else_type(), no);
        }
        assert!(plan(&variable(), Boolean, &variable(), Int).is_none());
        assert!(plan(&variable(), Int, &variable(), Boolean).is_none());
        assert!(matches!(
            result_type(
                &variable(),
                &JavaType::Primitive(Boolean),
                &variable(),
                &JavaType::Primitive(Int)
            ),
            Some(JavaType::Unknown(_))
        ));
        assert!(
            result_type(
                &variable(),
                &JavaType::String,
                &variable(),
                &JavaType::String
            )
            .is_none()
        );
        // A long constant with value 1 remains a long arm, never int narrowing.
        assert_eq!(
            plan(&variable(), Char, &Expr::Literal(Literal::Long(1)), Long)
                .unwrap()
                .result(),
            Long
        );
    }
    #[test]
    fn ordinary_expression_inference_uses_conditional_rules_before_common_numeric_type() {
        use PrimitiveType::*;
        let mut env = crate::types::TypeEnv::new();
        for (name, ty) in [
            ("c", Char),
            ("b", Byte),
            ("s", Short),
            ("i", Int),
            ("flag", Boolean),
        ] {
            env.insert_local(name, JavaType::Primitive(ty));
        }
        for (text, expected) in [
            ("flag?c:1", Char),
            ("flag?1:c", Char),
            ("flag?c:(1+2)", Char),
            ("flag?c:i", Int),
            ("flag?b:s", Short),
            ("flag?c:-1", Int),
        ] {
            assert_eq!(
                crate::types::infer_expr_type(&crate::parser::parse_expr(text), &env),
                JavaType::Primitive(expected),
                "{text}"
            );
        }
    }
}
