//! Shape of an immediate natural TreeSet iterator over one Map key view.
use crate::java_ir::{Expr, JavaType};

pub(crate) struct KeyTree<'a> {
    pub(crate) allocation: &'a Expr,
    pub(crate) key_view: &'a Expr,
    pub(crate) map: &'a Expr,
}

pub(crate) fn operands(expr: &Expr) -> Option<KeyTree<'_>> {
    let Expr::Call { receiver: Some(allocation), name, args, type_args, .. } = expr
    else { return None; };
    if name != "iterator" || !args.is_empty() || !type_args.is_empty() {
        return None;
    }
    let Expr::New { qualifier: None, body: None, ty: JavaType::Named { name, .. }, args, .. }
        = allocation.as_ref()
    else { return None; };
    if !matches!(name.as_str(), "TreeSet" | "java.util.TreeSet")
        || !crate::call_plan::new_expression_is_plain(allocation)
    {
        return None;
    }
    let [key_view @ Expr::Call { receiver: Some(map), name, args, type_args, .. }] = args.as_slice()
    else { return None; };
    (name == "keySet" && args.is_empty() && type_args.is_empty())
        .then_some(KeyTree { allocation, key_view, map })
}
