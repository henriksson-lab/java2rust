//! Owned javac functional typing and original-body/GEN implementation identity.
//! These immutable observations are not current-body, factory or execution grants.
use super::*;
use crate::{diagnostics::Span, jvm_class_metadata as classfile};
use executable_selection::{path, span};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
mod method_references;
pub(crate) use method_references::VerifiedMethodReferenceSelection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FunctionalBodyKind {
    Expression,
    Block,
    Reference,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FunctionalReturnConversion { Identity, NullReference, ReferenceWiden }
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedFunctionalReturnSite {
    span: Span,
    graph: Option<OriginalJavaTypeSelection>,
    erased: Option<OriginalJavaTypeSelection>,
    descriptor: String,
    conversion: FunctionalReturnConversion,
}
impl VerifiedFunctionalReturnSite {
    pub(crate) fn operand_span(&self)->Span {self.span}
    pub(crate) fn actual_graph(&self)->Option<&OriginalJavaTypeSelection>{self.graph.as_ref()}
    pub(crate) fn actual_erased_graph(&self)->Option<&OriginalJavaTypeSelection>{self.erased.as_ref()}
    pub(crate) fn actual_descriptor(&self)->&str{&self.descriptor}
    pub(crate) fn conversion(&self)->FunctionalReturnConversion{self.conversion}
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedFunctionalReturnAdaptation {
    target: OriginalJavaTypeSelection,
    descriptor: String,
    sites: Vec<VerifiedFunctionalReturnSite>,
}
impl VerifiedFunctionalReturnAdaptation {
    pub(crate) fn target_graph(&self)->&OriginalJavaTypeSelection{&self.target}
    pub(crate) fn target_descriptor(&self)->&str{&self.descriptor}
    pub(crate) fn sites(&self)->&[VerifiedFunctionalReturnSite]{&self.sites}
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedFunctionalParameter {
    index: usize,
    name: String,
    span: Span,
    graph: OriginalJavaTypeSelection,
    descriptor: String,
    kind: String,
    modifiers: Vec<String>,
}
impl VerifiedFunctionalParameter {
    pub(crate) fn index(&self) -> usize {
        self.index
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn declaration_span(&self) -> Span {
        self.span
    }
    pub(crate) fn source_span(&self) -> Span {
        self.span
    }
    pub(crate) fn selected_type(&self) -> &OriginalJavaTypeSelection {
        &self.graph
    }
    pub(crate) fn type_graph(&self) -> &OriginalJavaTypeSelection {
        &self.graph
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn kind(&self) -> &str {
        &self.kind
    }
    pub(crate) fn modifiers(&self) -> &[String] {
        &self.modifiers
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedLambdaImplementation {
    owner: String,
    name: String,
    descriptor: String,
    modifiers: Vec<String>,
    flags: u16,
    class_sha256: String,
}
impl VerifiedLambdaImplementation {
    pub(crate) fn owner(&self) -> &str {
        &self.owner
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn modifiers(&self) -> &[String] {
        &self.modifiers
    }
    pub(crate) fn flags(&self) -> u16 {
        self.flags
    }
    pub(crate) fn class_sha256(&self) -> &str {
        &self.class_sha256
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedFunctionalFactorySite {
    owner: String,
    method: String,
    descriptor: String,
    bci: u32,
    pool_index: u16,
}
impl VerifiedFunctionalFactorySite {
    pub(crate) fn owner(&self) -> &str {
        &self.owner
    }
    pub(crate) fn method_name(&self) -> &str {
        &self.method
    }
    pub(crate) fn method_descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn bci(&self) -> u32 {
        self.bci
    }
    pub(crate) fn pool_index(&self) -> u16 {
        self.pool_index
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct FieldIdentityAnchor { owner:String, name:String, descriptor:String, parameter:usize }
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedFunctionalSelection {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: OriginalFunctionalSiteId,
    body: Span,
    body_kind: FunctionalBodyKind,
    target_graph: Option<OriginalJavaTypeSelection>,
    target_descriptor: String,
    target: Option<ResultUseTarget>,
    sam_owner: Option<ResultUseTarget>,
    sam_name: String,
    sam_declared: String,
    sam_instantiated: String,
    sam_parameters: Vec<OriginalJavaTypeSelection>,
    sam_result: Option<OriginalJavaTypeSelection>,
    parameters: Vec<VerifiedFunctionalParameter>,
    captures: Vec<VerifiedFunctionalParameter>,
    lexical_this: bool,
    body_graph: Option<OriginalJavaTypeSelection>,
    body_descriptor: String,
    return_adaptation: Option<VerifiedFunctionalReturnAdaptation>,
    implementation: Option<VerifiedLambdaImplementation>,
    factory_sites: Vec<VerifiedFunctionalFactorySite>,
    field_identity: Option<FieldIdentityAnchor>,
    method_parameters:Vec<VerifiedMethodTypeParameter>,
    positive: bool,
    frontier: String,
    reference: Option<VerifiedMethodReferenceSelection>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FunctionalEpoch {
    rows: Vec<OwnedFunctionalSelection>,
    classes: BTreeMap<String, Arc<[u8]>>,
    parameters:Vec<VerifiedMethodTypeParameter>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedFunctionalSelection<'a> {
    row: &'a OwnedFunctionalSelection,
}
impl VerifiedFunctionalSelection<'_> {
    pub(crate) fn source(&self) -> &Path {
        &self.row.source
    }
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        self.row.context.as_ref().unwrap()
    }
    pub(crate) fn original_site(&self) -> &OriginalFunctionalSiteId {
        &self.row.site
    }
    pub(crate) fn body_span(&self) -> Span {
        self.row.body
    }
    pub(crate) fn body_kind(&self) -> FunctionalBodyKind {
        self.row.body_kind
    }
    pub(crate) fn parameters(&self) -> &[VerifiedFunctionalParameter] {
        &self.row.parameters
    }
    pub(crate) fn captures(&self) -> &[VerifiedFunctionalParameter] {
        &self.row.captures
    }
    pub(crate) fn lexical_this(&self) -> bool {
        self.row.lexical_this
    }
    pub(crate) fn erased_helper_type(&self,graph:&OriginalJavaTypeSelection)->Result<OriginalJavaTypeSelection,String>{method_type_parameters::erase(graph,&self.row.method_parameters)}
    pub(crate) fn target_graph(&self) -> &OriginalJavaTypeSelection {
        self.row.target_graph.as_ref().unwrap()
    }
    pub(crate) fn target_descriptor(&self) -> &str {
        &self.row.target_descriptor
    }
    pub(crate) fn target(&self) -> &ResultUseTarget {
        self.row.target.as_ref().unwrap()
    }
    pub(crate) fn target_carrier(&self) -> &ResultUseTarget {
        self.target()
    }
    pub(crate) fn sam_owner(&self) -> &ResultUseTarget {
        self.row.sam_owner.as_ref().unwrap()
    }
    pub(crate) fn sam_name(&self) -> &str {
        &self.row.sam_name
    }
    pub(crate) fn sam_declared_descriptor(&self) -> &str {
        &self.row.sam_declared
    }
    pub(crate) fn sam_instantiated_descriptor(&self) -> &str {
        &self.row.sam_instantiated
    }
    pub(crate) fn sam_parameter_graphs(&self) -> &[OriginalJavaTypeSelection] {
        &self.row.sam_parameters
    }
    pub(crate) fn sam_result_graph(&self) -> &OriginalJavaTypeSelection {
        self.row.sam_result.as_ref().unwrap()
    }
    pub(crate) fn body_result_graph(&self) -> Option<&OriginalJavaTypeSelection> {
        self.row.body_graph.as_ref()
    }
    pub(crate) fn body_result_descriptor(&self) -> &str {
        &self.row.body_descriptor
    }
    pub(crate) fn return_adaptation(&self)->Option<&VerifiedFunctionalReturnAdaptation>{self.row.return_adaptation.as_ref()}
    pub(crate) fn implementation(&self) -> &VerifiedLambdaImplementation {
        self.row.implementation.as_ref().unwrap()
    }
    pub(crate) fn caller_binary_owner(&self) -> &str {
        self.implementation().owner()
    }
    pub(crate) fn is_supported_static_body(&self) -> bool {
        true
    }
    pub(crate) fn grounded_descriptor(&self) -> &str {
        self.sam_instantiated_descriptor()
    }
    pub(crate) fn result_graph(&self) -> &OriginalJavaTypeSelection {
        self.sam_result_graph()
    }
    pub(crate) fn result_descriptor(&self) -> &str {
        self.row.sam_instantiated.split_once(')').unwrap().1
    }
    pub(crate) fn implementation_descriptor(&self) -> &str {
        self.implementation().descriptor()
    }
    pub(crate) fn implementation_name(&self) -> &str {
        self.implementation().name()
    }

    pub(crate) fn factory_sites(&self) -> &[VerifiedFunctionalFactorySite] {
        &self.row.factory_sites
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct FunctionalObservation<'a> {
    row: &'a OwnedFunctionalSelection,
}
impl FunctionalObservation<'_> {
    pub(crate) fn selected_reference(&self) -> Option<&VerifiedMethodReferenceSelection> {
        self.row.reference.as_ref()
    }
    pub(crate) fn source(&self) -> &Path {
        &self.row.source
    }
    pub(crate) fn original_site(&self) -> &OriginalFunctionalSiteId {
        &self.row.site
    }
    pub(crate) fn is_supported(&self) -> bool {
        self.row.positive
    }
    pub(crate) fn frontier(&self) -> &str {
        &self.row.frontier
    }
}
fn boolean(s: &str) -> Result<bool, String> {
    match s {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("invalid functional boolean".into()),
    }
}
fn flags(s: &str) -> Result<Vec<String>, String> {
    let fields: Vec<String> = if s.is_empty() {
        vec![]
    } else {
        s.split(',').map(str::to_owned).collect()
    };
    if !fields.windows(2).all(|w| w[0] < w[1])
        || fields.iter().any(|f| {
            !matches!(
                f.as_str(),
                "PUBLIC"
                    | "PRIVATE"
                    | "PROTECTED"
                    | "STATIC"
                    | "FINAL"
                    | "ABSTRACT"
                    | "DEFAULT"
                    | "SYNCHRONIZED"
                    | "NATIVE"
                    | "STRICTFP"
                    | "TRANSIENT"
                    | "VOLATILE"
                    | "SEALED"
                    | "NON_SEALED"
            )
        })
        || fields
            .iter()
            .filter(|f| matches!(f.as_str(), "PUBLIC" | "PRIVATE" | "PROTECTED"))
            .count()
            > 1
    {
        return Err("invalid functional modifiers".into());
    }
    Ok(fields)
}
fn graph(s: &str) -> Result<OriginalJavaTypeSelection, String> {
    decode_original_type_selection(s).ok_or_else(|| "invalid functional TYPE graph".into())
}
fn graph_abi(g: &OriginalJavaTypeSelection, d: &str, bindings:&[VerifiedMethodTypeParameter]) -> Result<(), String> {
    if method_type_parameters::descriptor(g,bindings).as_deref() != Some(d) {
        return Err(format!("functional TYPE graph/ABI disagreement: graph={g:?}, ABI={d}, method_binders={bindings:?}"));
    }
    Ok(())
}
fn lambda_syntax(
    text: &str,
    whole: Span,
    expected_body: Span,
    kind: FunctionalSiteKind,
) -> Result<Vec<(Span, String)>, String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|e| e.to_string())?;
    let tree = parser
        .parse(text, None)
        .ok_or("functional syntax missing")?;
    fn find(node: tree_sitter::Node<'_>, span: Span) -> Option<tree_sitter::Node<'_>> {
        if node.start_byte() == span.start() && node.end_byte() == span.end() {
            return Some(node);
        }
        let mut c = node.walk();
        node.named_children(&mut c).find_map(|n| find(n, span))
    }
    let node = find(tree.root_node(), whole).ok_or("functional site absent from exact syntax")?;
    if kind == FunctionalSiteKind::MethodReference {
        if node.kind() != "method_reference" || whole != expected_body {
            return Err("method-reference body/site differs".into());
        }
        return Ok(vec![]);
    }
    if node.kind() != "lambda_expression" {
        return Err("lambda site kind differs".into());
    }
    let body = node
        .child_by_field_name("body")
        .ok_or("lambda body absent")?;
    if body.start_byte() != expected_body.start() || body.end_byte() != expected_body.end() {
        return Err("lambda body span differs".into());
    }
    let params = node
        .child_by_field_name("parameters")
        .ok_or("lambda parameters absent")?;
    if params.kind() == "identifier" {
        return Ok(vec![(
            Span::new(params.start_byte(), params.end_byte()),
            crate::parser::expression_identifier_name(&text[params.byte_range()]),
        )]);
    }
    let mut cursor = params.walk();
    Ok(params
        .named_children(&mut cursor)
        .filter(|n| {
            matches!(
                n.kind(),
                "identifier" | "formal_parameter" | "spread_parameter"
            )
        })
        .map(|n| {
            let name = if n.kind() == "identifier" {
                Some(n)
            } else {
                n.child_by_field_name("name")
            }
            .ok_or("lambda parameter identifier absent")?;
            Ok((
                Span::new(n.start_byte(), n.end_byte()),
                crate::parser::expression_identifier_name(&text[name.byte_range()]),
            ))
        })
        .collect::<Result<Vec<_>, String>>()?)
}
fn context(
    f: &[String],
    source: &Path,
    text: &str,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<Option<OriginalExecutableContext>, String> {
    if f[1].is_empty() {
        if f[2..10].iter().any(|v| !v.is_empty()) {
            return Err("partial unavailable functional context".into());
        }
        return Ok(None);
    }
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    if os.start() > cs.start()
        || cs.end() > os.end()
        || !matches!(
            f[1].as_str(),
            "METHOD"
                | "CONSTRUCTOR"
                | "FIELD_INITIALIZER"
                | "INSTANCE_INITIALIZER"
                | "STATIC_INITIALIZER"
        )
    {
        return Err("invalid functional context span/kind".into());
    }
    let unit = parsed
        .entry(source.to_owned())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let owner = executable_types::original_owner(unit, os, &f[9])?;
    Ok(unit
        .original_syntax
        .executable_context_at(&f[1], cs, &f[5])
        .cloned()
        .filter(|c| {
            owner.as_ref().is_some_and(|owner| match c {
                OriginalExecutableContext::NamedCallable(id) => {
                    if f[1] == "CONSTRUCTOR" {
                        id.is_direct_constructor_of(owner)
                    } else {
                        id.is_direct_method_of(owner)
                    }
                }
                OriginalExecutableContext::FieldInitializer { field, .. } => {
                    field.is_direct_field_of(owner)
                }
                OriginalExecutableContext::InitializerBlock { owner: id, .. } => id == owner,
            })
        }))
}
fn parameters(
    value: &str,
    text: &str,
    expected: &[(Span, String)],
    bindings:&[VerifiedMethodTypeParameter],
) -> Result<Vec<VerifiedFunctionalParameter>, String> {
    let mut out = vec![];
    if !value.is_empty() {
        for line in value.lines() {
            let f = line
                .split('\t')
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()?;
            if f.len() != 9 {
                return Err("invalid functional parameter tuple".into());
            }
            let index = f[0]
                .parse::<usize>()
                .map_err(|_| "invalid functional parameter index")?;
            let position = span(text, &f, 1)?;
            if index != out.len()
                || expected.get(index).map(|p| p.0) != Some(position)
                || expected.get(index).map(|p| p.1.as_str()) != Some(f[4].as_str())
                || f[4].is_empty()
                || f[7] != "PARAMETER"
            {
                return Err("functional parameter index/span/symbol kind differs".into());
            }
            let graph = graph(&f[5])?;
            graph_abi(&graph, &f[6],bindings)?;
            out.push(VerifiedFunctionalParameter {
                index,
                name: f[4].clone(),
                span: position,
                graph,
                descriptor: f[6].clone(),
                kind: f[7].clone(),
                modifiers: flags(&f[8])?,
            });
        }
    }
    if out.len() != expected.len() {
        return Err("functional original parameter census differs".into());
    }
    Ok(out)
}
fn return_operand_spans(text:&str,whole:Span,body:Span,kind:FunctionalBodyKind)->Result<Vec<Span>,String>{
    if kind==FunctionalBodyKind::Expression {return Ok(vec![body])}
    if kind!=FunctionalBodyKind::Block{return Err("return adaptation requires a real lambda body".into())}
    let mut parser=tree_sitter::Parser::new();parser.set_language(&tree_sitter_java::LANGUAGE.into()).map_err(|e|e.to_string())?;
    let tree=parser.parse(text,None).ok_or("return syntax absent")?;
    fn find(node:tree_sitter::Node<'_>,span:Span)->Option<tree_sitter::Node<'_>>{
        if node.start_byte()==span.start()&&node.end_byte()==span.end(){return Some(node)}
        let mut cursor=node.walk();node.named_children(&mut cursor).find_map(|n|find(n,span))
    }
    let lambda=find(tree.root_node(),whole).ok_or("return owner syntax absent")?;
    let block=lambda.child_by_field_name("body").filter(|n|n.start_byte()==body.start()&&n.end_byte()==body.end()&&n.kind()=="block").ok_or("return block differs")?;
    fn walk(node:tree_sitter::Node<'_>,out:&mut Vec<Span>)->Result<(),String>{
        if matches!(node.kind(),"lambda_expression"|"class_declaration"|"interface_declaration"|"class_body"){return Err("nested callable return scope remains unsupported".into())}
        if node.kind()=="return_statement"{
            let mut cursor=node.walk();let mut children=node.named_children(&mut cursor).filter(|child|!matches!(child.kind(),"line_comment"|"block_comment"));
            let operand=children.next().ok_or("reference lambda has bare return")?;
            if children.next().is_some(){return Err("return syntax has ambiguous operand".into())}
            out.push(Span::new(operand.start_byte(),operand.end_byte()));return Ok(())
        }
        let mut cursor=node.walk();for child in node.named_children(&mut cursor){walk(child,out)?}Ok(())
    }
    let mut spans=vec![];walk(block,&mut spans)?;Ok(spans)
}
fn parse_return_adaptation(value:&str,text:&str,whole:Span,body:Span,kind:FunctionalBodyKind,target:&OriginalJavaTypeSelection,descriptor:&str,bindings:&[VerifiedMethodTypeParameter])->Result<VerifiedFunctionalReturnAdaptation,String>{
    let fields=value.split('\t').map(decode64).collect::<Result<Vec<_>,_>>()?;
    if fields.len()!=5||!matches!(fields[4].as_str(),"PUBLIC_JAVAC_LAMBDA_RETURN_V1"|"PUBLIC_JAVAC_LAMBDA_RETURN_AND_OPERAND_ERASURE_V2")||graph(&fields[1])?!=*target||fields[2]!=descriptor{return Err("functional return target/proof differs".into())}
    let operand_erasure=fields[4]=="PUBLIC_JAVAC_LAMBDA_RETURN_AND_OPERAND_ERASURE_V2";
    if fields[0]=="VOID_DISCARD" {
        if operand_erasure||target!=&OriginalJavaTypeSelection::Void||descriptor!="V"||!fields[3].is_empty(){return Err("void return profile differs".into())}
        return Ok(VerifiedFunctionalReturnAdaptation{target:target.clone(),descriptor:descriptor.into(),sites:vec![]})
    }
    if fields[0]!="REFERENCE_TRANSPORT"||!matches!(descriptor.as_bytes().first(),Some(b'L'|b'[')){return Err("return conversion needs independent reference assignment proof".into())}
    let spans=return_operand_spans(text,whole,body,kind)?;let mut sites=vec![];
    for line in fields[3].lines(){
        let f=line.split('\t').map(decode64).collect::<Result<Vec<_>,_>>()?;
        if f.len()!=if operand_erasure{7}else{6}{return Err("functional return tuple differs".into())}
        let position=span(text,&f,0)?;
        if spans.get(sites.len())!=Some(&position){return Err("functional return operand inventory differs".into())}
        let conversion=match f[5].as_str(){"IDENTITY"=>FunctionalReturnConversion::Identity,"NULL_REFERENCE"=>FunctionalReturnConversion::NullReference,"REFERENCE_WIDEN"=>FunctionalReturnConversion::ReferenceWiden,_=>return Err("unsupported lambda return conversion".into())};
        let mut erased=None;
        let actual=if conversion==FunctionalReturnConversion::NullReference{
            if operand_erasure&&!f[6].is_empty(){return Err("null lambda operand has an erasure carrier".into())}
            if !matches!(f[3].as_str(),"NULL"|"NULL[<nulltype>]")||f[4]!="NULL"||!matches!(crate::parser::parse_expr(&text[position.start()..position.end()]),crate::java_ir::Expr::Literal(crate::java_ir::Literal::Null)){return Err("null lambda return proof differs".into())}None
        }else{
            let actual=graph(&f[3])?;
            if operand_erasure {
                let carrier=graph(&f[6])?;
                graph_abi(&carrier,&f[4],&[])?;
                if let Some(derived)=method_type_parameters::descriptor(&actual,bindings) {
                    if derived!=f[4]{return Err("lambda operand erasure differs from its actual graph/binder".into())}
                }else if conversion!=FunctionalReturnConversion::ReferenceWiden {
                    return Err("unnameable operand type needs its independently proved reference widening".into())
                }
                if let Some(binding)=bindings.iter().find(|b|b.selected()==&actual) {
                    if binding.erased()!=&carrier{return Err("lambda operand erasure differs from its scoped method binder".into())}
                }
                erased=Some(carrier);
            }else{
                if executable_types::graph_descriptor(&actual).is_none(){return Err("legacy lambda return has no independent operand erasure".into())}
                graph_abi(&actual,&f[4],&[])?;
            }
            if !matches!(f[4].as_bytes().first(),Some(b'L'|b'['))||conversion==FunctionalReturnConversion::Identity&&actual!=*target{return Err("reference lambda return graph differs".into())}Some(actual)
        };
        sites.push(VerifiedFunctionalReturnSite{span:position,graph:actual,erased,descriptor:f[4].clone(),conversion});
    }
    if sites.len()!=spans.len(){return Err("functional return census incomplete".into())}
    Ok(VerifiedFunctionalReturnAdaptation{target:target.clone(),descriptor:descriptor.into(),sites})
}
fn parse_row(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedFunctionalSelection, String> {
    parse_row_with_parameters(f,sources,parsed,&[])
}
fn parse_row_with_parameters(f:&[String],sources:&BTreeMap<PathBuf,String>,parsed:&mut BTreeMap<PathBuf,crate::parser::ParsedProgram>,all_parameters:&[VerifiedMethodTypeParameter])->Result<OwnedFunctionalSelection,String>{
    if !(f.len()==50 && f[45]=="PUBLIC_JAVAC_FUNCTIONAL_BODY_IDENTITY_V1"
        || f.len()==51 && f[45]=="PUBLIC_JAVAC_FUNCTIONAL_BODY_IDENTITY_AND_RETURN_V2"
        || f.len()==52 && f[45]=="PUBLIC_JAVAC_STATIC_FIELD_IDENTITY_V1") {
        return Err("invalid functional observation schema/proof".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let whole = span(text, f, 11)?;
    let body = span(text, f, 14)?;
    if whole.start() > body.start() || body.end() > whole.end() {
        return Err("functional body outside original site".into());
    }
    let kind = match f[10].as_str() {
        "LAMBDA" => FunctionalSiteKind::Lambda,
        "METHOD_REFERENCE" => FunctionalSiteKind::MethodReference,
        _ => return Err("invalid functional site discriminator".into()),
    };
    let body_kind = match f[17].as_str() {
        "EXPRESSION" => FunctionalBodyKind::Expression,
        "BLOCK" => FunctionalBodyKind::Block,
        "REFERENCE" => FunctionalBodyKind::Reference,
        _ => return Err("invalid functional body discriminator".into()),
    };
    let parameter_spans = lambda_syntax(text, whole, body, kind)?;
    if (kind == FunctionalSiteKind::MethodReference) != (body_kind == FunctionalBodyKind::Reference)
    {
        return Err("functional body/site kind mismatch".into());
    }
    if kind == FunctionalSiteKind::Lambda
        && (text[body.start()..body.end()].trim_start().starts_with('{')
            != (body_kind == FunctionalBodyKind::Block))
    {
        return Err("functional body block classification differs".into());
    }
    let context = context(f, &source, text, parsed)?;
    let field_identity=f[42]=="FIELD_IDENTITY_CANDIDATE";
    if f[42] == "POSITIVE" || field_identity {
        let cs = span(text, f, 2)?;
        if cs.start() > whole.start() || whole.end() > cs.end() {
            return Err("functional site outside exact executable context".into());
        }
        let os = span(text, f, 6)?;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .map_err(|e| e.to_string())?;
        let tree = parser
            .parse(text, None)
            .ok_or("functional lexical owner syntax absent")?;
        let mut node = tree
            .root_node()
            .descendant_for_byte_range(whole.start(), whole.end())
            .ok_or("functional lexical site missing")?;
        let owner = loop {
            if matches!(
                node.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "annotation_type_declaration"
                    | "enum_declaration"
                    | "record_declaration"
            ) {
                break Span::new(node.start_byte(), node.end_byte());
            }
            node = node
                .parent()
                .ok_or("functional site lacks original lexical type")?;
        };
        if owner != os {
            return Err("functional owner is not exact nearest original type".into());
        }
    }
    let unit = parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let mut matching = unit
        .original_syntax
        .functional_sites()
        .iter()
        .filter(|s| s.source_span() == whole && s.kind() == kind);
    let site = matching
        .next()
        .ok_or("missing exact original functional site")?
        .clone();
    if matching.next().is_some() {
        return Err("ambiguous original functional site".into());
    }
    let method_parameters=all_parameters.iter().filter(|p|p.source()==source&&matches!(&context,Some(OriginalExecutableContext::NamedCallable(id))if p.declaration()==id)).cloned().collect::<Vec<_>>();
    let lexical_this = boolean(&f[33])?;
    let opaque = boolean(&f[49])?;
    let positive = match f[42].as_str() {
        "POSITIVE" => true,
        "FIELD_IDENTITY_CANDIDATE" if f.len()==52 => true,
        "UNSUPPORTED" => false,
        _ => return Err("invalid functional status".into()),
    };
    let mut row = OwnedFunctionalSelection {
        source,
        context,
        site,
        body,
        body_kind,
        target_graph: None,
        target_descriptor: f[19].clone(),
        target: None,
        sam_owner: None,
        sam_name: f[24].clone(),
        sam_declared: f[25].clone(),
        sam_instantiated: f[26].clone(),
        sam_parameters: vec![],
        sam_result: None,
        parameters: vec![],
        captures: vec![],
        lexical_this,
        body_graph: None,
        body_descriptor: f[35].clone(),
        return_adaptation: None,
        implementation: None,
        factory_sites: vec![],
        field_identity: None,
        method_parameters,
        positive,
        frontier: f[43].clone(),
        reference: None,
    };
    if !positive {
        if kind==FunctionalSiteKind::MethodReference && !f[18].is_empty() {
            let target=graph(&f[18])?;
            if executable_types::graph_descriptor(&target).as_deref()!=Some(row.target_descriptor.as_str()) {
                return Err("reference SAM target graph/erasure differ".into());
            }
            row.target_graph=Some(target);
        }
        if row.frontier.is_empty() || !f[46].is_empty() {
            return Err(
                "unsupported functional row has no frontier or claims positive position proof"
                    .into(),
            );
        }
        return Ok(row);
    }
    if kind != FunctionalSiteKind::Lambda
        || row.context.is_none()
        || !row.frontier.is_empty()
        || opaque
        || lexical_this
        || !f[32].is_empty()
        || if field_identity { f[41]!="0" || f[46]!="PUBLIC_JAVAC_ORIGINAL_PARAMETER_IDENTITY_V1" || !f[37].is_empty() || !f[39].is_empty() }
           else { f[41]!="1" || f[46]!="PUBLIC_JAVAC_LAMBDA_PARAMETER_POSITION_V1" || f[37].is_empty() }
        || f[47] != "INTERFACE"
        || f[48] != "INTERFACE"
        || f[36] != f[9]
        || f[44] != f[36]
    {
        return Err(
            "positive functional row lacks exact static noncapturing GEN body proof".into(),
        );
    }
    let bindings=&row.method_parameters;
    let target = graph(&f[18])?;
    graph_abi(&target, &f[19],bindings)?;
    if !matches!(target, OriginalJavaTypeSelection::Declared { .. }) {
        return Err("positive functional target must be declared interface".into());
    }
    let carrier = result_use::parse_target(&f[20], sources, parsed)?;
    if carrier.descriptor() != f[19]
        || carrier.array_depth() != 0
        || !matches!(&target,OriginalJavaTypeSelection::Declared{binary_name,module,origin,..}
        if binary_name==carrier.component_binary()&&module==carrier.component_module()&&match origin{OriginalSelectedTypeOrigin::Class=>carrier.origin()=="CLASS",OriginalSelectedTypeOrigin::Source=>carrier.origin()=="SOURCE"})
    {
        return Err("functional target carrier disagrees".into());
    }
    let sam = result_use::parse_target(&f[29], sources, parsed)?;
    if sam.component_binary() != f[21]
        || sam.component_module() != f[22]
        || sam.origin() != f[23]
        || sam.array_depth() != 0
        || !matches!(f[23].as_str(), "SOURCE" | "CLASS")
    {
        return Err("functional SAM owner carrier disagrees".into());
    }
    let modifiers = flags(&f[30])?;
    if !modifiers.iter().any(|m| m == "PUBLIC")
        || !modifiers.iter().any(|m| m == "ABSTRACT")
        || modifiers
            .iter()
            .any(|m| matches!(m.as_str(), "STATIC" | "PRIVATE" | "PROTECTED" | "DEFAULT"))
    {
        return Err("functional SAM is not public abstract instance method".into());
    }
    let raw = classfile::method_descriptor(&f[25])?;
    let ground = classfile::method_descriptor(&f[26])?;
    let implementation = classfile::method_descriptor(&f[38])?;
    if raw.parameters().len() != ground.parameters().len() || f[38] != f[26] {
        return Err("functional implementation/ground SAM ABI differs".into());
    }
    let parameter_graphs = if f[27].is_empty() {
        vec![]
    } else {
        f[27].lines().map(graph).collect::<Result<Vec<_>, _>>()?
    };
    if parameter_graphs.len() != ground.parameters().len() {
        return Err("functional SAM parameter graph count differs".into());
    }
    for (g, d) in parameter_graphs.iter().zip(ground.parameters()) {
        graph_abi(g, &d.descriptor(),bindings)?;
    }
    let sam_result = graph(&f[28])?;
    graph_abi(&sam_result, &ground.result().descriptor(),bindings)?;
    let params = parameters(&f[31], text, &parameter_spans,bindings)?;
    let generated: Vec<&str> = if f[40].is_empty() {
        vec![]
    } else {
        f[40].lines().collect()
    };
    if params.len() != ground.parameters().len() || generated.len() != params.len() {
        return Err("functional GEN/original parameter count differs".into());
    }
    for (index, p) in params.iter().enumerate() {
        if p.graph != parameter_graphs[index]
            || p.descriptor != ground.parameters()[index].descriptor()
            || generated[index] != p.descriptor
        {
            return Err("functional original/GEN parameter position differs".into());
        }
    }
    let imods = flags(&f[39])?;
    if !field_identity && (!imods.iter().any(|m| m == "STATIC") || !imods.iter().any(|m| m == "PRIVATE")) {
        return Err("functional implementation not private static".into());
    }
    let absent_body = f[34].is_empty() || f[34] == "<none>";
    let null_body = f[34] == "NULL" || f[34] == "NULL[<nulltype>]";
    let body_graph = if absent_body || null_body {
        None
    } else {
        decode_original_type_selection(&f[34])
    };
    if absent_body && !f[35].is_empty() {
        return Err("functional absent body graph has a descriptor".into());
    }
    if null_body && f[35] != "NULL" {
        return Err("functional null graph has wrong descriptor".into());
    }
    if let Some(g) = &body_graph {
        if let Some(derived) = executable_types::graph_descriptor(g) {
            if derived != f[35] {
                return Err("functional body graph/descriptor differs".into());
            }
        } else if f[35].is_empty() || !executable_selection::descriptor(&f[35], false, true) {
            return Err("functional body has invalid observed erasure".into());
        }
    } else if !absent_body && !null_body {
        if !executable_selection::descriptor(&f[35], false, true) {
            return Err("functional unknown body has invalid descriptor".into());
        }
        row.positive = false;
        row.frontier = "FUNCTIONAL_ORIGINAL_BODY_TYPE_FRONTIER".into();
    }
    row.target_graph = Some(target);
    row.target = Some(carrier);
    row.sam_owner = Some(sam);
    row.sam_parameters = parameter_graphs;
    if let Some(profile)=f.get(50).filter(|value|!value.is_empty()) {
        row.return_adaptation=Some(parse_return_adaptation(profile,text,whole,body,body_kind,&sam_result,&ground.result().descriptor(),bindings)?);
    }
    row.sam_result = Some(sam_result);
    if field_identity {
        let anchor=f[51].split('\t').map(decode64).collect::<Result<Vec<_>,_>>()?;
        if anchor.len()!=4 || anchor[3]!="PUBLIC_JAVAC_EXACT_FIELD_PARAMETER_IDENTITY_V1" || anchor[0]!=f[5] || anchor[1]!=row.target_descriptor
            || f[1]!="FIELD_INITIALIZER" || span(text,f,2)?!=whole || body_kind!=FunctionalBodyKind::Expression {
            return Err("static identity anchor differs from exact original field initializer".into())
        }
        let index=anchor[2].parse::<usize>().map_err(|_|"identity parameter index invalid")?;
        let parameter=params.get(index).ok_or("identity parameter index absent")?;
        let expression=crate::parser::parse_expr(&text[body.start()..body.end()]);
        if !matches!(expression,crate::java_ir::Expr::Var(ref name,_) if name==parameter.name())
            || params.iter().any(|p|!matches!(p.descriptor.as_bytes().first(),Some(b'L'|b'[')))
            || !matches!(ground.result().descriptor().as_bytes().first(),Some(b'L'|b'['))
            || row.return_adaptation.as_ref().is_none_or(|a|a.sites.len()!=1 || a.sites[0].span!=body || a.sites[0].graph.as_ref()!=Some(&parameter.graph)) {
            return Err("static identity anchor lacks exact original reference parameter return".into())
        }
        row.field_identity=Some(FieldIdentityAnchor{owner:f[36].clone(),name:anchor[0].clone(),descriptor:anchor[1].clone(),parameter:index});
    }
    row.parameters = params;
    row.body_graph = body_graph;
    row.implementation = (!field_identity).then(||VerifiedLambdaImplementation {
        owner: f[36].clone(),
        name: f[37].clone(),
        descriptor: f[38].clone(),
        modifiers: imods,
        flags: 0,
        class_sha256: String::new(),
    });
    let _ = implementation;
    Ok(row)
}
fn decode_bytes(value: &str) -> Result<Vec<u8>, String> {
    if value.len() % 4 != 0 {
        return Err("invalid class byte base64 length".into());
    }
    let digit = |b| match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err("invalid class byte base64".to_string()),
    };
    let mut out = vec![];
    for (index, c) in value.as_bytes().chunks_exact(4).enumerate() {
        let last = (index + 1) * 4 == value.len();
        let a = digit(c[0])?;
        let b = digit(c[1])?;
        out.push((a << 2) | (b >> 4));
        if c[2] == b'=' {
            if !last || c[3] != b'=' || b & 15 != 0 {
                return Err("invalid class base64 padding".into());
            }
        } else {
            let d = digit(c[2])?;
            out.push((b << 4) | (d >> 2));
            if c[3] == b'=' {
                if !last || d & 3 != 0 {
                    return Err("invalid class base64 padding".into());
                }
            } else {
                out.push((d << 6) | digit(c[3])?);
            }
        }
    }
    Ok(out)
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn bind_field_identity(row:&mut OwnedFunctionalSelection,classes:&BTreeMap<String,Arc<[u8]>>)->Result<(),String>{
    let Some(anchor)=&row.field_identity else {return Ok(())};
    let bytes=classes.get(&anchor.owner).ok_or("identity anchor owner class missing")?;
    let header=classfile::parse(bytes)?;
    let fields=header.fields().iter().filter(|f|f.name()==anchor.name && f.descriptor()==anchor.descriptor).collect::<Vec<_>>();
    let [field]=fields.as_slice() else {return Err("identity anchor field absent/ambiguous".into())};
    if field.flags() & 0x18 != 0x18 {return Err("identity anchor field is not static final".into())}
    let mut stores=vec![];
    for method in header.methods().iter().filter(|m|m.code().is_some()){
        for site in header.static_field_write_sites(method.name(),method.descriptor())? {
            let member=site.member();
            if member.owner()==anchor.owner && member.name()==anchor.name && member.descriptor()==anchor.descriptor {
                stores.push((method.name().to_owned(),method.descriptor().to_owned(),site));
            }
        }
    }
    let [(name,descriptor,store)]=stores.as_slice() else {return Err("identity field needs exactly one class-local write".into())};
    if name!="<clinit>"||descriptor!="()V"{return Err("identity field write must be in exact class initializer".into())}
    let factory=store.direct_factory().ok_or("identity field store lacks unambiguous direct factory flow")?;
    let args=factory.dynamic().bootstrap().arguments();
    let [classfile::BootstrapArgument::MethodType(_),classfile::BootstrapArgument::MethodHandle(target),classfile::BootstrapArgument::MethodType(_)]=args
        else {return Err("identity field factory lacks an exact LMF implementation tuple".into())};
    let member=target.member();
    if target.kind()!=6 || member.owner()!=anchor.owner || member.descriptor()!=row.sam_instantiated {
        return Err("identity field factory implementation owner/ABI differs".into())
    }
    let methods=header.methods().iter().filter(|m|m.name()==member.name()&&m.descriptor()==member.descriptor()).collect::<Vec<_>>();
    let [method]=methods.as_slice() else {return Err("identity implementation absent/ambiguous".into())};
    let code=method.code().ok_or("identity implementation has no Code")?;
    let index=u8::try_from(anchor.parameter).map_err(|_|"identity parameter index exceeds local profile")?;
    let expected=if index<4 {vec![0x2a+index,0xb0]}else{vec![0x19,index,0xb0]};
    if code.bytes()!=expected || code.max_stack()!=1 || usize::from(code.max_locals())!=row.parameters.len() || code.exception_handlers()!=0 {
        return Err("identity implementation is not exact selected reference-parameter return Code".into())
    }
    row.implementation=Some(VerifiedLambdaImplementation{owner:anchor.owner.clone(),name:member.name().into(),descriptor:member.descriptor().into(),
        modifiers:vec!["PRIVATE".into(),"STATIC".into()],flags:0,class_sha256:String::new()});
    Ok(())
}
fn validate_implementation(
    row: &mut OwnedFunctionalSelection,
    classes: &BTreeMap<String, Arc<[u8]>>,
) -> Result<(), String> {
    if !row.positive {
        return Ok(());
    }
    if let Err(reason)=bind_field_identity(row,classes) {
        row.positive=false;
        row.frontier=format!("STATIC_FIELD_IDENTITY_JOIN_FRONTIER: {reason}");
        return Ok(())
    }
    let implementation = row.implementation.as_mut().unwrap();
    let bytes = classes
        .get(&implementation.owner)
        .ok_or("functional implementation class output missing")?;
    let header = classfile::parse(bytes)?;
    let methods = header
        .methods()
        .iter()
        .filter(|m| m.name() == implementation.name && m.descriptor() == implementation.descriptor)
        .collect::<Vec<_>>();
    let [method] = methods.as_slice() else {
        return Err("functional implementation method missing/ambiguous".into());
    };
    if method.flags() & 0x100f != 0x100a || method.flags() & 0x0500 != 0 || method.code().is_none()
    {
        return Err("functional implementation not real private static synthetic Code".into());
    }
    implementation.flags = method.flags();
    implementation.class_sha256 = sha(bytes);
    const LMF: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";
    let mut sites = vec![];
    for method in header.methods().iter().filter(|m| m.code().is_some()) {
        for site in header.invoke_dynamic_sites(method.name(), method.descriptor())? {
            let dynamic = site.dynamic();
            let bootstrap = dynamic.bootstrap();
            let h = bootstrap.handle();
            let member = h.member();
            let args = bootstrap.arguments();
            let references_impl=args.iter().any(|a|matches!(a,classfile::BootstrapArgument::MethodHandle(h)if h.member().owner()==implementation.owner&&h.member().name()==implementation.name&&h.member().descriptor()==implementation.descriptor));
            if !references_impl {
                continue;
            }
            if h.kind() != 6
                || member.owner() != "java.lang.invoke.LambdaMetafactory"
                || member.name() != "metafactory"
                || member.descriptor() != LMF
                || dynamic.name() != row.sam_name
                || dynamic.descriptor() != format!("(){}", row.target_descriptor)
                || args.len() != 3
            {
                return Err("functional bootstrap/capture descriptor disagrees".into());
            }
            match args {
                [
                    classfile::BootstrapArgument::MethodType(raw),
                    classfile::BootstrapArgument::MethodHandle(target),
                    classfile::BootstrapArgument::MethodType(ground),
                ] if raw == &row.sam_declared
                    && ground == &row.sam_instantiated
                    && target.kind() == 6
                    && target.member().owner() == implementation.owner
                    && target.member().name() == implementation.name
                    && target.member().descriptor() == implementation.descriptor => {}
                _ => return Err("functional bootstrap SAM/implementation tuple differs".into()),
            }
            sites.push(VerifiedFunctionalFactorySite {
                owner: header.binary_name().into(),
                method: method.name().into(),
                descriptor: method.descriptor().into(),
                bci: site.bci(),
                pool_index: site.pool_index(),
            });
        }
    }
    let mut distinct = BTreeSet::new();
    if sites.is_empty()
        || sites.iter().any(|s| {
            !distinct.insert((
                s.owner.clone(),
                s.method.clone(),
                s.descriptor.clone(),
                s.bci,
            ))
        })
    {
        return Err(
            "functional implementation lacks distinct actual invokedynamic factory sites".into(),
        );
    }
    row.factory_sites = sites;
    Ok(())
}

pub(super) fn parse_epoch(
    tail: &str,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<(String, FunctionalEpoch), String> {
    let (tail,parameters)=method_type_parameters::parse_epoch(tail,sources,parsed)?;
    let mut rest = String::new();
    let mut rows = vec![];
    let mut classes = BTreeMap::new();
    let mut outputs = BTreeMap::new();
    let mut summary = false;
    let mut final_epoch = false;
    let mut keys = BTreeSet::new();
    let mut references = vec![];
    let mut reference_summary = None;
    for line in tail.split_inclusive('\n') {
        let mut c = line.trim_end_matches('\n').split('\t');
        let tag = c.next().unwrap_or("");
        if tag.starts_with("FUNCTIONAL_") {
            if summary || final_epoch {
                return Err("functional observations after terminal epoch".into());
            }
            let f = c.map(decode64).collect::<Result<Vec<_>, _>>()?;
            match tag {
                "FUNCTIONAL_REFERENCE_SELECTION_V1" | "FUNCTIONAL_REFERENCE_SELECTION_V2" => references.push(f),
                "FUNCTIONAL_REFERENCE_EPOCH_V1" => {
                    if reference_summary.replace(f).is_some() { return Err("duplicate reference epoch".into()); }
                }
                "FUNCTIONAL_SELECTION_V1" => {
                    let row = parse_row_with_parameters(&f, sources, parsed,&parameters)?;
                    if !keys.insert((
                        row.source.clone(),
                        row.site.source_span().start(),
                        row.site.source_span().end(),
                    )) {
                        return Err("duplicate original functional observation".into());
                    }
                    rows.push(row);
                }
                "FUNCTIONAL_CLASS_BYTES_V1" => {
                    if f.len() != 3
                        || f[0].is_empty()
                        || f[1].len() != 64
                        || !f[1]
                            .bytes()
                            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                    {
                        return Err("invalid functional class output frame".into());
                    }
                    let bytes = decode_bytes(&f[2])?;
                    if sha(&bytes) != f[1]
                        || classfile::parse(&bytes)?.binary_name() != f[0]
                        || classes
                            .insert(f[0].clone(), Arc::<[u8]>::from(bytes))
                            .is_some()
                    {
                        return Err("functional class bytes/hash/name/duplicate disagree".into());
                    }
                }
                "FUNCTIONAL_EPOCH_V1" => {
                    if f.len() != 4
                        || f[0].parse::<usize>().ok() != Some(rows.len())
                        || f[1].parse::<usize>().ok() != Some(classes.len())
                        || f[2] != "0"
                        || f[3] != "PUBLIC_JAVAC_FUNCTIONAL_EPOCH_V1"
                    {
                        return Err("incomplete functional epoch".into());
                    }
                    summary = true;
                }
                _ => return Err("unknown functional observation version".into()),
            }
        } else {
            if tag == "RESULT_USE_CLASS_OUTPUT_V1" {
                let f = c.map(decode64).collect::<Result<Vec<_>, _>>()?;
                if f.len() != 2 || outputs.insert(f[0].clone(), f[1].clone()).is_some() {
                    return Err("duplicate/malformed common class output".into());
                }
            }
            if tag == "RESULT_USE_EPOCH_V1" {
                final_epoch = true;
            }
            rest.push_str(line);
        }
    }
    if !summary || !final_epoch {
        return Err("missing functional/final generation epoch".into());
    }
    if outputs.len() != classes.len()
        || classes
            .iter()
            .any(|(name, bytes)| outputs.get(name) != Some(&sha(bytes)))
    {
        return Err("functional class byte census differs from common generation outputs".into());
    }
    for (source, text) in sources {
        let unit = parsed
            .entry(source.clone())
            .or_insert_with(|| crate::parser::parse_java_source(text));
        for site in unit.original_syntax.functional_sites() {
            if rows
                .iter()
                .filter(|r| r.source == *source && r.site == *site)
                .count()
                != 1
            {
                return Err("functional epoch omits represented original syntax site".into());
            }
        }
    }
    for row in &mut rows {
        validate_implementation(row, &classes)?;
    }
    method_references::attach(&mut rows, references, reference_summary, sources, parsed)?;
    method_references::bind_factories(&mut rows, &classes)?;
    Ok((rest, FunctionalEpoch { rows, classes,parameters }))
}
impl VerifiedOriginalEnvironment {
    pub(crate) fn method_type_parameters(&self,source:&Path,declaration:&OriginalDeclarationId)->Result<Vec<VerifiedMethodTypeParameter>,String>{
        self.validate_unchanged()?;
        Ok(self.functional_selections.iter().flat_map(|epoch|epoch.parameters.iter()).filter(|p|p.source()==source&&p.declaration()==declaration).cloned().collect())
    }
    pub(crate) fn has_functional_epoch(&self) -> bool {
        self.functional_selections.is_some()
    }
    pub(crate) fn functional_observations(&self) -> Vec<FunctionalObservation<'_>> {
        self.functional_selections
            .iter()
            .flat_map(|e| e.rows.iter())
            .map(|row| FunctionalObservation { row })
            .collect()
    }
    pub(crate) fn functional_inventory(
        &self,
    ) -> Result<Vec<VerifiedFunctionalSelection<'_>>, String> {
        self.validate_unchanged()?;
        Ok(self.functional_inventory_snapshot())
    }
    pub(super) fn functional_inventory_snapshot(&self) -> Vec<VerifiedFunctionalSelection<'_>> {
        self.functional_selections
            .iter()
            .flat_map(|e| e.rows.iter())
            .filter(|row| row.positive)
            .map(|row| VerifiedFunctionalSelection { row })
            .collect()
    }
    pub(crate) fn functional_selection(
        &self,
        path_: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalFunctionalSiteId,
    ) -> Result<Option<VerifiedFunctionalSelection<'_>>, String> {
        self.validate_unchanged()?;
        let source = path_.canonicalize().map_err(|e| e.to_string())?;
        let Some(text) = self.sources.get(&source) else {
            return Ok(None);
        };
        let parsed = crate::parser::parse_java_source(text);
        self.functional_selection_snapshot(&source, context, site, &parsed)
    }
    pub(super) fn functional_selection_snapshot(
        &self,
        source: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalFunctionalSiteId,
        parsed: &crate::parser::ParsedProgram,
    ) -> Result<Option<VerifiedFunctionalSelection<'_>>, String> {
        let Some(text) = self.sources.get(source) else {
            return Ok(None);
        };
        if site.original_source() != text
            || parsed.original_syntax.unit.as_ref() != text
            || !parsed.original_syntax.valid_syntax
            || !parsed
                .original_syntax
                .executable_contexts()
                .contains(context)
            || parsed
                .original_syntax
                .functional_sites()
                .iter()
                .filter(|s| *s == site)
                .count()
                != 1
        {
            return Ok(None);
        }
        let mut rows = self
            .functional_selections
            .iter()
            .flat_map(|e| e.rows.iter())
            .filter(|r| {
                r.source == source && r.context.as_ref() == Some(context) && &r.site == site
            });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous original functional selection".into());
        }
        if !row.positive {
            return Err(format!(
                "unsupported original functional selection: {}",
                row.frontier
            ));
        }
        Ok(Some(VerifiedFunctionalSelection { row }))
    }
}
#[cfg(test)]
#[path = "../original_functional_selection_tests.rs"]
mod tests;
