//! Original Java declaration scaffolds with unbound Rust callback sites.
//!
//! A compiled closure proves generated metadata/bytes only. Neither this plan
//! nor its classfiles grant SOURCE execution, constructor or dispatch authority.
use crate::{
    java_ir::{self, Expr, JavaType, Member, Modifier, PrimitiveType, TypeDecl},
    original_java_authority::{
        ConstructorEdgeKind, OriginalDeclarationId, VerifiedOriginalEnvironment,
    },
    source_input::SourceEncoding,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

const BRIDGE: &str = "java2rust.generated.SourceBridge";
const BRIDGE_PATH: &str = "java2rust/generated/SourceBridge.java";
const BRIDGE_SOURCE: &str = "package java2rust.generated;\npublic final class SourceBridge { private SourceBridge() {} public static native Object invoke(int site, Object receiver, Object[] arguments); }\n";
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Debug, Clone)]
pub(crate) struct SourceUnit {
    path: PathBuf,
    source: Arc<str>,
    bytes: Arc<[u8]>,
    encoding: SourceEncoding,
}
impl SourceUnit {
    pub(crate) fn read(path: impl AsRef<Path>, encoding: SourceEncoding) -> Result<Self, String> {
        let path = path.as_ref().canonicalize().map_err(|e| e.to_string())?;
        let bytes: Arc<[u8]> = std::fs::read(&path).map_err(|e| e.to_string())?.into();
        let source = encoding.decode(&bytes).map_err(|e| e.to_string())?.into();
        Ok(Self {
            path,
            source,
            bytes,
            encoding,
        })
    }
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
    pub(crate) fn source(&self) -> &str {
        &self.source
    }
    pub(crate) fn raw_sha256(&self) -> String {
        hash(&self.bytes)
    }
    pub(crate) fn encoding(&self) -> SourceEncoding {
        self.encoding
    }
    fn validate(&self) -> Result<(), String> {
        if std::fs::read(&self.path)
            .map_err(|e| e.to_string())?
            .as_slice()
            != self.bytes.as_ref()
        {
            return Err(format!(
                "scaffold original source changed: {}",
                self.path.display()
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallbackKind {
    MethodBody,
    FieldInitializerRhs,
    InitializerStatements,
    ConstructorStatements,
    ConstructorFinalRhs,
    ConstructorArgument,
}
#[derive(Debug, Clone)]
pub(crate) struct CallbackSite {
    id: u32,
    source: PathBuf,
    owner: OriginalDeclarationId,
    declaration: Option<OriginalDeclarationId>,
    range: std::ops::Range<usize>,
    kind: CallbackKind,
    parameter_names: Vec<String>,
    java_result_type: String,
    constructor_descriptor: Option<String>,
    action_index: Option<usize>,
    argument_index: Option<usize>,
    chain_kind: Option<java_ir::ConstructorInvocationKind>,
}
impl CallbackSite {
    pub(crate) fn id(&self) -> u32 {
        self.id
    }
    pub(crate) fn source(&self) -> &Path {
        &self.source
    }
    pub(crate) fn owner(&self) -> &OriginalDeclarationId {
        &self.owner
    }
    pub(crate) fn declaration(&self) -> Option<&OriginalDeclarationId> {
        self.declaration.as_ref()
    }
    pub(crate) fn original_range(&self) -> std::ops::Range<usize> {
        self.range.clone()
    }
    pub(crate) fn kind(&self) -> CallbackKind {
        self.kind
    }
    pub(crate) fn parameter_names(&self) -> &[String] {
        &self.parameter_names
    }
    pub(crate) fn java_result_type(&self) -> &str {
        &self.java_result_type
    }
    pub(crate) fn action_index(&self) -> Option<usize> {
        self.action_index
    }
    pub(crate) fn argument_index(&self) -> Option<usize> {
        self.argument_index
    }
    pub(crate) fn chain_kind(&self) -> Option<java_ir::ConstructorInvocationKind> {
        self.chain_kind
    }
    pub(crate) fn constructor_descriptor(&self) -> Option<&str> {
        self.constructor_descriptor.as_deref()
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Frontier {
    /// A callback manifest is not a lowered/registered original algorithm.
    UnboundCallback(u32),
    /// Metadata compiles, but argument sequencing/state needs an executable plan.
    ConstructorArgumentState(u32),
    OriginalNativeMethod {
        source: PathBuf,
        range: std::ops::Range<usize>,
    },
}
#[derive(Debug, Clone)]
pub(crate) struct GeneratedSource {
    relative_path: PathBuf,
    text: Arc<str>,
}
impl GeneratedSource {
    pub(crate) fn relative_path(&self) -> &Path {
        &self.relative_path
    }
    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}
#[derive(Clone)]
pub(crate) struct ForwardingHeaderPlan {
    environment: Arc<VerifiedOriginalEnvironment>,
    source_members: crate::jvm_source_members::SourceMemberPlan,
    cast_helpers: crate::jvm_cast_helpers::CastHelperPlan,
    functional_helpers: crate::jvm_functional_helpers::FunctionalFactoryPlan,
    originals: Vec<SourceUnit>,
    sources: Vec<GeneratedSource>,
    callbacks: Vec<CallbackSite>,
    frontiers: Vec<Frontier>,
}
impl ForwardingHeaderPlan {
    pub(crate) fn sources(&self) -> &[GeneratedSource] {
        &self.sources
    }
    pub(crate) fn bridge_binary_name(&self) -> &'static str {
        BRIDGE
    }
    pub(crate) fn bridge_method_descriptor(&self) -> &'static str {
        "(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"
    }
    pub(crate) fn callbacks(&self) -> &[CallbackSite] {
        &self.callbacks
    }
    pub(crate) fn frontiers(&self) -> &[Frontier] {
        &self.frontiers
    }
    pub(crate) fn original_units(&self) -> &[SourceUnit] {
        &self.originals
    }
    pub(crate) fn matches_environment(&self, environment: &VerifiedOriginalEnvironment) -> bool {
        self.environment.as_ref() == environment
    }
    pub(crate) fn validate_unchanged(&self) -> Result<(), String> {
        self.environment.validate_unchanged()?;
        for unit in &self.originals {
            unit.validate()?;
        }
        Ok(())
    }
}

struct Edit {
    range: std::ops::Range<usize>,
    replacement: String,
}
struct Rendered {
    source_members: crate::jvm_source_members::SourceMemberPlan,
    sources: Vec<GeneratedSource>,
    callbacks: Vec<CallbackSite>,
    frontiers: Vec<Frontier>,
}
struct Emitter<'a> {
    unit: &'a SourceUnit,
    program: &'a java_ir::Program,
    environment: Option<&'a VerifiedOriginalEnvironment>,
    binary_names: &'a BTreeMap<String, String>,
    source_members: &'a mut crate::jvm_source_members::SourceMemberPlan,
    edits: Vec<Edit>,
    callbacks: &'a mut Vec<CallbackSite>,
    frontiers: &'a mut Vec<Frontier>,
}
fn children(node: tree_sitter::Node<'_>) -> Vec<tree_sitter::Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}
fn field<'a>(node: tree_sitter::Node<'a>, name: &str) -> Result<tree_sitter::Node<'a>, String> {
    node.child_by_field_name(name)
        .ok_or_else(|| format!("missing scaffold {name} on {}", node.kind()))
}
fn raw<'a>(source: &'a str, node: tree_sitter::Node<'_>) -> Result<&'a str, String> {
    source
        .get(node.byte_range())
        .ok_or_else(|| "scaffold syntax outside original UTF8 bytes".into())
}
fn find_owner(types: &[TypeDecl], range: std::ops::Range<usize>) -> Result<&TypeDecl, String> {
    fn collect<'a>(
        types: &'a [TypeDecl],
        range: &std::ops::Range<usize>,
        out: &mut Vec<&'a TypeDecl>,
    ) {
        for ty in types {
            if ty.span.start() == range.start && ty.span.end() == range.end {
                out.push(ty);
            }
            for member in &ty.members {
                if let Member::Type(child) = member {
                    collect(std::slice::from_ref(child), range, out);
                }
            }
        }
    }
    let mut found = vec![];
    collect(types, &range, &mut found);
    match found.as_slice() {
        [owner] => Ok(*owner),
        _ => Err("ambiguous/missing raw scaffold owner".into()),
    }
}
fn owner_id(owner: &TypeDecl) -> Result<&OriginalDeclarationId, String> {
    owner
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.as_ref())
        .filter(|id| id.matches_type_declaration(owner))
        .ok_or_else(|| "missing raw scaffold owner identity".into())
}
fn constant(expr: &Expr) -> bool {
    match expr {
        Expr::Literal(java_ir::Literal::Null) => false,
        Expr::Literal(_) => true,
        Expr::Unary {
            op:
                java_ir::UnaryOp::Neg
                | java_ir::UnaryOp::Pos
                | java_ir::UnaryOp::Not
                | java_ir::UnaryOp::BitNot,
            expr,
        } => constant(expr),
        _ => false,
    }
}
fn value(expression: &str, java_type: &str, ty: Option<&JavaType>) -> Result<String, String> {
    let primitive = match ty {
        Some(JavaType::Void) => return Ok(format!("{expression};")),
        Some(JavaType::Primitive(p)) => Some(*p),
        _ => match java_type.trim() {
            "boolean" => Some(PrimitiveType::Boolean),
            "byte" => Some(PrimitiveType::Byte),
            "short" => Some(PrimitiveType::Short),
            "char" => Some(PrimitiveType::Char),
            "int" => Some(PrimitiveType::Int),
            "long" => Some(PrimitiveType::Long),
            "float" => Some(PrimitiveType::Float),
            "double" => Some(PrimitiveType::Double),
            _ => None,
        },
    };
    let result = if let Some(p) = primitive {
        let (boxed, unbox) = match p {
            PrimitiveType::Boolean => ("Boolean", "booleanValue"),
            PrimitiveType::Byte => ("Byte", "byteValue"),
            PrimitiveType::Short => ("Short", "shortValue"),
            PrimitiveType::Char => ("Character", "charValue"),
            PrimitiveType::Int => ("Integer", "intValue"),
            PrimitiveType::Long => ("Long", "longValue"),
            PrimitiveType::Float => ("Float", "floatValue"),
            PrimitiveType::Double => ("Double", "doubleValue"),
        };
        format!("((java.lang.{boxed})({expression})).{unbox}()")
    } else {
        format!("({java_type})({expression})")
    };
    Ok(result)
}
fn typed_text(
    source: &str,
    ty: tree_sitter::Node<'_>,
    declaration: tree_sitter::Node<'_>,
) -> Result<String, String> {
    let mut text = raw(source, ty)?.to_string();
    if let Some(dimensions) = declaration.child_by_field_name("dimensions") {
        text.push_str(raw(source, dimensions)?);
    }
    Ok(text)
}
fn descriptor_parameters(
    descriptor: &str,
    binary_names: &BTreeMap<String, String>,
) -> Result<Vec<String>, String> {
    let bytes = descriptor.as_bytes();
    if bytes.first() != Some(&b'(') {
        return Err("invalid selected ctor descriptor".into());
    }
    let mut at = 1;
    let mut result = vec![];
    while bytes.get(at) != Some(&b')') {
        let mut dimensions = 0;
        while bytes.get(at) == Some(&b'[') {
            at += 1;
            dimensions += 1;
        }
        let Some(code) = bytes.get(at).copied() else {
            return Err("truncated selected ctor descriptor".into());
        };
        at += 1;
        let mut name = match code {
            b'Z' => "boolean".into(),
            b'B' => "byte".into(),
            b'S' => "short".into(),
            b'C' => "char".into(),
            b'I' => "int".into(),
            b'J' => "long".into(),
            b'F' => "float".into(),
            b'D' => "double".into(),
            b'L' => {
                let start = at;
                while bytes.get(at).is_some_and(|b| *b != b';') {
                    at += 1;
                }
                if bytes.get(at) != Some(&b';') {
                    return Err("unterminated ctor descriptor".into());
                }
                let binary = descriptor[start..at].replace('/', ".");
                let name =
                    match binary_names.get(&binary) {
                        Some(canonical) => canonical.clone(),
                        None if !binary.contains('$') => binary,
                        None => return Err(
                            "nested external constructor formal needs exact canonical type receipt"
                                .into(),
                        ),
                    };
                at += 1;
                name
            }
            _ => return Err("unsupported selected ctor descriptor".into()),
        };
        for _ in 0..dimensions {
            name.push_str("[]");
        }
        result.push(name);
    }
    if bytes.get(at..) != Some(b")V".as_slice()) {
        return Err("selected descriptor is not ctor".into());
    }
    Ok(result)
}

impl<'a> Emitter<'a> {
    fn callback(
        &mut self,
        owner: &TypeDecl,
        declaration: Option<&OriginalDeclarationId>,
        range: std::ops::Range<usize>,
        kind: CallbackKind,
        names: &[String],
        result: &str,
        is_static: bool,
        descriptor: Option<&str>,
    ) -> Result<String, String> {
        if range.start > range.end || self.unit.source.get(range.clone()).is_none() {
            return Err("invalid callback original range".into());
        }
        let id = u32::try_from(self.callbacks.len()).map_err(|_| "too many scaffold callbacks")?;
        self.callbacks.push(CallbackSite {
            id,
            source: self.unit.path.clone(),
            owner: owner_id(owner)?.clone(),
            declaration: declaration.cloned(),
            range,
            kind,
            parameter_names: names.to_vec(),
            java_result_type: result.into(),
            constructor_descriptor: descriptor.map(str::to_string),
            action_index: None,
            argument_index: None,
            chain_kind: None,
        });
        self.frontiers.push(Frontier::UnboundCallback(id));
        Ok(format!(
            "{BRIDGE}.invoke({id}, {}, new java.lang.Object[]{{{}}})",
            if is_static { "null" } else { "this" },
            names.join(", ")
        ))
    }
    fn params(&self, declaration: tree_sitter::Node<'_>) -> Result<Vec<String>, String> {
        let params = field(declaration, "parameters")?;
        children(params)
            .into_iter()
            .map(|param| {
                if !matches!(param.kind(), "formal_parameter" | "spread_parameter") {
                    return Err("unsupported scaffold receiver/parameter syntax".into());
                }
                let name = param
                    .child_by_field_name("name")
                    .or_else(|| {
                        children(param)
                            .into_iter()
                            .find(|child| child.kind() == "variable_declarator")
                            .and_then(|child| child.child_by_field_name("name"))
                    })
                    .ok_or("missing original scaffold parameter name")?;
                Ok(raw(&self.unit.source, name)?.to_string())
            })
            .collect()
    }
    fn field_type(
        &self,
        owner_node: tree_sitter::Node<'_>,
        declaration: &java_ir::FieldDecl,
    ) -> Result<String, String> {
        for member in children(field(owner_node, "body")?) {
            if matches!(member.kind(), "field_declaration" | "constant_declaration") {
                for declarator in children(member)
                    .into_iter()
                    .filter(|n| n.kind() == "variable_declarator")
                {
                    if declarator.byte_range() == (declaration.span.start()..declaration.span.end())
                    {
                        return typed_text(&self.unit.source, field(member, "type")?, declarator);
                    }
                }
            }
        }
        Err("missing exact original field declaration syntax".into())
    }
    fn method(&mut self, owner: &TypeDecl, node: tree_sitter::Node<'_>) -> Result<(), String> {
        let methods = owner
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Method(m)
                    if m.span.start() == node.start_byte() && m.span.end() == node.end_byte() =>
                {
                    Some(m)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let [method] = methods.as_slice() else {
            return Err("ambiguous raw method syntax".into());
        };
        let declaring = owner_id(owner)?;
        let original = method
            .original_type_context
            .as_ref()
            .and_then(|index| index.named_declaration_at(method.span, "method_declaration"))
            .filter(|id| id.is_direct_method_of(declaring))
            .ok_or("wrong original method scaffold owner")?;
        let Some(body) = node.child_by_field_name("body") else {
            if method.modifiers.contains(&Modifier::Native) {
                self.frontiers.push(Frontier::OriginalNativeMethod {
                    source: self.unit.path.clone(),
                    range: node.byte_range(),
                });
            }
            return Ok(());
        };
        let names = self.params(node)?;
        let result = typed_text(&self.unit.source, field(node, "type")?, node)?;
        let call = self.callback(
            owner,
            Some(original),
            body.byte_range(),
            CallbackKind::MethodBody,
            &names,
            &result,
            method.modifiers.contains(&Modifier::Static),
            None,
        )?;
        let replacement = if method.return_type == JavaType::Void {
            format!("{{ {call}; }}")
        } else {
            format!(
                "{{ return {}; }}",
                value(&call, &result, Some(&method.return_type))?
            )
        };
        self.edits.push(Edit {
            range: body.byte_range(),
            replacement,
        });
        Ok(())
    }
    fn fields(&mut self, owner: &TypeDecl, node: tree_sitter::Node<'_>) -> Result<(), String> {
        for declarator in children(node)
            .into_iter()
            .filter(|n| n.kind() == "variable_declarator")
        {
            let fields = owner
                .members
                .iter()
                .filter_map(|m| match m {
                    Member::Field(f)
                        if f.span.start() == declarator.start_byte()
                            && f.span.end() == declarator.end_byte() =>
                    {
                        Some(f)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let [declaration] = fields.as_slice() else {
                return Err("ambiguous raw field syntax".into());
            };
            let declaring = owner_id(owner)?;
            let original = declaration
                .original_type_use
                .as_ref()
                .map(|origin| origin.declaration())
                .filter(|id| id.is_direct_field_of(declaring))
                .ok_or("wrong original field scaffold owner")?;
            let Some(initializer) = declarator.child_by_field_name("value") else {
                continue;
            };
            let expr = declaration
                .initializer
                .as_ref()
                .ok_or("missing original field initializer")?;
            // Preserve only literal/unary primitive or String constant variables.
            // Array/reference final fields never become immutable value constants.
            if declaration.modifiers.contains(&Modifier::Final)
                && matches!(declaration.ty, JavaType::Primitive(_) | JavaType::String)
                && constant(expr)
            {
                continue;
            }
            if declaration.modifiers.contains(&Modifier::Final)
                && matches!(declaration.ty, JavaType::Primitive(_) | JavaType::String)
                && matches!(
                    expr,
                    Expr::Var(_, _)
                        | Expr::FieldAccess(..)
                        | Expr::Binary { .. }
                        | Expr::Cast { .. }
                        | Expr::Ternary { .. }
                )
            {
                return Err(
                    "scalar constant expression needs exact ConstantValue classification".into(),
                );
            }
            let result = typed_text(&self.unit.source, field(node, "type")?, declarator)?;
            let call = self.callback(
                owner,
                Some(original),
                initializer.byte_range(),
                CallbackKind::FieldInitializerRhs,
                &[],
                &result,
                declaration.modifiers.contains(&Modifier::Static),
                None,
            )?;
            self.edits.push(Edit {
                range: initializer.byte_range(),
                replacement: value(&call, &result, Some(&declaration.ty))?,
            });
        }
        Ok(())
    }
    fn actions(
        &mut self,
        owner: &TypeDecl,
        owner_node: tree_sitter::Node<'_>,
        declaration: Option<&OriginalDeclarationId>,
        actions: &[crate::jvm_constructor_actions::Action<'_>],
        names: &[String],
        range: std::ops::Range<usize>,
        phase: crate::jvm_constructor_actions::Phase,
    ) -> Result<String, String> {
        use crate::jvm_constructor_actions::Action;
        let mut result = String::new();
        for (action_index, action) in actions.iter().enumerate() {
            match action {
                Action::Statements { phase: actual, .. } if *actual == phase => {
                    let kind = if phase == crate::jvm_constructor_actions::Phase::Body {
                        CallbackKind::ConstructorStatements
                    } else {
                        CallbackKind::InitializerStatements
                    };
                    let call = self.callback(
                        owner,
                        declaration,
                        range.clone(),
                        kind,
                        names,
                        "void",
                        false,
                        None,
                    )?;
                    self.callbacks.last_mut().unwrap().action_index = Some(action_index);
                    result.push_str(&format!("{call};\n"));
                }
                Action::FinalStore {
                    phase: actual,
                    field,
                    ..
                } if *actual == phase => {
                    let ty = self.field_type(owner_node, field)?;
                    let call = self.callback(
                        owner,
                        declaration,
                        range.clone(),
                        CallbackKind::ConstructorFinalRhs,
                        names,
                        &ty,
                        false,
                        None,
                    )?;
                    self.callbacks.last_mut().unwrap().action_index = Some(action_index);
                    let original = field
                        .original_type_use
                        .as_ref()
                        .ok_or("missing final store field origin")?
                        .declaration();
                    result.push_str(&format!(
                        "this.{} = {};\n",
                        original.original_name(),
                        value(&call, &ty, Some(&field.ty))?
                    ));
                }
                _ => {}
            }
        }
        Ok(result)
    }
    fn constructor(
        &mut self,
        owner: &TypeDecl,
        owner_node: tree_sitter::Node<'_>,
        node: tree_sitter::Node<'_>,
    ) -> Result<(), String> {
        let constructors = owner
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Constructor(c)
                    if c.span.start() == node.start_byte() && c.span.end() == node.end_byte() =>
                {
                    Some(c)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let [constructor] = constructors.as_slice() else {
            return Err("ambiguous original scaffold constructor".into());
        };
        let planned = crate::jvm_constructor_actions::plan(owner, constructor)
            .map_err(|e| format!("constructor action frontier: {e:?}"))?;
        let body = field(node, "body")?;
        let names = self.params(node)?;
        let mut replacement = String::from("{\n");
        let kind = match planned.chain() {
            crate::constructor_plan::ConstructorChainEntry::ImplicitSuper => {
                ConstructorEdgeKind::ImplicitSuper
            }
            crate::constructor_plan::ConstructorChainEntry::Explicit {
                kind: java_ir::ConstructorInvocationKind::This,
                ..
            } => ConstructorEdgeKind::This,
            crate::constructor_plan::ConstructorChainEntry::Explicit { .. } => {
                ConstructorEdgeKind::Super
            }
        };
        let environment = self
            .environment
            .ok_or("constructor metadata requires owned original selection")?;
        let selected = environment
            .constructor_chain_selection(&self.unit.path, planned.original(), kind)?
            .ok_or("missing exact original constructor selection")?;
        if selected.caller_owner() != owner_id(owner)? {
            return Err("constructor selection wrong caller owner".into());
        }
        if kind != ConstructorEdgeKind::ImplicitSuper {
            let statement = children(body)
                .into_iter()
                .find(|n| !matches!(n.kind(), "line_comment" | "block_comment"))
                .filter(|n| n.kind() == "explicit_constructor_invocation")
                .ok_or("missing original this/super statement syntax")?;
            let args = field(statement, "arguments")?;
            let prefix = self
                .unit
                .source
                .get(statement.start_byte()..args.start_byte())
                .ok_or("constructor prefix outside original source")?
                .trim();
            if prefix != "this" && prefix != "super" {
                return Err(
                    "qualified/generic constructor chain needs an explicit scaffold recipe".into(),
                );
            }
            let arguments = children(args)
                .into_iter()
                .filter(|n| !matches!(n.kind(), "line_comment" | "block_comment"))
                .collect::<Vec<_>>();
            // A pre-this frame may be enabled only when EVERY original
            // argument, including retained literal/parameter spelling, has a
            // genuine same-chain applicability receipt. Missing/unsupported
            // evidence leaves this metadata scaffold explicitly nonexecutable.
            let mut chain_supported = true;
            let mut instantiated = None;
            for (argument_index, argument) in arguments.iter().enumerate() {
                let receipt = environment.constructor_chain_argument(
                    &self.unit.path,
                    planned.original(),
                    kind,
                    argument_index,
                )?;
                let Some(receipt) = receipt else {
                    chain_supported = false;
                    continue;
                };
                let target = receipt.target();
                let span = receipt.argument_span();
                if receipt.caller() != planned.original()
                    || receipt.chain_kind() != kind
                    || receipt.argument_index() != argument_index
                    || receipt.argument_count() != arguments.len()
                    || span.start() != argument.start_byte()
                    || span.end() != argument.end_byte()
                    || Some(receipt.chain_span()) != selected.original_site()
                    || target.kind() != selected.kind()
                    || target.caller() != selected.caller()
                    || target.target_binary_owner() != selected.target_binary_owner()
                    || target.target_module() != selected.target_module()
                    || target.target_origin() != selected.target_origin()
                    || target.target_source_declaration() != selected.target_source_declaration()
                    || target.target_source_owner() != selected.target_source_owner()
                    || receipt.declared_erasure_descriptor()
                        != selected.declared_erasure_descriptor()
                {
                    return Err(
                        "constructor argument receipt differs from exact original chain/index"
                            .into(),
                    );
                }
                if let Some(previous) = instantiated.as_deref() {
                    if previous != receipt.instantiated_descriptor() {
                        return Err("constructor arguments disagree on instantiated target".into());
                    }
                } else {
                    instantiated = Some(receipt.instantiated_descriptor().to_owned());
                }
                chain_supported &= receipt.frontier().is_none()
                    && receipt.frame_readonly()
                    && receipt.conversion().is_some();
            }
            let descriptor = if chain_supported {
                instantiated
                    .as_deref()
                    .unwrap_or(selected.declared_erasure_descriptor())
            } else {
                selected.declared_erasure_descriptor()
            };
            let parameter_types = descriptor_parameters(descriptor, self.binary_names)?;
            if arguments.len() != parameter_types.len() {
                return Err(
                    "constructor varargs/hidden argument layout requires explicit plan".into(),
                );
            }
            let mut rendered = vec![];
            for (argument_index, (argument, ty)) in
                arguments.into_iter().zip(parameter_types).enumerate()
            {
                let spelling = raw(&self.unit.source, argument)?;
                let pure = matches!(
                    argument.kind(),
                    "null_literal"
                        | "true"
                        | "false"
                        | "decimal_integer_literal"
                        | "hex_integer_literal"
                        | "octal_integer_literal"
                        | "binary_integer_literal"
                        | "decimal_floating_point_literal"
                        | "hex_floating_point_literal"
                        | "character_literal"
                        | "string_literal"
                ) || argument.kind() == "identifier"
                    && names.iter().any(|name| name == spelling);
                if pure {
                    rendered.push(spelling.to_string());
                } else {
                    let id = self.callbacks.len() as u32;
                    let call = self.callback(
                        owner,
                        Some(planned.original()),
                        argument.byte_range(),
                        CallbackKind::ConstructorArgument,
                        &names,
                        &ty,
                        true,
                        Some(selected.declared_erasure_descriptor()),
                    )?;
                    let site = self.callbacks.last_mut().unwrap();
                    site.argument_index = Some(argument_index);
                    site.chain_kind = Some(if kind == ConstructorEdgeKind::This {
                        java_ir::ConstructorInvocationKind::This
                    } else {
                        java_ir::ConstructorInvocationKind::Super
                    });
                    if !chain_supported {
                        self.frontiers.push(Frontier::ConstructorArgumentState(id));
                    }
                    rendered.push(value(&call, &ty, None)?);
                }
            }
            replacement.push_str(&format!(
                "{}({});\n",
                if kind == ConstructorEdgeKind::This {
                    "this"
                } else {
                    "super"
                },
                rendered.join(", ")
            ));
        }
        replacement.push_str(&self.actions(
            owner,
            owner_node,
            Some(planned.original()),
            planned.actions(),
            &names,
            body.byte_range(),
            crate::jvm_constructor_actions::Phase::Body,
        )?);
        replacement.push('}');
        self.edits.push(Edit {
            range: body.byte_range(),
            replacement,
        });
        Ok(())
    }
    fn initializer(
        &mut self,
        owner: &TypeDecl,
        owner_node: tree_sitter::Node<'_>,
        node: tree_sitter::Node<'_>,
        is_static: bool,
    ) -> Result<(), String> {
        if is_static {
            if owner.members.iter().any(|m|matches!(m,Member::Field(f)if f.modifiers.contains(&Modifier::Static)&&f.modifiers.contains(&Modifier::Final)&&f.initializer.is_none())) {
                return Err("blank static-final block publication needs an explicit action plan".into());
            }
            let body = children(node)
                .into_iter()
                .find(|n| n.kind() == "block")
                .ok_or("missing static initializer block")?;
            let call = self.callback(
                owner,
                None,
                body.byte_range(),
                CallbackKind::InitializerStatements,
                &[],
                "void",
                true,
                None,
            )?;
            self.edits.push(Edit {
                range: body.byte_range(),
                replacement: format!("{{ {call}; }}"),
            });
        } else {
            let initializers = owner
                .members
                .iter()
                .filter_map(|m| match m {
                    Member::InstanceInitializer(i)
                        if i.span().start() == node.start_byte()
                            && i.span().end() == node.end_byte() =>
                    {
                        Some(i)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let [initializer] = initializers.as_slice() else {
                return Err("ambiguous original instance initializer".into());
            };
            let actions = crate::jvm_constructor_actions::initializer_actions(owner, initializer)
                .map_err(|e| format!("initializer action frontier: {e:?}"))?;
            let code = self.actions(
                owner,
                owner_node,
                None,
                &actions,
                &[],
                node.byte_range(),
                crate::jvm_constructor_actions::Phase::Initializers,
            )?;
            self.edits.push(Edit {
                range: node.byte_range(),
                replacement: format!("{{\n{code}}}"),
            });
        }
        Ok(())
    }
    fn owner(&mut self, node: tree_sitter::Node<'_>) -> Result<(), String> {
        if !matches!(node.kind(), "class_declaration" | "interface_declaration") {
            return Err(format!("unsupported scaffold owner kind {}", node.kind()));
        }
        let program = self.program;
        let owner = find_owner(&program.types, node.byte_range())?;
        owner_id(owner)?;
        if owner
            .source_names
            .as_ref()
            .is_some_and(|n| n.canonical == BRIDGE)
        {
            return Err("SOURCE owner collides with reserved external Bridge".into());
        }
        for member in children(field(node, "body")?) {
            match member.kind() {
                "method_declaration" => self.method(owner, member)?,
                "constructor_declaration" => self.constructor(owner, node, member)?,
                "field_declaration" | "constant_declaration" => self.fields(owner, member)?,
                "static_initializer" => self.initializer(owner, node, member, true)?,
                "block" => self.initializer(owner, node, member, false)?,
                "class_declaration" | "interface_declaration" => self.owner(member)?,
                "line_comment" | "block_comment" => {}
                _ => {
                    return Err(format!(
                        "unsupported scaffold member kind {}",
                        member.kind()
                    ));
                }
            }
        }
        // A method reference needs its genuine lexical lookup owner. Do not
        // attribute a nested/anonymous/local class's references to this owner.
        fn owns_reference(node: tree_sitter::Node<'_>) -> bool {
            if node.kind() == "method_reference" { return true; }
            if matches!(node.kind(), "class_declaration" | "interface_declaration"
                | "enum_declaration" | "record_declaration" | "annotation_type_declaration"
                | "class_body") { return false; }
            children(node).into_iter().any(owns_reference)
        }
        let body = field(node, "body")?;
        if self.environment.is_some() && children(body).into_iter().any(owns_reference) {
            let names = owner.source_names.as_ref().ok_or("Source lookup owner names missing")?;
            let mut replacement = self.source_members.add_lookup(
                owner_id(owner)?.clone(), &names.binary, &self.unit.source,
            )?;
            for observation in self.environment.unwrap().functional_observations() {
                if observation.source()!=self.unit.path() {continue;}
                let Some(reference)=observation.selected_reference() else {continue};
                if reference.lexical_owner().source_declaration()!=Some(owner_id(owner)?) {continue;}
                if let Some(text)=self.source_members.add_reference(reference,owner_id(owner)?,&self.unit.source)? {
                    replacement.push_str(&text);
                }
            }
            let at = body.end_byte().checked_sub(1).ok_or("Source lookup body boundary missing")?;
            self.edits.push(Edit { range: at..at, replacement });
        }
        Ok(())
    }
}

fn render(
    units: &[SourceUnit],
    environment: Option<&VerifiedOriginalEnvironment>,
) -> Result<Rendered, String> {
    let mut sources = vec![];
    let mut source_members = crate::jvm_source_members::SourceMemberPlan::default();
    if let Some(environment)=environment {source_members.bind_environment(environment);}
    let mut callbacks = vec![];
    let mut frontiers = vec![];
    let mut paths = BTreeSet::new();
    let mut binary_names = BTreeMap::new();
    fn census(types: &[TypeDecl], names: &mut BTreeMap<String, String>) -> Result<(), String> {
        for ty in types {
            let original = ty
                .source_names
                .as_ref()
                .ok_or("missing source type names")?;
            if names
                .insert(original.binary.clone(), original.canonical.clone())
                .is_some()
            {
                return Err("duplicate original binary owner".into());
            }
            for member in &ty.members {
                if let Member::Type(child) = member {
                    census(std::slice::from_ref(child), names)?;
                }
            }
        }
        Ok(())
    }
    for unit in units {
        let parsed = crate::parser::parse_java_source(&unit.source);
        census(&parsed.program.types, &mut binary_names)?;
    }
    for unit in units {
        let parsed = crate::parser::parse_java_source(&unit.source);
        if parsed.diagnostics.has_errors() {
            return Err("scaffold original parse failed".into());
        }
        if let Some(environment) = environment {
            environment.bind_index(&unit.path, &parsed.original_syntax)?;
        }
        let normalized = crate::java_literal::normalize_unicode_escape_spelling(&unit.source)?;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .map_err(|e| e.to_string())?;
        let mut tree = parser
            .parse(normalized.source.as_ref(), None)
            .ok_or("scaffold tree unavailable")?;
        normalized.restore_tree_ranges(&mut tree);
        if tree.root_node().has_error() {
            return Err("scaffold original syntax is erroneous".into());
        }
        let mut qualifier_shadow = false;
        fn qualifier(node: tree_sitter::Node<'_>, source: &str, found: &mut bool) {
            if node.kind() == "identifier" && source.get(node.byte_range()) == Some("java2rust") {
                *found = true;
            }
            for child in children(node) {
                qualifier(child, source, found);
            }
        }
        qualifier(tree.root_node(), &unit.source, &mut qualifier_shadow);
        if qualifier_shadow {
            return Err("original identifier shadows reserved Bridge qualifier".into());
        }
        let mut emitter = Emitter {
            unit,
            program: &parsed.program,
            environment,
            binary_names: &binary_names,
            source_members: &mut source_members,
            edits: vec![],
            callbacks: &mut callbacks,
            frontiers: &mut frontiers,
        };
        for declaration in children(tree.root_node()) {
            match declaration.kind() {
                "class_declaration" | "interface_declaration" => {
                    emitter.owner(declaration)?;
                }
                "package_declaration" | "import_declaration" | "line_comment" | "block_comment" => {
                }
                _ => {
                    return Err(format!(
                        "unsupported scaffold unit item {}",
                        declaration.kind()
                    ));
                }
            }
        }
        emitter.edits.sort_by_key(|edit| edit.range.start);
        let mut text = String::new();
        let mut end = 0;
        for edit in emitter.edits {
            if edit.range.start < end || edit.range.end < edit.range.start {
                return Err("overlapping scaffold syntax edits".into());
            }
            text.push_str(
                unit.source
                    .get(end..edit.range.start)
                    .ok_or("invalid original scaffold edit boundary")?,
            );
            text.push_str(&edit.replacement);
            end = edit.range.end;
        }
        text.push_str(unit.source.get(end..).ok_or("invalid scaffold suffix")?);
        let mut relative = PathBuf::new();
        if let Some(package) = &parsed.program.package {
            for component in package.split('.') {
                if component.is_empty() || component.contains(['/', '\\']) {
                    return Err("invalid scaffold package path".into());
                }
                relative.push(component);
            }
        }
        relative.push(
            unit.path
                .file_name()
                .ok_or("source unit filename missing")?,
        );
        if relative == Path::new(BRIDGE_PATH) || !paths.insert(relative.clone()) {
            return Err("duplicate/reserved scaffold unit path".into());
        }
        sources.push(GeneratedSource {
            relative_path: relative,
            text: text.into(),
        });
    }
    sources.push(GeneratedSource {
        relative_path: BRIDGE_PATH.into(),
        text: BRIDGE_SOURCE.into(),
    });
    Ok(Rendered {
        source_members,
        sources,
        callbacks,
        frontiers,
    })
}

pub(crate) fn plan(
    environment: Arc<VerifiedOriginalEnvironment>,
    units: &[SourceUnit],
) -> Result<ForwardingHeaderPlan, String> {
    if units.is_empty() {
        return Err("scaffold needs exact original source units".into());
    }
    environment.validate_unchanged()?;
    for unit in units {
        unit.validate()?;
    }
    let mut rendered = render(units, Some(&environment))?;
    let cast_helpers = crate::jvm_cast_helpers::CastHelperPlan::build(environment.clone(), units)?;
    if let Some((relative_path, text)) = cast_helpers.generated_source()? {
        if rendered
            .sources
            .iter()
            .any(|source| source.relative_path == relative_path)
        {
            return Err("cast helper path collides with an original generated source".into());
        }
        rendered.sources.push(GeneratedSource {
            relative_path,
            text: text.into(),
        });
    }
    let functional_helpers = crate::jvm_functional_helpers::FunctionalFactoryPlan::build(
        environment.clone(), units, rendered.callbacks.len(),
    )?;
    for (relative_path, text) in functional_helpers.generated_sources() {
        if rendered.sources.iter().any(|source| source.relative_path == relative_path) {
            return Err("functional helper path collides with generated source".into());
        }
        rendered.sources.push(GeneratedSource { relative_path, text: text.into() });
    }
    environment.validate_unchanged()?;
    for unit in units {
        unit.validate()?;
    }
    Ok(ForwardingHeaderPlan {
        environment,
        source_members: rendered.source_members,
        cast_helpers,
        functional_helpers,
        originals: units.to_vec(),
        sources: rendered.sources,
        callbacks: rendered.callbacks,
        frontiers: rendered.frontiers,
    })
}

#[derive(Debug, Clone)]
pub(crate) struct JavacRequest {
    pub(crate) jdk_home: PathBuf,
    /// Must not exist. All generated sources and classes remain inside it.
    pub(crate) workspace: PathBuf,
    /// Explicit metadata dependencies; no ambient CLASSPATH/source lookup.
    pub(crate) classpath: Vec<PathBuf>,
}
#[derive(Clone)]
pub(crate) struct ExpectedDefinitionClosure {
    plan: ForwardingHeaderPlan,
    classes: BTreeMap<String, Arc<[u8]>>,
    source_members: crate::jvm_source_members::SourceMemberCatalog,
    cast_helpers: crate::jvm_cast_helpers::CastHelperCatalog,
    functional_helpers: crate::jvm_functional_helpers::FunctionalFactoryCatalog,
    tool_sha256: BTreeMap<PathBuf, String>,
    dependency_sha256: BTreeMap<PathBuf, String>,
    javac_arguments: Vec<std::ffi::OsString>,
}
impl ExpectedDefinitionClosure {
    pub(crate) fn source_members(&self) -> &crate::jvm_source_members::SourceMemberCatalog {
        &self.source_members
    }
    pub(crate) fn functional_helpers(&self) -> &crate::jvm_functional_helpers::FunctionalFactoryCatalog {
        &self.functional_helpers
    }
    pub(crate) fn cast_helpers(&self) -> &crate::jvm_cast_helpers::CastHelperCatalog {
        &self.cast_helpers
    }
    pub(crate) fn plan(&self) -> &ForwardingHeaderPlan {
        &self.plan
    }
    pub(crate) fn classes(&self) -> &BTreeMap<String, Arc<[u8]>> {
        &self.classes
    }
    pub(crate) fn tool_sha256(&self) -> &BTreeMap<PathBuf, String> {
        &self.tool_sha256
    }
    pub(crate) fn dependency_sha256(&self) -> &BTreeMap<PathBuf, String> {
        &self.dependency_sha256
    }
    pub(crate) fn javac_arguments(&self) -> &[std::ffi::OsString] {
        &self.javac_arguments
    }
    /// Definition/metadata input bytes, never a SOURCE executable receipt.
    pub(crate) fn class_bytes(&self, binary_name: &str) -> Option<&[u8]> {
        self.classes.get(binary_name).map(|bytes| bytes.as_ref())
    }
}
fn file_rows(paths: &[PathBuf]) -> Result<BTreeMap<PathBuf, String>, String> {
    fn visit(path: &Path, rows: &mut BTreeMap<PathBuf, String>) -> Result<(), String> {
        let metadata = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("symlinked scaffold dependency inventory is unsupported".into());
        }
        if metadata.is_dir() {
            let mut entries = std::fs::read_dir(path)
                .map_err(|e| e.to_string())?
                .map(|e| e.map(|e| e.path()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            entries.sort();
            for entry in entries {
                visit(&entry, rows)?;
            }
        } else if metadata.is_file() {
            rows.insert(
                path.to_path_buf(),
                hash(&std::fs::read(path).map_err(|e| e.to_string())?),
            );
        } else {
            return Err("nonfile scaffold input".into());
        }
        Ok(())
    }
    let mut rows = BTreeMap::new();
    for path in paths {
        visit(path, &mut rows)?;
    }
    Ok(rows)
}
fn run_javac(program: &Path, args: &[std::ffi::OsString], workspace: &Path) -> Result<(), String> {
    use std::{
        process::{Child, Command, Stdio},
        time::{Duration, Instant},
    };
    struct OwnedChild(Option<Child>);
    impl Drop for OwnedChild {
        fn drop(&mut self) {
            if let Some(child) = &mut self.0 {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
    let stdout =
        std::fs::File::create(workspace.join("javac.stdout")).map_err(|e| e.to_string())?;
    let stderr =
        std::fs::File::create(workspace.join("javac.stderr")).map_err(|e| e.to_string())?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(workspace)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr);
    for name in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(name);
    }
    command.env("RUST_MIN_STACK", "8388608");
    let mut child = OwnedChild(Some(command.spawn().map_err(|e| e.to_string())?));
    let start = Instant::now();
    loop {
        let status = child
            .0
            .as_mut()
            .unwrap()
            .try_wait()
            .map_err(|e| e.to_string())?;
        if let Some(status) = status {
            // try_wait has reaped the direct process; wait is idempotent and
            // makes ownership completion explicit before dropping the guard.
            child
                .0
                .as_mut()
                .unwrap()
                .wait()
                .map_err(|e| e.to_string())?;
            child.0 = None;
            if status.success() {
                return Ok(());
            }
            return Err(format!(
                "scaffold javac failed ({status}): {}",
                std::fs::read_to_string(workspace.join("javac.stderr")).unwrap_or_default()
            ));
        }
        if start.elapsed() > Duration::from_secs(120) {
            return Err("scaffold javac timed out; owned child killed/reaped".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(crate) fn compile_headers(
    plan: &ForwardingHeaderPlan,
    request: &JavacRequest,
) -> Result<ExpectedDefinitionClosure, String> {
    plan.validate_unchanged()?;
    plan.environment.validate_jdk_home(&request.jdk_home)?;
    let jdk = request.jdk_home.canonicalize().map_err(|e| e.to_string())?;
    let tools = ["bin/java", "bin/javac", "lib/modules", "release"]
        .map(|part| jdk.join(part).canonicalize().map_err(|e| e.to_string()))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let before_tools = file_rows(&tools)?;
    let dependencies = request
        .classpath
        .iter()
        .map(|path| path.canonicalize().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let before_dependencies = file_rows(&dependencies)?;
    if request.workspace.exists() {
        return Err("scaffold javac workspace must be fresh".into());
    }
    std::fs::create_dir_all(&request.workspace).map_err(|e| e.to_string())?;
    let workspace = request
        .workspace
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let result = (|| {
        let source_root = workspace.join("sources");
        let classes_root = workspace.join("classes");
        std::fs::create_dir_all(&source_root).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&classes_root).map_err(|e| e.to_string())?;
        let mut source_paths = vec![];
        for source in &plan.sources {
            if source
                .relative_path
                .components()
                .any(|part| !matches!(part, std::path::Component::Normal(_)))
            {
                return Err("invalid generated source path".into());
            }
            let path = source_root.join(&source.relative_path);
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&path, source.text.as_bytes()).map_err(|e| e.to_string())?;
            source_paths.push(path);
        }
        let classpath = if dependencies.is_empty() {
            workspace.join("empty-classpath").into_os_string()
        } else {
            std::env::join_paths(&dependencies).map_err(|e| e.to_string())?
        };
        let mut args: Vec<std::ffi::OsString> = [
            "-J-Xss8m",
            "-proc:none",
            "-g",
            "-encoding",
            "UTF-8",
            "-sourcepath",
            "",
            "-classpath",
        ]
        .map(Into::into)
        .to_vec();
        args.push(classpath);
        args.push("-d".into());
        args.push(classes_root.clone().into_os_string());
        args.extend(
            source_paths
                .iter()
                .map(|path| path.clone().into_os_string()),
        );
        run_javac(&jdk.join("bin/javac"), &args, &workspace)?;
        // Inputs generated from the immutable plan must not be rewritten by a
        // compiler/plugin. Processing is disabled; still check exact bytes.
        for (source, path) in plan.sources.iter().zip(&source_paths) {
            if std::fs::read(path).map_err(|e| e.to_string())?.as_slice() != source.text.as_bytes()
            {
                return Err("generated scaffold source changed during javac".into());
            }
        }
        let rows = file_rows(std::slice::from_ref(&classes_root))?;
        let mut classes = BTreeMap::new();
        for path in rows.keys() {
            if path.extension().and_then(|s| s.to_str()) != Some("class") {
                return Err("unexpected nonclass scaffold compiler output".into());
            }
            let relative = path
                .strip_prefix(&classes_root)
                .map_err(|e| e.to_string())?;
            let binary = relative
                .with_extension("")
                .components()
                .map(|part| part.as_os_str().to_str().ok_or("nonUTF8 class name"))
                .collect::<Result<Vec<_>, _>>()?
                .join(".");
            let bytes: Arc<[u8]> = std::fs::read(path).map_err(|e| e.to_string())?.into();
            if bytes.get(..4) != Some(b"\xca\xfe\xba\xbe".as_slice()) {
                return Err("invalid scaffold classfile magic".into());
            }
            classes.insert(binary, bytes);
        }
        if classes.is_empty() {
            return Err("scaffold compiler emitted no definitions".into());
        }
        let cast_helpers = plan.cast_helpers.authenticate(&classes)?;
        let functional_helpers = plan.functional_helpers.authenticate(&classes)?;
        let source_members = plan.source_members.authenticate(&classes)?;
        Ok(ExpectedDefinitionClosure {
            plan: plan.clone(),
            classes,
            source_members,
            cast_helpers,
            functional_helpers,
            tool_sha256: before_tools.clone(),
            dependency_sha256: before_dependencies.clone(),
            javac_arguments: args,
        })
    })();
    // Verify even failed compiler runs. No compilation failure becomes success.
    let post = plan
        .validate_unchanged()
        .and_then(|()| plan.environment.validate_jdk_home(&request.jdk_home))
        .and_then(|()| {
            if file_rows(&tools)? == before_tools
                && file_rows(&dependencies)? == before_dependencies
            {
                Ok(())
            } else {
                Err("scaffold tool/dependency inputs changed".into())
            }
        });
    post?;
    result
}

#[cfg(test)]
#[path = "jvm_source_scaffold_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "jvm_cast_helper_scaffold_tests.rs"]
mod cast_helper_scaffold_contracts;

#[cfg(test)]
#[path = "jvm_source_member_scaffold_tests.rs"]
mod source_member_scaffold_contracts;

#[cfg(test)]
#[path = "jvm_prethis_scaffold_selection_tests.rs"]
mod prethis_scaffold_selection_contracts;
