//! Bounded SOURCE primitive-method syntax plans for an existing JVM receiver.
//! These plans grant no loader, definition, constructor or execution authority.
use crate::{
    java_ir::{
        BinaryOp, Block, Expr, FieldDecl, JavaType, Literal, Member, MethodDecl, Modifier,
        PrimitiveType, Stmt, TypeDecl, TypeKind, UnaryOp,
    },
    original_java_authority::OriginalDeclarationId,
};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrimitiveKind {
    Int,
    Boolean,
    Char,
}
impl PrimitiveKind {
    pub(crate) fn from_java(ty: &JavaType) -> Option<Self> {
        match ty {
            JavaType::Primitive(PrimitiveType::Int) => Some(Self::Int),
            JavaType::Primitive(PrimitiveType::Boolean) => Some(Self::Boolean),
            JavaType::Primitive(PrimitiveType::Char) => Some(Self::Char),
            _ => None,
        }
    }
    pub(crate) fn descriptor(self) -> &'static str {
        match self {
            Self::Int => "I",
            Self::Boolean => "Z",
            Self::Char => "C",
        }
    }
    fn numeric(self) -> bool {
        matches!(self, Self::Int | Self::Char)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FieldPlan<'a> {
    owner: &'a TypeDecl,
    declaration: &'a FieldDecl,
    original_name: &'a str,
    kind: PrimitiveKind,
    constant: Option<&'a Expr>,
}
impl<'a> FieldPlan<'a> {
    pub(crate) fn owner(&self) -> &'a TypeDecl {
        self.owner
    }
    pub(crate) fn declaration(&self) -> &'a FieldDecl {
        self.declaration
    }
    pub(crate) fn original_name(&self) -> &'a str {
        self.original_name
    }
    pub(crate) fn kind(&self) -> PrimitiveKind {
        self.kind
    }
    pub(crate) fn descriptor(&self) -> &'static str {
        self.kind.descriptor()
    }
    pub(crate) fn constant(&self) -> Option<&'a Expr> {
        self.constant
    }
    pub(crate) fn original_declaration(&self) -> &'a OriginalDeclarationId {
        self.declaration
            .original_type_use
            .as_ref()
            .expect("validated field origin")
            .declaration()
    }
    fn matches_name(&self, name: &str) -> bool {
        self.declaration.name == name || self.original_name == name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlanError {
    NotClass,
    ForeignMethod,
    MissingOriginalOwner,
    MissingOriginalMethod,
    MissingBody,
    UnsupportedMethod,
    UnsupportedSignature,
    UnsupportedStatement,
    UnsupportedExpression,
    UnknownName(String),
    AmbiguousField(String),
    MissingOriginalField(String),
    UnsupportedField(String),
    FinalFieldWrite(String),
    TypeMismatch,
    MissingReturn,
    DuplicateBinding(String),
}

#[derive(Debug)]
pub(crate) struct BodyPlan<'a> {
    owner: &'a TypeDecl,
    method: &'a MethodDecl,
    fields: Vec<FieldPlan<'a>>,
    result: Option<PrimitiveKind>,
    original_owner: OriginalDeclarationId,
    original_method: OriginalDeclarationId,
    owner_snapshot: TypeDecl,
    method_snapshot: MethodDecl,
}
impl<'a> BodyPlan<'a> {
    pub(crate) fn owner(&self) -> &'a TypeDecl {
        self.owner
    }
    pub(crate) fn method(&self) -> &'a MethodDecl {
        self.method
    }
    pub(crate) fn fields(&self) -> &[FieldPlan<'a>] {
        &self.fields
    }
    pub(crate) fn result_kind(&self) -> Option<PrimitiveKind> {
        self.result
    }
    pub(crate) fn original_owner(&self) -> &OriginalDeclarationId {
        &self.original_owner
    }
    pub(crate) fn original_method(&self) -> &OriginalDeclarationId {
        &self.original_method
    }
    /// The lowering caller supplies actual binding/shadow evidence. Explicit
    /// this.field uses false; a bare local or parameter must supply true.
    pub(crate) fn field_for_name(&self, name: &str, shadowed: bool) -> Option<&FieldPlan<'a>> {
        if shadowed {
            return None;
        }
        let mut found = self.fields.iter().filter(|field| field.matches_name(name));
        let field = found.next()?;
        found.next().is_none().then_some(field)
    }
    pub(crate) fn matches_current(&self, owner: &TypeDecl, method: &MethodDecl) -> bool {
        std::ptr::eq(owner, self.owner)
            && std::ptr::eq(method, self.method)
            && owner == &self.owner_snapshot
            && method == &self.method_snapshot
            && owner.members.iter().any(|member| {
                matches!(member,
                Member::Method(candidate) if std::ptr::eq(candidate, method))
            })
            && owner
                .source_names
                .as_ref()
                .and_then(|names| names.original_declaration.as_ref())
                == Some(&self.original_owner)
            && method
                .original_type_context
                .as_ref()
                .and_then(|index| index.named_declaration_at(method.span, "method_declaration"))
                == Some(&self.original_method)
    }
}

fn literal_kind(value: &Literal) -> Option<PrimitiveKind> {
    match value {
        Literal::Int(_) => Some(PrimitiveKind::Int),
        Literal::Bool(_) => Some(PrimitiveKind::Boolean),
        Literal::Char(_) | Literal::CharUtf16(_) => Some(PrimitiveKind::Char),
        _ => None,
    }
}
/// No field/method name is evidence that an initializer is a constant.
fn constant_kind(value: &Expr) -> Option<PrimitiveKind> {
    match value {
        Expr::Literal(value) => literal_kind(value),
        Expr::Unary { op, expr } => {
            let kind = constant_kind(expr)?;
            match op {
                UnaryOp::Neg | UnaryOp::Pos | UnaryOp::BitNot if kind == PrimitiveKind::Int => {
                    Some(kind)
                }
                UnaryOp::Not if kind == PrimitiveKind::Boolean => Some(kind),
                _ => None,
            }
        }
        _ => None,
    }
}
fn assignable(actual: PrimitiveKind, target: PrimitiveKind) -> bool {
    actual == target || actual == PrimitiveKind::Char && target == PrimitiveKind::Int
}

type Bindings = HashMap<String, PrimitiveKind>;
struct Validator<'a> {
    owner: &'a TypeDecl,
    result: Option<PrimitiveKind>,
    used: Vec<FieldPlan<'a>>,
}
impl<'a> Validator<'a> {
    fn field(&mut self, name: &str, writing: bool) -> Result<PrimitiveKind, PlanError> {
        let mut candidates = self.owner.members.iter().filter_map(|member| match member {
            Member::Field(field)
                if field.name == name
                    || field
                        .original_type_use
                        .as_ref()
                        .is_some_and(|origin| origin.declaration().original_name() == name) =>
            {
                Some(field)
            }
            _ => None,
        });
        let declaration = candidates
            .next()
            .ok_or_else(|| PlanError::UnknownName(name.into()))?;
        if candidates.next().is_some() {
            return Err(PlanError::AmbiguousField(name.into()));
        }
        let original = declaration
            .original_type_use
            .as_ref()
            .ok_or_else(|| PlanError::MissingOriginalField(name.into()))?
            .declaration();
        let original_name = original.original_name();
        let owner_origin = self
            .owner
            .source_names
            .as_ref()
            .and_then(|names| names.original_declaration.as_ref())
            .ok_or(PlanError::MissingOriginalOwner)?;
        if !original.is_direct_field_of(owner_origin)
            || !original.matches_declaration_span(declaration.span)
            || crate::parser::expression_identifier_name(original_name) != declaration.name
            || original.original_source_arc() != owner_origin.original_source_arc()
            || declaration.span.start() < self.owner.span.start()
            || declaration.span.end() > self.owner.span.end()
        {
            return Err(PlanError::MissingOriginalField(name.into()));
        }
        let kind = PrimitiveKind::from_java(&declaration.ty)
            .ok_or_else(|| PlanError::UnsupportedField(original_name.into()))?;
        let constant = if declaration.modifiers.contains(&Modifier::Static) {
            if !declaration.modifiers.contains(&Modifier::Final) || writing {
                return Err(PlanError::UnsupportedField(original_name.into()));
            }
            let value = declaration
                .initializer
                .as_ref()
                .filter(|value| constant_kind(value) == Some(kind))
                .ok_or_else(|| PlanError::UnsupportedField(original_name.into()))?;
            Some(value)
        } else {
            if writing && declaration.modifiers.contains(&Modifier::Final) {
                return Err(PlanError::FinalFieldWrite(original_name.into()));
            }
            None
        };
        if !self
            .used
            .iter()
            .any(|field| std::ptr::eq(field.declaration, declaration))
        {
            self.used.push(FieldPlan {
                owner: self.owner,
                declaration,
                original_name,
                kind,
                constant,
            });
        }
        Ok(kind)
    }
    fn place(&mut self, expr: &Expr, bindings: &Bindings) -> Result<PrimitiveKind, PlanError> {
        match expr {
            Expr::Var(name, _) => match bindings.get(name) {
                Some(kind) => Ok(*kind),
                None => self.field(name, true),
            },
            Expr::FieldAccess(base, name, _) if matches!(base.as_ref(), Expr::This) => {
                self.field(name, true)
            }
            _ => Err(PlanError::UnsupportedExpression),
        }
    }
    fn expr(&mut self, expr: &Expr, bindings: &Bindings) -> Result<PrimitiveKind, PlanError> {
        match expr {
            Expr::Literal(value) => literal_kind(value).ok_or(PlanError::UnsupportedExpression),
            Expr::Var(name, _) => match bindings.get(name) {
                Some(kind) => Ok(*kind),
                None => self.field(name, false),
            },
            Expr::FieldAccess(base, name, _) if matches!(base.as_ref(), Expr::This) => {
                self.field(name, false)
            }
            Expr::Unary { op, expr } => {
                let kind = self.expr(expr, bindings)?;
                match op {
                    UnaryOp::Not if kind == PrimitiveKind::Boolean => Ok(kind),
                    UnaryOp::Neg | UnaryOp::Pos | UnaryOp::BitNot if kind.numeric() => {
                        Ok(PrimitiveKind::Int)
                    }
                    _ => Err(PlanError::UnsupportedExpression),
                }
            }
            Expr::Binary { op, left, right } => {
                let left = self.expr(left, bindings)?;
                let right = self.expr(right, bindings)?;
                match op {
                    BinaryOp::Eq | BinaryOp::Ne
                        if left == right || left.numeric() && right.numeric() =>
                    {
                        Ok(PrimitiveKind::Boolean)
                    }
                    BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                        if left.numeric() && right.numeric() =>
                    {
                        Ok(PrimitiveKind::Boolean)
                    }
                    BinaryOp::And | BinaryOp::Or
                        if left == PrimitiveKind::Boolean && right == left =>
                    {
                        Ok(left)
                    }
                    BinaryOp::Add
                    | BinaryOp::Sub
                    | BinaryOp::Mul
                    | BinaryOp::Shl
                    | BinaryOp::Shr
                    | BinaryOp::UShr
                        if left.numeric() && right.numeric() =>
                    {
                        Ok(PrimitiveKind::Int)
                    }
                    BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor
                        if left == right && left == PrimitiveKind::Boolean =>
                    {
                        Ok(left)
                    }
                    BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor
                        if left.numeric() && right.numeric() =>
                    {
                        Ok(PrimitiveKind::Int)
                    }
                    _ => Err(PlanError::UnsupportedExpression),
                }
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                if self.expr(condition, bindings)? != PrimitiveKind::Boolean {
                    return Err(PlanError::TypeMismatch);
                }
                let left = self.expr(then_expr, bindings)?;
                let right = self.expr(else_expr, bindings)?;
                if left == right {
                    Ok(left)
                } else if left.numeric() && right.numeric() {
                    Ok(PrimitiveKind::Int)
                } else {
                    Err(PlanError::TypeMismatch)
                }
            }
            Expr::Cast { ty, expr, .. } => {
                let target =
                    PrimitiveKind::from_java(ty).ok_or(PlanError::UnsupportedExpression)?;
                let actual = self.expr(expr, bindings)?;
                if actual == target || actual.numeric() && target.numeric() {
                    Ok(target)
                } else {
                    Err(PlanError::TypeMismatch)
                }
            }
            _ => Err(PlanError::UnsupportedExpression),
        }
    }
    fn block(&mut self, block: &Block, bindings: &Bindings) -> Result<bool, PlanError> {
        let mut locals = bindings.clone();
        let mut completes = false;
        for stmt in &block.statements {
            let returns = match stmt {
                Stmt::VarDecl {
                    ty,
                    name,
                    source_name,
                    initializer: Some(value),
                    ..
                } => {
                    let kind =
                        PrimitiveKind::from_java(ty).ok_or(PlanError::UnsupportedSignature)?;
                    if !assignable(self.expr(value, &locals)?, kind) {
                        return Err(PlanError::TypeMismatch);
                    }
                    for key in [name, source_name] {
                        if locals.contains_key(key) {
                            return Err(PlanError::DuplicateBinding(key.clone()));
                        }
                    }
                    locals.insert(name.clone(), kind);
                    locals.insert(source_name.clone(), kind);
                    false
                }
                Stmt::Assign { target, value } => {
                    let kind = self.place(target, &locals)?;
                    if !assignable(self.expr(value, &locals)?, kind) {
                        return Err(PlanError::TypeMismatch);
                    }
                    false
                }
                Stmt::Return(value) => {
                    match (self.result, value) {
                        (None, None) => {}
                        (Some(target), Some(expr))
                            if assignable(self.expr(expr, &locals)?, target) => {}
                        _ => return Err(PlanError::TypeMismatch),
                    }
                    true
                }
                Stmt::Block(block) => self.block(block, &locals)?,
                Stmt::If {
                    condition,
                    then_block,
                    else_block,
                } => {
                    if self.expr(condition, &locals)? != PrimitiveKind::Boolean {
                        return Err(PlanError::TypeMismatch);
                    }
                    let then_returns = self.block(then_block, &locals)?;
                    let else_returns = match else_block {
                        Some(block) => self.block(block, &locals)?,
                        None => false,
                    };
                    then_returns && else_returns
                }
                _ => return Err(PlanError::UnsupportedStatement),
            };
            // Continue validating even unreachable syntax: no unsupported node
            // can leak into the generic lowerer's native SOURCE fallback.
            completes |= returns;
        }
        Ok(completes)
    }
}

pub(crate) fn plan_method<'a>(
    owner: &'a TypeDecl,
    method: &'a MethodDecl,
) -> Result<BodyPlan<'a>, PlanError> {
    if owner.kind != TypeKind::Class {
        return Err(PlanError::NotClass);
    }
    if !owner.members.iter().any(|member| {
        matches!(member,
        Member::Method(candidate) if std::ptr::eq(candidate, method))
    }) {
        return Err(PlanError::ForeignMethod);
    }
    let original_owner = owner
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.as_ref())
        .filter(|id| id.matches_type_declaration(owner))
        .ok_or(PlanError::MissingOriginalOwner)?
        .clone();
    let original_method = method
        .original_type_context
        .as_ref()
        .and_then(|index| index.named_declaration_at(method.span, "method_declaration"))
        .filter(|id| id.original_name() == method.name && id.is_direct_method_of(&original_owner))
        .ok_or(PlanError::MissingOriginalMethod)?
        .clone();
    if !owner.type_params.is_empty()
        || !method.type_params.is_empty()
        || method.modifiers.iter().any(|modifier| {
            matches!(
                modifier,
                Modifier::Static | Modifier::Synchronized | Modifier::Abstract | Modifier::Native
            )
        })
    {
        return Err(PlanError::UnsupportedMethod);
    }
    let body = method.body.as_ref().ok_or(PlanError::MissingBody)?;
    let result = if method.return_type == JavaType::Void {
        None
    } else {
        Some(PrimitiveKind::from_java(&method.return_type).ok_or(PlanError::UnsupportedSignature)?)
    };
    let mut bindings = Bindings::new();
    for param in &method.params {
        if param.is_varargs {
            return Err(PlanError::UnsupportedSignature);
        }
        let kind = PrimitiveKind::from_java(&param.ty).ok_or(PlanError::UnsupportedSignature)?;
        for key in [&param.name, &param.source_name] {
            if bindings.get(key).is_some() {
                return Err(PlanError::DuplicateBinding(key.clone()));
            }
        }
        bindings.insert(param.name.clone(), kind);
        bindings.insert(param.source_name.clone(), kind);
    }
    let mut validator = Validator {
        owner,
        result,
        used: Vec::new(),
    };
    if !validator.block(body, &bindings)? && result.is_some() {
        return Err(PlanError::MissingReturn);
    }
    // Stable declaration order, regardless of which branch first references a field.
    validator.used.sort_by_key(|field| owner.members.iter().position(|member|
        matches!(member, Member::Field(candidate) if std::ptr::eq(candidate, field.declaration))).unwrap());
    Ok(BodyPlan {
        owner,
        method,
        fields: validator.used,
        result,
        original_owner,
        original_method,
        owner_snapshot: owner.clone(),
        method_snapshot: method.clone(),
    })
}

#[cfg(test)]
#[path = "jvm_existing_receiver_tests.rs"]
mod tests;
