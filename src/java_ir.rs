use crate::diagnostics::Span;

use crate::binding_id::BindingId;

// Public opaque payload; only the compiler recipe producer can construct it.
pub use crate::java_number_plan::MaterializedNumberDefaultOrigin;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Program {
    /// Opaque scope-only current-source transport. None carries no authority.
    #[doc(hidden)]
    pub initializer_type_context: Option<std::sync::Arc<crate::original_java_authority::InitializerProgramContext>>,
    pub package: Option<String>,
    pub imports: Vec<ImportDecl>,
    pub types: Vec<TypeDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDecl {
    pub path: String,
    pub is_static: bool,
    pub is_wildcard: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeDecl {
    pub kind: TypeKind,
    pub name: String,
    /// Original Java runtime identity, preserved across emitted-name and
    /// compilation-unit merge rewrites. Synthetic/non-named types may lack it.
    pub source_names: Option<SourceTypeNames>,
    /// Parser-owned named declaration syntax, including local classes with no
    /// canonical/binary SOURCE alias. This is provenance, not a TYPE/body permit.
    pub original_declaration: Option<crate::original_java_authority::OriginalDeclarationId>,
    /// Compiler-owned anonymous declaration; never a parsed named Java alias.
    pub compiler_anonymous_origin: Option<std::sync::Arc<crate::anonymous_lifting::AnonymousTypeOrigin>>,
    pub type_params: Vec<String>,
    pub type_param_bounds: Vec<Option<JavaType>>,
    pub modifiers: Vec<Modifier>,
    pub extends: Option<String>,
    pub implements: Vec<String>,
    pub permits: Vec<String>,
    pub members: Vec<Member>,
    pub static_init_blocks: Vec<StaticInitBlock>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTypeNames {
    pub canonical: String,
    pub binary: String,
    /// Exact original named declaration; emitted-name rewrites retain it.
    pub original_declaration: Option<crate::original_java_authority::OriginalDeclarationId>,
}

impl TypeDecl {
    /// Only a non-static member class of a class has an enclosing instance.
    /// Member types declared in interfaces, and member interfaces/enums/
    /// records themselves, are implicitly static under Java's nesting rules.
    pub(crate) fn has_enclosing_instance_in(&self, enclosing_kind: TypeKind) -> bool {
        self.kind == TypeKind::Class
            && !self.modifiers.contains(&Modifier::Static)
            && enclosing_kind != TypeKind::Interface
    }
}

/// A `static { ... }` initializer block, with the position it occupied among the
/// type's members. Java runs static field initializers and static blocks in
/// textual order (JLS 12.4.2), so class initialization needs the position, not
/// just the block.
#[derive(Debug, Clone, PartialEq)]
pub struct StaticInitBlock {
    /// Number of members already declared before this block appeared.
    pub member_index: usize,
    pub block: Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeKind {
    Class,
    Interface,
    Enum,
    Record,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Member {
    Field(FieldDecl),
    Method(MethodDecl),
    Constructor(ConstructorDecl),
    /// A real class-body instance block; never a Java method or constructor.
    InstanceInitializer(InstanceInitializerDecl),
    Type(TypeDecl),
    Unsupported { reason: String, span: Span },
}

impl Member {
    /// Compiler callable analysis explicitly includes an initializer frame.
    /// Source method and override inventories must continue matching Method.
    pub(crate) fn analysis_method(&self) -> Option<&MethodDecl> {
        match self { Self::Method(m) => Some(m), Self::InstanceInitializer(i) => Some(i.analysis_frame()), _ => None }
    }
    pub(crate) fn analysis_method_mut(&mut self) -> Option<&mut MethodDecl> {
        match self { Self::Method(m) => Some(m), Self::InstanceInitializer(i) => Some(i.analysis_frame_mut()), _ => None }
    }
}

/// Exact block AST plus a distinct compiler-only analysis frame. The frame
/// is not published in source method/override/invocation inventories.
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceInitializerDecl {
    pub(crate) original_initializer_context: Option<std::sync::Arc<crate::original_java_authority::InitializerTypeContext>>,
    pub(crate) original_initializer: Option<std::sync::Arc<crate::original_java_authority::OriginalInitializerId>>,
    pub(crate) frame: MethodDecl,
}
impl InstanceInitializerDecl {
    pub(crate) fn new(body: Block, span: Span) -> Self {
        Self { original_initializer_context: None, original_initializer: None, frame: MethodDecl {
            original_type_context: None,
            name: format!("<instance-initializer:{}:{}>", span.start(), span.end()),
            rust_name: None, return_type: JavaType::Void,
            type_params: Vec::new(), type_param_bounds: Vec::new(),
            throws: Vec::new(), params: Vec::new(), modifiers: Vec::new(),
            body: Some(body), span,
        } }
    }
    pub fn body(&self) -> &Block { self.frame.body.as_ref().expect("initializer body") }
    pub(crate) fn body_mut(&mut self) -> &mut Block { self.frame.body.as_mut().expect("initializer body") }
    pub fn span(&self) -> Span { self.frame.span }
    /// Callable analysis only. This must never enter a Java method inventory.
    pub(crate) fn analysis_frame(&self) -> &MethodDecl { &self.frame }
    pub(crate) fn analysis_frame_mut(&mut self) -> &mut MethodDecl { &mut self.frame }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldDecl {
    pub original_type_use: Option<crate::original_java_authority::OriginalTypeUseId>,
    pub name: String,
    pub ty: JavaType,
    pub modifiers: Vec<Modifier>,
    pub initializer: Option<Expr>,
    pub span: Span,
}

impl FieldDecl {
    /// Primitive fields have a Java default even without a source initializer.
    /// Reference defaults additionally require nullable storage planning.
    pub(crate) fn has_initializer_or_primitive_default(&self) -> bool {
        self.initializer.is_some() || matches!(self.ty, JavaType::Primitive(_))
    }

    /// Declaration provenance, equivalent to the JVM enum-constant flag.
    /// A self-typed field or static alias is not an enum constant.
    pub fn is_enum_constant(&self) -> bool {
        self.modifiers.contains(&Modifier::EnumConstant)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MethodDecl {
    pub original_type_context: Option<std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>>,
    pub name: String,
    pub rust_name: Option<String>,
    pub type_params: Vec<String>,
    pub type_param_bounds: Vec<Option<JavaType>>,
    pub return_type: JavaType,
    pub throws: Vec<JavaType>,
    pub params: Vec<Param>,
    pub modifiers: Vec<Modifier>,
    pub body: Option<Block>,
    pub span: Span,
}

impl MethodDecl {
    pub fn params(&self) -> &[Param] {
        &self.params
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstructorDecl {
    pub original_type_context: Option<std::sync::Arc<crate::original_java_authority::OriginalSyntaxIndex>>,
    pub name: String,
    pub rust_name: Option<String>,
    pub type_params: Vec<String>,
    pub type_param_bounds: Vec<Option<JavaType>>,
    pub params: Vec<Param>,
    pub throws: Vec<JavaType>,
    pub modifiers: Vec<Modifier>,
    pub body: Option<Block>,
    pub span: Span,
}

impl ConstructorDecl {
    pub fn params(&self) -> &[Param] {
        &self.params
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub source_name: String,
    pub ty: JavaType,
    pub is_varargs: bool,
    pub binding: Option<BindingId>,
}

impl Param {
    pub fn is_varargs(&self) -> bool {
        self.is_varargs
    }

    pub fn binding(&self) -> Option<&BindingId> {
        self.binding.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modifier {
    Public,
    Protected,
    Private,
    Static,
    Synchronized,
    Volatile,
    Native,
    Final,
    Sealed,
    Abstract,
    /// Set only by an enum constant declaration, not a Java source modifier.
    EnumConstant,
    /// An abstract surface contract materialized from a source/native parent.
    /// This is derived IR provenance, not a declared Java source modifier.
    InheritedContract,
    /// Resolver-produced Number byte/short narrowing recipe, not Java syntax
    /// or original declaration authority. Inherited copies retain its owner.
    MaterializedNumberDefault(MaterializedNumberDefaultOrigin),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum JavaType {
    Void,
    Primitive(PrimitiveType),
    String,
    Array(Box<JavaType>),
    /// Internal physical storage nullability, distinct from every declared
    /// Java class (including java.util.Optional and source classes named Optional).
    /// Java source parsing never introduces this constructor.
    Nullable(Box<JavaType>),
    Named {
        name: String,
        args: Vec<JavaType>,
    },
    /// A Java type-parameter intersection bound such as
    /// `T extends Observation & CentroidFactory<T>`.
    ///
    /// Java permits this form only in bounds, but keeping it in the type IR
    /// prevents later analysis and Rust signature emission from silently
    /// discarding every capability after the first one.
    Intersection(Vec<JavaType>),
    Wildcard(Option<WildcardBound>),
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WildcardBound {
    Extends(Box<JavaType>),
    Super(Box<JavaType>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrimitiveType {
    Boolean,
    Byte,
    Short,
    Char,
    Int,
    Long,
    Float,
    Double,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    pub statements: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    VarDecl {
        original_span: Span,
        /// Source declaration fact; a final primitive/String constant can be
        /// folded by javac without allocating a JVM local register.
        is_final: bool,
        ty: JavaType,
        name: String,
        source_name: String,
        initializer: Option<Expr>,
        binding: Option<BindingId>,
    },
    Assign {
        target: Expr,
        value: Expr,
    },
    Expr(Expr),
    Return(Option<Expr>),
    If {
        condition: Expr,
        then_block: Block,
        else_block: Option<Block>,
    },
    While {
        condition: Expr,
        body: Block,
        label: Option<String>,
    },
    DoWhile {
        body: Block,
        condition: Expr,
        label: Option<String>,
    },
    For {
        init: Vec<Stmt>,
        condition: Option<Expr>,
        update: Vec<Expr>,
        body: Block,
        label: Option<String>,
    },
    EnhancedFor {
        origin: crate::original_java_authority::EnhancedForOrigin,
        var_type: JavaType,
        var_name: String,
        source_var_name: String,
        iterable: Expr,
        body: Block,
        label: Option<String>,
        binding: Option<BindingId>,
    },
    Switch {
        selector: Expr,
        cases: Vec<SwitchCase>,
    },
    Try {
        resources: Vec<Stmt>,
        body: Block,
        catches: Vec<CatchClause>,
        finally_block: Option<Block>,
    },
    Throw(Expr),
    LocalType(TypeDecl),
    ConstructorInvocation {
        kind: ConstructorInvocationKind,
        args: Vec<Expr>,
        resolved: Option<ResolvedConstructor>,
    },
    Break(Option<String>),
    Continue(Option<String>),
    Block(Block),
    LabeledBlock {
        label: String,
        body: Block,
    },
    Unsupported(String),
}

// Keep the operand and body visible to the ordinary expression and block
// visitors. The colon makes this marker impossible as a written Java label.
pub(crate) const SYNCHRONIZED_MONITOR_BLOCK: &str = ":synchronized-monitor";

pub(crate) fn synchronized_monitor_block(monitor: Expr, body: Block) -> Stmt {
    Stmt::LabeledBlock {
        label: SYNCHRONIZED_MONITOR_BLOCK.into(),
        body: Block { statements: vec![Stmt::Expr(monitor), Stmt::Block(body)] },
    }
}

pub(crate) fn synchronized_monitor_block_parts(body: &Block) -> (&Expr, &Block) {
    let [Stmt::Expr(monitor), Stmt::Block(body)] = body.statements.as_slice() else {
        unreachable!("malformed synchronized Java statement");
    };
    (monitor, body)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchCase {
    pub labels: Vec<SwitchLabel>,
    pub statements: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SwitchLabel {
    Expr(Expr),
    Default,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatchClause {
    pub origin: crate::original_java_authority::CatchClauseOrigin,
    pub types: Vec<JavaType>,
    pub name: String,
    pub source_name: String,
    pub body: Block,
    pub binding: Option<BindingId>,
}

impl CatchClause {
    pub fn binding(&self) -> Option<&BindingId> {
        self.binding.as_ref()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructorInvocationKind {
    This,
    Super,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvocationPhase { StrictFixed, LooseFixed, VariableArity }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvocationLayout {
    Fixed,
    ExpandedVarargs { fixed_count: usize, component_type: JavaType, erased_component_type: JavaType },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvocationDeclaration {
    pub rust_name: String,
    pub declaring_type: String,
    pub java_name: String,
    pub declared_params: Vec<Param>,
    pub owner_type_params: Vec<String>,
    pub owner_type_param_bounds: Vec<Option<JavaType>>,
    pub type_params: Vec<String>,
    pub type_param_bounds: Vec<Option<JavaType>>,
}

/// Invocation-local logical capture, retained independently of the restored ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvocationCaptureRow {
    pub id: String,
    pub actual_index: usize,
    pub type_argument_index: usize,
    pub original: JavaType,
    pub upper: JavaType,
    pub lower: Option<JavaType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvocationCaptureEvidence {
    pub rows: Vec<InvocationCaptureRow>,
    pub semantic_actuals: Vec<JavaType>,
    pub semantic_substitutions: Vec<(String, JavaType)>,
}

impl InvocationCaptureEvidence {
    pub(crate) fn restore(&self, ty: &JavaType) -> JavaType {
        match ty {
            JavaType::Named { name, args } if args.is_empty() => self.rows.iter().find(|row| row.id == *name)
                .map_or_else(|| ty.clone(), |row| row.original.clone()),
            JavaType::Named { name, args } => JavaType::Named { name: name.clone(), args: args.iter().map(|a| self.restore(a)).collect() },
            JavaType::Array(t) => JavaType::Array(Box::new(self.restore(t))),
            JavaType::Nullable(t) => JavaType::Nullable(Box::new(self.restore(t))),
            JavaType::Wildcard(Some(WildcardBound::Extends(t))) => JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(self.restore(t))))),
            JavaType::Wildcard(Some(WildcardBound::Super(t))) => JavaType::Wildcard(Some(WildcardBound::Super(Box::new(self.restore(t))))),
            JavaType::Intersection(ts) => JavaType::Intersection(ts.iter().map(|t| self.restore(t)).collect()),
            _ => ty.clone(),
        }
    }

    pub(crate) fn matches_public(&self, receipt: &SelectedInvocation) -> bool {
        if self.rows.is_empty() || self.semantic_actuals.len() != receipt.argument_coercions.len() { return false; }
        let mut ids = std::collections::HashSet::new();
        let mut coordinates = std::collections::HashSet::new();
        for row in &self.rows {
            if !ids.insert(&row.id) || !coordinates.insert((row.actual_index, row.type_argument_index))
                || receipt.declaration.type_params.contains(&row.id) || receipt.declaration.owner_type_params.contains(&row.id)
                || !matches!(row.original, JavaType::Wildcard(_)) { return false; }
            let expected_lower = match &row.original {
                JavaType::Wildcard(Some(WildcardBound::Super(bound))) => Some(bound.as_ref()),
                _ => None,
            };
            if row.lower.as_ref() != expected_lower { return false; }
            let Some(JavaType::Named { args, .. }) = self.semantic_actuals.get(row.actual_index) else { return false; };
            if args.get(row.type_argument_index) != Some(&JavaType::Named { name: row.id.clone(), args: vec![] }) { return false; }
            let Some((_, bound)) = receipt.caller_type_param_bounds.iter().find(|(n,_)| n == &row.id) else { return false; };
            if *bound != self.restore(&row.upper) { return false; }
        }
        let mut expected_semantic = receipt.argument_coercions.iter().map(|e| e.actual.clone()).collect::<Vec<_>>();
        let wildcard_coordinates = receipt.argument_coercions.iter().enumerate().flat_map(|(actual, e)| {
            let args = match &e.actual { JavaType::Named { args, .. } => args.as_slice(), _ => &[] };
            args.iter().enumerate().filter_map(move |(arg, ty)| matches!(ty, JavaType::Wildcard(_)).then_some((actual, arg)))
        }).collect::<std::collections::HashSet<_>>();
        if wildcard_coordinates != coordinates { return false; }
        for row in &self.rows {
            let JavaType::Named { args, .. } = &mut expected_semantic[row.actual_index] else { return false; };
            if args.get(row.type_argument_index) != Some(&row.original) { return false; }
            args[row.type_argument_index] = JavaType::Named { name: row.id.clone(), args: vec![] };
        }
        if expected_semantic != self.semantic_actuals { return false; }
        self.semantic_actuals.iter().zip(&receipt.argument_coercions).all(|(semantic, public)| self.restore(semantic) == public.actual)
            && self.semantic_substitutions.iter().map(|(n,t)| (n.clone(),self.restore(t))).collect::<Vec<_>>() == receipt.substitutions
    }
}

/// Resolution proof for a source callable. Native/synthetic calls carry None.
/// Declaration formals remain separate from invocation inference and ABI slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedInvocation {
    pub capture: Option<InvocationCaptureEvidence>,
    pub validation_error: Option<String>,
    pub pending_poly_arguments: Vec<usize>,
    pub caller_type_param_bounds: Vec<(String, JavaType)>,
    /// Arguments whose Java signature contains a generic binder, independently
    /// of whether the Java conversion itself is boxing or reference identity.
    pub generic_argument_indices: Vec<usize>,
    pub phase: InvocationPhase,
    pub layout: InvocationLayout,
    pub declaration: InvocationDeclaration,
    pub owner_substitutions: Vec<(String, JavaType)>,
    pub substitutions: Vec<(String, JavaType)>,
    /// Binders fixed by argument constraints or explicit witnesses, not defaults.
    pub inference_witnesses: Vec<String>,
    pub instantiated_params: Vec<Param>,
    pub argument_targets: Vec<JavaType>,
    pub argument_coercions: Vec<JavaCoercionEvidence>,
}

impl SelectedInvocation {
    pub fn structurally_valid(&self) -> bool {
        if self.capture.as_ref().is_some_and(|capture| !capture.matches_public(self)) { return false; }
        if self.validation_error.is_some() || !self.pending_poly_arguments.is_empty()
            || self.argument_targets.len()!=self.argument_coercions.len() { return false; }
        if !self.argument_coercions.iter().enumerate().all(|(i,e)|e.arg_index==i && e.target==self.argument_targets[i]) {return false;}
        match &self.layout {
            InvocationLayout::Fixed => self.phase!=InvocationPhase::VariableArity
                && self.instantiated_params.len()==self.argument_targets.len()
                && self.instantiated_params.iter().zip(&self.argument_targets).all(|(p,t)|p.ty==*t),
            InvocationLayout::ExpandedVarargs{fixed_count,component_type,..} => {
                self.phase==InvocationPhase::VariableArity && self.instantiated_params.len()==fixed_count+1
                    && self.argument_targets.len()>=*fixed_count
                    && matches!(self.instantiated_params.last(),Some(Param{ty:JavaType::Array(t),is_varargs:true,..}) if **t==*component_type)
                    && self.argument_targets.iter().enumerate().all(|(i,t)|if i<*fixed_count{*t==self.instantiated_params[i].ty}else{t==component_type})
            }
        }
    }
    /// The caller supplies a FORMAL ABI slot index; provenance is per ACTUAL.
    pub fn generic_formal_argument(&self,index:usize)->bool {
        if !self.structurally_valid(){return false;}
        fn contains(ty:&JavaType,names:&[&String])->bool {
            match ty {
                JavaType::Named{name,args}=>names.iter().any(|n|*n==name)||args.iter().any(|t|contains(t,names)),
                JavaType::Array(t)|JavaType::Nullable(t)=>contains(t,names),
                JavaType::Wildcard(Some(WildcardBound::Extends(t)|WildcardBound::Super(t)))=>contains(t,names),
                JavaType::Intersection(ts)=>ts.iter().any(|t|contains(t,names)),_=>false,
            }
        }
        let names=self.declaration.owner_type_params.iter().chain(&self.declaration.type_params).collect::<Vec<_>>();
        self.declaration.declared_params.get(index).is_some_and(|p|contains(&p.ty,&names))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedConstructor {
    pub invocation: Option<Box<SelectedInvocation>>,
    pub declaring_type: String,
    pub rust_name: String,
    pub constructed_type: JavaType,
    pub params: Vec<Param>,
    pub arg_coercions: Vec<JavaCoercionEvidence>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Literal(Literal),
    Var(String, crate::original_java_authority::ValueExprOrigin),
    This,
    Super,
    FieldAccess(Box<Expr>, String, crate::original_java_authority::ValueExprOrigin),
    ArrayAccess(Box<Expr>, Box<Expr>),
    ArrayCreation {
        element_type: JavaType,
        dimensions: Vec<Expr>,
        initializer: Option<Vec<Expr>>,
    },
    ArrayInitializer(Vec<Expr>),
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Ternary {
        /// Original conditional site; synthesized expressions remain unowned.
        origin: crate::original_java_authority::ConditionalExprOrigin,
        condition: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Switch {
        selector: Box<Expr>,
        cases: Vec<SwitchExprCase>,
    },
    Call {
        /// Parser-owned original site attribution. Synthesized calls retain
        /// the default unowned origin; this grants no invocation permission.
        origin: crate::original_java_authority::CallExprOrigin,
        receiver: Option<Box<Expr>>,
        name: String,
        /// Explicit Java method type witnesses, kept separate from value args.
        type_args: Vec<JavaType>,
        args: Vec<Expr>,
        resolved: Option<ResolvedCall>,
    },
    New {
        /// Original syntax provenance, independent of constructor resolution.
        /// A synthetic expression does not acquire original Java authority.
        origin: crate::original_java_authority::NewExprOrigin,
        ty: JavaType,
        /// True for Java diamond syntax (`new Type<>(...)`), distinct from
        /// constructing a raw generic type (`new Type(...)`).
        infer_type_arguments: bool,
        qualifier: Option<Box<Expr>>,
        args: Vec<Expr>,
        body: Option<Vec<Member>>,
        resolved: Option<ResolvedConstructor>,
    },
    Cast {
        origin: crate::original_java_authority::TypeOperationExprOrigin,
        ty: JavaType,
        expr: Box<Expr>,
    },
    InstanceOf {
        origin: crate::original_java_authority::TypeOperationExprOrigin,
        expr: Box<Expr>,
        ty: JavaType,
        binding: Option<String>,
    },
    Lambda {
        /// Parser-owned syntax site, separate from current body/target authority.
        origin: crate::original_java_authority::FunctionalExprOrigin,
        params: Vec<LambdaParam>,
        body: LambdaBody,
    },
    MethodReference {
        /// Parser-owned syntax site; synthetic references remain unowned.
        origin: crate::original_java_authority::FunctionalExprOrigin,
        target: String,
        method: String,
        /// Parsed receiver/ambiguous expression name. Type-only constructor
        /// targets have no expression. Resolution retains call identities here;
        /// consumers must not reconstruct this tree from `target` text.
        receiver: Option<Box<Expr>>,
    },
    ClassLiteral(JavaType, crate::original_java_authority::ClassLiteralExprOrigin),
    Unsupported {
        reason: String,
        span: Span,
    },
    Raw(String),
}

impl Expr {
    /// Parser provenance only; lookup in the owned original environment is
    /// still required before a name or member can authorize a field operation.
    pub(crate) fn value_origin(&self) -> Option<&crate::original_java_authority::ValueExprOrigin> {
        match self {
            Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => Some(origin),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LambdaParam {
    /// Declaration identity in the enclosing callable's lexical local frame.
    pub binding: Option<BindingId>,
    pub name: String,
    pub source_name: String,
    pub ty: Option<JavaType>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchExprCase {
    pub labels: Vec<SwitchLabel>,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LambdaBody {
    Expr(Box<Expr>),
    Block(Block),
}

pub(crate) fn block_mentions_this_or_super(block: &Block) -> bool {
    block.statements.iter().any(stmt_mentions_this_or_super)
}

fn stmt_mentions_this_or_super(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::VarDecl { initializer, .. } => initializer
            .as_ref()
            .is_some_and(expr_mentions_this_or_super),
        Stmt::Return(Some(expr)) => expr_mentions_this_or_super(expr),
        Stmt::Assign { target, value } => {
            expr_mentions_this_or_super(target) || expr_mentions_this_or_super(value)
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => expr_mentions_this_or_super(expr),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            expr_mentions_this_or_super(condition)
                || block_mentions_this_or_super(then_block)
                || else_block
                    .as_ref()
                    .is_some_and(block_mentions_this_or_super)
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => expr_mentions_this_or_super(condition) || block_mentions_this_or_super(body),
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter().any(stmt_mentions_this_or_super)
                || condition.as_ref().is_some_and(expr_mentions_this_or_super)
                || update.iter().any(expr_mentions_this_or_super)
                || block_mentions_this_or_super(body)
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            expr_mentions_this_or_super(iterable) || block_mentions_this_or_super(body)
        }
        Stmt::Switch { selector, cases } => {
            expr_mentions_this_or_super(selector)
                || cases.iter().any(|case| {
                    case.labels.iter().any(|label| match label {
                        SwitchLabel::Expr(expr) => expr_mentions_this_or_super(expr),
                        SwitchLabel::Default => false,
                    }) || case.statements.iter().any(stmt_mentions_this_or_super)
                })
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources.iter().any(stmt_mentions_this_or_super)
                || block_mentions_this_or_super(body)
                || catches
                    .iter()
                    .any(|catch| block_mentions_this_or_super(&catch.body))
                || finally_block
                    .as_ref()
                    .is_some_and(block_mentions_this_or_super)
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            block_mentions_this_or_super(block)
        }
        Stmt::ConstructorInvocation { args, .. } => args.iter().any(expr_mentions_this_or_super),
        Stmt::Return(None)
        | Stmt::LocalType(_)
        | Stmt::Break(_)
        | Stmt::Continue(_)
        | Stmt::Unsupported(_) => false,
    }
}

fn expr_mentions_this_or_super(expr: &Expr) -> bool {
    match expr {
        Expr::This | Expr::Super => true,
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        }
        | Expr::Unary { expr: receiver, .. }
        | Expr::Cast { expr: receiver, .. }
        | Expr::InstanceOf { expr: receiver, .. } => expr_mentions_this_or_super(receiver),
        Expr::ArrayAccess(array, index) => {
            expr_mentions_this_or_super(array) || expr_mentions_this_or_super(index)
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            dimensions.iter().any(expr_mentions_this_or_super)
                || initializer
                    .as_ref()
                    .is_some_and(|items| items.iter().any(expr_mentions_this_or_super))
        }
        Expr::ArrayInitializer(items) => items.iter().any(expr_mentions_this_or_super),
        Expr::Binary { left, right, .. } => {
            expr_mentions_this_or_super(left) || expr_mentions_this_or_super(right)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            expr_mentions_this_or_super(condition)
                || expr_mentions_this_or_super(then_expr)
                || expr_mentions_this_or_super(else_expr)
        }
        Expr::Switch { selector, cases } => {
            expr_mentions_this_or_super(selector)
                || cases.iter().any(|case| {
                    case.labels.iter().any(|label| match label {
                        SwitchLabel::Expr(expr) => expr_mentions_this_or_super(expr),
                        SwitchLabel::Default => false,
                    }) || expr_mentions_this_or_super(&case.value)
                })
        }
        Expr::Call { receiver, args, .. } => {
            receiver
                .as_ref()
                .is_some_and(|receiver| expr_mentions_this_or_super(receiver))
                || args.iter().any(expr_mentions_this_or_super)
        }
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            qualifier
                .as_ref()
                .is_some_and(|qualifier| expr_mentions_this_or_super(qualifier))
                || args.iter().any(expr_mentions_this_or_super)
                || body.as_ref().is_some_and(|members| {
                    members.iter().any(|member| match member {
                        Member::Method(method) => method
                            .body
                            .as_ref()
                            .is_some_and(block_mentions_this_or_super),
                        Member::Type(ty) => ty.members.iter().any(|member| match member {
                            Member::Method(method) => method
                                .body
                                .as_ref()
                                .is_some_and(block_mentions_this_or_super),
                            _ => false,
                        }),
                        _ => false,
                    })
                })
        }
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => expr_mentions_this_or_super(expr),
            LambdaBody::Block(block) => block_mentions_this_or_super(block),
        },
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCall {
    pub invocation: Option<Box<SelectedInvocation>>,
    pub declaring_type: String,
    pub rust_name: String,
    pub kind: CallKind,
    /// Explicit witnesses belonging to the selected generic method binder.
    pub type_args: Vec<JavaType>,
    pub return_type: JavaType,
    pub arg_target_types: Vec<JavaType>,
    pub arg_coercions: Vec<JavaCoercionEvidence>,
}

impl ResolvedCall {
    pub fn invocation_is_consistent(&self)->bool {
        self.invocation.as_ref().is_none_or(|r|r.structurally_valid()
            && r.declaration.declaring_type==self.declaring_type && r.declaration.rust_name==self.rust_name
            && r.instantiated_params.iter().map(|p|p.ty.clone()).collect::<Vec<_>>()==self.arg_target_types
            && r.argument_coercions==self.arg_coercions)
    }
}
impl ResolvedConstructor {
    pub fn invocation_is_consistent(&self)->bool {
        self.invocation.as_ref().is_none_or(|r|r.structurally_valid()
            && r.declaration.declaring_type==self.declaring_type && r.declaration.rust_name==self.rust_name
            && r.instantiated_params==self.params && r.argument_coercions==self.arg_coercions)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallKind {
    Instance,
    Static,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaCoercionEvidence {
    pub arg_index: usize,
    pub actual: JavaType,
    pub target: JavaType,
    pub kind: JavaCoercionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaCoercionKind {
    Identity,
    PrimitiveWidening,
    Boxing,
    Unboxing,
    BoxingWidening,
    ReferenceWidening,
    GenericInference,
    NullToReference,
    LambdaAdaptation,
    MethodReferenceAdaptation,
    UnknownFallback,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    Char(char),
    /// Java text not representable by Rust's Unicode-scalar String/char.
    /// Preserve the source value; emission must not substitute U+FFFD or zero.
    StringUtf16(Vec<u16>),
    CharUtf16(u16),
}

impl Literal {
    pub fn from_java_string_units(units: Vec<u16>) -> Self {
        match String::from_utf16(&units) {
            Ok(value) => Self::String(value),
            Err(_) => Self::StringUtf16(units),
        }
    }

    pub fn from_java_char_unit(unit: u16) -> Self {
        match char::from_u32(u32::from(unit)) {
            Some(value) => Self::Char(value),
            None => Self::CharUtf16(unit),
        }
    }

    pub fn java_char_unit(&self) -> Option<u16> {
        match self {
            Self::Char(value) => u16::try_from(u32::from(*value)).ok(),
            Self::CharUtf16(value) => Some(*value),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Assign,
    /// Original Java compound assignment. Left is the location expression and
    /// right is the original RHS, each occurring exactly once in the IR.
    CompoundAssign(CompoundAssignmentOp),
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    UShr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompoundAssignmentOp { Add, Sub, Mul, Div, Rem, BitAnd, BitOr, BitXor, Shl, Shr, UShr }
impl CompoundAssignmentOp {
    pub fn underlying_binary_op(self) -> BinaryOp {
        match self {
            Self::Add=>BinaryOp::Add,Self::Sub=>BinaryOp::Sub,Self::Mul=>BinaryOp::Mul,
            Self::Div=>BinaryOp::Div,Self::Rem=>BinaryOp::Rem,Self::BitAnd=>BinaryOp::BitAnd,
            Self::BitOr=>BinaryOp::BitOr,Self::BitXor=>BinaryOp::BitXor,Self::Shl=>BinaryOp::Shl,
            Self::Shr=>BinaryOp::Shr,Self::UShr=>BinaryOp::UShr,
        }
    }
}
impl BinaryOp {
    pub fn is_assignment(self) -> bool { matches!(self,Self::Assign|Self::CompoundAssign(_)) }
    pub fn arithmetic_operator(self) -> Self {
        if let Self::CompoundAssign(op)=self {op.underlying_binary_op()} else {self}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    BitNot,
    Neg,
    Pos,
    PreInc,
    PreDec,
    PostInc,
    PostDec,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualified_new_receiver_mentions_this() {
        let block = Block {
            statements: vec![Stmt::Expr(Expr::New { origin: Default::default(),
                infer_type_arguments: false,
                ty: JavaType::Named {
                    name: "Inner".to_string(),
                    args: Vec::new(),
                },
                qualifier: Some(Box::new(Expr::This)),
                args: Vec::new(),
                body: None,
                resolved: None,
            })],
        };

        assert!(block_mentions_this_or_super(&block));
    }
}
