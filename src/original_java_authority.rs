//! Optional, owned original-Java analysis authority. Untrusted serialized
//! observations cannot construct a verified environment.
mod catch_sites;
mod catch_selection;
pub use catch_sites::{CatchClauseOrigin,OriginalCatchSiteId};
pub(crate) use catch_selection::VerifiedCatchSelection;
#[path = "original_java_authority/callable_types.rs"]
mod callable_types;
#[cfg(test)]
pub(crate) fn take_callable_type_diagnostics() -> Vec<String> {
    callable_types::take_diagnostics()
}
mod catch_types;
mod functional_sites;
mod functional_selection;
mod method_type_parameters;
pub(crate) use method_type_parameters::VerifiedMethodTypeParameter;
pub(crate) use functional_selection::VerifiedMethodReferenceSelection;
pub(crate) use functional_selection::{VerifiedFunctionalSelection,VerifiedFunctionalParameter,VerifiedLambdaImplementation,FunctionalBodyKind,VerifiedFunctionalFactorySite,VerifiedFunctionalReturnAdaptation,VerifiedFunctionalReturnSite,FunctionalReturnConversion};
mod constructor_selection;
mod constructor_argument_adaptation;
mod executable_sites;
mod executable_selection;
mod prepared_method_selection;
pub(crate) use prepared_method_selection::{PreparedOriginalMethodSelection, PreparedOriginalMethodSelections};
mod executable_types;
mod type_operations;
mod iterations;
mod iteration_sites;
mod declared_field_types;
mod declared_callable_types;
mod type_operation_sites;
mod executable_adaptation;
mod field_selection;
mod source_constants;
pub(crate) use source_constants::{VerifiedSourceConstantCensus, VerifiedSourceFieldConstant, SourceConstantUnit, SourceConstantValue};
mod conditional_selection;
mod planning_queries;
pub(crate) use planning_queries::PlanningQueries;
mod result_use;
pub(crate) use result_use::{ResultUseKind,ResultUseTarget,VerifiedResultUse};
pub use conditional_selection::{ConditionalExprOrigin,OriginalConditionalSiteId};
pub(crate) use conditional_selection::{VerifiedConditionalSelection,ConditionalType,ConditionalConditionAdaptation};
pub use field_selection::{ValueExprOrigin,OriginalFieldSiteId,FieldSiteKind};
pub(crate) use field_selection::{exact_program_image, exact_type_image, exact_expr_image, exact_block_image};
pub(crate) use field_selection::{VerifiedFieldSelection,FieldReceiverRole,FieldConstantValue};
pub(crate) use field_selection::{PreparedOriginalFieldSelection, PreparedOriginalFieldSelections};
pub(crate) use executable_adaptation::{VerifiedInvocationAdaptation,InvocationArity,ArgumentConversionKind,ArgumentConversion,ConversionBridge};
pub(crate) use executable_types::VerifiedExecutableTypeSelection;
pub(crate) use executable_types::graph_descriptor as jvm_graph_descriptor;
pub use type_operation_sites::{TypeOperationExprOrigin,TypeOperationKind,OriginalTypeOperationSiteId};
pub(crate) use type_operations::{VerifiedTypeOperation,TypeOperationCompletion};
pub use iteration_sites::{EnhancedForOrigin,OriginalEnhancedForSiteId};
pub(crate) use iterations::{VerifiedIteration,VerifiedIterationMember,IterationKind,IterationMemberRole};
pub(crate) use result_use::ResultUseTarget as ReferenceTypeTarget;
pub use executable_sites::{ClassLiteralExprOrigin,CallExprOrigin,OriginalCallSiteId,OriginalExecutableContext,OriginalExecutableTypeSiteId};
pub(crate) use executable_selection::{VerifiedExecutableSelection,InvocationMode,ReceiverRole};
pub(crate) use constructor_argument_adaptation::VerifiedConstructorArgumentAdaptation;
pub(crate) use constructor_selection::{ConstructorEdgeKind, ConstructorTargetOrigin, PreparedDefaultSuperSelection, VerifiedConstructorSelection, PreparedOriginalConstructorSelections, PreparedOriginalConstructorSelection};
pub use functional_sites::{FunctionalExprOrigin,FunctionalSiteKind,OriginalFunctionalSiteId};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use crate::source_input::{LoadedSourcePlan, SourceEncoding};

mod initializer_types;
pub use initializer_types::{OriginalInitializerId,InitializerProgramContext};
pub(crate) use initializer_types::{CurrentSourceConstants, current_source_constants};
pub(crate) use initializer_types::captured_local_emission_type;
pub(crate) use initializer_types::{CurrentCaptureDeclarationProjection, SourceDeclarationSite, current_capture_declaration_projection, source_declaration_sites};
pub(crate) use initializer_types::{prepare_source_symbol_program,prepare_source_symbol_names,materialize_source_class_initializers,prepare_resolver_declaration_surface,assign_source_local_bindings,prepare_resolver_declaration_names};
pub(crate) use initializer_types::{initializer_summary_declarations,normalize_initializer_optional,assign_initializer_context_names,capture_initializer_program,lift_initializer_anonymous,resolve_initializer_program,CurrentInitializerTypeScope,ResolverInitializerPermit,ResolverInitializerExpressionSite,ResolverInitializerOwner,ResolverInitializerScope,current_initializer_scope,has_exact_raw_binding as initializer_has_exact_raw_type_binding,InitializerTypeContext,OriginalInitializerTypeSelection,bind_original_raw_units,prepare_initializer_unit,prepare_initializer_unit_with_scopes,normalize_initializer_binders,normalize_initializer_duplicate_names,merge_initializer_units};

#[derive(Clone, PartialEq, Eq)]
pub struct OriginalDeclarationId {
    unit: Arc<str>,
    start: usize,
    end: usize,
    kind: String,
    raw_name: String,
    lexical_owners: Vec<String>,
    enclosing_callable: Option<(usize, usize)>,
}
impl OriginalDeclarationId {
    /// Immutable parser-owned unit bytes; not an analysis/owner certificate.
    pub(crate) fn original_source_arc(&self)->Arc<str> { self.unit.clone() }
    /// Original declaration spelling; this syntax identity grants no authority.
    pub(crate) fn original_name(&self)->&str { &self.raw_name }
    /// Deterministic internal spelling only. This is neither a Java binary
    /// name nor permission to publish, allocate or execute the declaration.
    pub(crate) fn local_wire_name(&self)->String {
        use sha2::Digest;
        let mut digest=sha2::Sha256::new();
        digest.update(b"java2rust/local-type-wire/v1\0");
        for value in [self.unit.as_ref(),self.kind.as_str(),self.raw_name.as_str()] {
            digest.update((value.len() as u64).to_le_bytes());
            digest.update(value.as_bytes());
        }
        digest.update((self.start as u64).to_le_bytes());
        digest.update((self.end as u64).to_le_bytes());
        for owner in &self.lexical_owners {
            digest.update((owner.len() as u64).to_le_bytes());
            digest.update(owner.as_bytes());
        }
        format!("__java_local_type_{:x}",digest.finalize())
    }
    pub(crate) fn matches_declaration_span(&self,span:crate::diagnostics::Span)->bool{self.start==span.start()&&self.end==span.end()}
    /// Exact parser site/kind only. Wire names can change; syntax identity does
    /// not publish a local canonical name or endorse a transformed body.
    pub(crate) fn matches_type_declaration(&self,ty:&crate::java_ir::TypeDecl)->bool {
        use crate::java_ir::TypeKind;
        self.matches_declaration_span(ty.span) && ty.compiler_anonymous_origin.is_none()
            && matches!((self.kind.as_str(),ty.kind),
                ("class_declaration",TypeKind::Class)
                |("interface_declaration",TypeKind::Interface)
                |("annotation_type_declaration",TypeKind::Interface)
                |("record_declaration",TypeKind::Record)
                |("enum_declaration",TypeKind::Enum))
            && ty.source_names.as_ref().is_none_or(|names|names.original_declaration.as_ref()==Some(self))
    }
    /// Exact lexical syntax membership, independent of current IR member
    /// placement. This grants neither execution nor backend authority.
    pub(crate) fn is_direct_method_of(&self, owner: &Self) -> bool {
        self.kind == "method_declaration" && self.is_within_type(owner)
            && self.lexical_owners.len() == owner.lexical_owners.len() + 1
            && self.lexical_owners[..owner.lexical_owners.len()] == owner.lexical_owners
            && self.lexical_owners.last().is_some_and(|frame|
                frame == &format!("method_declaration:{}@{}", self.raw_name, self.start))
    }
    pub(crate) fn is_direct_constructor_of(&self, owner: &Self) -> bool {
        self.kind == "constructor_declaration" && self.is_within_type(owner)
            && self.lexical_owners.len() == owner.lexical_owners.len() + 1
            && self.lexical_owners[..owner.lexical_owners.len()] == owner.lexical_owners
            && self.lexical_owners.last().is_some_and(|frame|
                frame == &format!("constructor_declaration:{}@{}", self.raw_name, self.start))
    }
    /// Fields do not introduce an owner frame in the original syntax index.
    /// In particular, a nested type's field cannot become an outer field by
    /// moving its current FieldDecl into the outer member list.
    pub(crate) fn is_direct_field_of(&self, owner: &Self) -> bool {
        self.kind == "variable_declarator" && self.is_within_type(owner)
            && self.lexical_owners == owner.lexical_owners
    }
    fn is_within_type(&self, owner: &Self) -> bool {
        matches!(owner.kind.as_str(), "class_declaration" | "interface_declaration"
            | "record_declaration" | "enum_declaration" | "annotation_type_declaration")
            && self.unit == owner.unit && owner.start < self.start && self.end < owner.end
    }
    /// Syntax identity only: the original named type is a direct member of
    /// this exact original declaration, sharing its enclosing callable domain.
    pub(crate) fn is_direct_type_child_of(&self, parent: &Self) -> bool {
        self.unit == parent.unit && self.enclosing_callable == parent.enclosing_callable
            && self.lexical_owners.len() == parent.lexical_owners.len() + 1
            && self.lexical_owners[..parent.lexical_owners.len()] == parent.lexical_owners
    }
    pub(crate) fn is_callable_type_child_of(&self,parent:&Self,callable:(usize,usize))->bool{
        if self.unit!=parent.unit || self.lexical_owners.len()!=parent.lexical_owners.len()+2
            || self.lexical_owners[..parent.lexical_owners.len()]!=parent.lexical_owners
            || callable.0>self.start || self.end>callable.1 || callable.1>self.unit.len(){return false;}
        let frame=&self.lexical_owners[parent.lexical_owners.len()];
        (frame.starts_with("method_declaration:")||frame.starts_with("constructor_declaration:"))
            && frame.rsplit_once('@').and_then(|(_,start)|start.parse::<usize>().ok())==Some(callable.0)
    }

}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginalTypeUseId {
    declaration: OriginalDeclarationId,
    start: usize,
    end: usize,
    role: String,
}

/// A written supertype use. Relations describe syntax, not emission permission.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum OriginalHierarchyRelation { Extends, Implements }
impl OriginalHierarchyRelation {
    fn spelling(self)->&'static str{match self{Self::Extends=>"EXTENDS",Self::Implements=>"IMPLEMENTS"}}
}
#[derive(Debug,Clone,PartialEq,Eq)]
struct OriginalHierarchyTypeUse { original:OriginalTypeUseId, relation:OriginalHierarchyRelation, ordinal:usize }

/// An anonymous class has no named source declaration. Its original creation
/// and body ranges, not a fabricated Java name, identify its lexical owner.
#[derive(Clone, PartialEq, Eq)]
pub struct OriginalAnonymousClassId {
    unit: Arc<str>,
    construction_start: usize,
    construction_end: usize,
    body_start: usize,
    body_end: usize,
    lexical_owners: Vec<String>,
    enclosing_callable: Option<(usize, usize)>,
}
impl std::fmt::Debug for OriginalAnonymousClassId {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        f.debug_struct("OriginalAnonymousClassId")
            .field("construction",&self.construction_byte_range())
            .field("body",&self.body_byte_range())
            .field("owners",&self.lexical_owners).finish()
    }
}
impl OriginalAnonymousClassId {
    pub fn construction_byte_range(&self)->std::ops::Range<usize>{self.construction_start..self.construction_end}
    pub fn body_byte_range(&self)->std::ops::Range<usize>{self.body_start..self.body_end}
    pub fn original_construction(&self)->&str{&self.unit[self.construction_byte_range()]}
    /// Nearest lexical source callable (including lambdas), potentially across
    /// a class-body boundary. This is NOT JVM getEnclosingMethod/Constructor:
    /// field initialization has its own execution frame despite lexical scope.
    pub fn enclosing_callable(&self)->Option<(usize,usize)>{self.enclosing_callable}

    pub(crate) fn is_directly_in_method(
        &self,
        owner: &OriginalDeclarationId,
        method: &OriginalDeclarationId,
    ) -> bool {
        method.is_direct_method_of(owner)
            && self.unit == method.unit
            && self.enclosing_callable == Some((method.start, method.end))
            && self.lexical_owners == method.lexical_owners
            && method.start < self.construction_start
            && self.construction_end < method.end
    }

    fn direct_member_frames<'a>(&self, member: &'a OriginalDeclarationId) -> Option<&'a [String]> {
        if self.unit != member.unit || member.start <= self.body_start || member.end >= self.body_end {
            return None;
        }
        let frames = member.lexical_owners.strip_prefix(self.lexical_owners.as_slice())?;
        let (anonymous, rest) = frames.split_first()?;
        (anonymous == &format!("anonymous_class@{}", self.construction_start)).then_some(rest)
    }

    pub(crate) fn has_direct_field(&self, field: &OriginalDeclarationId) -> bool {
        field.kind == "variable_declarator"
            && self.direct_member_frames(field).is_some_and(<[String]>::is_empty)
    }

    pub(crate) fn has_direct_method(&self, method: &OriginalDeclarationId) -> bool {
        method.kind == "method_declaration"
            && self.direct_member_frames(method).is_some_and(|frames| {
                matches!(frames, [frame] if frame == &format!(
                    "method_declaration:{}@{}", method.raw_name, method.start,
                ))
            })
    }
}
#[derive(Clone,Default,PartialEq)]
pub struct NewExprOrigin {
    source_span: Option<crate::diagnostics::Span>,
    original_written_type: Option<crate::java_ir::JavaType>,
    anonymous: Option<OriginalAnonymousClassId>,
    original_structure: Option<Arc<ParsedAnonymousConstruction>>,
    lifted: Option<Arc<crate::anonymous_lifting::AnonymousTypeOrigin>>,
}
#[derive(Clone,Debug,PartialEq)]
struct ParsedAnonymousConstruction {
    ty: crate::java_ir::JavaType,
    qualifier: Option<Box<crate::java_ir::Expr>>,
    args: Vec<crate::java_ir::Expr>,
    members: Arc<Vec<crate::java_ir::Member>>,
}
impl std::fmt::Debug for NewExprOrigin {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        f.debug_struct("NewExprOrigin").field("span",&self.source_span)
            .field("anonymous",&self.anonymous).field("original_structure",&self.original_structure.is_some())
            .field("lifted",&self.lifted.as_ref().map(|value|value.wire_owner())).finish()
    }
}
impl NewExprOrigin {
    pub(crate) fn parsed(span:crate::diagnostics::Span, ty:crate::java_ir::JavaType)->Self {
        Self {source_span:Some(span),original_written_type:Some(ty),..Self::default()}
    }
    /// Original spelling only: consumers still require current semantic TYPE
    /// and backend proof. Qualification must not overwrite this syntax record.
    pub(crate) fn original_written_type(&self)->Option<&crate::java_ir::JavaType> {
        self.original_written_type.as_ref()
    }
    pub fn anonymous_class(&self)->Option<&OriginalAnonymousClassId>{self.anonymous.as_ref()}
    pub fn source_span(&self)->Option<crate::diagnostics::Span>{self.source_span}
    /// A separate complete-current-structure check. Site attribution alone
    /// deliberately does not endorse any body/base/argument substitution.
    pub(crate) fn matches_parsed_structure(&self,expr:&crate::java_ir::Expr)->bool {
        let crate::java_ir::Expr::New{ty,qualifier,args,body:Some(body),..}=expr else{return false};
        self.original_structure.as_ref().is_some_and(|original|
            original.ty==*ty&&original.qualifier==*qualifier&&original.args==*args&&original.members.as_ref()==body)
    }
    pub(crate) fn original_members(&self)->Option<Arc<Vec<crate::java_ir::Member>>>{self.original_structure.as_ref().map(|value|value.members.clone())}
    pub(crate) fn mark_lifted(&mut self,origin:Arc<crate::anonymous_lifting::AnonymousTypeOrigin>){self.lifted=Some(origin);}
    pub(crate) fn ready_lifted<'a>(&'a self,expr:&crate::java_ir::Expr)->Option<&'a crate::anonymous_lifting::AnonymousTypeOrigin>{
        let crate::java_ir::Expr::New{ty,infer_type_arguments:false,qualifier:None,args,body:None,..}=expr else{return None};
        let origin=self.lifted.as_deref()?;
        let span=self.source_span?;let original=self.anonymous.as_ref()?;
        let crate::java_ir::JavaType::Named { name, args: parameters } = ty else { return None; };
        let original_parameters = parameters.is_empty()
            || origin.retained_iterator_binder().is_some_and(|binder| {
                matches!(parameters.as_slice(), [crate::java_ir::JavaType::Named { name, args }]
                    if name == binder && args.is_empty())
            });
        (args.is_empty()&&original==origin.original()&&span.start()==original.construction_start
            &&span.end()==original.construction_end && name==origin.wire_owner() && original_parameters)
            .then_some(origin)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct OriginalFormalTypeUse {
    original: OriginalTypeUseId,
    callable: (usize, usize),
    parameter: crate::java_ir::Param,
}
#[derive(Clone, Default, PartialEq, Eq)]
pub struct OriginalSyntaxIndex {
    unit: Arc<str>,
    valid_syntax: bool,
    capture_value_origins: bool,
    uses: Vec<OriginalTypeUseId>,
    named_declarations: Vec<OriginalDeclarationId>,
    anonymous_classes: Vec<OriginalAnonymousClassId>,
    functional_sites: Vec<OriginalFunctionalSiteId>,
    call_sites: Vec<OriginalCallSiteId>,
    field_sites: Vec<OriginalFieldSiteId>,
    conditional_sites: Vec<OriginalConditionalSiteId>,
    executable_new_sites:Vec<(OriginalExecutableContext,crate::diagnostics::Span)>,
    executable_type_sites:Vec<OriginalExecutableTypeSiteId>,
    catch_sites:Vec<OriginalCatchSiteId>,
    type_operation_sites:Vec<OriginalTypeOperationSiteId>,
    enhanced_for_sites:Vec<OriginalEnhancedForSiteId>,
    executable_contexts: Vec<OriginalExecutableContext>,
    initializers: Vec<OriginalInitializerId>,
    formals: Vec<OriginalFormalTypeUse>,
    hierarchy_uses: Vec<OriginalHierarchyTypeUse>,
    written_imports: Vec<crate::java_ir::ImportDecl>,
}
impl OriginalSyntaxIndex {
    pub(crate) fn original_source_text(&self) -> &str { &self.unit }
    pub(crate) fn valid_original_syntax(&self) -> bool { self.valid_syntax }
    /// Parser reconstruction policy only; field-site identities/selection do
    /// not depend on whether expression payloads carry the optional metadata.
    pub(crate) fn captures_value_origins(&self) -> bool { self.capture_value_origins }
    pub(crate) fn set_value_origin_capture(&mut self, enabled: bool) { self.capture_value_origins = enabled; }
    pub fn type_uses(&self) -> &[OriginalTypeUseId] {
        &self.uses
    }
    pub fn anonymous_classes(&self)->&[OriginalAnonymousClassId]{&self.anonymous_classes}
    pub fn functional_sites(&self)->&[OriginalFunctionalSiteId]{&self.functional_sites}
    pub fn field_sites(&self)->&[OriginalFieldSiteId]{&self.field_sites}
    pub(crate) fn field_site_at(&self,span:crate::diagnostics::Span,kind:FieldSiteKind)->Option<&OriginalFieldSiteId>{
        if !self.valid_syntax{return None;}
        let mut sites=self.field_sites.iter().filter(|site|site.source_span()==span&&site.kind()==kind);
        let site=sites.next()?;sites.next().is_none().then_some(site)
    }
    pub(crate) fn functional_site_at(&self,span:crate::diagnostics::Span,kind:FunctionalSiteKind)->Option<&OriginalFunctionalSiteId>{
        if !self.valid_syntax{return None;}
        let mut sites=self.functional_sites.iter().filter(|site|site.source_span()==span&&site.kind()==kind);
        let site=sites.next()?;sites.next().is_none().then_some(site)
    }
    pub(crate) fn declaration_at(
        &self,
        span: crate::diagnostics::Span,
    ) -> Option<&OriginalTypeUseId> {
        self.uses
            .iter()
            .find(|u| u.declaration.start == span.start() && u.declaration.end == span.end())
    }
    pub(crate) fn named_type_declaration_at(&self,span:crate::diagnostics::Span)->Option<&OriginalDeclarationId>{
        let mut declarations=self.named_declarations.iter().filter(|id|id.matches_declaration_span(span)
            && matches!(id.kind.as_str(),"class_declaration"|"interface_declaration"|"record_declaration"|"enum_declaration"|"annotation_type_declaration"));
        let selected=declarations.next()?;declarations.next().is_none().then_some(selected)
    }
    pub(crate) fn named_declaration_at(&self,span:crate::diagnostics::Span,kind:&str)->Option<&OriginalDeclarationId>{
        let mut matches=self.named_declarations.iter().filter(|value|value.start==span.start()&&value.end==span.end()&&value.kind==kind);
        let value=matches.next()?;matches.next().is_none().then_some(value)
    }
    /// Immutable written hierarchy coordinates for one exact original owner.
    /// This reports syntax only: it grants no selected type or native authority.
    pub(crate) fn written_hierarchy_uses_for(
        &self, owner: &OriginalDeclarationId,
    ) -> Vec<(OriginalHierarchyRelation, usize, &OriginalTypeUseId)> {
        if !self.valid_syntax { return Vec::new(); }
        self.hierarchy_uses.iter().filter(|entry| entry.original.declaration() == owner)
            .map(|entry| (entry.relation, entry.ordinal, &entry.original)).collect()
    }
    /// Original-unit header metadata only; an aggregate batch's imports do not
    /// establish this owner's lexical namespace or any selected type authority.
    pub(crate) fn written_imports_for(
        &self, owner: &OriginalDeclarationId,
    ) -> Option<&[crate::java_ir::ImportDecl]> {
        (self.valid_syntax && owner.unit == self.unit
            && self.named_declarations.iter().filter(|declaration| *declaration == owner).count() == 1)
            .then_some(self.written_imports.as_slice())
    }
    pub(crate) fn return_at(&self, span: crate::diagnostics::Span) -> Option<&OriginalTypeUseId> {
        self.uses.iter().find(|u| {
            u.role.starts_with("RETURN:")
                && u.declaration.start == span.start()
                && u.declaration.end == span.end()
        })
    }
    pub(crate) fn parameter_at(
        &self,
        span: crate::diagnostics::Span,
        index: usize,
    ) -> Option<&OriginalTypeUseId> {
        self.formals.iter().filter(|formal| formal.callable == (span.start(), span.end()))
            .nth(index).map(|formal| &formal.original)
    }
    pub(crate) fn attach_members(&self, types: &mut [crate::java_ir::TypeDecl]) {
        let shared=Arc::new(self.clone());
        for ty in types { attach_syntax::walk(ty,&shared); }
    }
    pub(crate) fn attach_original_expression(&self, expr:&mut crate::java_ir::Expr) {
        attach_syntax::expr(expr,&Arc::new(self.clone()));
    }
    pub(crate) fn attach_original_statement(&self, stmt:&mut crate::java_ir::Stmt) {
        attach_syntax::stmt(stmt,&Arc::new(self.clone()));
    }
    pub(crate) fn attach_original_block(&self, block:&mut crate::java_ir::Block) {
        attach_syntax::block(block,&Arc::new(self.clone()));
    }
    pub(crate) fn capture(root: tree_sitter::Node<'_>, source: &str) -> Self {
        fn walk(
            node: tree_sitter::Node<'_>,
            source: &Arc<str>,
            owners: &mut Vec<String>,
            out: &mut Vec<OriginalTypeUseId>,
            declarations: &mut Vec<OriginalDeclarationId>,
            anonymous: &mut Vec<OriginalAnonymousClassId>,
            formals: &mut Vec<OriginalFormalTypeUse>,
            hierarchy: &mut Vec<OriginalHierarchyTypeUse>,
        ) {
            let lambda_frame=node.kind()=="lambda_expression";
            if lambda_frame{owners.push(format!("lambda_expression@{}",node.start_byte()));}
            let anonymous_body = (node.kind()=="object_creation_expression").then(|| {
                let mut cursor=node.walk();
                node.named_children(&mut cursor).find(|child|child.kind()=="class_body")
            }).flatten();
            if let Some(body)=anonymous_body {
                let mut at=node.parent();let mut callable=None;
                while let Some(parent)=at {
                    if matches!(parent.kind(),"method_declaration"|"constructor_declaration"|"lambda_expression") {
                        callable=Some((parent.start_byte(),parent.end_byte()));break;
                    }
                    at=parent.parent();
                }
                anonymous.push(OriginalAnonymousClassId {
                    unit:source.clone(),construction_start:node.start_byte(),construction_end:node.end_byte(),
                    body_start:body.start_byte(),body_end:body.end_byte(),
                    lexical_owners:owners.clone(),enclosing_callable:callable,
                });
            }
            let name = node
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
                .unwrap_or("");
            let owner = matches!(
                node.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "annotation_type_declaration"
                    | "record_declaration"
                    | "enum_declaration"
                    | "method_declaration"
                    | "annotation_type_element_declaration"
                    | "constructor_declaration"
            );
            if owner {
                owners.push(format!("{}:{}@{}", node.kind(), name, node.start_byte()));
                declarations.push(OriginalDeclarationId {
                    unit: source.clone(), start: node.start_byte(), end: node.end_byte(),
                    kind: node.kind().into(), raw_name: name.into(),
                    lexical_owners: owners.clone(), enclosing_callable: None,
                });
            }
            if matches!(node.kind(),"class_declaration"|"interface_declaration"|"record_declaration"|"enum_declaration") {
                if let Some(declaration)=declarations.last().filter(|d|d.start==node.start_byte()&&d.end==node.end_byte()).cloned(){
                    let mut push=|ty:tree_sitter::Node<'_>,relation:OriginalHierarchyRelation,ordinal:usize|{
                        hierarchy.push(OriginalHierarchyTypeUse{original:OriginalTypeUseId{declaration:declaration.clone(),
                            start:ty.start_byte(),end:ty.end_byte(),role:format!("HIERARCHY:{}:{ordinal}",relation.spelling())},relation,ordinal});
                    };
                    if let Some(parent)=node.child_by_field_name("superclass") {
                        let mut c=parent.walk();let children=parent.named_children(&mut c).collect::<Vec<_>>();
                        if let [ty]=children.as_slice(){push(*ty,OriginalHierarchyRelation::Extends,0);}
                    }
                    let clause=node.child_by_field_name("interfaces").or_else(||{
                        let mut c=node.walk();node.named_children(&mut c).find(|n|n.kind()=="extends_interfaces")
                    });
                    if let Some(clause)=clause {
                        let mut c=clause.walk();let list=clause.named_children(&mut c).find(|n|n.kind()=="type_list");
                        if let Some(list)=list {let mut c=list.walk();for(ordinal,ty)in list.named_children(&mut c).enumerate(){
                            push(ty,if node.kind()=="interface_declaration"{OriginalHierarchyRelation::Extends}else{OriginalHierarchyRelation::Implements},ordinal);
                        }}
                    }
                }
            }
            let mut add = |decl: tree_sitter::Node<'_>,
                           ty: tree_sitter::Node<'_>,
                           name: String,
                           role: String| {
                let original = OriginalTypeUseId {
                    declaration: OriginalDeclarationId {
                        unit: source.clone(),
                        start: decl.start_byte(),
                        end: decl.end_byte(),
                        kind: decl.kind().into(),
                        raw_name: name,
                        lexical_owners: owners.clone(),
                        enclosing_callable: {
                            let mut at = Some(decl);
                            let mut result = None;
                            while let Some(node) = at {
                                if matches!(
                                    node.kind(),
                                    "method_declaration" | "annotation_type_element_declaration" | "constructor_declaration"
                                ) {
                                    result = Some((node.start_byte(), node.end_byte()));
                                    break;
                                }
                                at = node.parent();
                            }
                            result
                        },
                    },
                    start: ty.start_byte(),
                    end: ty.end_byte(),
                    role,
                };
                out.push(original.clone());
                original
            };
            match node.kind() {
                "field_declaration" | "constant_declaration" | "local_variable_declaration" => {
                    if let Some(ty) = node.child_by_field_name("type") {
                        let mut cursor = node.walk();
                        for decl in node
                            .named_children(&mut cursor)
                            .filter(|n| n.kind() == "variable_declarator")
                        {
                            if let Some(name) = decl
                                .child_by_field_name("name")
                                .and_then(|n| source.get(n.byte_range()))
                            {
                                add(decl, ty, name.into(), format!("VARIABLE:{name}"));
                            }
                        }
                    }
                }
                "catch_formal_parameter" => {
                    let mut cursor = node.walk();
                    let written = node.named_children(&mut cursor).find(|n| n.kind() == "catch_type");
                    if let (Some(written), Some(name)) = (written, node.child_by_field_name("name").and_then(|n| source.get(n.byte_range()))) {
                        add(node, written, name.into(), format!("VARIABLE:{name}"));
                    }
                }
                "formal_parameter" | "spread_parameter" => {
                    if let Some(syntax) = crate::parser::original_formal_parameter_syntax(node, source)
                        && let Some(ty) = syntax.type_node {
                        let original = add(node, ty, syntax.raw_name.clone(), format!("VARIABLE:{}", syntax.raw_name));
                        // Only direct method/constructor formals belong to this
                        // callable. A typed lambda/catch/loop is not a formal of
                        // its nearest enclosing source method.
                        if let Some(parameters) = node.parent()
                            && parameters.kind() == "formal_parameters"
                            && let Some(callable) = parameters.parent()
                            && matches!(callable.kind(), "method_declaration" | "constructor_declaration") {
                            formals.push(OriginalFormalTypeUse { original,
                                callable: (callable.start_byte(), callable.end_byte()),
                                parameter: syntax.parameter });
                        }
                    }
                }
                "method_declaration" | "annotation_type_element_declaration" => {
                    if let Some(ty) = node.child_by_field_name("type") {
                        add(node, ty, name.into(), format!("RETURN:{name}"));
                    }
                }
                _ => {}
            }
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                let enters_anonymous_body=anonymous_body.is_some_and(|body|body==child);
                if enters_anonymous_body{owners.push(format!("anonymous_class@{}",node.start_byte()));}
                walk(child, source, owners, out, declarations, anonymous, formals, hierarchy);
                if enters_anonymous_body{owners.pop();}
            }
            if owner {
                owners.pop();
            }
            if lambda_frame{owners.pop();}
        }
        // Capture immutable namespace syntax from the same original tree; do
        // not later reparse a prepared expression or borrow another unit's imports.
        let mut import_cursor = root.walk();
        let written_imports = root.named_children(&mut import_cursor)
            .filter(|node| node.kind() == "import_declaration")
            .filter_map(|node| source.get(node.start_byte()..node.end_byte()))
            .map(|raw| {
                let raw = raw.trim().trim_start_matches("import").trim()
                    .trim_end_matches(';').trim();
                let (is_static, path) = raw.strip_prefix("static ")
                    .map(|path| (true, path.trim())).unwrap_or((false, raw));
                crate::java_ir::ImportDecl { path: path.trim_end_matches(".*").to_string(),
                    is_static, is_wildcard: path.ends_with(".*") }
            }).collect();
        let mut result = Self {
            unit: Arc::from(source),
            valid_syntax: !root.has_error(),
            capture_value_origins: false,
            uses: Vec::new(),
            named_declarations: Vec::new(),
            anonymous_classes: Vec::new(),
            functional_sites: Vec::new(),
            field_sites: Vec::new(),
            conditional_sites: Vec::new(),
            call_sites:Vec::new(),executable_contexts:Vec::new(),executable_new_sites:Vec::new(),executable_type_sites:Vec::new(),catch_sites:Vec::new(),type_operation_sites:Vec::new(),enhanced_for_sites:Vec::new(),
            initializers: Vec::new(),
            formals: Vec::new(),
            hierarchy_uses: Vec::new(),
            written_imports,
        };
        walk(root, &result.unit, &mut Vec::new(), &mut result.uses, &mut result.named_declarations, &mut result.anonymous_classes, &mut result.formals, &mut result.hierarchy_uses);
        result.functional_sites = functional_sites::capture(root, &result.unit);
        result.initializers = initializer_types::capture_initializers(root, &result);
        (result.executable_contexts,result.call_sites,result.executable_new_sites,result.executable_type_sites)=executable_sites::capture(root,&result);
        result.field_sites=field_selection::capture(root,&result);
        result.conditional_sites=conditional_selection::capture(root,&result);
        result.catch_sites=catch_sites::capture(root,&result);
        result.type_operation_sites=type_operation_sites::capture(root,&result);
        result.enhanced_for_sites=iteration_sites::capture(root,&result);
        result
    }
}
mod attach_syntax {
    use super::*;
    use crate::java_ir::{Block,Expr,LambdaBody,Member,Stmt,SwitchLabel};
        pub(super) fn expr(value:&mut Expr,index:&Arc<OriginalSyntaxIndex>){
            match value {
                Expr::Var(_,origin)=>origin.attach(index),
                Expr::FieldAccess(v,_,origin)=>{origin.attach(index);expr(v,index);},
                Expr::Unary{expr:v,..}=>expr(v,index),
                Expr::Cast{origin,expr:v,..}=>{origin.attach(index,TypeOperationKind::Cast);expr(v,index);},
                Expr::InstanceOf{origin,expr:v,..}=>{origin.attach(index,TypeOperationKind::InstanceOf);expr(v,index);},
                Expr::ArrayAccess(a,b)|Expr::Binary{left:a,right:b,..}=>{expr(a,index);expr(b,index);},
                Expr::ArrayCreation{dimensions,initializer,..}=>{for v in dimensions{expr(v,index);}if let Some(values)=initializer{for v in values{expr(v,index);}}},
                Expr::ArrayInitializer(values)=>for v in values{expr(v,index);},
                Expr::Ternary{origin,condition,then_expr,else_expr}=>{origin.attach(index);expr(condition,index);expr(then_expr,index);expr(else_expr,index);},
                Expr::Switch{selector,cases}=>{expr(selector,index);for case in cases{for label in &mut case.labels{if let SwitchLabel::Expr(v)=label{expr(v,index);}}expr(&mut case.value,index);}},
                Expr::Call{origin,receiver,args,..}=>{origin.attach(index);if let Some(v)=receiver{expr(v,index);}for v in args{expr(v,index);}},
                Expr::New{origin,ty,qualifier,args,body,..}=>{
                    origin.anonymous=if body.is_some(){origin.source_span.and_then(|span|index.anonymous_classes.iter().find(|id|id.construction_start==span.start()&&id.construction_end==span.end()).cloned())}else{None};
                    if let Some(v)=qualifier.as_mut(){expr(v,index);}for v in args.iter_mut(){expr(v,index);}
                    if let Some(body)=body {for value in body.iter_mut(){member(value,index);}
                        if origin.anonymous.is_some()&&qualifier.is_none()&&args.is_empty()
                            &&(crate::anonymous_lifting::scope_a_snapshot_shape(body)
                                || crate::anonymous_lifting::retained_iterator_snapshot_shape(body)){origin.original_structure=Some(Arc::new(ParsedAnonymousConstruction{
                            ty:ty.clone(),qualifier:qualifier.clone(),args:args.clone(),members:Arc::new(body.clone()),
                        }));}
                    }
                },
                Expr::Lambda{origin,body,..}=>{origin.attach(index,FunctionalSiteKind::Lambda);match body{LambdaBody::Expr(v)=>expr(v,index),LambdaBody::Block(b)=>block(b,index)}},
                Expr::MethodReference{origin,receiver,..}=>{origin.attach(index,FunctionalSiteKind::MethodReference);if let Some(v)=receiver{expr(v,index);}},
                Expr::ClassLiteral(_,origin)=>origin.attach(index),
                Expr::Literal(_)|Expr::This|Expr::Super|Expr::Unsupported{..}|Expr::Raw(_)=>{},
            }
        }
        pub(super) fn stmt(value:&mut Stmt,index:&Arc<OriginalSyntaxIndex>){
            match value{
                Stmt::VarDecl{initializer,..}|Stmt::Return(initializer)=>if let Some(v)=initializer{expr(v,index);},
                Stmt::Assign{target,value}=>{expr(target,index);expr(value,index);},
                Stmt::Expr(v)|Stmt::Throw(v)=>expr(v,index),
                Stmt::If{condition,then_block,else_block}=>{expr(condition,index);block(then_block,index);if let Some(b)=else_block{block(b,index);}},
                Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>{expr(condition,index);block(body,index);},
                Stmt::For{init,condition,update,body,..}=>{for v in init{stmt(v,index);}if let Some(v)=condition{expr(v,index);}for v in update{expr(v,index);}block(body,index);},
                Stmt::EnhancedFor{origin,iterable,body,..}=>{origin.attach(index);expr(iterable,index);block(body,index);},
                Stmt::Switch{selector,cases}=>{expr(selector,index);for case in cases{for label in &mut case.labels{if let SwitchLabel::Expr(v)=label{expr(v,index);}}for v in &mut case.statements{stmt(v,index);}}},
                Stmt::Try{resources,body,catches,finally_block}=>{for v in resources{stmt(v,index);}block(body,index);for c in catches{c.origin.attach(index);block(&mut c.body,index);}if let Some(b)=finally_block{block(b,index);}},
                Stmt::LocalType(t)=>walk(t,index),
                Stmt::ConstructorInvocation{args,..}=>for v in args{expr(v,index);},
                Stmt::Block(b)|Stmt::LabeledBlock{body:b,..}=>block(b,index),
                Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
            }
        }
        pub(super) fn block(value:&mut Block,index:&Arc<OriginalSyntaxIndex>){for v in &mut value.statements{stmt(v,index);}}
        fn member(value:&mut Member,index:&Arc<OriginalSyntaxIndex>){match value{
            Member::Field(field)=>{field.original_type_use=index.declaration_at(field.span).cloned();if let Some(v)=&mut field.initializer{expr(v,index);}},
            Member::Method(method)=>{method.original_type_context=Some(index.clone());if let Some(b)=&mut method.body{block(b,index);}},
            Member::Constructor(ctor)=>{ctor.original_type_context=Some(index.clone());if let Some(b)=&mut ctor.body{block(b,index);}},
            Member::InstanceInitializer(init)=>{
                let matches=index.initializers.iter().filter(|id|id.original_byte_range()==(init.span().start()..init.span().end())).collect::<Vec<_>>();
                init.original_initializer=match matches.as_slice(){[id]=>Some(Arc::new((*id).clone())),_=>None};
                block(init.body_mut(),index);
            },
            Member::Type(t)=>walk(t,index),Member::Unsupported{..}=>{},
        }}
        pub(super) fn walk(ty: &mut crate::java_ir::TypeDecl, index: &Arc<OriginalSyntaxIndex>) {
            let original=index.named_type_declaration_at(ty.span).filter(|id|
                matches!((id.kind.as_str(),ty.kind),
                    ("class_declaration",crate::java_ir::TypeKind::Class)
                    |("interface_declaration",crate::java_ir::TypeKind::Interface)
                    |("annotation_type_declaration",crate::java_ir::TypeKind::Interface)
                    |("record_declaration",crate::java_ir::TypeKind::Record)
                    |("enum_declaration",crate::java_ir::TypeKind::Enum))
                &&ty.compiler_anonymous_origin.is_none()).cloned();
            ty.original_declaration=original.clone();
            if let Some(names)=&mut ty.source_names {names.original_declaration=original;}
            for value in &mut ty.members{member(value,index);}
            for init in &mut ty.static_init_blocks{block(&mut init.block,index);}
        }
}
impl OriginalTypeUseId {
    pub fn original_slice(&self) -> &str {
        &self.declaration.unit[self.start..self.end]
    }
    pub fn original_byte_range(&self) -> std::ops::Range<usize> {
        self.start..self.end
    }
    pub fn declaration(&self) -> &OriginalDeclarationId {
        &self.declaration
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginalEncoding {
    Utf8,
    Iso8859_1,
}
impl OriginalEncoding {
    fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Iso8859_1 => "ISO-8859-1",
        }
    }
}
#[derive(Debug, Clone)]
pub struct OwnedOriginalAnalysisRequest {
    pub jdk_home: PathBuf,
    pub source_files: Vec<PathBuf>,
    pub encoding: OriginalEncoding,
    /// Must be a fresh, private directory. Not a serialized authority input.
    pub workspace: PathBuf,
}
#[derive(Clone)]
struct OwnedAnalysisExecution(Arc<()>);
impl PartialEq for OwnedAnalysisExecution {
    fn eq(&self, other:&Self)->bool { Arc::ptr_eq(&self.0,&other.0) }
}
impl Eq for OwnedAnalysisExecution {}
#[derive(Debug, Clone, PartialEq, Eq)]
enum OwnedEncodingPolicy {
    UniformV1(OriginalEncoding),
    PerSourceV2,
}
#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedOriginalEnvironment {
    constructor_edges: Vec<constructor_selection::OwnedConstructorEdge>,
    constructor_argument_adaptations:Option<Vec<constructor_argument_adaptation::OwnedConstructorArgumentAdaptation>>,
    executable_edges: Vec<executable_selection::OwnedExecutableEdge>,
    executable_type_rows:Vec<executable_types::OwnedExecutableType>,
    invocation_adaptations:Vec<executable_adaptation::OwnedInvocationAdaptation>,
    field_selections:Vec<field_selection::OwnedFieldSelection>,
    source_constants:Option<source_constants::DeclaredFieldConstantEpoch>,
    conditional_selections:Vec<conditional_selection::OwnedConditionalSelection>,
    result_uses: Option<result_use::ResultUseEpoch>,
    functional_selections: Option<functional_selection::FunctionalEpoch>,
    catch_selections: Option<Vec<catch_selection::OwnedCatchSelection>>,
    type_operations: Option<Vec<type_operations::OwnedTypeOperation>>,
    iterations:Option<iterations::IterationEpoch>,
    execution: OwnedAnalysisExecution,
    encoding: OwnedEncodingPolicy,
    source_plan: Option<LoadedSourcePlan>,
    observations: String,
    input_bytes: BTreeMap<PathBuf, Arc<[u8]>>,
    sources: BTreeMap<PathBuf, String>,
    source_request_count: usize,
    bindings: Vec<OwnedBinding>,
    type_bindings: Vec<OwnedBinding>,
    formal_bindings: Vec<OwnedFormalBinding>,
    hierarchy_bindings: Vec<OwnedHierarchyOwnerBinding>,
    object_equals: Vec<OwnedObjectEquals>,
    object_hash: Vec<OwnedObjectEquals>,
    anonymous_classes: Vec<OwnedAnonymousClass>,
    initializer_scopes: Vec<initializer_types::OwnedInitializerScope>,
    initializer_types: Vec<initializer_types::OwnedInitializerType>,
    initializer_binders: Vec<initializer_types::OwnedInitializerBinder>,
    callable_scopes: Vec<callable_types::OwnedCallableScope>,
    callable_types: Vec<initializer_types::OwnedInitializerType>,
    callable_binders: Vec<initializer_types::OwnedInitializerBinder>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
struct OwnedHierarchyOwnerBinding {
    source:PathBuf, declaration:(usize,usize), relation:String, ordinal:usize,
    range:(usize,usize), slice:String, canonical:String, binary:String, origin:String, module:String,
    target:Option<(PathBuf,usize,usize)>, kind:String, declaring_canonical:String, declaring_binary:String,
}
#[derive(Debug,Clone,PartialEq,Eq)]
struct OwnedAnonymousClass {
    source:PathBuf,new_start_utf16:usize,new_end_utf16:usize,
    body_start_utf16:usize,body_end_utf16:usize,binary_owner:String,
    base_descriptor:String,expression_descriptor:String,constructor:String,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct VerifiedAnonymousClass {
    original:OriginalAnonymousClassId,
    binary_owner:String,
    base_descriptor:String,
    expression_descriptor:String,
    constructor:String,
    equals_dispatch:Option<VerifiedObjectEqualsDispatch>,
    hash_dispatch:Option<VerifiedObjectHashDispatch>,
}
impl VerifiedAnonymousClass {
    pub fn original(&self)->&OriginalAnonymousClassId{&self.original}
    pub fn binary_owner(&self)->&str{&self.binary_owner}
    pub fn base_descriptor(&self)->&str{&self.base_descriptor}
    pub fn expression_descriptor(&self)->&str{&self.expression_descriptor}
    pub fn constructor(&self)->&str{&self.constructor}
    pub fn equals_dispatch(&self)->Option<&VerifiedObjectEqualsDispatch>{self.equals_dispatch.as_ref()}
    pub fn hash_dispatch(&self)->Option<&VerifiedObjectHashDispatch>{self.hash_dispatch.as_ref()}

    pub(crate) fn matches_linked_map_binders(&self, binary: &str, key: &str, value: &str) -> bool {
        self.base_descriptor == format!(
            "DECLARED[java.util.LinkedHashMap;module=java.base;origin=CLASS;args=[TYPEVAR[{binary}:{key}],TYPEVAR[{binary}:{value}]]]"
        )
    }

    /// The anonymous allocation's observed interface must carry the actual
    /// named enclosing declaration's type parameter.
    pub(crate) fn matches_retained_iterator_binder(&self, binary: &str, binder: &str) -> bool {
        self.base_descriptor == format!(
            "DECLARED[java.util.Iterator;module=java.base;origin=CLASS;args=[TYPEVAR[{binary}:{binder}]]]"
        )
    }
}
/// Attribution only. This does not prove a lifted carrier or emitted method.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct VerifiedAnonymousClassContext {
    environment:Arc<VerifiedOriginalEnvironment>,
    classes:Vec<VerifiedAnonymousClass>,
    reserved_rust_names:std::collections::BTreeSet<String>,
}
impl VerifiedAnonymousClassContext {
    pub fn classes(&self)->&[VerifiedAnonymousClass]{&self.classes}
    pub(crate) fn direct_method_parameter(
        &self, anonymous: &VerifiedAnonymousClass, method: &crate::java_ir::MethodDecl, index: usize,
    ) -> Option<VerifiedDeclaredTypeSelection> {
        if !self.classes.contains(anonymous) { return None; }
        let syntax = method.original_type_context.as_ref()?;
        let declaration = syntax.named_declaration_at(method.span, "method_declaration")?;
        if !anonymous.original.has_direct_method(declaration) { return None; }
        let mut sources = self.environment.sources.iter().filter(|(_, source)| {
            source.as_str() == anonymous.original.unit.as_ref()
        });
        let (source, _) = sources.next()?;
        if sources.next().is_some() { return None; }
        let parameters = syntax.formals.iter().filter(|formal| {
            formal.callable == (method.span.start(), method.span.end())
        }).map(|formal| formal.parameter.clone()).collect::<Vec<_>>();
        let lookup = SourceTypeObservationIndex::new(
            source, syntax, self.environment.type_bindings.iter(), self.environment.formal_bindings.iter(),
        );
        lookup.selected_formals(method.span, &parameters).into_iter().nth(index)?
    }
    pub(crate) fn reserved_rust_names(&self)->&std::collections::BTreeSet<String>{&self.reserved_rust_names}
    pub(crate) fn compatible_named(&self,other:&VerifiedObjectEqualsContext)->bool{self.environment.execution==other.environment.execution&&self.environment==other.environment}
    pub(crate) fn compatible_hash(&self,other:&VerifiedObjectHashContext)->bool{self.environment.execution==other.environment.execution&&self.environment==other.environment}
    pub(crate) fn compatible_raw(&self,other:&VerifiedRawCollectionContext)->bool{self.environment.execution==other.environment.execution&&self.environment==other.environment}
    pub(crate) fn compatible_hierarchy(&self, other: &VerifiedOriginalHierarchyOwners) -> bool {
        self.environment.execution == other.environment.execution && self.environment == other.environment
    }
    pub(crate) fn anonymous_stock_remove_constructor(
        &self,
        anonymous: &VerifiedAnonymousClass,
        method: &OriginalDeclarationId,
        site: crate::diagnostics::Span,
    ) -> bool {
        self.classes.contains(anonymous)
            && self.environment.anonymous_stock_remove_constructor(anonymous, method, site)
    }
    pub(crate) fn anonymous_stock_sorted_key_initializer(
        &self,
        anonymous: &VerifiedAnonymousClass,
        field: &OriginalDeclarationId,
        iterator: crate::diagnostics::Span,
        allocation: crate::diagnostics::Span,
        key_view: crate::diagnostics::Span,
    ) -> bool {
        self.classes.contains(anonymous)
            && self.environment.anonymous_stock_sorted_key_initializer(
                anonymous, field, iterator, allocation, key_view,
            )
    }
    pub(crate) fn validate_companion_contexts(&self,facts:&crate::facts::FactSet)->Result<(),String>{
        if facts.original_object_equals_context.as_ref().is_some_and(|other|!self.compatible_named(other))
            ||facts.original_raw_collection_context.as_ref().is_some_and(|other|!self.compatible_raw(other))
            ||facts.original_object_hash_context.as_ref().is_some_and(|other|!self.compatible_hash(other)){
            return Err("anonymous authority cannot combine independently analyzed original universes".into());
        }Ok(())
    }

    pub fn validate_original_sources(&self,sources:&[&str])->Result<(),String>{
        self.environment.validate_unchanged()?;
        let mut actual=sources.to_vec();actual.sort_unstable();
        let mut expected=self.environment.sources.values().map(String::as_str).collect::<Vec<_>>();expected.sort_unstable();
        if actual!=expected{return Err("anonymous original compilation source census/content mismatch".into());}Ok(())
    }

    pub fn same_universe(&self,other:&Self)->bool{self.environment.execution==other.environment.execution&&self.environment==other.environment}
    /// Original-site attribution only. Retaining/cloning an origin does not
    /// authenticate a rewritten base/body, lifted carrier or emitted method.
    /// Those require a separate current-body/construction/emission receipt.
    pub fn class_for_new(&self,expr:&crate::java_ir::Expr)->Option<&VerifiedAnonymousClass>{
        let crate::java_ir::Expr::New{origin,body:Some(_),..}=expr else{return None};
        let id=origin.anonymous_class()?;let span=origin.source_span()?;
        if id.construction_start!=span.start()||id.construction_end!=span.end(){return None;}
        self.classes.iter().find(|value|value.original==*id)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct OwnedObjectEquals {
    source: PathBuf,
    start_utf16: usize,
    end_utf16: usize,
    canonical_owner: String,
    binary_owner: String,
    outcome: String,
    method_owner: String,
    method_source: Option<PathBuf>,
    method_start_utf16: Option<usize>,
    method_end_utf16: Option<usize>,
    descriptor: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifiedObjectEqualsDispatch {
    ObjectIdentity,
    Source { declaration: OriginalDeclarationId },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedObjectEqualsContext {
    environment: Arc<VerifiedOriginalEnvironment>,
    outcomes: Vec<(OriginalDeclarationId, String, String, VerifiedObjectEqualsDispatch)>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifiedObjectHashDispatch {
    ObjectIdentity,
    Source { declaration: OriginalDeclarationId },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedObjectHashContext {
    environment: Arc<VerifiedOriginalEnvironment>,
    outcomes: Vec<(OriginalDeclarationId, String, String, VerifiedObjectHashDispatch)>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct OwnedBinding {
    source: PathBuf,
    role: String,
    start_utf16: usize,
    end_utf16: usize,
    slice: String,
    selected_type: String,
    java_declaration: String,
    binder_kind: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct OwnedFormalBinding {
    source: PathBuf,
    callable: (usize, usize),
    declaration: (usize, usize),
    slice: String,
    raw_name: String,
    selected_type: String,
    java_declaration: String,
    binder_kind: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedTypeUse {
    original: OriginalTypeUseId,
    selected_type: String,
    java_declaration: String,
    binder_kind: String,
}
impl VerifiedTypeUse {
    pub fn original(&self) -> &OriginalTypeUseId {
        &self.original
    }
    pub fn selected_type(&self) -> &str {
        &self.selected_type
    }
    pub fn java_declaration(&self) -> &str {
        &self.java_declaration
    }
    pub fn binder_kind(&self) -> &str {
        &self.binder_kind
    }
}

/// Scalar boundaries only: an offset inside a UTF-16 surrogate pair is invalid.
pub fn utf16_to_original_utf8(source: &str, offset: usize) -> Option<usize> {
    let mut units = 0;
    for (byte, ch) in source.char_indices() {
        if units == offset {
            return Some(byte);
        }
        units += ch.len_utf16();
    }
    (units == offset).then_some(source.len())
}
fn decode64(value: &str) -> Result<String, String> {
    let invalid = || "invalid owned analyzer encoding".to_owned();
    if value.len() % 4 != 0 {
        return Err(invalid());
    }
    let digit = |b: u8| -> Result<u8, String> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(invalid()),
        }
    };
    let mut output = Vec::new();
    for (index, chunk) in value.as_bytes().chunks_exact(4).enumerate() {
        let last = (index + 1) * 4 == value.len();
        let a = digit(chunk[0])?;
        let b = digit(chunk[1])?;
        output.push((a << 2) | (b >> 4));
        if chunk[2] == b'=' {
            if !last || chunk[3] != b'=' || b & 15 != 0 {
                return Err(invalid());
            }
        } else {
            let c = digit(chunk[2])?;
            output.push((b << 4) | (c >> 2));
            if chunk[3] == b'=' {
                if !last || c & 3 != 0 {
                    return Err(invalid());
                }
            } else {
                output.push((c << 6) | digit(chunk[3])?);
            }
        }
    }
    String::from_utf8(output).map_err(|e| e.to_string())
}
fn owned_analysis_failure(
    workspace: &Path,
    encoding: &str,
    frame: &[u8],
    output: &std::process::Output,
    pipe_error: Option<&str>,
) -> String {
    // A failed analyzer grants no authority. Preserve its exact binary input
    // and both output streams so failures before SUMMARY can be reproduced.
    let mut capture_errors = Vec::new();
    for (name, bytes) in [
        ("analysis-input.bin", frame),
        ("analysis-stdout.bin", output.stdout.as_slice()),
        ("analysis-stderr.bin", output.stderr.as_slice()),
    ] {
        if let Err(error) = std::fs::write(workspace.join(name), bytes) {
            capture_errors.push(format!("{name}: {error}"));
        }
    }
    let status = format!(
        "encoding: {encoding}\nexit status: {}\nsource pipe error: {}\n",
        output.status,
        pipe_error.unwrap_or("<none>"),
    );
    if let Err(error) = std::fs::write(workspace.join("analysis-status.txt"), status) {
        capture_errors.push(format!("analysis-status.txt: {error}"));
    }
    format!(
        "original Java analysis failed: status={}; source pipe error={}; diagnostics={}{}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        pipe_error.unwrap_or("<none>"),
        workspace.display(),
        if capture_errors.is_empty() { String::new() } else { format!("; diagnostic capture errors: {}", capture_errors.join("; ")) },
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

#[cfg(all(test, unix))]
mod owned_analysis_failure_contracts {
    use super::owned_analysis_failure;
    use std::os::unix::process::ExitStatusExt;

    fn workspace() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "java2rust-owned-analysis-failure-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
        ))
    }
    fn failed_output() -> std::process::Output {
        std::process::Output {
            status: std::process::ExitStatus::from_raw(7 << 8),
            stdout: vec![b'S', 0xff, b'\n'],
            stderr: b"java.lang.NullPointerException: analyzer failure\n".to_vec(),
        }
    }

    #[test]
    fn failed_analyzer_keeps_binary_frame_streams_status_and_pipe_error() {
        let root = workspace();
        std::fs::create_dir(&root).unwrap();
        let frame = [0, 0, 0, 1, 0xff, 0, b'\n'];
        let output = failed_output();
        let message = owned_analysis_failure(&root, "UTF-8", &frame, &output, Some("Broken pipe"));
        assert_eq!(std::fs::read(root.join("analysis-input.bin")).unwrap(), frame);
        assert_eq!(std::fs::read(root.join("analysis-stdout.bin")).unwrap(), output.stdout);
        assert_eq!(std::fs::read(root.join("analysis-stderr.bin")).unwrap(), output.stderr);
        let status = std::fs::read_to_string(root.join("analysis-status.txt")).unwrap();
        assert!(status.contains("UTF-8") && status.contains('7') && status.contains("Broken pipe"));
        assert!(message.contains("java.lang.NullPointerException") && message.contains("Broken pipe"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_capture_does_not_mask_the_original_analyzer_failure() {
        let root = workspace();
        let message = owned_analysis_failure(&root, "ISO-8859-1", &[0xff], &failed_output(), None);
        assert!(message.contains("java.lang.NullPointerException"));
        assert!(message.contains("diagnostic capture errors") && message.contains("analysis-input.bin"));
        assert!(!root.exists());
    }
}

fn owned_java_command(binary: impl AsRef<Path>) -> Command {
    let mut command = Command::new(binary.as_ref());
    // Environment options can install agents/plugins despite -proc:none.
    for key in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(key);
    }
    command
}
/// Validate the complete source census before any v2 execution witness exists.
/// Digests describe the owned raw bytes and the exact UTF-16 text Javac saw.
fn validate_source_v2_observations(
    observations: &str,
    expected: &BTreeMap<PathBuf, (String, String, String)>,
) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut dependencies = std::collections::BTreeSet::new();
    let mut summary = false;
    for line in observations.lines() {
        if summary {
            return Err("owned v2 observations after SUMMARY".into());
        }
        let mut columns = line.split('\t');
        let kind = columns.next().unwrap_or("");
        let fields = columns.map(decode64).collect::<Result<Vec<_>, _>>()?;
        match kind {
            "SOURCE" => return Err("uniform source receipt in v2 analysis".into()),
            "SOURCEv2" => {
                if fields.len() != 4 {
                    return Err("malformed owned SOURCEv2 receipt".into());
                }
                let uri = fields[0].strip_prefix("file://").ok_or("owned SOURCEv2 URI is not file")?;
                if uri.contains('%') {
                    return Err("encoded SOURCEv2 URI is not yet admitted".into());
                }
                let path = PathBuf::from(uri);
                let descriptor = expected.get(&path).ok_or("unlisted SOURCEv2 unit")?;
                if descriptor != &(fields[1].clone(), fields[2].clone(), fields[3].clone()) {
                    return Err("SOURCEv2 bytes, decoded text or codec mismatch".into());
                }
                if !seen.insert(path) {
                    return Err("duplicate SOURCEv2 unit".into());
                }
            }
            "DEPENDENCY" => {
                if fields.len() != 3 || !dependencies.insert(fields) {
                    return Err("malformed or duplicate owned dependency receipt".into());
                }
            }
            "DIAGNOSTIC" => {
                if fields.len() != 3 || fields[0] == "ERROR" {
                    return Err("invalid successful owned v2 diagnostics".into());
                }
            }
            "SUMMARY" => {
                if fields.len() != 3 {
                    return Err("malformed owned v2 SUMMARY".into());
                }
                let counts = fields.iter().map(|f| f.parse::<usize>().map_err(|_| "invalid owned v2 SUMMARY count"))
                    .collect::<Result<Vec<_>, _>>()?;
                if counts != [expected.len(), dependencies.len(), 0] || seen.len() != expected.len() {
                    return Err("incomplete owned v2 source/dependency census".into());
                }
                summary = true;
            }
            kind if kind.starts_with("SOURCE") || kind.starts_with("SUMMARY") => {
                return Err("unknown owned source census receipt version".into());
            }
            _ => {}
        }
    }
    if !summary {
        return Err("missing owned v2 SUMMARY".into());
    }
    Ok(())
}
impl VerifiedOriginalEnvironment {
    /// Mint authority only by compiling/executing the bundled analyzer. This
    /// API has no `from_json`, owner override or externally claimed tool hash.
    pub fn analyze(request: &OwnedOriginalAnalysisRequest) -> Result<Self, String> {
        Self::analyze_internal(request, None, false)
    }
    /// Explicit JVM observation epoch; generated original class bytes remain
    /// analyzer-local and never become runtime implementations.
    pub fn analyze_jvm(request: &OwnedOriginalAnalysisRequest) -> Result<Self, String> {
        Self::analyze_internal(request, None, true)
    }
    /// Analyze a compiled subset of one immutable discovery snapshot. Excluded
    /// discovery candidates remain integrity inputs, but are not compiler units.
    pub fn analyze_inputs(
        jdk_home: &Path,
        plan: &LoadedSourcePlan,
        compiled_source_files: &[PathBuf],
        workspace: &Path,
    ) -> Result<Self, String> {
        let request = OwnedOriginalAnalysisRequest {
            jdk_home: jdk_home.to_path_buf(),
            source_files: compiled_source_files.to_vec(),
            // Only used by the preserved v1 adapter; v2 frames each codec.
            encoding: OriginalEncoding::Utf8,
            workspace: workspace.to_path_buf(),
        };
        Self::analyze_internal(&request, Some(plan), false)
    }
    pub fn analyze_jvm_inputs(
        jdk_home: &Path,
        plan: &LoadedSourcePlan,
        compiled_source_files: &[PathBuf],
        workspace: &Path,
    ) -> Result<Self,String> {
        let request=OwnedOriginalAnalysisRequest{jdk_home:jdk_home.to_owned(),source_files:compiled_source_files.to_vec(),encoding:OriginalEncoding::Utf8,workspace:workspace.to_owned()};
        Self::analyze_internal(&request,Some(plan),true)
    }
    pub fn validate_input_plan(
        &self,
        plan: &LoadedSourcePlan,
        compiled_source_files: &[PathBuf],
    ) -> Result<(), String> {
        plan.validate_unchanged().map_err(|e| e.to_string())?;
        let selected = plan.select(compiled_source_files).map_err(|e| e.to_string())?;
        match (&self.encoding, &self.source_plan) {
            (OwnedEncodingPolicy::PerSourceV2, Some(original)) if original == plan => {}
            (OwnedEncodingPolicy::UniformV1(encoding), None) => {
                let expected = match encoding {
                    OriginalEncoding::Utf8 => SourceEncoding::Utf8,
                    OriginalEncoding::Iso8859_1 => SourceEncoding::Iso8859_1,
                };
                // The v1 request owns only its compiled census. Additional
                // discovery candidates are checked by the caller's plan, and
                // cannot become observations from this legacy execution.
                if selected.iter().any(|unit| unit.encoding() != expected
                    || self.input_bytes.get(unit.canonical_path()).map(|bytes| bytes.as_ref()) != Some(unit.raw_bytes())) {
                    return Err("uniform original analysis input bytes or codec differ".into());
                }
            }
            _ => return Err("original analysis input plan differs from owned execution".into()),
        }
        if selected.len() != self.sources.len()
            || selected.iter().any(|unit| self.sources.get(unit.canonical_path()).map(String::as_str) != Some(unit.text()))
        {
            return Err("original analysis compiled source census differs".into());
        }
        self.validate_unchanged()
    }
    fn analyze_internal(request: &OwnedOriginalAnalysisRequest, plan: Option<&LoadedSourcePlan>, jvm_result_use: bool) -> Result<Self, String> {
        if request.workspace.exists() {
            return Err("owned analysis workspace must be fresh".into());
        }
        let jdk = request.jdk_home.canonicalize().map_err(|e| e.to_string())?;
        let mut inputs = BTreeMap::new();
        for name in ["bin/java", "bin/javac", "lib/modules", "release"] {
            let path = jdk.join(name).canonicalize().map_err(|e| e.to_string())?;
            inputs.insert(
                path.clone(),
                Arc::<[u8]>::from(std::fs::read(path).map_err(|e| e.to_string())?),
            );
        }
        let uniform_plan;
        let loaded = if let Some(plan) = plan {
            plan
        } else {
            let encoding = match request.encoding {
                OriginalEncoding::Utf8 => SourceEncoding::Utf8,
                OriginalEncoding::Iso8859_1 => SourceEncoding::Iso8859_1,
            };
            uniform_plan = LoadedSourcePlan::load_uniform(&request.source_files, encoding).map_err(|e| e.to_string())?;
            &uniform_plan
        };
        loaded.validate_unchanged().map_err(|e| e.to_string())?;
        let selected = loaded.select(&request.source_files).map_err(|e| e.to_string())?;
        let mut sources = BTreeMap::new();
        let mut source_descriptors = BTreeMap::new();
        for unit in loaded.units() {
            inputs.insert(unit.canonical_path().to_path_buf(), unit.raw_snapshot());
        }
        for unit in selected {
            let path = unit.canonical_path().to_path_buf();
            sources.insert(path.clone(), unit.text().to_owned());
            source_descriptors.insert(path, (unit.raw_sha256().to_owned(), unit.decoded_utf16le_sha256().to_owned(), unit.encoding().name().to_owned()));
        }
        std::fs::create_dir_all(&request.workspace).map_err(|e| e.to_string())?;
        let workspace = request
            .workspace
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let helper = workspace.join("OwnedBindingAnalysis.java");
        let owned = include_bytes!("original_java_authority/OwnedBindingAnalysis.java");
        std::fs::write(&helper, owned).map_err(|e| e.to_string())?;
        let classes = workspace.join("classes");
        let empty = workspace.join("empty");
        std::fs::create_dir(&classes).map_err(|e| e.to_string())?;
        std::fs::create_dir(&empty).map_err(|e| e.to_string())?;
        let compiled = owned_java_command(jdk.join("bin/javac"))
            .args(["-proc:none", "--class-path"])
            .arg(&empty)
            .arg("--source-path")
            .arg(&empty)
            .arg("-d")
            .arg(&classes)
            .arg(&helper)
            .output()
            .map_err(|e| e.to_string())?;
        if !compiled.status.success() {
            return Err(format!(
                "owned analyzer compilation failed: {}",
                String::from_utf8_lossy(&compiled.stderr)
            ));
        }
        let mut generated = BTreeMap::new();
        for entry in std::fs::read_dir(&classes).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            generated.insert(
                path.clone(),
                Arc::<[u8]>::from(std::fs::read(path).map_err(|e| e.to_string())?),
            );
        }
        let mut frame = Vec::new();
        if plan.is_some() {
            frame.extend_from_slice(&0x4a325332u32.to_be_bytes());
        }
        frame.extend_from_slice(
            &u32::try_from(sources.len())
                .map_err(|_| "too many source units")?
                .to_be_bytes(),
        );
        for path in sources.keys() {
            let name = path
                .to_str()
                .ok_or("non-UTF8 original source path")?
                .as_bytes();
            let bytes = inputs.get(path).ok_or("source snapshot missing")?;
            let codec = source_descriptors.get(path).ok_or("source descriptor missing")?.2.as_bytes();
            let blobs = if plan.is_some() { vec![name, codec, bytes.as_ref()] } else { vec![name, bytes.as_ref()] };
            for blob in blobs {
                frame.extend_from_slice(
                    &u32::try_from(blob.len())
                        .map_err(|_| "original source snapshot too large")?
                        .to_be_bytes(),
                );
                frame.extend_from_slice(blob);
            }
        }
        let encoding_arg = if plan.is_some() { "--per-source-v2" } else { request.encoding.name() };
        let mut command = owned_java_command(jdk.join("bin/java"));
        command.arg("-cp").arg(&classes).arg("OwnedBindingAnalysis").arg(encoding_arg).arg(&empty);
        if jvm_result_use {command.arg("--jvm-result-use-v1");}
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let sent = match child.stdin.take() {
            Some(mut input) => input.write_all(&frame).map_err(|e| e.to_string()),
            None => Err("owned source pipe unavailable".into()),
        };
        // Always reap the owned analyzer, including a failed source-pipe write.
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        let pipe_error = sent.err();
        if pipe_error.is_some() || !output.status.success() {
            return Err(owned_analysis_failure(
                &workspace,
                encoding_arg,
                &frame,
                &output,
                pipe_error.as_deref(),
            ));
        }
        if std::fs::read(&helper).map_err(|e| e.to_string())? != owned {
            return Err("owned analyzer changed".into());
        }
        for (path, bytes) in inputs.iter().chain(generated.iter()) {
            if std::fs::read(path).map_err(|e| e.to_string())?.as_slice() != bytes.as_ref() {
                return Err(format!("analysis input changed: {}", path.display()));
            }
        }
        if std::fs::read_dir(&empty)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
        {
            return Err("analysis class/source path changed".into());
        }
        let observations = String::from_utf8(output.stdout).map_err(|e| e.to_string())?;
        let (legacy_observations,result_use_tail)=if jvm_result_use {
            result_use::split_observations(&observations)?
        }else{(observations.as_str(),"")};
        loaded.validate_unchanged().map_err(|e| e.to_string())?;
        if plan.is_some() {
            validate_source_v2_observations(legacy_observations, &source_descriptors)?;
        }
        let mut bindings = Vec::new();
        let mut type_bindings = Vec::new();
        let mut formal_bindings = Vec::new();
        let mut hierarchy_bindings = Vec::new();
        let mut object_equals = Vec::new();
        let mut object_hash = Vec::new();
        let mut anonymous_classes = Vec::new();
        let mut initializer_scopes = Vec::new();
        let mut initializer_types = Vec::new();
        let mut initializer_binders = Vec::new();
        let mut callable_scopes = Vec::new();let mut callable_types = Vec::new();let mut callable_binders = Vec::new();
        let mut constructor_edges = Vec::new();
        let mut executable_edges = Vec::new();
        let mut executable_type_rows=Vec::new();
        let mut invocation_adaptations=Vec::new();
        let mut field_selections=Vec::new();
        let mut conditional_selections=Vec::new();
        let mut constructor_units = BTreeMap::new();
        for line in legacy_observations.lines() {
            let mut columns = line.split('\t');
            let kind = columns.next().unwrap_or("");
            let fields = columns.map(decode64).collect::<Result<Vec<_>, _>>()?;
            if kind == "EXECUTABLE_CONDITIONAL_V1" {
                conditional_selections.push(conditional_selection::parse_observation(&fields,&sources,&mut constructor_units)?);
            }
            if kind == "EXECUTABLE_FIELD_V1" {
                field_selections.push(field_selection::parse_observation(&fields,&sources,&mut constructor_units)?);
            }
            if kind == "EXECUTABLE_ADAPTATION_V1" {
                invocation_adaptations.push(executable_adaptation::parse_observation(&fields,&sources,&mut constructor_units)?);
            }
            if kind == "EXECUTABLE_TYPE_V1" {
                executable_type_rows.push(executable_types::parse_observation(&fields,&sources,&mut constructor_units)?);
            }
            if kind == "EXECUTABLE_EDGE_V1" {
                executable_edges.push(executable_selection::parse_observation(&fields,&sources,&mut constructor_units)?);
            }
            if matches!(kind, "CONSTRUCTOR_EDGE_V1" | "DEFAULT_CONSTRUCTOR_SUPER_V1") {
                constructor_edges.push(constructor_selection::parse_observation(
                    kind == "DEFAULT_CONSTRUCTOR_SUPER_V1", &fields, &sources, &mut constructor_units,
                )?);
            }
            if matches!(kind,"CALLABLE_SCOPE"|"CALLABLE_TYPE"|"CALLABLE_BINDER") {
                callable_types::parse_observation(kind,&fields,&sources,&mut callable_scopes,&mut callable_types,&mut callable_binders)?;
            }
            if kind == "INIT_SCOPE" || kind == "INIT_TYPE" || kind == "INIT_BINDER" {
                initializer_types::parse_observation(kind, &fields, &sources, &mut initializer_scopes, &mut initializer_types, &mut initializer_binders)?;
            }
            if kind == "BIND" && fields.len() == 8 {
                let uri = fields[0]
                    .strip_prefix("file://")
                    .ok_or("owned source URI not file")?;
                // Percent-encoded paths need a URI decoder before admission.
                if uri.contains('%') {
                    return Err("encoded source URI is not yet admitted".into());
                }
                let source = PathBuf::from(uri)
                    .canonicalize()
                    .map_err(|e| e.to_string())?;
                if !sources.contains_key(&source) {
                    return Err("unlisted original source".into());
                }
                bindings.push(OwnedBinding {
                    source,
                    role: fields[1].clone(),
                    start_utf16: fields[2].parse().map_err(|_| "bad start")?,
                    end_utf16: fields[3].parse().map_err(|_| "bad end")?,
                    slice: fields[4].clone(),
                    selected_type: fields[5].clone(),
                    java_declaration: fields[6].clone(),
                    binder_kind: fields[7].clone(),
                });
            }
            if kind == "TYPE_BIND" || kind == "FORMAL_BIND" {
                let expected = if kind == "TYPE_BIND" { 8 } else { 10 };
                if fields.len() != expected { return Err("malformed owned TYPE observation".into()); }
                let uri=fields[0].strip_prefix("file://").ok_or("owned TYPE source URI not file")?;
                if uri.contains('%') { return Err("encoded TYPE source URI is not yet admitted".into()); }
                let source=PathBuf::from(uri).canonicalize().map_err(|e|e.to_string())?;
                if !sources.contains_key(&source) { return Err("unlisted TYPE original source".into()); }
                let position=|n:usize| fields[n].parse::<usize>().map_err(|_|"invalid owned TYPE position");
                if kind == "TYPE_BIND" {
                    type_bindings.push(OwnedBinding { source, role:fields[1].clone(),
                        start_utf16:position(2)?,end_utf16:position(3)?,slice:fields[4].clone(),
                        selected_type:fields[5].clone(),java_declaration:fields[6].clone(),binder_kind:fields[7].clone() });
                } else {
                    formal_bindings.push(OwnedFormalBinding { source, callable:(position(1)?,position(2)?),
                        declaration:(position(3)?,position(4)?),slice:fields[5].clone(),raw_name:fields[6].clone(),
                        selected_type:fields[7].clone(),java_declaration:fields[8].clone(),binder_kind:fields[9].clone() });
                }
            }
            if kind == "HIERARCHY_OWNER" {
                if fields.len()!=18{return Err("malformed owned hierarchy owner observation".into());}
                let path=|uri:&str|->Result<PathBuf,String>{
                    let value=uri.strip_prefix("file://").ok_or("hierarchy URI is not file")?;
                    if value.contains('%'){return Err("encoded hierarchy URI is not yet admitted".into());}
                    let value=PathBuf::from(value).canonicalize().map_err(|e|e.to_string())?;
                    if !sources.contains_key(&value){return Err("unlisted hierarchy source".into());}Ok(value)
                };
                let pos=|i:usize|fields[i].parse::<usize>().map_err(|_|"bad hierarchy position".to_string());
                let target=match fields[10].as_str(){
                    "SOURCE"=>Some((path(&fields[12])?,pos(13)?,pos(14)?)),
                    "CLASS" if fields[12..15].iter().all(String::is_empty)=>None,
                    _=>return Err("invalid hierarchy owner origin".into()),
                };
                hierarchy_bindings.push(OwnedHierarchyOwnerBinding{source:path(&fields[0])?,declaration:(pos(1)?,pos(2)?),
                    relation:fields[3].clone(),ordinal:pos(4)?,range:(pos(5)?,pos(6)?),slice:fields[7].clone(),
                    canonical:fields[8].clone(),binary:fields[9].clone(),origin:fields[10].clone(),module:fields[11].clone(),
                    target,kind:fields[15].clone(),declaring_canonical:fields[16].clone(),declaring_binary:fields[17].clone()});
            }
            if kind == "OBJECT_EQUALS" && fields.len() == 11 {
                let path = |uri: &str| -> Result<PathBuf,String> {
                    let name = uri.strip_prefix("file://").ok_or("owned declaration URI not file")?;
                    if name.contains('%') { return Err("encoded declaration URI is not yet admitted".into()); }
                    let result = PathBuf::from(name).canonicalize().map_err(|e|e.to_string())?;
                    if !sources.contains_key(&result) {return Err("unlisted declaration source".into());}
                    Ok(result)
                };
                object_equals.push(OwnedObjectEquals {
                    source: path(&fields[0])?, start_utf16: fields[1].parse().map_err(|_|"bad class start")?,
                    end_utf16: fields[2].parse().map_err(|_|"bad class end")?, canonical_owner:fields[3].clone(),
                    binary_owner:fields[4].clone(), outcome:fields[5].clone(), method_owner:fields[6].clone(),
                    method_source:(!fields[7].is_empty()).then(||path(&fields[7])).transpose()?,
                    method_start_utf16:(!fields[8].is_empty()).then(||fields[8].parse().map_err(|_|"bad method start")).transpose()?,
                    method_end_utf16:(!fields[9].is_empty()).then(||fields[9].parse().map_err(|_|"bad method end")).transpose()?,
                    descriptor:fields[10].clone(),
                });
            }
            if kind == "OBJECT_HASH" && fields.len() == 11 {
                let path = |uri: &str| -> Result<PathBuf,String> {
                    let name = uri.strip_prefix("file://").ok_or("owned declaration URI not file")?;
                    if name.contains('%') { return Err("encoded declaration URI is not yet admitted".into()); }
                    let result = PathBuf::from(name).canonicalize().map_err(|e|e.to_string())?;
                    if !sources.contains_key(&result) {return Err("unlisted declaration source".into());}
                    Ok(result)
                };
                object_hash.push(OwnedObjectEquals {
                    source: path(&fields[0])?, start_utf16: fields[1].parse().map_err(|_|"bad class start")?,
                    end_utf16: fields[2].parse().map_err(|_|"bad class end")?, canonical_owner:fields[3].clone(),
                    binary_owner:fields[4].clone(), outcome:fields[5].clone(), method_owner:fields[6].clone(),
                    method_source:(!fields[7].is_empty()).then(||path(&fields[7])).transpose()?,
                    method_start_utf16:(!fields[8].is_empty()).then(||fields[8].parse().map_err(|_|"bad method start")).transpose()?,
                    method_end_utf16:(!fields[9].is_empty()).then(||fields[9].parse().map_err(|_|"bad method end")).transpose()?,
                    descriptor:fields[10].clone(),
                });
            }
            if kind=="ANONYMOUS_CLASS"&&fields.len()==9 {
                let name=fields[0].strip_prefix("file://").ok_or("anonymous source URI not file")?;
                if name.contains('%'){return Err("encoded anonymous source URI not admitted".into());}
                let source=PathBuf::from(name).canonicalize().map_err(|e|e.to_string())?;
                if !sources.contains_key(&source){return Err("unlisted anonymous source".into());}
                let position=|n:usize|fields[n].parse().map_err(|_|"bad anonymous position");
                anonymous_classes.push(OwnedAnonymousClass{source,new_start_utf16:position(1)?,new_end_utf16:position(2)?,
                    body_start_utf16:position(3)?,body_end_utf16:position(4)?,binary_owner:fields[5].clone(),
                    base_descriptor:fields[6].clone(),expression_descriptor:fields[7].clone(),constructor:fields[8].clone()});
            }
        }
        conditional_selection::validate_unique(&conditional_selections)?;
        let (catch_tail,catch_selections)=if jvm_result_use {let (tail,rows)=catch_selection::parse_epoch(result_use_tail,&sources,&mut constructor_units)?;(tail,Some(rows))}else{(String::new(),None)};
        let (constructor_tail,constructor_argument_adaptations)=if jvm_result_use{let (tail,rows)=constructor_argument_adaptation::parse_epoch(&catch_tail,&sources,&mut constructor_units)?;(tail,Some(rows))}else{(String::new(),None)};
        let (iteration_tail,iterations)=if jvm_result_use{let (tail,epoch)=iterations::parse_epoch(&constructor_tail,&sources,&mut constructor_units)?;(tail,Some(epoch))}else{(String::new(),None)};
        let (result_tail,type_operations)=if jvm_result_use {let (tail,ops)=type_operations::parse_epoch(&iteration_tail,&sources,&mut constructor_units)?;(tail,Some(ops))}else{(String::new(),None)};
        let (functional_tail,functional_selections)=if jvm_result_use {let (tail,epoch)=functional_selection::parse_epoch(&result_tail,&sources,&mut constructor_units)?;(tail,Some(epoch))}else{(String::new(),None)};
        let result_uses=if jvm_result_use {Some(result_use::parse_epoch(&functional_tail,&sources,&mut constructor_units)?)}else{None};
        if let Some(epoch)=&result_uses {result_use::validate_dependency_epoch(legacy_observations,epoch)?;}
        let source_constants=source_constants::parse_epoch(legacy_observations,&sources)?;
        let environment=Self {
            source_constants,constructor_edges,constructor_argument_adaptations,executable_edges,executable_type_rows,invocation_adaptations,field_selections,conditional_selections,
            result_uses,functional_selections,catch_selections,type_operations,iterations,
            // Only completed, validated actual execution mints this witness.
            execution: OwnedAnalysisExecution(Arc::new(())),
            encoding: if plan.is_some() { OwnedEncodingPolicy::PerSourceV2 } else { OwnedEncodingPolicy::UniformV1(request.encoding) },
            source_plan: plan.cloned(),
            observations,
            input_bytes: inputs,
            sources,
            source_request_count: request.source_files.len(),
            bindings,
            type_bindings,
            formal_bindings,
            hierarchy_bindings,
            object_equals,
            object_hash,
            anonymous_classes,
            initializer_scopes,
            initializer_types,
            initializer_binders,callable_scopes,callable_types,callable_binders,
        };
        environment.validate_result_use_selections()?;
        environment.validate_iteration_consumers()?;
        result_use::validate_vararg_consumers(&environment)?;
        result_use::validate_lambda_return_consumers(&environment)?;
        Ok(environment)
    }
    pub(crate) fn same_owned_execution(&self, other:&Self)->bool {self.execution==other.execution}
    pub fn validate_unchanged(&self) -> Result<(), String> {
        if let Some(plan) = &self.source_plan {
            plan.validate_unchanged().map_err(|e| e.to_string())?;
        }
        for (path, bytes) in &self.input_bytes {
            if std::fs::read(path).map_err(|e| e.to_string())?.as_slice() != bytes.as_ref() {
                return Err(format!("verified environment stale: {}", path.display()));
            }
        }
        Ok(())
    }
    /// Require the exact JDK tool inputs retained by this owned analysis.
    /// A later generated-header compilation cannot silently select another
    /// compiler world just because its version string is identical.
    pub(crate) fn validate_jdk_home(&self, home: &Path) -> Result<(), String> {
        self.validate_unchanged()?;
        let home = home.canonicalize().map_err(|error| error.to_string())?;
        for relative in ["bin/java", "bin/javac", "lib/modules", "release"] {
            let path = home.join(relative).canonicalize().map_err(|error| error.to_string())?;
            let expected = self.input_bytes.get(&path)
                .ok_or_else(|| format!("JDK input was not selected by original analysis: {}", path.display()))?;
            let actual = std::fs::read(&path).map_err(|error| error.to_string())?;
            if actual.as_slice() != expected.as_ref() {
                return Err(format!("selected JDK input changed: {}", path.display()));
            }
        }
        Ok(())
    }
    /// External JSON/text is never authority: it must equal observations from
    /// this actual owned execution. Wrong-owner edits fail with unchanged input.
    pub fn matches_untrusted_observations(&self, untrusted: &str) -> bool {
        self.observations == untrusted
    }
    pub fn observations(&self) -> &str {
        &self.observations
    }
    pub fn bind_index(
        &self,
        path: &Path,
        index: &OriginalSyntaxIndex,
    ) -> Result<Vec<VerifiedTypeUse>, String> {
        self.validate_unchanged()?;
        self.bind_index_snapshot(path, index)
    }
    fn bind_index_snapshot(
        &self,
        path: &Path,
        index: &OriginalSyntaxIndex,
    ) -> Result<Vec<VerifiedTypeUse>, String> {
        if !index.valid_syntax {
            return Err("original parser syntax is not admitted".into());
        }
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        self.bind_index_canonical_snapshot(&path, index)
    }
    fn bind_index_canonical_snapshot(
        &self,
        path: &Path,
        index: &OriginalSyntaxIndex,
    ) -> Result<Vec<VerifiedTypeUse>, String> {
        if !index.valid_syntax {
            return Err("original parser syntax is not admitted".into());
        }
        let source = self
            .sources
            .get(path)
            .ok_or("source not in owned environment")?;
        if index.unit.as_ref() != source {
            return Err("original syntax/source mismatch".into());
        }
        let mut result = Vec::new();
        for original in index.type_uses() {
            if original.declaration.unit.as_ref() != source {
                return Err("original syntax/source mismatch".into());
            }
            let candidates = self
                .bindings
                .iter()
                .filter(|b| {
                    b.source.as_path() == path
                        && b.role == original.role
                        && utf16_to_original_utf8(source, b.start_utf16) == Some(original.start)
                        && utf16_to_original_utf8(source, b.end_utf16) == Some(original.end)
                        && b.slice == original.original_slice()
                })
                .collect::<Vec<_>>();
            if candidates.len() == 1 {
                let b = candidates[0];
                result.push(VerifiedTypeUse {
                    original: original.clone(),
                    selected_type: b.selected_type.clone(),
                    java_declaration: b.java_declaration.clone(),
                    binder_kind: b.binder_kind.clone(),
                });
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_authority_utf16_scalar_boundary_and_original_escapes() {
        let s = "😀é\\uu0069\r\n";
        assert_eq!(utf16_to_original_utf8(s, 1), None);
        assert_eq!(utf16_to_original_utf8(s, 2), Some(4));
        assert_eq!(utf16_to_original_utf8(s, 3), Some(6));
        assert_eq!(
            utf16_to_original_utf8(s, s.encode_utf16().count()),
            Some(s.len())
        );
    }
    #[test]
    fn original_authority_base64_is_strict() {
        assert_eq!(
            decode64("amF2YS51dGlsLkxpc3Q="),
            Ok("java.util.List".into())
        );
        assert!(decode64("bad!").is_err());
        for invalid in ["VVRGLTg=!garbage", "VVRGLTg", "Zg==AAAA", "Zh==", "Zm9=", "====", "Zg=", "Zg==="] {
            assert!(decode64(invalid).is_err(), "{invalid}");
        }
        for (encoded, decoded) in [("", ""), ("Zg==", "f"), ("Zm8=", "fo"), ("Zm9v", "foo"), ("w6k=", "é")] {
            assert_eq!(decode64(encoded).unwrap(), decoded);
        }
    }
}

#[cfg(test)]
mod owned_execution_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fn scratch() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "java2rust-owned-original-{}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&p).unwrap();
        p
    }
    #[test]
    fn original_authority_mixed_inputs_keep_one_execution_and_decoded_spans() {
        use crate::source_input::SourceInputSpec;
        let root = scratch();
        let latin = root.join("Latin.java");
        let utf = root.join("Utf.java");
        let excluded = root.join("Excluded.java");
        let latin_text = "class Latin { /* é */ Utf other; String café = \"é\"; }";
        let utf_text = "class Utf { /* 😀 */ Latin other; }";
        std::fs::write(&latin, latin_text.chars().map(|c| u8::try_from(c as u32).unwrap()).collect::<Vec<_>>()).unwrap();
        std::fs::write(&utf, utf_text).unwrap();
        std::fs::write(&excluded, "class Excluded {} ").unwrap();
        let files = vec![latin.clone(), utf.clone(), excluded.clone()];
        let specs = [
            SourceInputSpec::new(latin.clone(), SourceEncoding::Iso8859_1, None).unwrap(),
            SourceInputSpec::new(utf.clone(), SourceEncoding::Utf8, None).unwrap(),
            SourceInputSpec::new(excluded.clone(), SourceEncoding::Utf8, None).unwrap(),
        ];
        let plan = LoadedSourcePlan::load_specs(&files, &specs).unwrap();
        let compiled = vec![latin.clone(), utf.clone()];
        let jdk = Path::new("/usr/lib/jvm/java-19-openjdk-amd64");
        let env = Arc::new(VerifiedOriginalEnvironment::analyze_inputs(jdk, &plan, &compiled, &root.join("owned")).unwrap());
        assert_eq!(env.sources.len(), 2);
        assert_eq!(env.input_bytes[&excluded], plan.unit(&excluded).unwrap().raw_snapshot());
        assert_eq!(env.observations.lines().filter(|l| l.starts_with("SOURCEv2\t")).count(), 2);
        env.validate_input_plan(&plan, &compiled).unwrap();
        assert!(env.validate_input_plan(&plan, &[latin.clone()]).is_err());
        let latin_parsed = crate::parser::parse_java_source(latin_text);
        let utf_parsed = crate::parser::parse_java_source(utf_text);
        for (path, parsed, text, selected_name) in [
            (&latin, &latin_parsed, latin_text, "Utf"),
            (&utf, &utf_parsed, utf_text, "Latin"),
        ] {
            let bindings = env.bind_index(path, &parsed.original_syntax).unwrap();
            let selected = bindings.iter().find(|b| b.original.original_slice() == selected_name).unwrap();
            assert_eq!(&text[selected.original.original_byte_range()], selected_name);
            assert!(selected.selected_type().contains("origin=SOURCE"));
        }
        let units = [
            (latin.clone(), OriginalTypeUnitRole::Primary, &latin_parsed),
            (utf.clone(), OriginalTypeUnitRole::Context, &utf_parsed),
        ];
        let types = env.type_selection_context(&units).unwrap();
        let general = env.object_equals_context(&[(latin.clone(), &latin_parsed), (utf.clone(), &utf_parsed)]).unwrap();
        assert!(Arc::ptr_eq(&types.environment, &general.environment));
        let mut ascii_relabel = specs.to_vec();
        ascii_relabel[2] = SourceInputSpec::new(excluded.clone(), SourceEncoding::Iso8859_1, None).unwrap();
        let relabeled = LoadedSourcePlan::load_specs(&files, &ascii_relabel).unwrap();
        assert_eq!(plan.unit(&excluded).unwrap().text(), relabeled.unit(&excluded).unwrap().text());
        assert!(env.validate_input_plan(&relabeled, &compiled).is_err());
        let legacy = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.to_path_buf(), source_files: vec![excluded.clone()],
            encoding: OriginalEncoding::Utf8, workspace: root.join("legacy"),
        }).unwrap();
        legacy.validate_input_plan(&plan, &[excluded.clone()]).unwrap();
        assert!(legacy.validate_input_plan(&relabeled, &[excluded.clone()]).is_err());
        assert!(legacy.observations.lines().any(|line| line.starts_with("SOURCE\t")));
        assert!(!legacy.observations.lines().any(|line| line.starts_with("SOURCEv2\t")));
        std::fs::write(&excluded, "class Excluded { int changed; }").unwrap();
        assert!(env.validate_unchanged().is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn original_authority_initializer_owners_decode_without_becoming_callables() {
        let source = r#"class Initializers {
 // café: original offsets must survive both declared encodings.
 static { String first = "é"; }
 static { String second = "é";
   try (java.io.Reader resource = new java.io.StringReader("")) {
     String inside = "";
   } catch (java.io.IOException caught) { String handled = ""; }
 }
 { String instance = ""; }
 static java.util.function.IntSupplier supplier = () -> { String fieldLocal = ""; return 1; };
 java.util.function.IntSupplier other = () -> { String instanceFieldLocal = ""; return 2; };
 Initializers(String argument) { String constructorLocal = argument; }
 String ordinary(String parameter) { String methodLocal = parameter; return methodLocal; }
}"#;
        for encoding in [OriginalEncoding::Utf8, OriginalEncoding::Iso8859_1] {
            let root = scratch();
            let file = root.join("Initializers.java");
            let bytes = match encoding {
                OriginalEncoding::Utf8 => source.as_bytes().to_vec(),
                OriginalEncoding::Iso8859_1 => source.chars()
                    .map(|c| u8::try_from(u32::from(c)).unwrap()).collect(),
            };
            std::fs::write(&file, bytes).unwrap();
            let verified = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
                source_files: vec![file.clone()], encoding, workspace: root.join("owned"),
            }).unwrap();
            let variable = |name: &str| verified.bindings.iter()
                .find(|binding| binding.role == format!("VARIABLE:{name}")).unwrap();
            for (name, kind) in [
                ("first", "STATIC_BLOCK"), ("second", "STATIC_BLOCK"),
                ("resource", "STATIC_BLOCK"), ("inside", "STATIC_BLOCK"),
                ("caught", "STATIC_BLOCK"), ("handled", "STATIC_BLOCK"),
                ("instance", "INSTANCE_BLOCK"), ("fieldLocal", "STATIC_FIELD"),
                ("instanceFieldLocal", "INSTANCE_FIELD"),
            ] {
                let binding = variable(name);
                assert!(binding.java_declaration.starts_with(
                    &format!("Initializers#INITIALIZER_V1[{kind};")), "{binding:?}");
                let start = utf16_to_original_utf8(source, binding.start_utf16).unwrap();
                let end = utf16_to_original_utf8(source, binding.end_utf16).unwrap();
                assert_eq!(&source[start..end], binding.slice);
            }
            let owner = |name| variable(name).java_declaration.split("]#").next().unwrap();
            assert_ne!(owner("first"), owner("second"));
            assert_eq!(owner("second"), owner("resource"));
            assert!(variable("constructorLocal").java_declaration
                .starts_with("Initializers#<init>(java.lang.String)void#"));
            assert!(variable("methodLocal").java_declaration
                .starts_with("Initializers#ordinary(java.lang.String)java.lang.String#"));
            assert!(verified.bindings.iter().any(|binding|
                binding.java_declaration.starts_with("java.io.StringReader#<init>")));
            let parsed = crate::parser::parse_java_source(source);
            let indexed = verified.bind_index(&file, &parsed.original_syntax).unwrap();
            for name in ["first", "second", "instance", "fieldLocal", "instanceFieldLocal"] {
                let binding = indexed.iter().find(|binding|
                    binding.original.declaration.raw_name == name).unwrap();
                assert_eq!(binding.java_declaration(), variable(name).java_declaration);
            }
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn original_authority_original_syntax_keeps_raw_name_and_type_use_spans() {
        let source = "import java.util.List; class Owner { List camelCase; List method(List input) { return input; } }";
        let parsed = crate::parser::parse_java_source(source);
        let uses = parsed.original_syntax.type_uses();
        assert_eq!(uses.len(), 3);
        let field = uses
            .iter()
            .find(|u| u.declaration.raw_name == "camelCase")
            .unwrap();
        assert_eq!(field.original_slice(), "List");
        assert_eq!(
            &source[field.declaration.start..field.declaration.end],
            "camelCase"
        );
        assert!(!field.declaration.lexical_owners.is_empty());
    }
    #[test]
    fn original_authority_owned_execution_rejects_tampered_owner_and_stale_source() {
        let root = scratch();
        let source = root.join("Owner.java");
        std::fs::write(&source,"import java.util.List; class Owner { List camelCase; List method(List input) { return input; } }").unwrap();
        let request = OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
            source_files: vec![source.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("owned"),
        };
        let verified = VerifiedOriginalEnvironment::analyze(&request).unwrap();
        let parsed = crate::parser::parse_java_source(&std::fs::read_to_string(&source).unwrap());
        let bindings = verified
            .bind_index(&source, &parsed.original_syntax)
            .unwrap();
        assert_eq!(bindings.len(), 3);
        assert!(
            bindings
                .iter()
                .all(|b| b.selected_type().contains("java.util.List"))
        );
        assert!(
            bindings
                .iter()
                .any(|b| b.java_declaration().ends_with("#FIELD:camelCase"))
        );
        assert!(verified.matches_untrusted_observations(verified.observations()));
        // Change an actual owner claim with unchanged source/environment.
        assert!(
            verified
                .observations()
                .contains("T3duZXIjRklFTEQ6Y2FtZWxDYXNl")
        );
        let tampered = verified.observations().replace(
            "T3duZXIjRklFTEQ6Y2FtZWxDYXNl",
            "Rm9yZWlnbiNGSUVMRDpjYW1lbENhc2U=",
        );
        assert_ne!(tampered, verified.observations());
        assert!(!verified.matches_untrusted_observations(&tampered));
        std::fs::write(&source, "class Owner {} ").unwrap();
        assert!(verified.validate_unchanged().is_err());
        assert!(
            verified
                .bind_index(&source, &parsed.original_syntax)
                .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn original_authority_owned_analysis_maps_all_original_cli_six_when_requested() {
        let Some(root) = std::env::var_os("JAVA2RUST_ORIGINAL_CLI_SOURCE") else {
            return;
        };
        fn collect(path: &Path, files: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(path).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    collect(&p, files)
                } else if p.extension().is_some_and(|x| x == "java") {
                    files.push(p);
                }
            }
        }
        let mut files = Vec::new();
        collect(Path::new(&root), &mut files);
        files.sort();
        assert_eq!(files.len(), 26);
        let temp = scratch();
        let request = OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
            source_files: files.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: temp.join("owned"),
        };
        let verified = Arc::new(VerifiedOriginalEnvironment::analyze(&request).unwrap());
        let parsed_units = files
            .iter()
            .map(|file| crate::parser::parse_java_source(&std::fs::read_to_string(file).unwrap()))
            .collect::<Vec<_>>();
        let unit_refs = files
            .iter()
            .cloned()
            .zip(parsed_units.iter())
            .collect::<Vec<_>>();
        let context = verified.raw_collection_context(&unit_refs).unwrap();
        assert_eq!(context.declarations().len(), 6);
        let sources = files
            .iter()
            .map(|file| std::fs::read_to_string(file).unwrap())
            .collect::<Vec<_>>();
        let source_refs = sources.iter().map(String::as_str).collect::<Vec<_>>();
        context.validate_original_sources(&source_refs).unwrap();
        assert!(
            context
                .validate_original_sources(&source_refs[..25])
                .is_err()
        );
        let mut extra = source_refs.clone();
        extra.push("class Unlisted {}");
        assert!(context.validate_original_sources(&extra).is_err());
        let mut hits = 0;
        for unit in &parsed_units {
            for ty in &unit.program.types {
                for member in &ty.members {
                    match member {
                        crate::java_ir::Member::Field(field) => {
                            if field
                                .original_type_use
                                .as_ref()
                                .is_some_and(|origin| context.declaration(origin).is_some())
                            {
                                hits += 1;
                            }
                        }
                        crate::java_ir::Member::Method(method) => {
                            if method
                                .original_type_context
                                .as_ref()
                                .and_then(|index| index.return_at(method.span))
                                .is_some_and(|origin| context.declaration(origin).is_some())
                            {
                                hits += 1;
                            }
                        }
                        crate::java_ir::Member::Constructor(ctor) => {
                            for n in 0..ctor.params.len() {
                                if ctor
                                    .original_type_context
                                    .as_ref()
                                    .and_then(|index| index.parameter_at(ctor.span, n))
                                    .is_some_and(|origin| context.declaration(origin).is_some())
                                {
                                    hits += 1;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        assert_eq!(
            hits, 6,
            "all6 actual IR field/return/constructor origins must reach their receipt"
        );
        let facts = crate::facts::FactSet {
            original_raw_collection_context: Some(context),
            ..Default::default()
        };
        let wrong = crate::translate_source_with_facts("class WrongUniverse {}", &facts);
        assert!(wrong.diagnostics.has_errors());
        assert!(wrong.rust.is_empty());
        let mut raw = Vec::new();
        for file in files {
            let parsed = crate::parser::parse_java_source(&std::fs::read_to_string(&file).unwrap());
            for binding in verified.bind_index(&file, &parsed.original_syntax).unwrap() {
                if binding.selected_type()
                    == "DECLARED[java.util.List;module=java.base;origin=CLASS;args=[]]"
                {
                    let receipt=crate::erased_reference_storage::VerifiedRawCollectionDeclaration::from_owned_binding(&binding).unwrap();
                    let declared = crate::slot_shape::RustSlotShape::for_storage(
                        crate::parser::parse_hierarchy_type(binding.original().original_slice()),
                    );
                    let physical = receipt.materialize(receipt.origin(), &declared).unwrap();
                    assert_eq!(physical.nominal_java_type(), &declared.java_ty);
                    assert_eq!(
                        receipt.materialize(receipt.origin(), &physical).unwrap(),
                        physical
                    );
                    let rendered = crate::emit::emit_type(
                        &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                            &physical,
                            &Default::default(),
                            &Default::default(),
                        ),
                    );
                    assert_eq!(
                        rendered,
                        "Vec<Option<JavaErasedValue>>",
                        "{}: {rendered}",
                        binding.java_declaration()
                    );
                    let child = crate::shape_projection::native_collection_stored_child_shape(
                        &physical,
                        0,
                        &Default::default(),
                        &Default::default(),
                    )
                    .unwrap();
                    assert_eq!(
                        child.erased_reference_storage.at(&[]),
                        crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader
                    );
                    let child_rendered = crate::emit::emit_type(
                        &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                            &child,
                            &Default::default(),
                            &Default::default(),
                        ),
                    );
                    assert_eq!(child_rendered, "Option<JavaErasedValue>");
                    raw.push(binding.java_declaration().to_owned());
                }
            }
        }
        assert_eq!(raw.len(), 6, "{raw:?}");
        assert_eq!(
            raw.iter()
                .filter(|s| s.starts_with("org.apache.commons.cli.MissingOptionException#"))
                .count(),
            3
        );
        verified.validate_unchanged().unwrap();
        std::fs::remove_dir_all(temp).unwrap();
    }
}

#[cfg(test)]
mod scope_and_encoding_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fn root() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "java2rust-original-scope-{}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&p).unwrap();
        p
    }
    fn request(
        root: &Path,
        files: Vec<PathBuf>,
        encoding: OriginalEncoding,
    ) -> OwnedOriginalAnalysisRequest {
        OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
            source_files: files,
            encoding,
            workspace: root.join("owned"),
        }
    }
    #[test]
    fn original_authority_owned_native_source_foreign_binder_and_diamond_are_distinct() {
        let root = root();
        let controls = root.join("Controls.java");
        let foreign = root.join("Foreign.java");
        std::fs::write(
            &foreign,
            "package foreign; class List {} class Use { List value; }",
        )
        .unwrap();
        let source = "import java.util.List; import java.util.ArrayList; class Controls { List raw; java.util.List qualified; List<String> typed; ArrayList<String> diamond=new ArrayList<>(); <List> List binder(List x){return x;} } class Base { static class List {} } class Inherited extends Base { List source; java.util.List nativeQualified; } class Shadow { static class java { static class util { static class List {} } } java.util.List sourceQualified; } class NativeScope extends Exception { List raw; }";
        std::fs::write(&controls, source).unwrap();
        let verified = VerifiedOriginalEnvironment::analyze(&request(
            &root,
            vec![controls.clone(), foreign.clone()],
            OriginalEncoding::Utf8,
        ))
        .unwrap();
        let parsed = crate::parser::parse_java_source(source);
        let bindings = verified
            .bind_index(&controls, &parsed.original_syntax)
            .unwrap();
        for name in ["raw", "qualified", "nativeQualified"] {
            assert!(
                bindings
                    .iter()
                    .filter(|b| b.original.declaration.raw_name == name)
                    .all(|b| b.selected_type()
                        == "DECLARED[java.util.List;module=java.base;origin=CLASS;args=[]]")
            );
        }
        let source = bindings
            .iter()
            .find(|b| b.original.declaration.raw_name == "source")
            .unwrap();
        assert!(
            source.selected_type().contains("Base$List;")
                && source.selected_type().contains("origin=SOURCE")
        );
        let shadow = bindings
            .iter()
            .find(|b| b.original.declaration.raw_name == "sourceQualified")
            .unwrap();
        assert!(
            shadow.selected_type().contains("Shadow$java$util$List;")
                && shadow.selected_type().contains("origin=SOURCE")
        );
        assert!(
            bindings
                .iter()
                .find(|b| b.original.role == "RETURN:binder")
                .unwrap()
                .selected_type()
                .starts_with("TYPEVAR[")
        );
        assert!(
            bindings
                .iter()
                .find(|b| b.original.declaration.raw_name == "diamond")
                .unwrap()
                .selected_type()
                .contains("java.lang.String")
        );
        let foreign_source = std::fs::read_to_string(&foreign).unwrap();
        let parsed = crate::parser::parse_java_source(&foreign_source);
        let foreign_bindings = verified
            .bind_index(&foreign, &parsed.original_syntax)
            .unwrap();
        assert_eq!(foreign_bindings.len(), 1);
        assert!(
            foreign_bindings[0]
                .selected_type()
                .contains("foreign.List;")
                && foreign_bindings[0]
                    .selected_type()
                    .contains("origin=SOURCE")
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn original_authority_owned_utf8_latin1_escape_and_crlf_map_original_ids() {
        for encoding in [OriginalEncoding::Utf8, OriginalEncoding::Iso8859_1] {
            let root = root();
            let file = root.join("Encoding.java");
            let prefix = if encoding == OriginalEncoding::Utf8 {
                "😀é"
            } else {
                "café"
            };
            let source = format!(
                "import java.util.List;\r\nclass Encoding {{ // {prefix}\r\n List raw; java.util.List escaped; String café=\"été\\uu0041\"; }}"
            );
            let raw = match encoding {
                OriginalEncoding::Utf8 => source.as_bytes().to_vec(),
                OriginalEncoding::Iso8859_1 => source
                    .chars()
                    .map(|c| u8::try_from(u32::from(c)).unwrap())
                    .collect(),
            };
            std::fs::write(&file, raw).unwrap();
            let verified =
                VerifiedOriginalEnvironment::analyze(&request(&root, vec![file.clone()], encoding))
                    .unwrap();
            let parsed = crate::parser::parse_java_source(&source);
            assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
            let bindings = verified.bind_index(&file, &parsed.original_syntax).unwrap();
            assert_eq!(bindings.len(), 3);
            let escaped = bindings
                .iter()
                .find(|b| b.original.declaration.raw_name == "escaped")
                .unwrap();
            assert_eq!(escaped.original.original_slice(), "java.util.List");
            assert_eq!(
                escaped.selected_type(),
                "DECLARED[java.util.List;module=java.base;origin=CLASS;args=[]]"
            );
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}

#[cfg(test)]
mod syntax_nonadmission_tests {
    use super::*;
    #[test]
    fn original_authority_owned_valid_java_escaped_type_does_not_repair_parser_syntax() {
        let root = std::env::temp_dir().join(format!(
            "java2rust-original-escaped-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let file = root.join("Escaped.java");
        let source = r"class Escaped { java.util.L\uu0069st raw; }";
        std::fs::write(&file, source).unwrap();
        let request = OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
            source_files: vec![file.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("owned"),
        };
        let verified = VerifiedOriginalEnvironment::analyze(&request).unwrap();
        assert!(
            verified.bindings.iter().any(|b| b.selected_type
                == "DECLARED[java.util.List;module=java.base;origin=CLASS;args=[]]")
        );
        let parsed = crate::parser::parse_java_source(source);
        assert!(parsed.diagnostics.has_errors());
        assert_eq!(
            verified
                .bind_index(&file, &parsed.original_syntax)
                .unwrap_err(),
            "original parser syntax is not admitted"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod origin_replay_tests {
    use super::*;
    use crate::java_ir::{Member, Stmt};
    #[test]
    fn original_authority_member_param_and_local_ids_survive_real_inherited_replay() {
        let source = "import java.util.List; class Base<T> { List camelCase; Base(List input) {} List get(List input) { List local=input; return local; } } class Child extends Base<String> {}";
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let base = &parsed.program.types[0];
        let child = &parsed.program.types[1];
        let field = base
            .members
            .iter()
            .find_map(|m| {
                if let Member::Field(f) = m {
                    Some(f)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(field.name, "camel_case");
        let origin = field.original_type_use.as_ref().unwrap();
        assert_eq!(origin.declaration.raw_name, "camelCase");
        assert_eq!(origin.original_slice(), "List");
        let ctor = base
            .members
            .iter()
            .find_map(|m| {
                if let Member::Constructor(c) = m {
                    Some(c)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(
            ctor.original_type_context
                .as_ref()
                .unwrap()
                .parameter_at(ctor.span, 0)
                .unwrap()
                .original_slice(),
            "List"
        );
        let inherited = crate::inherited_members::inherited_instance_method_refs_for_type(
            child,
            &parsed.program,
        );
        let selected = inherited.iter().find(|e| e.method().name == "get").unwrap();
        let mut method = crate::inherited_members::specialized_inherited_method_for_type(
            &parsed.program,
            child,
            selected,
        );
        method.rust_name = Some("renamed_for_emission".into());
        let context = method.original_type_context.as_ref().unwrap();
        assert_eq!(
            context.return_at(method.span).unwrap().original_slice(),
            "List"
        );
        assert_eq!(
            context
                .parameter_at(method.span, 0)
                .unwrap()
                .original_slice(),
            "List"
        );
        let Stmt::VarDecl { original_span, .. } = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("local")
        };
        let local = context.declaration_at(*original_span).unwrap();
        assert_eq!(local.declaration.raw_name, "local");
        assert_eq!(local.original_slice(), "List");
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedRawCollectionContext {
    environment: Arc<VerifiedOriginalEnvironment>,
    declarations: Vec<crate::erased_reference_storage::VerifiedRawCollectionDeclaration>,
    type_uses: Vec<VerifiedTypeUse>,
}
impl VerifiedOriginalEnvironment {
    pub fn anonymous_class_context(self:&Arc<Self>,units:&[(PathBuf,&crate::parser::ParsedProgram)]) -> Result<VerifiedAnonymousClassContext,String>{
        // Reuse complete original-source, syntax and execution validation.
        let _=self.object_equals_context(units)?;
        let mut indexes=BTreeMap::new();
        for (path,unit) in units{indexes.insert(path.canonicalize().map_err(|e|e.to_string())?,&unit.original_syntax);}
        let mut classes=Vec::new();
        for observation in &self.anonymous_classes{
            let index=indexes.get(&observation.source).ok_or("anonymous source missing")?;
            let range=|a,b|Some((utf16_to_original_utf8(&index.unit,a)?,utf16_to_original_utf8(&index.unit,b)?));
            let Some((start,end))=range(observation.new_start_utf16,observation.new_end_utf16)else{return Err("anonymous construction range invalid".into())};
            let Some((body_start,body_end))=range(observation.body_start_utf16,observation.body_end_utf16)else{return Err("anonymous body range invalid".into())};
            let Some(original)=index.anonymous_classes.iter().find(|id|id.construction_start==start&&id.construction_end==end&&id.body_start==body_start&&id.body_end==body_end).cloned()else{
                // For example, enum constant bodies have a different original
                // syntax contract. They do not become named/anonymous-new proof.
                continue;
            };
            if classes.iter().any(|v:&VerifiedAnonymousClass|v.original==original){return Err("duplicate anonymous class observation".into());}
            let mut matching=self.object_equals.iter().filter(|v|v.source==observation.source&&v.binary_owner==observation.binary_owner
                &&v.start_utf16==observation.body_start_utf16&&v.end_utf16==observation.body_end_utf16);
            let selected=matching.next();if matching.next().is_some(){return Err("duplicate anonymous equals observation".into());}
            let equals_dispatch=selected.and_then(|v|match v.outcome.as_str(){
                "OBJECT" if v.method_owner=="java.lang.Object"&&v.descriptor=="(java.lang.Object)boolean"=>Some(VerifiedObjectEqualsDispatch::ObjectIdentity),
                "SOURCE" if v.descriptor=="(java.lang.Object)boolean"=>{
                    let source=v.method_source.as_ref()?;let method_index=indexes.get(source)?;
                    let a=utf16_to_original_utf8(&method_index.unit,v.method_start_utf16?)?;
                    let b=utf16_to_original_utf8(&method_index.unit,v.method_end_utf16?)?;
                    let mut methods=method_index.named_declarations.iter().filter(|d|d.kind=="method_declaration"&&d.start==a&&d.end==b);
                    let method=methods.next()?.clone();if methods.next().is_some(){return None;}
                    Some(VerifiedObjectEqualsDispatch::Source{declaration:method})
                },_=>None,
            });
            let mut matching=self.object_hash.iter().filter(|v|v.source==observation.source&&v.binary_owner==observation.binary_owner
                &&v.start_utf16==observation.body_start_utf16&&v.end_utf16==observation.body_end_utf16);
            let selected=matching.next();if matching.next().is_some(){return Err("duplicate anonymous hash observation".into());}
            let hash_dispatch=selected.and_then(|v|match v.outcome.as_str(){
                "OBJECT" if v.method_owner=="java.lang.Object"&&v.descriptor=="()int"=>Some(VerifiedObjectHashDispatch::ObjectIdentity),
                "SOURCE" if v.descriptor=="()int"=>{
                    let source=v.method_source.as_ref()?;let method_index=indexes.get(source)?;
                    let a=utf16_to_original_utf8(&method_index.unit,v.method_start_utf16?)?;
                    let b=utf16_to_original_utf8(&method_index.unit,v.method_end_utf16?)?;
                    let mut methods=method_index.named_declarations.iter().filter(|d|d.kind=="method_declaration"&&d.start==a&&d.end==b);
                    let method=methods.next()?.clone();if methods.next().is_some(){return None;}
                    Some(VerifiedObjectHashDispatch::Source{declaration:method})
                },_=>None,
            });
            classes.push(VerifiedAnonymousClass{original,binary_owner:observation.binary_owner.clone(),
                base_descriptor:observation.base_descriptor.clone(),expression_descriptor:observation.expression_descriptor.clone(),
                constructor:observation.constructor.clone(),equals_dispatch,hash_dispatch});
        }
        self.validate_unchanged()?;
        let mut reserved_rust_names=std::collections::BTreeSet::new();
        fn reserve_type(ty:&crate::java_ir::TypeDecl,enclosing:Option<&str>,out:&mut std::collections::BTreeSet<String>){
            let path=crate::java_naming::source_type_name_in_owner(&ty.name,enclosing);
            for name in [&ty.name,&path]{out.insert(crate::java_naming::rust_name_for_java_named_type(name));}
            if let Some(names)=&ty.source_names{for name in [&names.canonical,&names.binary]{out.insert(crate::java_naming::rust_name_for_java_named_type(name));}}
            for m in &ty.members{if let crate::java_ir::Member::Type(child)=m{reserve_type(child,Some(&path),out);}}
        }
        for (_,unit) in units{for ty in &unit.program.types{reserve_type(ty,None,&mut reserved_rust_names);}}
        // Over-reserving lexical spellings is safe and includes local class
        // declarations as well as exact externally bound descriptor names.
        for text in self.sources.values().map(String::as_str).chain(self.bindings.iter().map(|b|b.selected_type.as_str())){
            for name in text.split(|c:char|!(c.is_alphanumeric()||matches!(c,'_'|'$'|'.'))).filter(|s|!s.is_empty()){
                reserved_rust_names.insert(name.into());reserved_rust_names.insert(crate::java_naming::rust_name_for_java_named_type(name));
            }
        }
        Ok(VerifiedAnonymousClassContext{environment:self.clone(),classes,reserved_rust_names})
    }
    pub fn object_equals_context(self: &Arc<Self>, units: &[(PathBuf,&crate::parser::ParsedProgram)]) -> Result<VerifiedObjectEqualsContext,String> {
        self.validate_unchanged()?;
        let mut indexes = BTreeMap::new();
        for (path,unit) in units {
            let path=path.canonicalize().map_err(|e|e.to_string())?;
            if !unit.original_syntax.valid_syntax || self.sources.get(&path).map(String::as_str)!=Some(unit.original_syntax.unit.as_ref()) {
                return Err("equals declaration syntax/source mismatch".into());
            }
            if indexes.insert(path,&unit.original_syntax).is_some(){return Err("duplicate original unit".into());}
        }
        if indexes.keys().ne(self.sources.keys()){return Err("equals original source census mismatch".into());}
        let declaration = |path:&PathBuf,start:usize,end:usize,class:bool| -> Option<OriginalDeclarationId> {
            let index=indexes.get(path)?;
            let start=utf16_to_original_utf8(index.unit.as_ref(),start)?;
            let end=utf16_to_original_utf8(index.unit.as_ref(),end)?;
            let mut matching=index.named_declarations.iter().filter(|d|d.start==start&&d.end==end&&if class {
                matches!(d.kind.as_str(),"class_declaration"|"record_declaration"|"enum_declaration")
            }else{d.kind=="method_declaration"});
            let result=matching.next()?.clone();
            matching.next().is_none().then_some(result)
        };
        let mut outcomes=Vec::new();
        for selected in &self.object_equals {
            let Some(class)=declaration(&selected.source,selected.start_utf16,selected.end_utf16,true) else {continue};
            let outcome=match selected.outcome.as_str(){
                "OBJECT" if selected.method_owner=="java.lang.Object"&&selected.descriptor=="(java.lang.Object)boolean"=>VerifiedObjectEqualsDispatch::ObjectIdentity,
                "SOURCE" if selected.descriptor=="(java.lang.Object)boolean"=>{
                    let Some(method)=selected.method_source.as_ref().zip(selected.method_start_utf16).zip(selected.method_end_utf16)
                        .and_then(|((path,start),end)|declaration(path,start,end,false)) else {continue};
                    VerifiedObjectEqualsDispatch::Source{declaration:method}
                },
                _=>continue,
            };
            // Duplicated or conflicting observations never acquire authority.
            if outcomes.iter().any(|(old,_,_,_)|old==&class){return Err("duplicate equals class observation".into());}
            outcomes.push((class,selected.canonical_owner.clone(),selected.binary_owner.clone(),outcome));
        }
        self.validate_unchanged()?;
        Ok(VerifiedObjectEqualsContext{environment:self.clone(),outcomes})
    }
    pub fn object_hash_context(self: &Arc<Self>, units: &[(PathBuf,&crate::parser::ParsedProgram)]) -> Result<VerifiedObjectHashContext,String> {
        self.validate_unchanged()?;
        let mut indexes = BTreeMap::new();
        for (path,unit) in units {
            let path=path.canonicalize().map_err(|e|e.to_string())?;
            if !unit.original_syntax.valid_syntax || self.sources.get(&path).map(String::as_str)!=Some(unit.original_syntax.unit.as_ref()) {
                return Err("hash declaration syntax/source mismatch".into());
            }
            if indexes.insert(path,&unit.original_syntax).is_some(){return Err("duplicate original unit".into());}
        }
        if indexes.keys().ne(self.sources.keys()){return Err("hash original source census mismatch".into());}
        let declaration = |path:&PathBuf,start:usize,end:usize,class:bool| -> Option<OriginalDeclarationId> {
            let index=indexes.get(path)?;
            let start=utf16_to_original_utf8(index.unit.as_ref(),start)?;
            let end=utf16_to_original_utf8(index.unit.as_ref(),end)?;
            let mut matching=index.named_declarations.iter().filter(|d|d.start==start&&d.end==end&&if class {
                matches!(d.kind.as_str(),"class_declaration"|"record_declaration"|"enum_declaration")
            }else{d.kind=="method_declaration"});
            let result=matching.next()?.clone();
            matching.next().is_none().then_some(result)
        };
        let mut outcomes=Vec::new();
        for selected in &self.object_hash {
            let Some(class)=declaration(&selected.source,selected.start_utf16,selected.end_utf16,true) else {continue};
            let outcome=match selected.outcome.as_str(){
                "OBJECT" if selected.method_owner=="java.lang.Object"&&selected.descriptor=="()int"=>VerifiedObjectHashDispatch::ObjectIdentity,
                "SOURCE" if selected.descriptor=="()int"=>{
                    let Some(method)=selected.method_source.as_ref().zip(selected.method_start_utf16).zip(selected.method_end_utf16)
                        .and_then(|((path,start),end)|declaration(path,start,end,false)) else {continue};
                    VerifiedObjectHashDispatch::Source{declaration:method}
                },
                _=>continue,
            };
            // Duplicated or conflicting observations never acquire authority.
            if outcomes.iter().any(|(old,_,_,_)|old==&class){return Err("duplicate hash class observation".into());}
            outcomes.push((class,selected.canonical_owner.clone(),selected.binary_owner.clone(),outcome));
        }
        self.validate_unchanged()?;
        Ok(VerifiedObjectHashContext{environment:self.clone(),outcomes})
    }
}
impl VerifiedObjectEqualsContext {
    pub(crate) fn dispatch_for_type(&self,ty:&crate::java_ir::TypeDecl)->Option<&VerifiedObjectEqualsDispatch>{
        let names=ty.source_names.as_ref()?;let origin=names.original_declaration.as_ref()?;
        if origin.start!=ty.span.start()||origin.end!=ty.span.end(){return None;}
        let matching_kind=matches!((ty.kind,origin.kind.as_str()),
            (crate::java_ir::TypeKind::Class,"class_declaration")
            |(crate::java_ir::TypeKind::Record,"record_declaration")
            |(crate::java_ir::TypeKind::Enum,"enum_declaration"));
        matching_kind.then(||self.dispatch_for(names)).flatten()
    }
    pub fn validate_original_sources(&self,sources:&[&str])->Result<(),String>{
        self.environment.validate_unchanged()?;
        let mut actual=sources.to_vec();actual.sort_unstable();
        let mut expected=self.environment.sources.values().map(String::as_str).collect::<Vec<_>>();expected.sort_unstable();
        if actual!=expected{return Err("equals original compilation source census/content mismatch".into());}Ok(())
    }
    pub(crate) fn dispatch_for(&self, names:&crate::java_ir::SourceTypeNames) -> Option<&VerifiedObjectEqualsDispatch> {
        let origin=names.original_declaration.as_ref()?;
        self.outcomes.iter().find(|(id,canonical,binary,_)|id==origin&&canonical==&names.canonical&&binary==&names.binary).map(|(_,_,_,outcome)|outcome)
    }
    pub(crate) fn same_universe(&self,other:&Self)->bool{self.environment.execution==other.environment.execution&&self.environment==other.environment}
    pub(crate) fn source_method_matches(declaration:&OriginalDeclarationId,method:&crate::java_ir::MethodDecl)->bool{
        method.original_type_context.as_ref().is_some_and(|index|index.named_declarations.iter().any(|d|d==declaration&&d.start==method.span.start()&&d.end==method.span.end()))
    }
}
impl VerifiedObjectHashContext {
    pub(crate) fn dispatch_for_type(&self,ty:&crate::java_ir::TypeDecl)->Option<&VerifiedObjectHashDispatch>{
        let names=ty.source_names.as_ref()?;let origin=names.original_declaration.as_ref()?;
        if origin.start!=ty.span.start()||origin.end!=ty.span.end(){return None;}
        let matching_kind=matches!((ty.kind,origin.kind.as_str()),
            (crate::java_ir::TypeKind::Class,"class_declaration")
            |(crate::java_ir::TypeKind::Record,"record_declaration")
            |(crate::java_ir::TypeKind::Enum,"enum_declaration"));
        matching_kind.then(||self.dispatch_for(names)).flatten()
    }
    pub(crate) fn validate_companion_contexts(&self, facts: &crate::facts::FactSet) -> Result<(),String> {
        if facts.original_object_equals_context.as_ref().is_some_and(|other| self.environment.execution != other.environment.execution || self.environment != other.environment)
            || facts.original_anonymous_class_context.as_ref().is_some_and(|other| self.environment.execution != other.environment.execution || self.environment != other.environment)
            || facts.original_raw_collection_context.as_ref().is_some_and(|other| self.environment.execution != other.environment.execution || self.environment != other.environment)
        { return Err("hash authority cannot combine independently analyzed original universes".into()); }
        Ok(())
    }
    pub fn validate_original_sources(&self,sources:&[&str])->Result<(),String>{
        self.environment.validate_unchanged()?;
        let mut actual=sources.to_vec();actual.sort_unstable();
        let mut expected=self.environment.sources.values().map(String::as_str).collect::<Vec<_>>();expected.sort_unstable();
        if actual!=expected{return Err("hash original compilation source census/content mismatch".into());}Ok(())
    }
    pub(crate) fn dispatch_for(&self, names:&crate::java_ir::SourceTypeNames) -> Option<&VerifiedObjectHashDispatch> {
        let origin=names.original_declaration.as_ref()?;
        self.outcomes.iter().find(|(id,canonical,binary,_)|id==origin&&canonical==&names.canonical&&binary==&names.binary).map(|(_,_,_,outcome)|outcome)
    }
    pub(crate) fn same_universe(&self,other:&Self)->bool{self.environment.execution==other.environment.execution&&self.environment==other.environment}
    pub(crate) fn source_method_matches(declaration:&OriginalDeclarationId,method:&crate::java_ir::MethodDecl)->bool{
        method.original_type_context.as_ref().is_some_and(|index|index.named_declarations.iter().any(|d|d==declaration&&d.start==method.span.start()&&d.end==method.span.end()))
    }
}
#[cfg(test)]
mod owned_object_equals_tests {
    use super::*;
    #[test]
    fn owned_object_equals_dispatch_distinguishes_foreign_overload_inheritance_and_identity(){
        let root=std::env::temp_dir().join(format!("java2rust-owned-equals-proof-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("ext")).unwrap();
        let marker=root.join("ext/Marker.java");let file=root.join("Probe.java");
        std::fs::write(&marker,"package ext; public interface Marker { class Object {} }").unwrap();
        let source="import ext.Marker; class Probe { static class Cell implements Marker { public boolean equals(Object other){return true;} } static class Base { public boolean equals(java.lang.Object other){return false;} } static class Child extends Base {} static class Plain {} static class Dollar$Name {} }";
        std::fs::write(&file,source).unwrap();
        let parsed=crate::parser::parse_java_source(source);let marker_parsed=crate::parser::parse_java_source(&std::fs::read_to_string(&marker).unwrap());
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone(),marker.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("analysis")}).unwrap());
        let context=environment.object_equals_context(&[(file.clone(),&parsed),(marker,&marker_parsed)]).unwrap();
        let nested=|name:&str|parsed.program.types[0].members.iter().find_map(|member|match member{crate::java_ir::Member::Type(ty)if ty.name==name=>Some(ty),_=>None}).unwrap();
        let cell=nested("Cell");
        assert_eq!(context.dispatch_for(cell.source_names.as_ref().unwrap()),Some(&VerifiedObjectEqualsDispatch::ObjectIdentity),"foreign inherited Object parameter is an overload, not Object.equals");
        let child=nested("Child");let Some(VerifiedObjectEqualsDispatch::Source{declaration})=context.dispatch_for(child.source_names.as_ref().unwrap())else{panic!("actual inherited source override receipt missing: {:?}",context)};
        let base=nested("Base");let method=base.members.iter().find_map(|member|if let crate::java_ir::Member::Method(method)=member{Some(method)}else{None}).unwrap();
        assert!(VerifiedObjectEqualsContext::source_method_matches(declaration,method));
        for name in ["Plain","Dollar$Name"]{assert_eq!(context.dispatch_for(nested(name).source_names.as_ref().unwrap()),Some(&VerifiedObjectEqualsDispatch::ObjectIdentity));}
        let mut renamed=cell.source_names.as_ref().unwrap().clone();renamed.canonical="Probe.Plain".into();assert!(context.dispatch_for(&renamed).is_none(),"class name alone cannot retarget a declaration receipt");
        let mut moved=cell.clone();moved.span=base.span;assert!(context.dispatch_for_type(&moved).is_none(),"a copied source name cannot authorize a different current declaration");
        moved=cell.clone();moved.kind=crate::java_ir::TypeKind::Record;assert!(context.dispatch_for_type(&moved).is_none());
        moved=cell.clone();moved.name="__emitted_renamed_Cell".into();assert_eq!(context.dispatch_for_type(&moved),context.dispatch_for_type(cell),"emitted-name changes preserve the original class");
        let mut tampered=environment.observations().to_owned();tampered.push_str("tampered");assert!(!environment.matches_untrusted_observations(&tampered));
        std::fs::remove_dir_all(root).unwrap();
    }
}
impl VerifiedOriginalEnvironment {
    pub fn raw_collection_context(
        self: &Arc<Self>,
        units: &[(PathBuf, &crate::parser::ParsedProgram)],
    ) -> Result<VerifiedRawCollectionContext, String> {
        self.validate_unchanged()?;
        let actual = units
            .iter()
            .map(|(path, _)| path.canonicalize().map_err(|e| e.to_string()))
            .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
        if actual.len() != units.len() || actual != self.sources.keys().cloned().collect() {
            return Err("original compilation source census mismatch".into());
        }
        let mut declarations = Vec::new();
        let mut type_uses = Vec::new();
        for (path, unit) in units {
            for binding in self.bind_index_snapshot(path, &unit.original_syntax)? {
                type_uses.push(binding.clone());
                if let Some(receipt)=crate::erased_reference_storage::VerifiedRawCollectionDeclaration::from_owned_binding(&binding){declarations.push(receipt);}
            }
        }
        self.validate_unchanged()?;
        Ok(VerifiedRawCollectionContext {
            environment: self.clone(),
            declarations,
            type_uses,
        })
    }
}
impl VerifiedRawCollectionContext {
    pub fn declarations(
        &self,
    ) -> &[crate::erased_reference_storage::VerifiedRawCollectionDeclaration] {
        &self.declarations
    }
    pub(crate) fn declaration(
        &self,
        origin: &OriginalTypeUseId,
    ) -> Option<&crate::erased_reference_storage::VerifiedRawCollectionDeclaration> {
        self.declarations
            .iter()
            .find(|d| d.origin() == origin.declaration())
    }
    pub(crate) fn native_erased_read_at(&self, origin: &OriginalTypeUseId, path: &[usize]) -> bool {
        if path == [0] && self.declaration(origin).is_some() {
            return true;
        }
        self.type_uses
            .iter()
            .find(|b| b.original() == origin)
            .is_some_and(|b| owned_type_native_object_at(b.selected_type(), path))
    }
    pub(crate) fn verified_nongeneric_source_type(&self, origin: &OriginalTypeUseId) -> Option<&str> {
        let mut uses = self.type_uses.iter().filter(|binding| binding.original() == origin);
        let binding = uses.next()?;
        if uses.next().is_some() || binding.binder_kind() != "PARAMETER" { return None; }
        let descriptor = binding.selected_type().strip_prefix("DECLARED[")?;
        let (binary, attributes) = descriptor.split_once(";module=")?;
        let (_, arguments) = attributes.split_once(";origin=SOURCE;")?;
        matches!(arguments, "args=[]]" | "enclosing=<none>;args=[]]").then_some(binary)
    }

    pub(crate) fn verified_source_object_actual(
        &self, origin: &OriginalTypeUseId, binary_owner: &str, index: usize,
    ) -> bool {
        let mut uses = self.type_uses.iter().filter(|binding| binding.original() == origin);
        let Some(binding) = uses.next() else { return false; };
        if uses.next().is_some() {
            return false;
        }
        let descriptor = binding.selected_type();
        let Some(header) = descriptor.strip_prefix("DECLARED[")
            .and_then(|text| text.split_once(";args=[").map(|(header, _)| header))
        else { return false; };
        if header.split(';').next() != Some(binary_owner) || !header.contains(";origin=SOURCE") {
            return false;
        }
        owned_descriptor_children(descriptor).and_then(|args| args.get(index).copied())
            .is_some_and(|argument| matches!(argument,
                "DECLARED[java.lang.Object;module=java.base;origin=CLASS;args=[]]"
                | "DECLARED[java.lang.Object;module=java.base;origin=CLASS;enclosing=<none>;args=[]]"))
    }

    pub(crate) fn same_universe(&self, other: &Self) -> bool {
        self.environment.execution == other.environment.execution
            && self.environment == other.environment
    }
    pub fn validate_original_sources(&self, sources: &[&str]) -> Result<(), String> {
        self.environment.validate_unchanged()?;
        let mut actual = sources.to_vec();
        actual.sort_unstable();
        let mut expected = self
            .environment
            .sources
            .values()
            .map(String::as_str)
            .collect::<Vec<_>>();
        expected.sort_unstable();
        if actual != expected {
            return Err("verified original compilation source universe mismatch".into());
        }
        Ok(())
    }
}

impl std::fmt::Debug for OriginalDeclarationId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OriginalDeclarationId")
            .field("range", &(self.start, self.end))
            .field("kind", &self.kind)
            .field("raw_name", &self.raw_name)
            .field("lexical_owners", &self.lexical_owners)
            .field("original_unit_bytes", &self.unit.len())
            .finish()
    }
}
impl std::fmt::Debug for OriginalSyntaxIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OriginalSyntaxIndex")
            .field("valid_syntax", &self.valid_syntax)
            .field("original_unit_bytes", &self.unit.len())
            .field("type_uses", &self.uses)
            .finish()
    }
}
impl std::fmt::Debug for VerifiedOriginalEnvironment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VerifiedOriginalEnvironment")
            .field("encoding", &self.encoding)
            .field("input_paths", &self.input_bytes.keys().collect::<Vec<_>>())
            .field("source_paths", &self.sources.keys().collect::<Vec<_>>())
            .field("binding_count", &self.bindings.len())
            .finish()
    }
}

#[cfg(test)]
mod universe_tests {
    use super::*;
    #[test]
    fn original_authority_distinct_whole_universes_never_union_receipts() {
        let root = std::env::temp_dir().join(format!(
            "java2rust-universe-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let mut contexts = Vec::new();
        for n in 0..2 {
            let dir = root.join(n.to_string());
            std::fs::create_dir(&dir).unwrap();
            let file = dir.join("Owner.java");
            let source =
                format!("import java.util.List; class Owner {{ List raw; int value={n}; }}");
            std::fs::write(&file, &source).unwrap();
            let env = Arc::new(
                VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                    jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),
                    source_files: vec![file.clone()],
                    encoding: OriginalEncoding::Utf8,
                    workspace: dir.join("owned"),
                })
                .unwrap(),
            );
            let parsed = crate::parser::parse_java_source(&source);
            let context = env.raw_collection_context(&[(file, &parsed)]).unwrap();
            assert_eq!(context.declarations().len(), 1);
            context.validate_original_sources(&[&source]).unwrap();
            contexts.push(context);
        }
        let mut facts = crate::facts::FactSet {
            original_raw_collection_context: Some(contexts[0].clone()),
            ..Default::default()
        };
        facts.extend_from(crate::facts::FactSet::default());
        assert!(facts.original_raw_collection_context.is_some());
        facts.extend_from(crate::facts::FactSet {
            original_raw_collection_context: Some(contexts[1].clone()),
            ..Default::default()
        });
        assert!(facts.original_raw_collection_context.is_none());
        // An external JSON round trip has no authority constructor. Compact
        // Debug also must not dump megabytes of compiler-module snapshots.
        assert!(format!("{:?}", contexts[0]).len() < 16000);
        std::fs::remove_dir_all(root).unwrap();
    }
}

fn owned_descriptor_children(descriptor: &str) -> Option<Vec<&str>> {
    let start = descriptor.find(";args=[")? + 7;
    let body = descriptor.get(start..descriptor.len().checked_sub(2)?)?;
    if body.is_empty() {
        return Some(Vec::new());
    }
    let mut result = Vec::new();
    let mut depth = 0isize;
    let mut first = 0;
    for (index, byte) in body.bytes().enumerate() {
        match byte {
            b'[' => depth += 1,
            b']' => depth -= 1,
            b',' if depth == 0 => {
                result.push(&body[first..index]);
                first = index + 1;
            }
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    if depth != 0 {
        return None;
    }
    result.push(&body[first..]);
    Some(result)
}
fn owned_type_native_object_at(descriptor: &str, path: &[usize]) -> bool {
    if path.is_empty() {
        return descriptor == "DECLARED[java.lang.Object;module=java.base;origin=CLASS;args=[]]"
            || descriptor == "WILDCARD[extends=<none>,super=<none>]"
            || descriptor.starts_with("WILDCARD[extends=<none>,super=");
    }
    let index = path[0];
    if let Some(element) = descriptor
        .strip_prefix("ARRAY[")
        .and_then(|d| d.strip_suffix(']'))
    {
        return index == 0 && owned_type_native_object_at(element, &path[1..]);
    }
    let Some(rest)=descriptor.strip_prefix("DECLARED[") else{return false;};
    let Some((owner,_))=rest.split_once(';') else{return false;};
    if !rest.contains(";module=java.base;origin=CLASS;"){return false;}
    let backend=crate::stdlib::java_collection_kind_for_type(&crate::parser::parse_hierarchy_type(owner)).is_some()
        || matches!(owner,"java.lang.Iterable"|"java.util.Iterator"|"java.util.ListIterator"|"java.util.Map.Entry"|"java.util.Optional"|"java.util.stream.Stream"|"java.util.Spliterator")
        || ((owner.starts_with("java.util.function.")||owner=="java.util.Comparator") && crate::stdlib::functional_interface_shape(&crate::stdlib::canonical_external_receiver_type_key(owner)).is_some());
    if !backend{return false;}
    owned_descriptor_children(descriptor)
        .and_then(|args| args.get(index).copied())
        .is_some_and(|child| owned_type_native_object_at(child, &path[1..]))
}

#[cfg(test)]
mod helper_compile_boundary_tests {
    use super::*;
    #[test]
    fn original_authority_owned_helper_compilation_excludes_cwd_shadows() {
        const CHILD: &str = "JAVA2RUST_OWNED_HELPER_CWD_TEST";
        if let Some(root) = std::env::var_os(CHILD) {
            let root = PathBuf::from(root);
            let file = root.join("Owner.java");
            let source = std::fs::read_to_string(&file).unwrap();
            let environment = Arc::new(
                VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                    jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
                    source_files: vec![file.clone()],
                    encoding: OriginalEncoding::Utf8,
                    workspace: root.join("owned"),
                })
                .unwrap(),
            );
            let parsed = crate::parser::parse_java_source(&source);
            let context = environment
                .raw_collection_context(&[(file, &parsed)])
                .unwrap();
            assert_eq!(context.declarations().len(), 1);
            assert!(
                !root.join("unowned-executed.txt").exists(),
                "bundled analyzer executed an unowned cwd class"
            );
            for entry in std::fs::read_dir(root.join("owned/classes")).unwrap() {
                assert!(
                    entry
                        .unwrap()
                        .file_name()
                        .to_string_lossy()
                        .starts_with("OwnedBindingAnalysis"),
                    "helper compile included an unowned source"
                );
            }
            return;
        }
        let root = std::env::temp_dir().join(format!(
            "java2rust-helper-cwd-shadow-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(
            root.join("Owner.java"),
            "class Owner { java.util.List raw; }\n",
        )
        .unwrap();
        let marker = root.join("unowned-executed.txt");
        std::fs::write(root.join("ToolProvider.java"),format!("public final class ToolProvider {{ public static javax.tools.JavaCompiler getSystemJavaCompiler() {{ try {{ java.nio.file.Files.writeString(java.nio.file.Path.of({:?}), \"executed\"); }} catch (Exception error) {{ throw new RuntimeException(error); }} return javax.tools.ToolProvider.getSystemJavaCompiler(); }} }}",marker.to_str().unwrap())).unwrap();
        let name = format!(
            "{}::original_authority_owned_helper_compilation_excludes_cwd_shadows",
            module_path!().split_once("::").unwrap().1
        );
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(name)
            .arg("--nocapture")
            .current_dir(&root)
            .env(CHILD, &root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "child failed: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("1 passed; 0 failed"),
            "child did not run exactly the requested control"
        );
        assert!(
            root.join("owned/classes/OwnedBindingAnalysis.class")
                .is_file()
        );
        assert!(!marker.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod execution_witness_tests {
    use super::*;
    #[test]
    fn original_authority_independent_runs_never_union_even_for_identical_inputs() {
        let root = std::env::temp_dir().join(format!(
            "java2rust-execution-witness-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let file = root.join("Owner.java");
        let source = "class Owner { java.util.List raw; }";
        std::fs::write(&file, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        let run = |workspace: &str| {
            Arc::new(
                VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                    jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
                    source_files: vec![file.clone()],
                    encoding: OriginalEncoding::Utf8,
                    workspace: root.join(workspace),
                })
                .unwrap(),
            )
        };
        let left = run("first");
        let right = run("second");
        assert_eq!(left.input_bytes, right.input_bytes);
        assert_eq!(left.sources, right.sources);
        let a = left
            .raw_collection_context(&[(file.clone(), &parsed)])
            .unwrap();
        let b = right
            .raw_collection_context(&[(file.clone(), &parsed)])
            .unwrap();
        assert!(!a.same_universe(&b));
        assert_ne!(a, b);
        let cloned = Arc::new((*left).clone())
            .raw_collection_context(&[(file, &parsed)])
            .unwrap();
        assert!(a.same_universe(&cloned));
        let mut facts = crate::facts::FactSet {
            original_raw_collection_context: Some(a),
            ..Default::default()
        };
        facts.extend_from(crate::facts::FactSet {
            original_raw_collection_context: Some(cloned),
            ..Default::default()
        });
        assert!(facts.original_raw_collection_context.is_some());
        facts.extend_from(crate::facts::FactSet {
            original_raw_collection_context: Some(b),
            ..Default::default()
        });
        assert!(facts.original_raw_collection_context.is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod anonymous_origin_contracts {
    use super::*;
    use crate::java_ir::{Expr,Member,Stmt};
    fn creation(parsed:&crate::parser::ParsedProgram)->&Expr {
        parsed.program.types.iter().flat_map(|t|&t.members).find_map(|m|{
            let Member::Method(method)=m else{return None};if method.name!="make"{return None;}
            method.body.as_ref()?.statements.iter().find_map(|s|match s{Stmt::Return(Some(v@Expr::New{..}))=>Some(v),_=>None})
        }).unwrap()
    }
    fn owned(source:&str,encoding:OriginalEncoding)->(PathBuf,Arc<VerifiedOriginalEnvironment>,crate::parser::ParsedProgram){
        let root=std::env::temp_dir().join(format!("java2rust-anonymous-origin-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&root).unwrap();let file=root.join("A.java");
        let bytes=match encoding{OriginalEncoding::Utf8=>source.as_bytes().to_vec(),OriginalEncoding::Iso8859_1=>source.chars().map(|c|u8::try_from(c as u32).unwrap()).collect()};std::fs::write(&file,bytes).unwrap();
        let env=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file],encoding,workspace:root.join("owned")}).unwrap());(root,env,crate::parser::parse_java_source(source))
    }
    #[test]fn anonymous_origin_empty_and_repeated_sites_are_distinct(){
        let parsed=crate::parser::parse_java_source("class A {Object make(){return new Object(){};}Object second(){return new Object(){};}}");
        assert!(!parsed.diagnostics.has_errors());let ids=parsed.original_syntax.anonymous_classes();assert_eq!(ids.len(),2);assert_ne!(ids[0],ids[1]);assert_eq!(ids[0].original_construction(),"new Object(){}");assert!(ids.iter().all(|id|id.enclosing_callable.is_some()));
        let Expr::New{origin,body,..}=creation(&parsed)else{unreachable!()};assert!(body.as_ref().unwrap().is_empty());assert_eq!(origin.anonymous_class(),Some(&ids[0]));assert!(Arc::ptr_eq(&ids[0].unit,&parsed.original_syntax.unit));
    }
    #[test]fn anonymous_origin_nested_methods_share_original_index_and_own_lexical_frame(){
        let source="class A {Object make(){return new Object(){public boolean equals(Object other){return other==null;}Object inner(){return new Object(){};}};}}";
        let parsed=crate::parser::parse_java_source(source);let Expr::New{body:Some(body),..}=creation(&parsed)else{unreachable!()};let outer=parsed.program.types[0].members.iter().find_map(|m|if let Member::Method(m)=m{Some(m)}else{None}).unwrap();
        let eq=body.iter().find_map(|m|if let Member::Method(m)=m{(m.name=="equals").then_some(m)}else{None}).unwrap();assert!(Arc::ptr_eq(outer.original_type_context.as_ref().unwrap(),eq.original_type_context.as_ref().unwrap()));
        assert_eq!(parsed.original_syntax.anonymous_classes.len(),2);assert!(parsed.original_syntax.named_declarations.iter().filter(|d|d.raw_name=="equals").all(|d|d.lexical_owners.iter().any(|o|o.starts_with("anonymous_class@"))));
    }
    #[test]fn anonymous_origin_lambda_frame_is_distinct_from_enclosing_method(){
        let source="class A {java.util.function.Supplier<Object> make(){return ()->new Object(){};}}";
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let id=&parsed.original_syntax.anonymous_classes()[0];assert!(id.lexical_owners.iter().any(|o|o.starts_with("lambda_expression@")));
        let (start,end)=id.enclosing_callable().unwrap();assert_eq!(&source[start..end],"()->new Object(){}");
    }
    #[test]fn anonymous_origin_owned_binary_and_true_override_are_observed(){
        let source="class A {static Object make(){return new Object(){public boolean equals(Object other){return other==null;}};}}";
        let (root,env,parsed)=owned(source,OriginalEncoding::Utf8);let context=env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).unwrap();let value=context.class_for_new(creation(&parsed)).unwrap();assert_eq!(value.binary_owner(),"A$1");assert!(matches!(value.equals_dispatch(),Some(VerifiedObjectEqualsDispatch::Source{..})));assert!(value.base_descriptor().contains("java.lang.Object"));assert_ne!(value.base_descriptor(),value.expression_descriptor());
        let independent=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![root.join("A.java")],encoding:OriginalEncoding::Utf8,workspace:root.join("independent")}).unwrap()).anonymous_class_context(&[(root.join("A.java"),&parsed)]).unwrap();assert!(!context.same_universe(&independent));assert!(context.same_universe(&context.clone()));std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_origin_source_Object_overload_and_source_base_are_not_native_aliases(){
        let source="class A {static class Object{} static java.lang.Object make(){return new java.lang.Object(){public boolean equals(Object other){return true;}};}}";
        let (root,env,parsed)=owned(source,OriginalEncoding::Utf8);let context=env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).unwrap();assert!(matches!(context.class_for_new(creation(&parsed)).unwrap().equals_dispatch(),Some(VerifiedObjectEqualsDispatch::ObjectIdentity)));std::fs::remove_dir_all(root).unwrap();
        let source="class A {static class Object{} static Object make(){return new Object(){};}}";let(root,env,parsed)=owned(source,OriginalEncoding::Utf8);let context=env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).unwrap();assert!(context.class_for_new(creation(&parsed)).unwrap().base_descriptor().contains("SOURCE"));std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_origin_raw_unicode_and_Latin1_offsets_survive_owned_mapping(){
        for(encoding,marker)in[(OriginalEncoding::Utf8,"é😀"),(OriginalEncoding::Iso8859_1,"é")]{let source=format!("class A {{String marker=\"{marker}\\u0061\";Object make(){{return new Object(){{}};}}}}");let(root,env,parsed)=owned(&source,encoding);let context=env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).unwrap();let value=context.class_for_new(creation(&parsed)).unwrap();assert_eq!(value.original().original_construction(),"new Object(){}");assert_eq!(value.original().construction_byte_range().start,source.find("new Object").unwrap());assert!(matches!(value.equals_dispatch(),Some(VerifiedObjectEqualsDispatch::ObjectIdentity)));std::fs::remove_dir_all(root).unwrap();}
    }
    // This original is valid Java, but keyword Unicode preprocessing is an
    // existing parser gap. Keep it Pending, never mint original authority.
    #[test]fn anonymous_origin_escaped_keyword_remains_pending_lexical_gap(){
        let source="class A {String marker=\"é😀\";Object make(){return n\\u0065w Object(){};}}";
        let(root,env,parsed)=owned(source,OriginalEncoding::Utf8);assert!(parsed.diagnostics.has_errors());
        assert!(env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).is_err());std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_origin_unknown_wrong_span_and_stale_source_do_not_gain_observations(){
        let source="class A {Object make(){return new Object(){};}Object second(){return new Object(){};}}";let(root,env,parsed)=owned(source,OriginalEncoding::Utf8);let context=env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).unwrap();let mut expr=creation(&parsed).clone();if let Expr::New{origin,..}=&mut expr{origin.anonymous=Some(parsed.original_syntax.anonymous_classes[1].clone());}assert!(context.class_for_new(&expr).is_none());if let Expr::New{origin,..}=&mut expr{*origin=Default::default();}assert!(context.class_for_new(&expr).is_none());std::fs::write(root.join("A.java"),source.replace("second","renamed")).unwrap();assert!(env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).is_err());std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_origin_argument_scope_is_outside_body_scope_and_lexical_is_not_reflection(){
        let source="import java.util.List;class A {static class Base {static class List<T>{}Base(java.util.function.Supplier<Object> value){}}Object make(){return new Base(()->new Object(){List<String> argumentValue;}){List<String> bodyValue;Object field=new Object(){};Object inside(){return new Object(){};}};}}";
        let(root,env,parsed)=owned(source,OriginalEncoding::Utf8);assert!(!parsed.diagnostics.has_errors());
        let ids=parsed.original_syntax.anonymous_classes();assert_eq!(ids.len(),4);
        let outer=ids.iter().find(|id|source[id.body_byte_range()].contains("bodyValue")).unwrap();
        let argument=ids.iter().find(|id|source[id.body_byte_range()].contains("argumentValue")).unwrap();
        let marker=format!("anonymous_class@{}",outer.construction_start);
        assert!(!argument.lexical_owners.contains(&marker));assert!(argument.lexical_owners.iter().any(|o|o.starts_with("lambda_expression@")));
        let uses=env.bind_index(&root.join("A.java"),&parsed.original_syntax).unwrap();
        let arg=uses.iter().find(|u|u.original.declaration.raw_name=="argumentValue").unwrap();
        let body=uses.iter().find(|u|u.original.declaration.raw_name=="bodyValue").unwrap();
        assert!(!arg.original.declaration.lexical_owners.contains(&marker));assert!(body.original.declaration.lexical_owners.contains(&marker));
        assert!(arg.selected_type().contains("java.util.List"));assert!(body.selected_type().contains("A$Base$List"));
        let field_start=source.find("field=new Object").unwrap()+"field=".len();let field=ids.iter().find(|id|id.construction_start==field_start).unwrap();
        let(a,b)=field.enclosing_callable().unwrap();assert!(source[a..b].starts_with("Object make"),"lexical ancestor only, not JVM execution/enclosing-method claim");
        let context=env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).unwrap();assert_eq!(context.classes().len(),4);
        assert_eq!(context.classes().iter().map(|v|v.binary_owner()).collect::<std::collections::BTreeSet<_>>().len(),4);std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn anonymous_origin_original_site_observation_does_not_authenticate_rewritten_body_or_base(){
        let source="class A {Object make(){return new Object(){public boolean equals(Object other){return true;}};}}";
        let(root,env,parsed)=owned(source,OriginalEncoding::Utf8);let context=env.anonymous_class_context(&[(root.join("A.java"),&parsed)]).unwrap();let mut changed=creation(&parsed).clone();
        if let Expr::New{ty,body,..}=&mut changed{*ty=crate::java_ir::JavaType::Named{name:"java.util.ArrayList".into(),args:vec![]};body.as_mut().unwrap().clear();}
        let original=context.class_for_new(&changed).unwrap();assert!(original.base_descriptor().contains("java.lang.Object"));
        assert!(matches!(crate::call_plan::NewConstructionKind::for_expression(&changed),crate::call_plan::NewConstructionKind::Anonymous(Some(_))));
        // This API reports the original site. It grants no current-body or
        // constructor/emission permission, and publishes no capability.
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Roles describe original translation inputs, never source-emission permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginalTypeUnitRole { Primary, Context, Summary }

pub struct OriginalTypeSelectionInput<'a> {
    pub path: Option<&'a Path>,
    pub role: OriginalTypeUnitRole,
    pub source: &'a str,
    pub program: &'a crate::java_ir::Program,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OriginalSelectedTypeOrigin { Source, Class }
/// A logical Java TYPE graph from this owned compiler execution. It says
/// nothing about native Rust storage, ownership, effects or header identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OriginalJavaTypeSelection {
    Declared { binary_name: String, module: String, origin: OriginalSelectedTypeOrigin,
        enclosing: Option<Box<OriginalJavaTypeSelection>>, arguments: Vec<OriginalJavaTypeSelection> },
    Array(Box<OriginalJavaTypeSelection>),
    TypeVariable { identity: String },
    Wildcard { upper: Option<Box<OriginalJavaTypeSelection>>, lower: Option<Box<OriginalJavaTypeSelection>> },
    Primitive(String),
    Void,
}
impl OriginalJavaTypeSelection {
    pub fn is_jdk_string(&self) -> bool {
        matches!(self, Self::Declared { binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
            enclosing: None, arguments } if binary_name == "java.lang.String" && module == "java.base" && arguments.is_empty())
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDeclaredTypeSelection {
    original: OriginalTypeUseId,
    declared: crate::java_ir::JavaType,
    selected: OriginalJavaTypeSelection,
}
impl VerifiedDeclaredTypeSelection {
    pub fn original(&self) -> &OriginalTypeUseId { &self.original }
    pub fn declared_type(&self) -> &crate::java_ir::JavaType { &self.declared }
    pub fn selected(&self) -> &OriginalJavaTypeSelection { &self.selected }
}

// This decoder accepts only the complete, separately emitted TYPE graph. It
// never extracts a native class through substring/name matching in legacy BIND.
fn decode_original_type_selection(text: &str) -> Option<OriginalJavaTypeSelection> {
    struct Decoder<'a> { text: &'a str, at: usize }
    impl Decoder<'_> {
        fn take(&mut self, token: &str) -> Option<()> {
            if !self.text.get(self.at..)?.starts_with(token) { return None; }
            self.at += token.len(); Some(())
        }
        fn until(&mut self, delimiter: &str) -> Option<String> {
            let rest=self.text.get(self.at..)?;let n=rest.find(delimiter)?;
            let out=rest[..n].to_owned();self.at+=n+delimiter.len();Some(out)
        }
        fn bracket_text(&mut self) -> Option<String> {
            let start=self.at;let mut nesting=0usize;
            for (offset,ch) in self.text.get(start..)?.char_indices() {
                if ch=='[' { nesting+=1; }
                if ch==']' {
                    if nesting==0 { self.at=start+offset+1; return Some(self.text[start..start+offset].into()); }
                    nesting-=1;
                }
            }
            None
        }
        fn optional(&mut self, depth: usize) -> Option<Option<Box<OriginalJavaTypeSelection>>> {
            if self.text.get(self.at..)?.starts_with("<none>") { self.take("<none>")?; return Some(None); }
            self.ty(depth).map(|v|Some(Box::new(v)))
        }
        fn ty(&mut self, depth: usize) -> Option<OriginalJavaTypeSelection> {
            if depth>128 { return None; }
            let tag=self.until("[")?;
            Some(match tag.as_str() {
                "DECLARED" => {
                    let binary_name=self.until(";module=")?;if binary_name.is_empty() { return None; }
                    let module=self.until(";origin=")?;
                    let origin=match self.until(";enclosing=")?.as_str() {"CLASS"=>OriginalSelectedTypeOrigin::Class,"SOURCE"=>OriginalSelectedTypeOrigin::Source,_=>return None};
                    let enclosing=self.optional(depth+1)?;self.take(";args=[")?;
                    let mut arguments=Vec::new();
                    if !self.text.get(self.at..)?.starts_with(']') {
                        loop { arguments.push(self.ty(depth+1)?);if self.text.get(self.at..)?.starts_with(','){self.take(",")?;}else{break;} }
                    }
                    self.take("]]")?;OriginalJavaTypeSelection::Declared{binary_name,module,origin,enclosing,arguments}
                },
                "ARRAY"=>{let element=self.ty(depth+1)?;self.take("]")?;OriginalJavaTypeSelection::Array(Box::new(element))},
                "TYPEVAR"=>{let identity=self.bracket_text()?;if identity.is_empty(){return None;}OriginalJavaTypeSelection::TypeVariable{identity}},
                "WILDCARD"=>{self.take("extends=")?;let upper=self.optional(depth+1)?;self.take(",super=")?;let lower=self.optional(depth+1)?;self.take("]")?;OriginalJavaTypeSelection::Wildcard{upper,lower}},
                "VOID"=>{self.take("void]")?;OriginalJavaTypeSelection::Void},
                "BOOLEAN"|"BYTE"|"SHORT"|"CHAR"|"INT"|"LONG"|"FLOAT"|"DOUBLE"=>{
                    let spelling=self.bracket_text()?;if spelling!=tag.to_ascii_lowercase(){return None;}OriginalJavaTypeSelection::Primitive(spelling)
                },
                _=>return None,
            })
        }
    }
    let mut decoder=Decoder{text,at:0};let result=decoder.ty(0)?;
    (decoder.at==text.len()).then_some(result)
}

// Verify syntax topology before publishing a semantic selection. This never
// decides a Java name: String may be a source class or lexical TYPEVAR. It only
// prevents array/varargs/generic shape loss (including unsupported enclosing
// generic owners) from acquiring a receipt.
fn selected_type_matches_declared_shape(declared:&crate::java_ir::JavaType,selected:&OriginalJavaTypeSelection)->bool {
    use crate::java_ir::{JavaType,WildcardBound};
    fn enclosing_has_arguments(value:&OriginalJavaTypeSelection)->bool {
        match value {
            OriginalJavaTypeSelection::Declared{arguments,enclosing,..}=>!arguments.is_empty()||enclosing.as_deref().is_some_and(enclosing_has_arguments),
            _=>true,
        }
    }
    match (declared,selected) {
        (JavaType::Array(a),OriginalJavaTypeSelection::Array(b))=>selected_type_matches_declared_shape(a,b),
        (JavaType::String,OriginalJavaTypeSelection::Declared{arguments,enclosing,..})=>arguments.is_empty()&&!enclosing.as_deref().is_some_and(enclosing_has_arguments),
        (JavaType::String,OriginalJavaTypeSelection::TypeVariable{..})=>true,
        (JavaType::Named{args,..},OriginalJavaTypeSelection::Declared{arguments,enclosing,..})=>args.len()==arguments.len()&&!enclosing.as_deref().is_some_and(enclosing_has_arguments)
            &&args.iter().zip(arguments).all(|(a,b)|selected_type_matches_declared_shape(a,b)),
        (JavaType::Named{args,..},OriginalJavaTypeSelection::TypeVariable{..})=>args.is_empty(),
        (JavaType::Primitive(p),OriginalJavaTypeSelection::Primitive(name))=>format!("{p:?}").to_ascii_lowercase()==*name,
        (JavaType::Void,OriginalJavaTypeSelection::Void)=>true,
        (JavaType::Wildcard(None),OriginalJavaTypeSelection::Wildcard{upper:None,lower:None})=>true,
        (JavaType::Wildcard(Some(WildcardBound::Extends(a))),OriginalJavaTypeSelection::Wildcard{upper:Some(b),lower:None})
        |(JavaType::Wildcard(Some(WildcardBound::Super(a))),OriginalJavaTypeSelection::Wildcard{upper:None,lower:Some(b)})=>selected_type_matches_declared_shape(a,b),
        _=>false,
    }
}

#[derive(Debug, Clone, PartialEq)]
struct OriginalMethodTypeSelections {
    original: crate::java_ir::MethodDecl,
    result: Option<VerifiedDeclaredTypeSelection>,
    parameters: Vec<Option<VerifiedDeclaredTypeSelection>>,
    locals: BTreeMap<(usize, usize), Vec<OriginalLocalTypeSelection>>,
}
#[derive(Debug, Clone, PartialEq)]
struct OriginalLocalTypeSelection {
    original: crate::java_ir::Stmt,
    selected: Option<VerifiedDeclaredTypeSelection>,
}

#[cfg(test)]
mod anonymous_local_type_selection_contracts {
    use super::*;
    #[test]
    fn current_local_type_observation_duplicates_are_not_hidden_by_indexes() {
        use crate::java_ir::{Expr, Member, Stmt};
        let source = "/* 🌍 */ class LocalTypes { Object value = new Object() { String text() { String local = \"x\"; return local; } }; }";
        let root = std::env::temp_dir().join(format!("owned-local-types-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap(); let path = root.join("LocalTypes.java"); std::fs::write(&path,source).unwrap();
        let parsed = crate::parser::parse_java_source(source); assert!(!parsed.diagnostics.has_errors());
        let env = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
        }).unwrap();
        let Member::Field(field) = &parsed.program.types[0].members[0] else { unreachable!() };
        let creation = field.initializer.as_ref().unwrap();
        let Expr::New { body: Some(members), .. } = creation else { unreachable!() };
        let Member::Method(method) = &members[0] else { unreachable!() };
        let local = &method.body.as_ref().unwrap().statements[0];
        let Stmt::VarDecl { original_span, .. } = local else { unreachable!() };
        let origin = parsed.original_syntax.declaration_at(*original_span).unwrap();
        let selected_row = env.type_bindings.iter().find(|row| row.source == path && row.role == origin.role
            && utf16_to_original_utf8(source,row.start_utf16) == Some(origin.start)
            && utf16_to_original_utf8(source,row.end_utf16) == Some(origin.end)).unwrap().clone();
        for duplicate in [false,true] {
            let mut current = env.clone(); if duplicate { current.type_bindings.push(selected_row.clone()); }
            let context = Arc::new(current).type_selection_context(&[(path.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
            let census = context.validate_raw_units(&[OriginalTypeSelectionInput { path:Some(&path),role:OriginalTypeUnitRole::Primary,source,program:&parsed.program }]).unwrap();
            let unit = census.unit(0).unwrap(); let scope = unit.anonymous_scope(creation).unwrap();
            let locals = scope.method_locals(method).unwrap();
            assert_eq!(locals.local(local).is_none(),duplicate,"duplicate current observation must make only this exact local TYPE selection unavailable");
            assert!(scope.method_return(method).is_some(),"unrelated method return remains selected");
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
#[derive(Debug, Clone, PartialEq)]
struct OriginalConstructorTypeSelections {
    original: crate::java_ir::ConstructorDecl,
    parameters: Vec<Option<VerifiedDeclaredTypeSelection>>,
    locals: BTreeMap<(usize, usize), Vec<OriginalLocalTypeSelection>>,
}
/// TYPE-only ownership of one original anonymous body. This is deliberately
/// separate from ScopeA's Ready/emission snapshot: constructors with arguments
/// and captured fields may have TYPE receipts without becoming lifted objects.
#[derive(Debug, Clone, PartialEq)]
struct OriginalAnonymousTypeSelections {
    original: crate::java_ir::Expr,
    owner: OriginalAnonymousClassId,
    fields: Vec<(crate::java_ir::FieldDecl, Option<VerifiedDeclaredTypeSelection>)>,
    methods: Vec<OriginalMethodTypeSelections>,
}
#[derive(Debug, Clone, PartialEq)]
struct OriginalTypeSelectionUnitSnapshot {
    path: PathBuf,
    role: OriginalTypeUnitRole,
    source: String,
    program: crate::java_ir::Program,
    captures_value_origins: bool,
    fields: Vec<(crate::java_ir::FieldDecl, Option<VerifiedDeclaredTypeSelection>)>,
    methods: Vec<OriginalMethodTypeSelections>,
    constructors: Vec<OriginalConstructorTypeSelections>,
    anonymous: Vec<OriginalAnonymousTypeSelections>,
    hierarchy:Vec<OriginalHierarchyHeader>,
    local_hierarchy:Vec<local_hierarchy::LocalHeader>,
    hierarchy_anonymous:Vec<OriginalAnonymousClassId>,
    initializers:Vec<initializer_types::InitializerSelection>,
    callables:Vec<callable_types::CallableBodySelection>,
}
/// Opaque owner selection from one written original class-header use.
/// It conveys no generic argument, native backend, body or emission authority.
#[derive(Debug,Clone,PartialEq,Eq)]
pub(crate) enum OriginalHierarchySelectedOwner {
    Source { canonical:String, binary:String, declaration:OriginalDeclarationId },
    Class { canonical:String, binary:String, module:String },
}
#[derive(Debug,Clone,PartialEq)]
struct OriginalHierarchyHeader {
    names:crate::java_ir::SourceTypeNames, parents:Vec<OriginalDeclarationId>,
    kind:crate::java_ir::TypeKind, parameters:Vec<String>, bounds:Vec<Option<crate::java_ir::JavaType>>,
    modifiers:Vec<crate::java_ir::Modifier>, extends:Option<String>, implements:Vec<String>, permits:Vec<String>,
    selections:Vec<(OriginalHierarchyRelation,usize,OriginalTypeUseId,Option<OriginalHierarchySelectedOwner>)>,
    selected_string_super_argument: bool,
}
impl OriginalHierarchyHeader {
    fn matches(&self,ty:&crate::java_ir::TypeDecl,parents:&[OriginalDeclarationId])->bool{
        ty.source_names.as_ref()==Some(&self.names)&&parents==self.parents&&ty.kind==self.kind
            &&ty.type_params==self.parameters&&ty.type_param_bounds==self.bounds&&ty.modifiers==self.modifiers
            &&ty.extends==self.extends&&ty.implements==self.implements&&ty.permits==self.permits
    }
}
#[derive(Debug,Clone,PartialEq)]
struct OriginalHierarchyUnit {
    path:PathBuf,role:OriginalTypeUnitRole,source:String,package:Option<String>,imports:Vec<crate::java_ir::ImportDecl>,
    headers:Vec<OriginalHierarchyHeader>,locals:Vec<local_hierarchy::LocalHeader>,anonymous:Vec<OriginalAnonymousClassId>,
}
#[derive(Debug,Clone,PartialEq)]
pub(crate) struct VerifiedOriginalHierarchyOwners { environment:Arc<VerifiedOriginalEnvironment>,units:Vec<OriginalHierarchyUnit> }
/// A transport of already-owned raw authority after the controlled compiler
/// preparation cut. Complete unit/source/role and every named header are
/// checked. Unsupported header normalization declines; it never mints a lease.
#[derive(Debug)]
pub(crate) struct PreparedOriginalHierarchyOwners { raw:Arc<VerifiedOriginalHierarchyOwners>,inputs:Vec<crate::java_ir::Program> }
impl VerifiedOriginalHierarchyOwners {
    /// Revalidate the retained source/tool/JDK receipt without granting a
    /// current hierarchy, initialization body, or executable native endpoint.
    pub(crate) fn validate_unchanged(&self) -> Result<(), String> {
        self.environment.validate_unchanged()
    }

    /// Replay one already attributed raw interface edge that forwards its
    /// own binder. Consumers separately certify the current header and body.
    pub(crate) fn selected_interface_parent_and_binder(
        &self,
        names: &crate::java_ir::SourceTypeNames,
        parent_count: usize,
        ordinal: usize,
    ) -> Option<(&OriginalHierarchySelectedOwner, usize)> {
        let declaration = names.original_declaration.as_ref()?;
        let mut headers = self.units.iter().flat_map(|unit| &unit.headers)
            .filter(|header| header.names.original_declaration.as_ref() == Some(declaration));
        let header = headers.next()?;
        if headers.next().is_some() || &header.names != names
            || header.kind != crate::java_ir::TypeKind::Interface
            || header.extends.iter().chain(&header.implements).count() != parent_count
        {
            return None;
        }
        let mut rows = header.selections.iter().filter(|(relation, index, _, _)| {
            *relation == OriginalHierarchyRelation::Extends && *index == ordinal
        });
        let (_, _, written, selected) = rows.next()?;
        if rows.next().is_some() {
            return None;
        }
        let crate::java_ir::JavaType::Named { args, .. } =
            crate::parser::parse_hierarchy_type(written.original_slice())
        else { return None; };
        let [crate::java_ir::JavaType::Named { name, args }] = args.as_slice()
        else { return None; };
        if !args.is_empty() {
            return None;
        }
        // A directly declared, unqualified binder wins over other source or
        // imported type names at this original usesite.
        let mut binders = header.parameters.iter().enumerate()
            .filter(|(_, parameter)| *parameter == name);
        let (index, _) = binders.next()?;
        if binders.next().is_some() {
            return None;
        }
        Some((selected.as_ref()?, index))
    }

    pub(crate) fn prepare_captured_units(self:&Arc<Self>,units:&[crate::java_ir::Program])->Option<PreparedOriginalHierarchyOwners>{
        if units.len()!=self.units.len(){return None;}
        let inputs=units.iter().zip(&self.units).map(|(unit,saved)|(unit,saved.source.as_str(),saved.role)).collect::<Vec<_>>();
        self.prepare(&inputs).ok()
    }
    pub(crate) fn prepare(self:&Arc<Self>,inputs:&[(&crate::java_ir::Program,&str,OriginalTypeUnitRole)])
        ->Result<PreparedOriginalHierarchyOwners,String>{
        self.environment.validate_unchanged()?;
        if inputs.len()!=self.units.len(){return Err("hierarchy original unit census mismatch".into());}
        for ((program,source,role),saved)in inputs.iter().zip(&self.units){
            if *source!=saved.source||*role!=saved.role||program.package!=saved.package||program.imports!=saved.imports{
                return Err("hierarchy source/role/original scope mismatch".into());
            }
            fn visit(ty:&crate::java_ir::TypeDecl,parents:&mut Vec<OriginalDeclarationId>,saved:&OriginalHierarchyUnit,seen:&mut Vec<OriginalDeclarationId>, seen_retained:&mut Vec<OriginalAnonymousClassId>)->Result<(),String>{
                use crate::java_ir::Member;
                if let Some(id)=ty.source_names.as_ref().and_then(|n|n.original_declaration.as_ref()){
                    let mut matches=saved.headers.iter().filter(|h|h.names.original_declaration.as_ref()==Some(id));
                    let header=matches.next().ok_or("unowned named hierarchy declaration")?;
                    if matches.next().is_some()||seen.contains(id)||!header.matches(ty,parents){return Err("hierarchy original header/binder/ordinal changed".into());}
                    seen.push(id.clone());parents.push(id.clone());
                    for member in &ty.members{if let Member::Type(child)=member{visit(child,parents,saved,seen,seen_retained)?;}}
                    parents.pop();
                }else{
                    let origin=ty.compiler_anonymous_origin.as_ref().ok_or("unowned hierarchy declaration")?;
                    if !saved.anonymous.contains(origin.original())||!origin.current_type_matches(ty){return Err("stale hierarchy anonymous census".into());}
                    if let Some(enclosing) = origin.retained_enclosing_declaration() {
                        if parents.last() != Some(enclosing) || seen_retained.contains(origin.original()) {
                            return Err("retained anonymous declaration changed lexical parent or was duplicated".into());
                        }
                        seen_retained.push(origin.original().clone());
                    }
                    // The existing derived-anonymous contract admits no new named
                    // Java aliases. Its own native ancestry remains independent.
                    if ty.members.iter().any(|m|matches!(m,Member::Type(_))){return Err("nested derived hierarchy is not admitted".into());}
                }Ok(())
            }
            let mut seen=Vec::new();
            let mut seen_retained=Vec::new();
            for ty in &program.types{visit(ty,&mut Vec::new(),saved,&mut seen,&mut seen_retained)?;}
            if seen.len()!=saved.headers.len(){return Err("hierarchy omitted an original named declaration".into());}
        }
        Ok(PreparedOriginalHierarchyOwners{raw:self.clone(),inputs:inputs.iter().map(|(p,_,_)|(*p).clone()).collect()})
    }
}
#[path="original_java_authority/local_hierarchy.rs"]
mod local_hierarchy;
pub(crate) use local_hierarchy::OriginalLocalHierarchyHeader;
impl PreparedOriginalHierarchyOwners {
    pub(crate) fn selected_string_super_argument(
        &self, unit: &crate::java_ir::Program, ty: &crate::java_ir::TypeDecl,
        written: &crate::java_ir::JavaType,
    ) -> bool {
        match self.selected_owner(unit, ty, OriginalHierarchyRelation::Extends, 0, written) {
            Some(OriginalHierarchySelectedOwner::Source { .. }) => {}
            Some(OriginalHierarchySelectedOwner::Class { canonical, binary, module })
                if canonical == "java.util.ArrayList" && binary == canonical && module == "java.base" => {}
            _ => return false,
        }
        let Some(names) = ty.source_names.as_ref() else { return false; };
        let mut rows = self.raw.units.iter().flat_map(|unit| &unit.headers)
            .filter(|header| &header.names == names);
        rows.next().is_some_and(|header| header.selected_string_super_argument)
            && rows.next().is_none()
    }

    pub(crate) fn selected_owner(&self,unit:&crate::java_ir::Program,ty:&crate::java_ir::TypeDecl,
        relation:OriginalHierarchyRelation,ordinal:usize,written:&crate::java_ir::JavaType)->Option<&OriginalHierarchySelectedOwner>{
        let mut units=self.inputs.iter().enumerate().filter(|(_,p)|exact_program_image(p,unit));
        let(index,_)=units.next()?;if units.next().is_some(){return None;}
        let names=ty.source_names.as_ref()?;
        fn current_matches(unit:&crate::java_ir::Program,ty:&crate::java_ir::TypeDecl)->bool{
            fn visit<'a>(types:&'a[crate::java_ir::TypeDecl],ty:&crate::java_ir::TypeDecl,found:&mut Vec<&'a crate::java_ir::TypeDecl>){for candidate in types{
                if candidate.source_names==ty.source_names{found.push(candidate);}
                for member in &candidate.members{if let crate::java_ir::Member::Type(child)=member{visit(std::slice::from_ref(child),ty,found);}}
            }}let mut found=Vec::new();visit(&unit.types,ty,&mut found);matches!(found.as_slice(),[current]if exact_type_image(current,ty))
        }
        if !current_matches(unit,ty){return None;}
        let mut declarations=self.raw.units[index].headers.iter().filter(|h|&h.names==names);
        let header=declarations.next()?;if declarations.next().is_some(){return None;}
        let mut uses=header.selections.iter().filter(|(r,i,_,_)|*r==relation&&*i==ordinal);
        let(_,_,origin,selected)=uses.next()?;if uses.next().is_some(){return None;}
        // Owner selection cannot erase/reconstruct the written argument AST.
        if crate::parser::parse_hierarchy_type(origin.original_slice())!=*written{return None;}
        selected.as_ref()
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct VerifiedOriginalTypeSelectionContext {
    environment: Arc<VerifiedOriginalEnvironment>,
    units: Vec<OriginalTypeSelectionUnitSnapshot>,
}
/// A completed validation of one exact raw census. Queries use original
/// snapshots; controlled binding may subsequently mutate the current products.
/// No prepared/current-mutated tree can be submitted as a fresh raw input.
pub struct OriginalTypeSelectionCensus<'a> {
    context: &'a VerifiedOriginalTypeSelectionContext,
    association: Vec<usize>,
}
pub struct OriginalTypeSelectionUnit<'a> { snapshot: &'a OriginalTypeSelectionUnitSnapshot,environment:Option<&'a Arc<VerifiedOriginalEnvironment>>,all_units:&'a [OriginalTypeSelectionUnitSnapshot] }
pub(crate) struct OriginalAnonymousTypeSelectionUnit<'a> {
    snapshot: &'a OriginalAnonymousTypeSelections,
    environment:&'a Arc<VerifiedOriginalEnvironment>,
    initializers:&'a [initializer_types::InitializerSelection],
}
pub(crate) struct OriginalCallableLocalTypeSelectionUnit<'a> {
    locals: &'a BTreeMap<(usize, usize), Vec<OriginalLocalTypeSelection>>,
}
impl<'a> OriginalCallableLocalTypeSelectionUnit<'a> {
    pub(crate) fn local(&self, original: &crate::java_ir::Stmt) -> Option<&'a VerifiedDeclaredTypeSelection> {
        let crate::java_ir::Stmt::VarDecl { original_span, .. } = original else { return None };
        let mut matches = self.locals.get(&(original_span.start(), original_span.end()))?
            .iter().filter(|local| &local.original == original);
        let value = matches.next()?;
        if matches.next().is_some() { return None; }
        value.selected.as_ref()
    }
}
impl<'a> OriginalAnonymousTypeSelectionUnit<'a> {
    pub(crate) fn owner(&self) -> &OriginalAnonymousClassId { &self.snapshot.owner }
    pub(crate) fn field(&self, original: &crate::java_ir::FieldDecl) -> Option<&'a VerifiedDeclaredTypeSelection> {
        let crate::java_ir::Member::Field(original)=initializer_types::raw_ancestor_member(&crate::java_ir::Member::Field(original.clone()),self.environment,self.initializers)? else{return None;};
        let mut matches = self.snapshot.fields.iter().filter(|(field, _)| field == &original);
        let value = matches.next()?;
        if matches.next().is_some() { return None; }
        value.1.as_ref()
    }
    fn method(&self, original: &crate::java_ir::MethodDecl) -> Option<&'a OriginalMethodTypeSelections> {
        let crate::java_ir::Member::Method(original)=initializer_types::raw_ancestor_member(&crate::java_ir::Member::Method(original.clone()),self.environment,self.initializers)? else{return None;};
        let mut matches = self.snapshot.methods.iter().filter(|method| &method.original == &original);
        let value = matches.next()?;
        matches.next().is_none().then_some(value)
    }
    pub(crate) fn method_return(&self, original: &crate::java_ir::MethodDecl) -> Option<&'a VerifiedDeclaredTypeSelection> {
        self.method(original)?.result.as_ref()
    }
    pub(crate) fn method_parameter(&self, original: &crate::java_ir::MethodDecl, position: usize) -> Option<&'a VerifiedDeclaredTypeSelection> {
        self.method(original)?.parameters.get(position)?.as_ref()
    }
    /// Only one exact original local declaration in this exact original method.
    /// This is TYPE authority; it conveys no local storage or emission policy.
    pub(crate) fn method_locals(&self, method: &crate::java_ir::MethodDecl) -> Option<OriginalCallableLocalTypeSelectionUnit<'a>> {
        Some(OriginalCallableLocalTypeSelectionUnit { locals: &self.method(method)?.locals })
    }
}
impl<'a> OriginalTypeSelectionCensus<'a> {
    pub(crate) fn hierarchy_owners(&self)->Arc<VerifiedOriginalHierarchyOwners>{
        Arc::new(VerifiedOriginalHierarchyOwners{environment:self.context.environment.clone(),units:self.association.iter().map(|index|{
            let unit=&self.context.units[*index];OriginalHierarchyUnit{path:unit.path.clone(),role:unit.role,source:unit.source.clone(),
                package:unit.program.package.clone(),imports:unit.program.imports.clone(),headers:unit.hierarchy.clone(),locals:unit.local_hierarchy.clone(),anonymous:unit.hierarchy_anonymous.clone()}
        }).collect()})
    }
    pub fn unit(&self, index: usize) -> Option<OriginalTypeSelectionUnit<'a>> {
        Some(OriginalTypeSelectionUnit{snapshot:self.context.units.get(*self.association.get(index)?)?,environment:Some(&self.context.environment),all_units:&self.context.units})
    }
}
impl<'a> OriginalTypeSelectionUnit<'a> {
    /// Policy of the exact caller-supplied raw ParsedProgram validated together
    /// with its complete immutable syntax index, even when no value use exists.
    pub(crate) fn captures_value_origins(&self) -> bool { self.snapshot.captures_value_origins }

    /// Test-only damaged preparation: no production caller can remove or
    /// manufacture owned callable observations through this hook.
    #[cfg(test)]
    pub(crate) fn test_without_callable_observation(
        environment:&VerifiedOriginalEnvironment,path:&Path,callable:(usize,usize),role:Option<&str>,
    )->Option<VerifiedOriginalEnvironment>{
        callable_types::test_without_callable_observation(environment,path,callable,role)
    }

    /// Exact named executable body selection. No declaration slot can lend
    /// permission to another expression or an unselected callable body.
    pub(crate) fn bind_callable_body_types(
        &self,current:&mut crate::java_ir::Member,original:&crate::java_ir::Member,
        names:&std::collections::HashMap<String,Option<String>>,
    )->Option<crate::java_ir::Member> {
        self.environment?;
        let mut found=self.snapshot.callables.iter().filter(|selection|selection.matches_original(original));
        let selected=found.next()?;if found.next().is_some(){return None;}
        selected.bind(current,names)
    }

    pub(crate) fn bind_platform_callable_body_types(
        &self,current:&mut crate::java_ir::Member,original:&crate::java_ir::Member,
        names:&std::collections::HashMap<String,Option<String>>,canonical:&str,
    )->Option<crate::java_ir::Member> {
        macro_rules! stage { ($value:expr) => { #[cfg(test)] {
            let name=match original {crate::java_ir::Member::Method(m)=>m.name.as_str(),crate::java_ir::Member::Constructor(c)=>c.name.as_str(),_=>"non-callable"};
            callable_types::note(format!("platform parent {name} {canonical}: {}",$value));
        } }; }
        stage!("environment/selection");
        self.environment?;
        let mut found=self.snapshot.callables.iter().filter(|selection|selection.matches_original(original));
        let selected=found.next()?;if found.next().is_some(){return None;}
        stage!("catch/header normalization");
        let normalized=self.platform_normalized_current(current,original,names,selected)?;
        stage!("current image");
        if !selected.platform_current_matches(&normalized,names){return None;}
        let mut candidate=current.clone();
        stage!("body plan/masks");
        let mut coverage=selected.bind_platform_after_validation(&mut candidate,names,canonical)?;
        stage!("candidate catch masks");
        catch_types::bind(self,&mut candidate,original,names,canonical)?;
        stage!("coverage catch masks");
        catch_types::bind(self,&mut coverage,original,names,canonical)?;
        stage!("complete");
        *current=candidate;Some(coverage)
    }
    pub(crate) fn restore_platform_callable_body_types(
        &self,current:&mut crate::java_ir::Member,original:&crate::java_ir::Member,
        names:&std::collections::HashMap<String,Option<String>>,canonical:&str,complete:bool,
    )->bool {
        let Some(_)=self.environment else{return false;};
        let mut found=self.snapshot.callables.iter().filter(|selection|selection.matches_original(original));
        let Some(selected)=found.next()else{return false;};if found.next().is_some(){return false;}
        let expressions=selected.restore_platform(current,names,canonical,complete);
        let catches=catch_types::restore(self,current,original,names,canonical,complete);
        expressions&&catches
    }
    pub(crate) fn bind_platform_catch_types(
        &self,current:&mut crate::java_ir::Member,original:&crate::java_ir::Member,
        names:&std::collections::HashMap<String,Option<String>>,canonical:&str,
    )->Option<crate::java_ir::Member> {
        self.environment?;
        let mut found=self.snapshot.callables.iter().filter(|selection|selection.matches_original(original));
        let selected=found.next()?;if found.next().is_some(){return None;}
        let normalized=self.platform_normalized_current(current,original,names,selected)?;
        if !selected.platform_current_matches(&normalized,names){return None;}
        catch_types::bind(self,current,original,names,canonical)
    }
    pub(crate) fn restore_platform_catch_types(
        &self,current:&mut crate::java_ir::Member,original:&crate::java_ir::Member,
        names:&std::collections::HashMap<String,Option<String>>,canonical:&str,complete:bool,
    )->bool {
        if self.environment.is_none(){return false;}
        catch_types::restore(self,current,original,names,canonical,complete)
    }

    fn platform_normalized_current(
        &self,current:&crate::java_ir::Member,original:&crate::java_ir::Member,
        names:&std::collections::HashMap<String,Option<String>>,selected:&callable_types::CallableBodySelection,
    )->Option<crate::java_ir::Member> {
        use crate::java_ir::Member;
        // A selected callable with no raw AST catches AND no immutable
        // named-callable syntax sites has no catch TYPE rewrite to rewind.
        // Keep header rewind and the caller's full current-image check intact.
        let mut normalized=if selected.certifies_zero_named_catches(){
            current.clone()
        }else{
            catch_types::normalized(self,current,original,names)?
        };
        let rewind=|actual:&mut crate::java_ir::JavaType,raw:&crate::java_ir::JavaType,receipt:Option<&VerifiedDeclaredTypeSelection>|{
            if actual==raw{return true;}
            let Some(receipt)=receipt.filter(|r|r.declared_type()==raw)else{return false;};
            selected.rewind_declared_type(actual,raw,receipt.selected(),names)
        };
        match (&mut normalized,original) {
            (Member::Method(actual),Member::Method(raw))=>{
                if actual.params.len()!=raw.params.len()||!rewind(&mut actual.return_type,&raw.return_type,self.method_return(raw)){return None;}
                for(i,(actual,raw_param))in actual.params.iter_mut().zip(&raw.params).enumerate(){
                    if !rewind(&mut actual.ty,&raw_param.ty,self.method_parameter(raw,i)){return None;}
                }
            },
            (Member::Constructor(actual),Member::Constructor(raw))=>{
                if actual.params.len()!=raw.params.len(){return None;}
                for(i,(actual,raw_param))in actual.params.iter_mut().zip(&raw.params).enumerate(){
                    if !rewind(&mut actual.ty,&raw_param.ty,self.constructor_parameter(raw,i)){return None;}
                }
            },_=>return None,
        }
        Some(normalized)
    }

    /// A temporary demand-only view. It is never installed in a Program and
    /// carries no current/executable marker. Only a complete independently bound
    /// initializer can disappear from a legacy outer-scope TYPE demand probe.
    pub(crate) fn initializer_type_coverage_probe(&self,original:&crate::java_ir::Member,current:&crate::java_ir::Member)->crate::java_ir::Member {
        use crate::java_ir::{Member,Expr};
        let Some(environment)=self.environment else{return original.clone();};
        let mut actual=current.clone();let mut candidates=Vec::new();
        crate::java_type_substitution::visit_original_anonymous_scope_roots(&mut actual,&mut|expr|{
            let Expr::New{origin,body:Some(members),..}=expr else{return;};
            let Some(owner)=origin.anonymous_class()else{return;};
            for member in members {if let Member::InstanceInitializer(init)=member {
                if init.original_initializer.as_ref().and_then(|id|id.anonymous_owner())==Some(owner)
                    &&initializer_types::has_exact_raw_binding(init){candidates.push(init.clone());}
            }}
        });
        let mut probe=original.clone();
        initializer_types::mask_covered_initializers(&mut probe,&candidates,environment,&self.snapshot.initializers);
        probe
    }
    pub(crate) fn initializer(&self, original:&crate::java_ir::InstanceInitializerDecl)->Option<OriginalInitializerTypeSelection<'a>> {
        let mut matches=self.snapshot.initializers.iter().filter(|scope|&scope.original==original);
        let selected=matches.next()?;if matches.next().is_some(){return None;}
        Some(initializer_types::initializer_selection(selected,self.environment?,self.all_units))
    }

    /// The whole original construction, not an attributed/cloned site ID alone,
    /// must match. Per-body selections never leak into the named-member lookup.
    pub(crate) fn anonymous_scope(&self, original: &crate::java_ir::Expr) -> Option<OriginalAnonymousTypeSelectionUnit<'a>> {
        let original=initializer_types::raw_ancestor_expression(original,self.environment?,&self.snapshot.initializers)?;
        let mut matches = self.snapshot.anonymous.iter().filter(|scope| scope.original == original);
        let value = matches.next()?;
        matches.next().is_none().then_some(OriginalAnonymousTypeSelectionUnit { snapshot: value,environment:self.environment?,initializers:&self.snapshot.initializers })
    }
    pub fn field(&self, original: &crate::java_ir::FieldDecl) -> Option<&'a VerifiedDeclaredTypeSelection> {
        let mut matches=self.snapshot.fields.iter().filter(|(field,_)|field==original);
        let value=matches.next()?;if matches.next().is_some(){return None;}value.1.as_ref()
    }
    pub fn method_return(&self, original: &crate::java_ir::MethodDecl) -> Option<&'a VerifiedDeclaredTypeSelection> {
        self.method(original)?.result.as_ref()
    }
    fn method(&self, original: &crate::java_ir::MethodDecl) -> Option<&'a OriginalMethodTypeSelections> {
        // A reparsed method carries a separately allocated whole-unit syntax
        // context. Rule out other declarations before comparing that context;
        // these keys only narrow candidates, never replace exact identity.
        let mut matches=self.snapshot.methods.iter().filter(|method|
            method.original.name==original.name && method.original.span==original.span
                && &method.original==original);
        let value=matches.next()?;matches.next().is_none().then_some(value)
    }
    pub fn method_parameter(&self, original: &crate::java_ir::MethodDecl, position: usize) -> Option<&'a VerifiedDeclaredTypeSelection> {
        self.method(original)?.parameters.get(position)?.as_ref()
    }
    fn constructor(&self, original: &crate::java_ir::ConstructorDecl) -> Option<&'a OriginalConstructorTypeSelections> {
        let mut matches = self.snapshot.constructors.iter().filter(|ctor|
            ctor.original.span == original.span && &ctor.original == original);
        let value = matches.next()?;
        matches.next().is_none().then_some(value)
    }
    pub fn constructor_parameter(&self, original: &crate::java_ir::ConstructorDecl, position: usize) -> Option<&'a VerifiedDeclaredTypeSelection> {
        self.constructor(original)?.parameters.get(position)?.as_ref()
    }
    /// Exact declaration-slot TYPE evidence within this unchanged original callable.
    /// This grants neither a lexical body namespace nor a nested callable's slots.
    pub(crate) fn method_locals(&self, method: &crate::java_ir::MethodDecl) -> Option<OriginalCallableLocalTypeSelectionUnit<'a>> {
        Some(OriginalCallableLocalTypeSelectionUnit { locals: &self.method(method)?.locals })
    }
    pub(crate) fn constructor_locals(&self, constructor: &crate::java_ir::ConstructorDecl) -> Option<OriginalCallableLocalTypeSelectionUnit<'a>> {
        Some(OriginalCallableLocalTypeSelectionUnit { locals: &self.constructor(constructor)?.locals })
    }
}
impl VerifiedOriginalTypeSelectionContext {
    /// Test-only capability subtraction. Declaration, local, anonymous and
    /// initializer receipts keep their exact original execution and census;
    /// only the separately captured named-callable body selections disappear.
    #[cfg(test)]
    pub(crate) fn without_callable_body_type_selections(&self) -> Self {
        let mut context = self.clone();
        for unit in &mut context.units {
            unit.callables.clear();
        }
        context
    }
    pub fn validate_raw_units<'a>(&'a self, inputs: &[OriginalTypeSelectionInput<'_>]) -> Result<OriginalTypeSelectionCensus<'a>,String> {
        self.environment.validate_unchanged()?;
        if inputs.len()!=self.units.len(){return Err("original TYPE input census mismatch".into());}
        let mut association=Vec::new();let mut used=std::collections::BTreeSet::new();
        for input in inputs {
            let path=input.path.map(|p|p.canonicalize().map_err(|e|e.to_string())).transpose()?;
            let mut matches=self.units.iter().enumerate().filter(|(_,unit)|unit.role==input.role&&unit.source==input.source&&exact_program_image(&unit.program,input.program)
                &&path.as_ref().is_none_or(|path|path==&unit.path));
            let (index,_)=matches.next().ok_or("original TYPE source/role/raw product mismatch")?;
            if matches.next().is_some(){return Err("ambiguous pathless original TYPE source association".into());}
            if !used.insert(index){return Err("duplicate original TYPE input association".into());}association.push(index);
        }
        self.environment.validate_unchanged()?;
        Ok(OriginalTypeSelectionCensus{context:self,association})
    }
    pub fn same_universe(&self, other:&Self) -> bool { self.environment.execution==other.environment.execution&&self.environment==other.environment }
    pub fn validate_companion_contexts(&self,facts:&crate::facts::FactSet)->Result<(),String>{
        let coherent=|environment:&Arc<VerifiedOriginalEnvironment>|environment.execution==self.environment.execution&&environment==&self.environment;
        if facts.original_raw_collection_context.as_ref().is_some_and(|c|!coherent(&c.environment))
            ||facts.original_object_equals_context.as_ref().is_some_and(|c|!coherent(&c.environment))
            ||facts.original_anonymous_class_context.as_ref().is_some_and(|c|!coherent(&c.environment)){
            return Err("original TYPE companion context universe mismatch".into());
        }Ok(())
    }
}
/// Exact UTF-16 scalar boundaries of one immutable decoded source. A low
/// surrogate interior and an out-of-range offset remain unrepresentable.
struct OriginalUtf16BoundaryIndex {
    bytes: Vec<Option<usize>>,
}
impl OriginalUtf16BoundaryIndex {
    fn new(source: &str) -> Self {
        let mut bytes = Vec::with_capacity(source.len() + 1);
        for (offset, scalar) in source.char_indices() {
            bytes.push(Some(offset));
            if scalar.len_utf16() == 2 { bytes.push(None); }
        }
        bytes.push(Some(source.len()));
        Self { bytes }
    }
    fn byte(&self, utf16: usize) -> Option<usize> {
        self.bytes.get(utf16).copied().flatten()
    }
}

/// Query acceleration only. Rebuilt from the CURRENT observation vectors for
/// each context construction, so cloned/mutated observations are never hidden
/// by a cache minted during analyze(). All rows, including duplicates and
/// malformed selected descriptors, survive until the legacy uniqueness check.
struct SourceTypeObservationIndex<'a> {
    syntax: &'a OriginalSyntaxIndex,
    type_rows: BTreeMap<(String, usize, usize), Vec<&'a OwnedBinding>>,
    formal_rows: BTreeMap<(usize, usize, usize, usize, String), Vec<&'a OwnedFormalBinding>>,
    syntax_formals: BTreeMap<(usize, usize), Vec<&'a OriginalFormalTypeUse>>,
    syntax_declarations: BTreeMap<(usize, usize), Vec<&'a OriginalTypeUseId>>,
}
impl<'a> SourceTypeObservationIndex<'a> {
    fn new(
        path: &Path,
        syntax: &'a OriginalSyntaxIndex,
        type_rows: impl IntoIterator<Item = &'a OwnedBinding>,
        formal_rows: impl IntoIterator<Item = &'a OwnedFormalBinding>,
    ) -> Self {
        let boundaries = OriginalUtf16BoundaryIndex::new(&syntax.unit);
        let mut indexed_types: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for row in type_rows {
            if row.source != path { continue; }
            let (Some(start), Some(end)) = (boundaries.byte(row.start_utf16), boundaries.byte(row.end_utf16)) else { continue };
            indexed_types.entry((row.role.clone(), start, end)).or_default().push(row);
        }
        let mut indexed_formals: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for row in formal_rows {
            if row.source != path { continue; }
            let (Some(a), Some(b), Some(c), Some(d)) = (
                boundaries.byte(row.callable.0), boundaries.byte(row.callable.1),
                boundaries.byte(row.declaration.0), boundaries.byte(row.declaration.1),
            ) else { continue };
            indexed_formals.entry((a, b, c, d, row.raw_name.clone())).or_default().push(row);
        }
        let mut syntax_formals: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for formal in &syntax.formals { syntax_formals.entry(formal.callable).or_default().push(formal); }
        let mut syntax_declarations: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for origin in &syntax.uses { syntax_declarations.entry((origin.declaration.start, origin.declaration.end)).or_default().push(origin); }
        Self { syntax, type_rows: indexed_types, formal_rows: indexed_formals, syntax_formals, syntax_declarations }
    }
    fn selected_type_use(&self, origin: &OriginalTypeUseId, declared: &crate::java_ir::JavaType) -> Option<VerifiedDeclaredTypeSelection> {
        let candidates = self.type_rows.get(&(origin.role.clone(), origin.start, origin.end))?;
        let mut matches = candidates.iter().copied().filter(|row| row.slice == origin.original_slice());
        let binding = matches.next()?;
        if matches.next().is_some() { return None; }
        let selected = decode_original_type_selection(&binding.selected_type)?;
        selected_type_matches_declared_shape(declared, &selected).then(|| VerifiedDeclaredTypeSelection {
            original: origin.clone(), declared: declared.clone(), selected,
        })
    }
    fn selected_callable_locals(&self, span: crate::diagnostics::Span, body: Option<&crate::java_ir::Block>) -> BTreeMap<(usize, usize), Vec<OriginalLocalTypeSelection>> {
        let mut result: BTreeMap<_, Vec<_>> = BTreeMap::new();
        // This statement walk does not enter expression lambdas, local types or
        // anonymous bodies. Their enclosing callable must never be borrowed.
        if let Some(body) = body {
            crate::semantic_analysis::walk_block_stmts(body, &mut |statement| {
                let crate::java_ir::Stmt::VarDecl { original_span, ty, name, source_name, binding, .. } = statement else { return };
                let mut origins = self.syntax_declarations.get(&(original_span.start(), original_span.end()))
                    .into_iter().flatten().copied();
                let origin = origins.next();
                let unique = origins.next().is_none();
                let selected = origin.filter(|origin| unique && binding.is_none()
                    && origin.declaration.kind == "variable_declarator"
                    && origin.declaration.enclosing_callable == Some((span.start(), span.end()))
                    && crate::parser::to_snake_case(&origin.declaration.raw_name) == *name
                    && crate::parser::expression_identifier_name(&origin.declaration.raw_name) == *source_name)
                    .and_then(|origin| self.selected_type_use(origin, ty));
                result.entry((original_span.start(), original_span.end())).or_default()
                    .push(OriginalLocalTypeSelection { original: statement.clone(), selected });
            });
        }
        result
    }
    fn selected_formals(&self, span: crate::diagnostics::Span, params: &[crate::java_ir::Param]) -> Vec<Option<VerifiedDeclaredTypeSelection>> {
        let originals = self.syntax_formals.get(&(span.start(), span.end())).map(Vec::as_slice).unwrap_or(&[]);
        if originals.len() != params.len() { return vec![None; params.len()]; }
        originals.iter().zip(params).map(|(formal, param)| {
            if formal.parameter.name != param.name || formal.parameter.source_name != param.source_name
                || formal.parameter.is_varargs != param.is_varargs || param.binding.is_some() { return None; }
            let origin = &formal.original;
            let candidates = self.formal_rows.get(&(span.start(), span.end(), origin.declaration.start,
                origin.declaration.end, origin.declaration.raw_name.clone()))?;
            let mut matches = candidates.iter().copied().filter(|row|
                row.slice == self.syntax.unit[origin.declaration.start..origin.declaration.end]);
            let binding = matches.next()?;
            if matches.next().is_some() { return None; }
            let selected = decode_original_type_selection(&binding.selected_type)?;
            selected_type_matches_declared_shape(&param.ty, &selected).then(|| VerifiedDeclaredTypeSelection {
                original: origin.clone(), declared: param.ty.clone(), selected,
            })
        }).collect()
    }
}
impl VerifiedOriginalEnvironment {
    #[cfg(test)]
    fn selected_type_use(&self,path:&Path,index:&OriginalSyntaxIndex,origin:&OriginalTypeUseId,declared:&crate::java_ir::JavaType)->Option<VerifiedDeclaredTypeSelection>{
        let mut matches=self.type_bindings.iter().filter(|binding|binding.source==path&&binding.role==origin.role
            &&utf16_to_original_utf8(&index.unit,binding.start_utf16)==Some(origin.start)
            &&utf16_to_original_utf8(&index.unit,binding.end_utf16)==Some(origin.end)&&binding.slice==origin.original_slice());
        let binding=matches.next()?;if matches.next().is_some(){return None;}
        let selected=decode_original_type_selection(&binding.selected_type)?;
        selected_type_matches_declared_shape(declared,&selected).then(||VerifiedDeclaredTypeSelection{original:origin.clone(),declared:declared.clone(),selected})
    }
    #[cfg(test)]
    fn selected_formals(&self,path:&Path,index:&OriginalSyntaxIndex,span:crate::diagnostics::Span,params:&[crate::java_ir::Param])->Vec<Option<VerifiedDeclaredTypeSelection>>{
        let originals=index.formals.iter().filter(|formal|formal.callable==(span.start(),span.end())).collect::<Vec<_>>();
        if originals.len()!=params.len(){return vec![None;params.len()];}
        originals.into_iter().zip(params).map(|(formal,param)|{
            if formal.parameter.name!=param.name||formal.parameter.source_name!=param.source_name||formal.parameter.is_varargs!=param.is_varargs||param.binding.is_some(){return None;}
            let origin=&formal.original;
            let mut matches=self.formal_bindings.iter().filter(|binding|binding.source==path
                &&utf16_to_original_utf8(&index.unit,binding.callable.0)==Some(span.start())
                &&utf16_to_original_utf8(&index.unit,binding.callable.1)==Some(span.end())
                &&utf16_to_original_utf8(&index.unit,binding.declaration.0)==Some(origin.declaration.start)
                &&utf16_to_original_utf8(&index.unit,binding.declaration.1)==Some(origin.declaration.end)
                &&binding.raw_name==origin.declaration.raw_name
                &&binding.slice==index.unit[origin.declaration.start..origin.declaration.end]);
            let binding=matches.next()?;if matches.next().is_some(){return None;}
            let selected=decode_original_type_selection(&binding.selected_type)?;
            selected_type_matches_declared_shape(&param.ty,&selected).then(||VerifiedDeclaredTypeSelection{original:origin.clone(),declared:param.ty.clone(),selected})
        }).collect()
    }
    fn hierarchy_selected_owner(&self,path:&Path,index:&OriginalSyntaxIndex,ty:&crate::java_ir::TypeDecl,
        use_:&OriginalHierarchyTypeUse,units:&[(PathBuf,OriginalTypeUnitRole,&crate::parser::ParsedProgram)]) ->Option<OriginalHierarchySelectedOwner>{
        let id=ty.source_names.as_ref()?.original_declaration.as_ref()?;let names=ty.source_names.as_ref()?;
        let mut matches=self.hierarchy_bindings.iter().filter(|b|b.source==path&&b.relation==use_.relation.spelling()&&b.ordinal==use_.ordinal
            &&utf16_to_original_utf8(&index.unit,b.declaration.0)==Some(id.start)&&utf16_to_original_utf8(&index.unit,b.declaration.1)==Some(id.end)
            &&utf16_to_original_utf8(&index.unit,b.range.0)==Some(use_.original.start)&&utf16_to_original_utf8(&index.unit,b.range.1)==Some(use_.original.end)
            &&b.slice==use_.original.original_slice()&&b.declaring_canonical==names.canonical&&b.declaring_binary==names.binary);
        let b=matches.next()?;if matches.next().is_some()||b.canonical.is_empty()||b.binary.is_empty(){return None;}
        if b.origin=="CLASS" {return Some(OriginalHierarchySelectedOwner::Class{canonical:b.canonical.clone(),binary:b.binary.clone(),module:b.module.clone()});}
        let(target_path,start,end)=b.target.as_ref()?;
        let mut found=Vec::new();
        fn visit<'a>(types:&'a[crate::java_ir::TypeDecl],out:&mut Vec<&'a crate::java_ir::TypeDecl>){for ty in types{out.push(ty);for member in &ty.members{if let crate::java_ir::Member::Type(child)=member{visit(std::slice::from_ref(child),out);}}}}
        for(unit_path,_,unit)in units{
            if unit_path.canonicalize().ok().as_ref()!=Some(target_path){continue;}
            let source=self.sources.get(target_path)?;let a=utf16_to_original_utf8(source,*start)?;let z=utf16_to_original_utf8(source,*end)?;
            let mut candidates=Vec::new();visit(&unit.program.types,&mut candidates);
            for candidate in candidates{
                let Some(n)=candidate.source_names.as_ref()else{continue;};let Some(d)=n.original_declaration.as_ref()else{continue;};
                let kind=match b.kind.as_str(){"CLASS"=>"class_declaration","INTERFACE"=>"interface_declaration","ANNOTATION_TYPE"=>"annotation_type_declaration","ENUM"=>"enum_declaration","RECORD"=>"record_declaration",_=>continue};
                if n.canonical==b.canonical&&n.binary==b.binary&&d.start==a&&d.end==z&&d.kind==kind&&d.unit.as_ref()==source{found.push((n,d));}
            }
        }
        let[(names,declaration)]=found.as_slice()else{return None;};
        Some(OriginalHierarchySelectedOwner::Source{canonical:names.canonical.clone(),binary:names.binary.clone(),declaration:(*declaration).clone()})
    }
    fn collect_hierarchy_headers(&self,path:&Path,index:&OriginalSyntaxIndex,types:&[crate::java_ir::TypeDecl],parents:&mut Vec<OriginalDeclarationId>,
        units:&[(PathBuf,OriginalTypeUnitRole,&crate::parser::ParsedProgram)],out:&mut Vec<OriginalHierarchyHeader>){
        for ty in types{
            let Some(names)=ty.source_names.as_ref()else{continue;};let Some(id)=names.original_declaration.as_ref()else{continue;};
            let selections=index.hierarchy_uses.iter().filter(|u|&u.original.declaration==id).map(|u|
                (u.relation,u.ordinal,u.original.clone(),self.hierarchy_selected_owner(path,index,ty,u,units))).collect::<Vec<_>>();
            let selected_string_super_argument = selections.iter().any(|(relation, ordinal, use_, owner)| {
                if *relation != OriginalHierarchyRelation::Extends || *ordinal != 0
                    || ty.kind != crate::java_ir::TypeKind::Class
                { return false; }
                let (binary, module, origin) = match owner {
                    Some(OriginalHierarchySelectedOwner::Source { binary, .. }) =>
                        (binary, "", "SOURCE"),
                    // This is the finite parent transport used by the stock
                    // ArrayList storage plan. A CLASS of the same leaf name
                    // from a different module does not select that layout.
                    Some(OriginalHierarchySelectedOwner::Class { canonical, binary, module })
                        if canonical == "java.util.ArrayList" && binary == canonical && module == "java.base" =>
                        (binary, module.as_str(), "CLASS"),
                    _ => return false,
                };
                let role = format!("EXTENDS:{}", id.original_name());
                let expected = format!(
                    "DECLARED[{binary};module={module};origin={origin};args=[DECLARED[java.lang.String;module=java.base;origin=CLASS;args=[]]]]"
                );
                let mut candidates = self.bindings.iter().filter(|bind| {
                    bind.source == path && bind.role == role
                        && utf16_to_original_utf8(&index.unit, bind.start_utf16) == Some(use_.start)
                        && utf16_to_original_utf8(&index.unit, bind.end_utf16) == Some(use_.end)
                        && bind.slice == use_.original_slice()
                        && bind.java_declaration == names.binary && bind.binder_kind == "CLASS"
                });
                candidates.next().is_some_and(|row| row.selected_type == expected)
                    && candidates.next().is_none()
            });
            out.push(OriginalHierarchyHeader{names:names.clone(),parents:parents.clone(),kind:ty.kind,parameters:ty.type_params.clone(),bounds:ty.type_param_bounds.clone(),
                modifiers:ty.modifiers.clone(),extends:ty.extends.clone(),implements:ty.implements.clone(),permits:ty.permits.clone(),selections,
                selected_string_super_argument});
            parents.push(id.clone());for member in &ty.members{if let crate::java_ir::Member::Type(child)=member{
                self.collect_hierarchy_headers(path,index,std::slice::from_ref(child),parents,units,out);
            }}parents.pop();
        }
    }
    pub fn type_selection_context(self:&Arc<Self>,units:&[(PathBuf,OriginalTypeUnitRole,&crate::parser::ParsedProgram)])->Result<VerifiedOriginalTypeSelectionContext,String>{
        self.validate_unchanged()?;
        if self.source_request_count!=self.sources.len()||units.len()!=self.sources.len(){return Err("original TYPE source census has duplicate or missing units".into());}
        let mut type_rows: BTreeMap<&Path, Vec<&OwnedBinding>> = BTreeMap::new();
        for row in &self.type_bindings { type_rows.entry(row.source.as_path()).or_default().push(row); }
        let mut formal_rows: BTreeMap<&Path, Vec<&OwnedFormalBinding>> = BTreeMap::new();
        for row in &self.formal_bindings { formal_rows.entry(row.source.as_path()).or_default().push(row); }
        let mut used=std::collections::BTreeSet::new();let mut snapshots=Vec::new();
        for (path,role,unit) in units {
            let path=path.canonicalize().map_err(|e|e.to_string())?;
            if !used.insert(path.clone()){return Err("duplicate original TYPE source unit".into());}
            let source=self.sources.get(&path).ok_or("unknown original TYPE source unit")?;
            let reparsed=if unit.original_syntax.captures_value_origins() {
                crate::parser::parse_java_source_for_jvm(source)
            } else { crate::parser::parse_java_source(source) };
            if !unit.original_syntax.valid_syntax||unit.diagnostics.has_errors()||reparsed.diagnostics.has_errors()||!exact_program_image(&unit.program,&reparsed.program)||unit.original_syntax!=reparsed.original_syntax{
                return Err("original TYPE context requires exact raw parser products".into());
            }
            let mut snapshot=OriginalTypeSelectionUnitSnapshot{path:path.clone(),role:*role,source:source.clone(),program:unit.program.clone(),captures_value_origins:unit.original_syntax.captures_value_origins(),fields:Vec::new(),methods:Vec::new(),constructors:Vec::new(),anonymous:Vec::new(),hierarchy:Vec::new(),local_hierarchy:Vec::new(),hierarchy_anonymous:unit.original_syntax.anonymous_classes.clone(),initializers:Vec::new(),callables:Vec::new()};
            for original in initializer_types::raw_initializer_values(&unit.program) {
                if let Some(selection)=self.join_initializer(&path,&unit.original_syntax,&original) {
                    snapshot.initializers.push(selection);
                }
            }
            snapshot.callables=callable_types::collect(self,&path,&unit.original_syntax,&unit.program);
            let lookup = SourceTypeObservationIndex::new(&path, &unit.original_syntax,
                type_rows.get(path.as_path()).into_iter().flat_map(|rows| rows.iter().copied()),
                formal_rows.get(path.as_path()).into_iter().flat_map(|rows| rows.iter().copied()));
            fn collect(lookup:&SourceTypeObservationIndex<'_>,index:&OriginalSyntaxIndex,ty:&crate::java_ir::TypeDecl,out:&mut OriginalTypeSelectionUnitSnapshot){
                use crate::java_ir::Member;
                for member in &ty.members {match member {
                    Member::Field(field)=>{let selected=field.original_type_use.as_ref().and_then(|origin|lookup.selected_type_use(origin,&field.ty));out.fields.push((field.clone(),selected));},
                    Member::Method(method)=>{let result=index.return_at(method.span).and_then(|origin|lookup.selected_type_use(origin,&method.return_type));let parameters=lookup.selected_formals(method.span,&method.params);let locals=lookup.selected_callable_locals(method.span,method.body.as_ref());out.methods.push(OriginalMethodTypeSelections{original:method.clone(),result,parameters,locals});},
                    Member::Constructor(ctor)=>{let parameters=lookup.selected_formals(ctor.span,&ctor.params);let locals=lookup.selected_callable_locals(ctor.span,ctor.body.as_ref());out.constructors.push(OriginalConstructorTypeSelections{original:ctor.clone(),parameters,locals});},
                    Member::Type(child)=>collect(lookup,index,child,out),
                    Member::InstanceInitializer(_)|Member::Unsupported{..}=>{},
                }}
            }
            for ty in &unit.program.types{collect(&lookup,&unit.original_syntax,ty,&mut snapshot);}
            let mut creations = Vec::new();
            fn find_creations(ty: &crate::java_ir::TypeDecl, out: &mut Vec<crate::java_ir::Expr>) {
                use crate::java_ir::{Expr, Member};
                let mut visit = |value: &Expr| { if matches!(value, Expr::New { body: Some(_), .. }) { out.push(value.clone()); } };
                for member in &ty.members {
                    match member {
                        Member::Field(field) => if let Some(value) = &field.initializer { crate::semantic_analysis::walk_expr(value, &mut visit); },
                        Member::Method(method) => if let Some(body) = &method.body { crate::semantic_analysis::walk_block_exprs(body, &mut visit); },
                        Member::Constructor(ctor) => if let Some(body) = &ctor.body { crate::semantic_analysis::walk_block_exprs(body, &mut visit); },
                        Member::InstanceInitializer(init) => crate::semantic_analysis::walk_block_exprs(init.body(), &mut visit),
                        _ => {},
                    }
                }
                for init in &ty.static_init_blocks { crate::semantic_analysis::walk_block_exprs(&init.block, &mut visit); }
                for member in &ty.members { if let Member::Type(child) = member { find_creations(child, out); } }
            }
            for ty in &unit.program.types { find_creations(ty, &mut creations); }
            for original in creations {
                use crate::java_ir::{Expr, Member};
                let Expr::New { origin, body: Some(members), .. } = &original else { unreachable!() };
                let Some(owner) = origin.anonymous_class() else { continue };
                // Same actual execution, same source and all four original
                // ranges. No independent Equals/Ready capability is consumed.
                let mut attributed = self.anonymous_classes.iter().filter(|entry| entry.source == path
                    && utf16_to_original_utf8(source, entry.new_start_utf16) == Some(owner.construction_start)
                    && utf16_to_original_utf8(source, entry.new_end_utf16) == Some(owner.construction_end)
                    && utf16_to_original_utf8(source, entry.body_start_utf16) == Some(owner.body_start)
                    && utf16_to_original_utf8(source, entry.body_end_utf16) == Some(owner.body_end)
                    && !entry.binary_owner.is_empty());
                if attributed.next().is_none() { continue; }
                if attributed.next().is_some() { return Err("duplicate anonymous TYPE owner observation".into()); }
                if snapshot.anonymous.iter().any(|scope| &scope.owner == owner) { return Err("duplicate original anonymous TYPE scope".into()); }
                let mut scope = OriginalAnonymousTypeSelections { original: original.clone(), owner: owner.clone(), fields: Vec::new(), methods: Vec::new() };
                for member in members {
                    match member {
                        Member::Field(field) => {
                            let selected = field.original_type_use.as_ref().and_then(|id| lookup.selected_type_use(id, &field.ty));
                            scope.fields.push((field.clone(), selected));
                        },
                        Member::Method(method) => {
                            let result = unit.original_syntax.return_at(method.span).and_then(|id| lookup.selected_type_use(id, &method.return_type));
                            let parameters = lookup.selected_formals(method.span, &method.params);
                            let locals = lookup.selected_callable_locals(method.span, method.body.as_ref());
                            scope.methods.push(OriginalMethodTypeSelections { original: method.clone(), result, parameters, locals });
                        },
                        _ => {},
                    }
                }
                snapshot.anonymous.push(scope);
            }
            self.collect_hierarchy_headers(&path,&unit.original_syntax,&unit.program.types,&mut Vec::new(),units,&mut snapshot.hierarchy);
            snapshot.local_hierarchy=local_hierarchy::collect(self,&path,&unit.original_syntax,&unit.program,units);
            snapshots.push(snapshot);
        }
        if used.iter().ne(self.sources.keys()){return Err("original TYPE source census mismatch".into());}
        self.validate_unchanged()?;Ok(VerifiedOriginalTypeSelectionContext{environment:self.clone(),units:snapshots})
    }
}

#[cfg(test)]
mod typed_type_selection_contracts {
    use super::*;
    use crate::java_ir::{JavaType, Member};
    fn method<'a>(program:&'a crate::java_ir::Program,name:&str)->&'a crate::java_ir::MethodDecl {
        let mut selected=program.types[0].members.iter().filter_map(|member|match member{Member::Method(method)if method.name==name=>Some(method),_=>None});
        let value=selected.next().unwrap();assert!(selected.next().is_none());value
    }
    fn array_rank(mut ty:&JavaType)->usize {let mut depth=0;while let JavaType::Array(child)=ty{depth+=1;ty=child;}depth}
    fn selected_array_rank(mut ty:&OriginalJavaTypeSelection)->usize {let mut depth=0;while let OriginalJavaTypeSelection::Array(child)=ty{depth+=1;ty=child;}depth}
    #[test]
    fn original_formal_origins_and_selected_graph_keep_sites_ranks_and_binders() {
        let source="class Origins { Origins(String ctor){} String join(String camelCase, String[] arrays[], String... rest){return camelCase;} void nested(){java.util.function.Consumer<String> fn=(String hidden)->{};} }";
        let parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let join=method(&parsed.program,"join");assert_eq!(join.params.len(),3);
        let index=&parsed.original_syntax;
        let formals=index.formals.iter().filter(|formal|formal.callable==(join.span.start(),join.span.end())).collect::<Vec<_>>();
        assert_eq!(formals.len(),3);
        assert_eq!(formals.iter().map(|formal|formal.original.declaration.raw_name.as_str()).collect::<Vec<_>>(),vec!["camelCase","arrays","rest"]);
        assert_eq!(formals.iter().map(|formal|array_rank(&formal.parameter.ty)).collect::<Vec<_>>(),vec![0,2,1]);
        assert!(formals[2].parameter.is_varargs);
        for (position,formal) in formals.iter().enumerate(){
            assert_eq!(index.parameter_at(join.span,position),Some(&formal.original));
            assert_eq!(&source[formal.original.declaration.start..formal.original.declaration.end],match position{0=>"String camelCase",1=>"String[] arrays[]",_=>"String... rest"});
            assert_eq!(formal.original.role,format!("VARIABLE:{}",formal.original.declaration.raw_name));
        }
        let nested=method(&parsed.program,"nested");assert!(nested.params.is_empty());assert!(index.parameter_at(nested.span,0).is_none(),"a lambda formal is not an outer method formal");
        let string="DECLARED[java.lang.String;module=java.base;origin=CLASS;enclosing=<none>;args=[]]";
        let exact=decode_original_type_selection(string).unwrap();assert!(exact.is_jdk_string());
        for foreign in ["DECLARED[p.String;module=;origin=SOURCE;enclosing=<none>;args=[]]","DECLARED[java.lang.String;module=other;origin=CLASS;enclosing=<none>;args=[]]","TYPEVAR[Origins#shadow(java.lang.String[])java.lang.Object:String]"] {
            assert!(!decode_original_type_selection(foreign).unwrap().is_jdk_string());
        }
        let arrays=decode_original_type_selection(&format!("ARRAY[ARRAY[{string}]]")).unwrap();assert_eq!(selected_array_rank(&arrays),2);
        assert!(selected_type_matches_declared_shape(&join.params[1].ty,&arrays));
        assert!(!selected_type_matches_declared_shape(&join.params[0].ty,&arrays));
        assert!(!selected_type_matches_declared_shape(&join.params[2].ty,&exact),"semantic array rank cannot be borrowed from base spelling");
        let nested_graph=format!("DECLARED[java.util.List;module=java.base;origin=CLASS;enclosing=<none>;args=[WILDCARD[extends=ARRAY[{string}],super=<none>]]]");
        assert!(decode_original_type_selection(&nested_graph).is_some());
        for malformed in [format!("{string}garbage"),"ERROR[p.String]".into(),"DECLARED[java.lang.String;module=java.base;origin=FAKE;enclosing=<none>;args=[]]".into()] {assert!(decode_original_type_selection(&malformed).is_none());}
        let enclosing=decode_original_type_selection(&format!("DECLARED[p.Outer$Inner;module=;origin=SOURCE;enclosing=DECLARED[p.Outer;module=;origin=SOURCE;enclosing=<none>;args=[{string}]];args=[]]")).unwrap();
        assert!(!selected_type_matches_declared_shape(&JavaType::Named{name:"p.Outer.Inner".into(),args:vec![]},&enclosing),"unrepresented enclosing generic args do not acquire authority");
    }
    #[test]
    fn owned_type_context_requires_exact_census_and_original_slots() {
        let root=std::env::temp_dir().join(format!("java2rust-owned-type-selection-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("p")).unwrap();
        let text="// 😀 original UTF16 boundary\nimport p.*; class Client { String field; java.lang.String[][] qualified; java.util.List<? extends String[]> generic; String join(String camelCase,String[] arrays[],String... rest){return camelCase;} <String> String shadow(String value){return value;} String overload(String value){return value;} String[] overload(String[] value){return value;} Client(String value){} void nested(){java.util.function.Consumer<String> fn=(String hidden)->{};} }";
        let source_texts=[text,"package p; public class Other {}","package p;","package p;"];
        let paths=[root.join("Client.java"),root.join("p/Other.java"),root.join("p/EmptyA.java"),root.join("p/EmptyB.java")];
        for(path,text)in paths.iter().zip(source_texts){std::fs::write(path,text).unwrap();}
        let parsed=source_texts.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
        let roles=[OriginalTypeUnitRole::Primary,OriginalTypeUnitRole::Summary,OriginalTypeUnitRole::Context,OriginalTypeUnitRole::Context];
        let request=OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:paths.to_vec(),encoding:OriginalEncoding::Utf8,workspace:root.join("analysis")};
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&request).unwrap());
        let units=paths.iter().zip(&parsed).zip(roles).map(|((path,parsed),role)|(path.clone(),role,parsed)).collect::<Vec<_>>();
        let context=environment.type_selection_context(&units).unwrap();
        let inputs=paths.iter().zip(&parsed).zip(source_texts).zip(roles).map(|(((path,parsed),source),role)|OriginalTypeSelectionInput{path:Some(path.as_path()),role,source,program:&parsed.program}).collect::<Vec<_>>();
        let census=context.validate_raw_units(&inputs).unwrap();let unit=census.unit(0).unwrap();
        let join=method(&parsed[0].program,"join");assert!(unit.method_return(join).unwrap().selected().is_jdk_string());
        for(position,rank)in [(0,0),(1,2),(2,1)] {
            let proof=unit.method_parameter(join,position).expect("full original formal span has its own semantic type");
            assert_eq!(selected_array_rank(proof.selected()),rank);assert_eq!(array_rank(proof.declared_type()),rank);
            assert_eq!(proof.original().declaration.raw_name,["camelCase","arrays","rest"][position]);
            assert_eq!(join.params[position].source_name,["camel_case","arrays","rest"][position]);
        }
        let shadow=method(&parsed[0].program,"shadow");assert!(matches!(unit.method_return(shadow).unwrap().selected(),OriginalJavaTypeSelection::TypeVariable{..}));
        assert!(!unit.method_parameter(shadow,0).unwrap().selected().is_jdk_string());
        let fields=parsed[0].program.types[0].members.iter().filter_map(|member|if let Member::Field(field)=member{Some(field)}else{None}).collect::<Vec<_>>();
        assert!(unit.field(fields[0]).unwrap().selected().is_jdk_string());assert_eq!(selected_array_rank(unit.field(fields[1]).unwrap().selected()),2);
        assert!(!unit.field(fields[2]).unwrap().selected().is_jdk_string(),"nested String is not a whole List receipt");
        let overloads=parsed[0].program.types[0].members.iter().filter_map(|member|match member{Member::Method(method)if method.name=="overload"=>Some(method),_=>None}).collect::<Vec<_>>();assert_eq!(overloads.len(),2);
        assert_ne!(unit.method_parameter(overloads[0],0).unwrap().original(),unit.method_parameter(overloads[1],0).unwrap().original());
        let mut forged=(*overloads[0]).clone();forged.span=overloads[1].span;assert!(unit.method_parameter(&forged,0).is_none());
        let mut reordered=(*join).clone();reordered.params.swap(0,1);assert!(unit.method_parameter(&reordered,0).is_none());
        let ctor=parsed[0].program.types[0].members.iter().find_map(|member|if let Member::Constructor(ctor)=member{Some(ctor)}else{None}).unwrap();assert!(unit.constructor_parameter(ctor,0).unwrap().selected().is_jdk_string());
        assert!(unit.method_parameter(method(&parsed[0].program,"nested"),0).is_none());
        let make_input=|index:usize,role,pathless|OriginalTypeSelectionInput{path:if pathless{None}else{Some(paths[index].as_path())},role,source:source_texts[index],program:&parsed[index].program};
        assert!(context.validate_raw_units(&[make_input(0,roles[0],false),make_input(1,roles[1],false),make_input(2,roles[2],true),make_input(3,roles[3],true)]).is_err(),"equal text needs explicit original path association");
        assert!(context.validate_raw_units(&[make_input(0,OriginalTypeUnitRole::Context,false),make_input(1,roles[1],false),make_input(2,roles[2],false),make_input(3,roles[3],false)]).is_err());
        assert!(context.validate_raw_units(&[make_input(0,roles[0],false),make_input(0,roles[0],false),make_input(2,roles[2],false),make_input(3,roles[3],false)]).is_err());
        let mut changed=parsed[1].program.clone();changed.package=Some("foreign".into());
        assert!(context.validate_raw_units(&[make_input(0,roles[0],false),OriginalTypeSelectionInput{path:Some(paths[1].as_path()),role:roles[1],source:source_texts[1],program:&changed},make_input(2,roles[2],false),make_input(3,roles[3],false)]).is_err(),"one stale peer invalidates the complete census");
        let mut duplicated=environment.as_ref().clone();let duplicate=duplicated.formal_bindings.iter().find(|binding|binding.raw_name=="camelCase").unwrap().clone();duplicated.formal_bindings.push(duplicate);
        let duplicate_context=Arc::new(duplicated).type_selection_context(&units).unwrap();let duplicate_census=duplicate_context.validate_raw_units(&inputs).unwrap();assert!(duplicate_census.unit(0).unwrap().method_parameter(join,0).is_none(),"duplicate actual observation is not first-match authority");
        let mut foreign_facts=crate::facts::FactSet::default();let compatible=environment.raw_collection_context(&paths.iter().zip(&parsed).map(|(path,parsed)|(path.clone(),parsed)).collect::<Vec<_>>()).unwrap();foreign_facts.original_raw_collection_context=Some(compatible);assert!(context.validate_companion_contexts(&foreign_facts).is_ok());
        let mut different=environment.as_ref().clone();different.execution=OwnedAnalysisExecution(Arc::new(()));let other=Arc::new(different).raw_collection_context(&paths.iter().zip(&parsed).map(|(path,parsed)|(path.clone(),parsed)).collect::<Vec<_>>()).unwrap();foreign_facts.original_raw_collection_context=Some(other);assert!(context.validate_companion_contexts(&foreign_facts).is_err());
        std::fs::write(&paths[1],"package p; public class Changed {} ").unwrap();assert!(context.validate_raw_units(&inputs).is_err(),"live source/JDK/helper freshness remains mandatory");
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod annotation_original_owner_contracts {
    use super::*;
    use crate::java_ir::{JavaType, Member, TypeDecl, TypeKind};

    fn nested<'a>(owner: &'a TypeDecl, name: &str) -> &'a TypeDecl {
        let mut candidates = owner.members.iter().filter_map(|member| match member {
            Member::Type(value) if value.name == name => Some(value),
            _ => None,
        });
        let value = candidates.next().unwrap();
        assert!(candidates.next().is_none());
        value
    }

    fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a crate::java_ir::MethodDecl {
        let mut candidates = owner.members.iter().filter_map(|member| match member {
            Member::Method(value) if value.name == name => Some(value),
            _ => None,
        });
        let value = candidates.next().unwrap();
        assert!(candidates.next().is_none());
        value
    }

    #[test]
    fn annotation_owners_keep_exact_original_kind_span_and_nested_namespace() {
        for name in ["DiffExclude", "EqualsExclude", "HashCodeExclude", "ToStringExclude", "ToStringSummary"] {
            let source = format!("package p; @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME) @java.lang.annotation.Target(java.lang.annotation.ElementType.FIELD) public @interface {name} {{}}");
            let parsed = crate::parser::parse_java_source(&source);
            assert!(!parsed.diagnostics.has_errors());
            let declaration = &parsed.program.types[0];
            assert_eq!(declaration.kind, TypeKind::Interface);
            let origin = declaration.source_names.as_ref().unwrap().original_declaration.as_ref().unwrap();
            assert_eq!(origin.kind, "annotation_type_declaration");
            assert_eq!(origin.raw_name, name);
            assert_eq!((origin.start, origin.end), (declaration.span.start(), declaration.span.end()));
            assert_eq!(&origin.unit[origin.start..origin.end], &source[declaration.span.start()..declaration.span.end()]);
            assert!(crate::instantiated_native_ancestry::OriginalTypeNameScopes::from_original_units(&[&parsed.program]).is_ok());
        }
        let source = "package p; class Outer { @interface Mark {} } @interface Mark {} interface Plain {}";
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let inner = nested(&parsed.program.types[0], "Mark");
        let outer = &parsed.program.types[1];
        let inner_names = inner.source_names.as_ref().unwrap();
        let outer_names = outer.source_names.as_ref().unwrap();
        assert_eq!(inner_names.binary, "p.Outer$Mark");
        assert_eq!(outer_names.binary, "p.Mark");
        assert_ne!(inner_names.original_declaration, outer_names.original_declaration);
        assert!(inner_names.original_declaration.as_ref().unwrap().lexical_owners.iter().any(|name| name.starts_with("class_declaration:Outer@")));
        assert!(crate::instantiated_native_ancestry::OriginalTypeNameScopes::from_original_units(&[&parsed.program]).is_ok());
        let mut forged = parsed.program.clone();
        let plain_origin = forged.types[2].source_names.as_ref().unwrap().original_declaration.clone();
        forged.types[1].source_names.as_mut().unwrap().original_declaration = plain_origin;
        assert!(crate::instantiated_native_ancestry::OriginalTypeNameScopes::from_original_units(&[&forged]).is_err(), "TypeKind::Interface cannot exchange annotation and ordinary-interface syntax identity");
        let mut renamed = parsed.program.clone();
        renamed.types[1].name = "Changed".into();
        assert!(crate::instantiated_native_ancestry::OriginalTypeNameScopes::from_original_units(&[&renamed]).is_err());
    }

    #[test]
    fn annotation_member_type_receipts_use_original_elements_constants_and_current_census() {
        let root = std::env::temp_dir().join(format!("java2rust-annotation-original-types-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();
        let source = "// 😀 exact UTF16 origin\npackage p; @interface Top { String[] values() default {}; String TEXT = \"value\"; int count() default 1; } class Outer { @interface Nested { String value() default \"ok\"; } }";
        let path = root.join("Annotations.java");
        std::fs::write(&path, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let top = &parsed.program.types[0];
        let values = method(top, "values");
        let index = &parsed.original_syntax;
        let origin = index.return_at(values.span).unwrap();
        assert_eq!(origin.declaration.kind, "annotation_type_element_declaration");
        assert_eq!(origin.declaration.raw_name, "values");
        assert_eq!(origin.role, "RETURN:values");
        assert_eq!(&source[origin.start..origin.end], "String[]");
        assert_eq!(origin.declaration.enclosing_callable, Some((values.span.start(), values.span.end())));
        let named = index.named_declaration_at(values.span, "annotation_type_element_declaration").unwrap();
        assert_eq!((named.start, named.end, named.kind.as_str(), named.raw_name.as_str()), (origin.declaration.start, origin.declaration.end, origin.declaration.kind.as_str(), origin.declaration.raw_name.as_str()));
        assert_eq!(named.lexical_owners, origin.declaration.lexical_owners);
        assert!(index.named_declaration_at(values.span, "method_declaration").is_none());
        assert!(matches!(values.return_type, JavaType::Array(_)));
        let constant = top.members.iter().find_map(|member| match member { Member::Field(value) => Some(value), _ => None }).unwrap();
        let constant_origin = constant.original_type_use.as_ref().unwrap();
        assert_eq!(constant_origin.role, "VARIABLE:TEXT");
        assert_eq!(&source[constant_origin.start..constant_origin.end], "String");
        let request = OwnedOriginalAnalysisRequest { jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis") };
        let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&request).unwrap());
        let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
        let inputs = [OriginalTypeSelectionInput { path: Some(&path), role: OriginalTypeUnitRole::Primary, source, program: &parsed.program }];
        let census = context.validate_raw_units(&inputs).unwrap();
        let unit = census.unit(0).unwrap();
        let selected = unit.method_return(values).unwrap();
        assert!(matches!(selected.selected(), OriginalJavaTypeSelection::Array(child) if child.is_jdk_string()));
        assert_eq!(selected.original(), origin);
        assert!(unit.field(constant).unwrap().selected().is_jdk_string());
        let inner = nested(&parsed.program.types[1], "Nested");
        let inner_method = method(inner, "value");
        assert!(unit.method_return(inner_method).unwrap().selected().is_jdk_string());
        assert_ne!(index.return_at(inner_method.span).unwrap().declaration.lexical_owners, origin.declaration.lexical_owners);
        let mut wrong_span = values.clone();
        wrong_span.span = inner_method.span;
        assert!(unit.method_return(&wrong_span).is_none());
        let mut wrong_rank = values.clone();
        wrong_rank.return_type = JavaType::String;
        assert!(unit.method_return(&wrong_rank).is_none());
        let mut wrong_field = constant.clone();
        wrong_field.ty = JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
        assert!(unit.field(&wrong_field).is_none());
        let mut changed_program = parsed.program.clone();
        changed_program.types[0].name = "Changed".into();
        assert!(context.validate_raw_units(&[OriginalTypeSelectionInput { path: Some(&path), role: OriginalTypeUnitRole::Primary, source, program: &changed_program }]).is_err());
        std::fs::write(&path, source.replace("default {}", "default {\"changed\"}")).unwrap();
        assert!(context.validate_raw_units(&inputs).is_err(), "annotation defaults remain exact source-census bytes, without claiming runtime default semantics");
        std::fs::remove_dir_all(root).unwrap();
    }
}


#[cfg(test)]
mod original_hierarchy_owner_contracts {
    use super::*;
    use crate::instantiated_native_ancestry::{BoundHierarchy,BoundOwner,BoundType,BinderId,BinderOwner};
    #[test]
    fn written_hierarchy_slots_keep_relation_ordinal_raw_unicode_and_argument_shape() {
        let source="/* 😀 */ interface First<T> {} interface Second<T> {} interface Child<T> extends First<T>, Second<T[]> {} abstract class Owner<T> implements Child<T> {}";
        let parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let uses=&parsed.original_syntax.hierarchy_uses;
        assert_eq!(uses.len(),3);
        assert_eq!(uses.iter().map(|u|(u.relation,u.ordinal,u.original.original_slice())).collect::<Vec<_>>(),vec![
            (OriginalHierarchyRelation::Extends,0,"First<T>"),
            (OriginalHierarchyRelation::Extends,1,"Second<T[]>"),
            (OriginalHierarchyRelation::Implements,0,"Child<T>")]);
        assert!(parsed.original_syntax.type_uses().is_empty(),"parent authority must not enter field/formal/body lookup");
        for use_ in uses { assert_eq!(utf16_to_original_utf8(source,source[..use_.original.start].encode_utf16().count()),Some(use_.original.start)); }
    }
    #[test]
    fn owned_parent_selection_does_not_close_ambiguous_external_or_enclosing_generic_hierarchies() {
        let root=std::env::temp_dir().join(format!("java2rust-hierarchy-negative-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("p")).unwrap();std::fs::create_dir_all(root.join("q")).unwrap();
        let sources=[
            "package p; import java.io.Serializable; public interface Open extends Serializable {}",
            "package p; public class Outer<T> { public class Inner {} }",
            "package q; public interface Other {}",
            "import p.*; import q.*; import java.io.Serializable; import java.util.*; abstract class OpenChild implements Open {} class ExternalChild implements java.io.Serializable {} class Nested<T> extends Outer<T>.Inner { Nested(Outer<T> outer) { outer.super(); } } class Host implements Serializable { class Inner implements Other {} }"];
        let paths=[root.join("p/Open.java"),root.join("p/Outer.java"),root.join("q/Other.java"),root.join("Cases.java")];
        for(path,source)in paths.iter().zip(&sources){std::fs::write(path,source).unwrap();}
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:paths.to_vec(),encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
        let parsed=sources.iter().map(|s|crate::parser::parse_java_source(s)).collect::<Vec<_>>();
        let units=paths.iter().zip(&parsed).map(|(path,unit)|(path.clone(),OriginalTypeUnitRole::Primary,unit)).collect::<Vec<_>>();
        let context=environment.type_selection_context(&units).unwrap();
        let inputs=paths.iter().zip(&sources).zip(&parsed).map(|((path,source),unit)|OriginalTypeSelectionInput{path:Some(path.as_path()),role:OriginalTypeUnitRole::Primary,source,program:&unit.program}).collect::<Vec<_>>();
        let raw=context.validate_raw_units(&inputs).unwrap().hierarchy_owners();
        let prepared_inputs=parsed.iter().zip(&sources).map(|(unit,source)|(&unit.program,*source,OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
        let prepared=raw.prepare(&prepared_inputs).unwrap();
        let refs=parsed.iter().map(|u|&u.program).collect::<Vec<_>>();
        let (hierarchy,errors)=BoundHierarchy::bind_original_units_partial_with_owner_scope(&refs,Some(&prepared));
        // Prove the negative preconditions rather than accepting a decline
        // before the new receipt-backed branch is exercised.
        assert!(hierarchy.source_template("p.Open").is_ok());
        assert!(hierarchy.source_template("Host").is_ok());
        assert!(!hierarchy.original_member_type_scope_complete(&parsed[0].program,"p.Open"));
        assert!(!hierarchy.original_member_type_scope_complete(&parsed[3].program,"Host"));
        let(_,legacy_errors)=BoundHierarchy::bind_original_units_partial(&refs);
        assert!(legacy_errors.iter().any(|(owner,_)|owner=="ExternalChild"));
        let external=&parsed[3].program.types[1];
        let external_written=crate::parser::parse_hierarchy_type(external.implements[0].as_str());
        assert!(matches!(prepared.selected_owner(&parsed[3].program,external,OriginalHierarchyRelation::Implements,0,&external_written),
            Some(OriginalHierarchySelectedOwner::Class{canonical,module,..})if canonical=="java.io.Serializable"&&module=="java.base"));
        assert!(errors.iter().any(|(owner,_)|owner=="OpenChild"),"a selected source name cannot certify its unknown external parent: {errors:?}");
        assert!(errors.iter().any(|(owner,_)|owner=="ExternalChild"),"a classpath owner alone cannot certify an external hierarchy: {errors:?}");
        assert!(errors.iter().any(|(owner,_)|owner=="Host.Inner"),"new owner proof cannot close an enclosing unknown inherited namespace: {errors:?}");
        assert!(hierarchy.source_template("OpenChild").is_err());
        assert!(hierarchy.source_template("ExternalChild").is_err());
        // A parameterized enclosing instance is not expressible in this owner-
        // only AST contract; the helper must not erase Outer<T> to admit it.
        let nested=&parsed[3].program.types[2];
        let written=crate::parser::parse_hierarchy_type(nested.extends.as_deref().unwrap());
        assert!(prepared.selected_owner(&parsed[3].program,nested,OriginalHierarchyRelation::Extends,0,&written).is_none());
        // Genuine multiple-source ambiguity fails the owned compiler step, not
        // a source-leaf or single-known-candidate heuristic.
        std::fs::write(root.join("q/Open.java"),"package q; public interface Open {}").unwrap();
        let mut ambiguous_paths=paths.to_vec();ambiguous_paths.push(root.join("q/Open.java"));
        assert!(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:ambiguous_paths,encoding:OriginalEncoding::Utf8,workspace:root.join("ambiguous")}).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn owned_hierarchy_owner_transport_is_exact_and_preserves_source_binder_arguments() {
        let root=std::env::temp_dir().join(format!("java2rust-hierarchy-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("p")).unwrap();std::fs::create_dir_all(root.join("q")).unwrap();
        let sources=[
            "package p; public interface Parent<T> extends java.util.Spliterator<T> {}",
            "package p; public interface Marker {}",
            "package q; public interface Other {}",
            "/* 😀 */ import p.*; import q.*; abstract class Owner<T> implements Parent<T> {} class State implements Marker {}"];
        let paths=[root.join("p/Parent.java"),root.join("p/Marker.java"),root.join("q/Other.java"),root.join("Owner.java")];
        for(path,source)in paths.iter().zip(&sources){std::fs::write(path,source).unwrap();}
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:paths.to_vec(),encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
        let parsed=sources.iter().map(|s|crate::parser::parse_java_source(s)).collect::<Vec<_>>();
        assert!(parsed.iter().all(|p|!p.diagnostics.has_errors()));
        let units=paths.iter().zip(&parsed).map(|(p,u)|(p.clone(),OriginalTypeUnitRole::Primary,u)).collect::<Vec<_>>();
        let context=environment.type_selection_context(&units).unwrap();
        let inputs=paths.iter().zip(sources.iter()).zip(&parsed).map(|((p,s),u)|OriginalTypeSelectionInput{path:Some(p.as_path()),role:OriginalTypeUnitRole::Primary,source:s,program:&u.program}).collect::<Vec<_>>();
        let census=context.validate_raw_units(&inputs).unwrap();let raw=census.hierarchy_owners();
        let prepared_inputs=parsed.iter().zip(&sources).map(|(p,s)|(&p.program,*s,OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
        let prepared=raw.prepare(&prepared_inputs).unwrap();
        let refs=parsed.iter().map(|u|&u.program).collect::<Vec<_>>();
        let(_,old_errors)=BoundHierarchy::bind_original_units_partial(&refs);
        assert!(old_errors.iter().any(|(owner,_)|owner=="Owner"));
        assert!(old_errors.iter().any(|(owner,_)|owner=="State"));
        let(hierarchy,errors)=BoundHierarchy::bind_original_units_partial_with_owner_scope(&refs,Some(&prepared));
        assert!(errors.is_empty(),"{errors:?}");
        let expected_argument=BoundType::Binder(BinderId{owner:BinderOwner::Type("Owner".into()),index:0});
        assert_eq!(hierarchy.original_parent_binding(&parsed[3].program,"Owner",0).unwrap(),BoundType::Named{owner:BoundOwner::Source("p.Parent".into()),args:vec![expected_argument.clone()]});
        let native=hierarchy.instantiated_native_parents(hierarchy.source_template("Owner").unwrap()).unwrap();
        assert_eq!(native.len(),1);assert_eq!(native[0].item,Some(expected_argument));
        assert!(hierarchy.instantiated_native_parents(hierarchy.source_template("State").unwrap()).unwrap().is_empty());
        let owner=&parsed[3].program.types[0];let written=crate::parser::parse_hierarchy_type("Parent<T>");
        assert!(matches!(prepared.selected_owner(&parsed[3].program,owner,OriginalHierarchyRelation::Implements,0,&written),Some(OriginalHierarchySelectedOwner::Source{canonical,..})if canonical=="p.Parent"));
        assert!(prepared.selected_owner(&parsed[3].program,owner,OriginalHierarchyRelation::Extends,0,&written).is_none());
        assert!(prepared.selected_owner(&parsed[3].program,owner,OriginalHierarchyRelation::Implements,1,&written).is_none());
        assert!(prepared.selected_owner(&parsed[3].program,owner,OriginalHierarchyRelation::Implements,0,&crate::parser::parse_hierarchy_type("Parent<T[]>")).is_none());
        // Exercise the actual producer-owned transport, rather than minting
        // authority from a post-prepare raw snapshot.
        let identities=paths.iter().map(|path|(Some(path.as_path()),OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
        let mut current=parsed.iter().map(|unit|unit.program.clone()).collect::<Vec<_>>();
        let receipt={let mut products=current.iter_mut().zip(&sources).map(|(unit,source)|(unit,*source)).collect::<Vec<_>>();
            crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut products,
                Some(crate::original_string_type_binding::OriginalTypeContextBinding{context:&context,units:&identities})).unwrap()};
        for(unit,source)in current.iter_mut().zip(&sources){crate::prepare_program_after_parse(unit,source);}
        {let mut products=current.iter_mut().collect::<Vec<_>>();crate::qualify_duplicate_program_type_names(&mut products);
            let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut products);for unit in &mut products{binders.normalize(unit);}
            crate::resolve::normalize_native_optional_units(&mut products);}
        let transported_inputs=current.iter().zip(&sources).map(|(unit,source)|(unit,*source,OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
        assert!(receipt.hierarchy_owner_scope(&transported_inputs).is_some());
        let mut namespace=crate::java_ir::Program::default();for unit in &current{crate::merge_program_context(&mut namespace,unit.clone());}
        let current_refs=current.iter().collect::<Vec<_>>();
        let sealed=receipt.seal_prepared(&namespace,&current_refs,crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
        let sealed_scope=sealed.hierarchy_owner_scope().expect("same raw lease must survive the controlled real producer path");
        assert!(BoundHierarchy::bind_original_units_partial_with_owner_scope(&current_refs,Some(&sealed_scope)).1.is_empty());
        let mut wrong_role=prepared_inputs.clone();wrong_role[3].2=OriginalTypeUnitRole::Summary;assert!(raw.prepare(&wrong_role).is_err());
        assert!(raw.prepare(&prepared_inputs[..3]).is_err());
        let mut reordered=prepared_inputs.clone();reordered.swap(0,1);assert!(raw.prepare(&reordered).is_err());
        let mut changed=parsed[3].program.clone();changed.types[0].implements[0]="Parent<T[]>".into();
        let mut stale=prepared_inputs.clone();stale[3].0=&changed;assert!(raw.prepare(&stale).is_err());
        assert!(prepared.selected_owner(&changed,&changed.types[0],OriginalHierarchyRelation::Implements,0,&written).is_none());
        assert!(hierarchy.original_parent_binding(&changed,"Owner",0).is_err());
        let mut binder_shadow=parsed[3].program.clone();binder_shadow.types[0].type_params[0]="Parent".into();
        let mut shadow_inputs=prepared_inputs.clone();shadow_inputs[3].0=&binder_shadow;assert!(raw.prepare(&shadow_inputs).is_err());
        let mut duplicate=prepared_inputs.clone();duplicate.push(prepared_inputs[3]);assert!(raw.prepare(&duplicate).is_err());
        // A duplicate actual observation is not selected by iteration order.
        let mut repeated=(*environment).clone();let row=repeated.hierarchy_bindings.iter().find(|b|b.declaring_canonical=="Owner").unwrap().clone();repeated.hierarchy_bindings.push(row);
        let repeated=Arc::new(repeated).type_selection_context(&units).unwrap();
        let repeated_raw=repeated.validate_raw_units(&inputs).unwrap().hierarchy_owners();
        let repeated_prepared=repeated_raw.prepare(&prepared_inputs).unwrap();
        assert!(repeated_prepared.selected_owner(&parsed[3].program,owner,OriginalHierarchyRelation::Implements,0,&written).is_none());
        assert!(BoundHierarchy::bind_original_units_partial_with_owner_scope(&refs,Some(&repeated_prepared)).1.iter().any(|(owner,_)|owner=="Owner"));
        std::fs::write(&paths[3],sources[3].replace("Parent<T>","Parent<T[]>" )).unwrap();
        assert!(raw.prepare(&prepared_inputs).is_err(),"unchanged in-memory headers cannot outlive changed owned inputs");
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod mixed_source_receipt_contracts {
    use super::*;
    fn encoded(value: &str) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in value.as_bytes().chunks(3) {
            let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
            out.push(ALPHABET[((n >> 18) & 63) as usize] as char);
            out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
            out.push(if chunk.len() > 1 { ALPHABET[((n >> 6) & 63) as usize] as char } else { '=' });
            out.push(if chunk.len() > 2 { ALPHABET[(n & 63) as usize] as char } else { '=' });
        }
        out
    }
    fn receipt(kind: &str, fields: &[&str]) -> String {
        std::iter::once(kind.to_owned()).chain(fields.iter().map(|field| encoded(field))).collect::<Vec<_>>().join("\t")
    }
    #[test]
    fn source_v2_census_rejects_forged_missing_duplicate_and_mixed_receipts() {
        let expected = BTreeMap::from([
            (PathBuf::from("/input/A.java"), ("raw-a".into(), "text-a".into(), "UTF-8".into())),
            (PathBuf::from("/input/B.java"), ("raw-b".into(), "text-b".into(), "ISO-8859-1".into())),
        ]);
        let a = receipt("SOURCEv2", &["file:///input/A.java", "raw-a", "text-a", "UTF-8"]);
        let b = receipt("SOURCEv2", &["file:///input/B.java", "raw-b", "text-b", "ISO-8859-1"]);
        let dep = receipt("DEPENDENCY", &["java.lang.Object", "jrt:/java.base/java/lang/Object.class", "digest"]);
        let summary = receipt("SUMMARY", &["2", "1", "0"]);
        let valid = [&a, &b, &dep, &summary].map(String::as_str).join("\n");
        assert!(validate_source_v2_observations(&valid, &expected).is_ok());
        let mut invalid = vec![
            [&a, &dep, &summary].map(String::as_str).join("\n"),
            [&a, &a, &b, &dep, &summary].map(String::as_str).join("\n"),
            [&a, &b, &dep].map(String::as_str).join("\n"),
            format!("{valid}\n{summary}"),
            format!("{valid}\n{dep}"),
            valid.replacen("SOURCEv2", "SOURCE", 1),
            valid.replacen("VVRGLTg=", "VVRGLTg=!garbage", 1),
            format!("{}\n{}\n{}\n{}\n{}", a, b, receipt("SOURCEv3", &["unlisted"]), dep, summary),
            format!("{}\n{}\n{}\n{}\n{}", a, b, receipt("SUMMARYv2", &["2", "1", "0"]), dep, summary),
            format!("{}\n{}\n{}", a, b, receipt("SUMMARY", &["2", "0", "1"])),
            format!("{}\n{}\n{}", a, b, receipt("SUMMARY", &["2", "1", "0"])),
            format!("{}\n{}\n{}\n{}", a, b, receipt("DIAGNOSTIC", &["ERROR", "code", "message"]), receipt("SUMMARY", &["2", "0", "0"])),
        ];
        for fields in [
            ["file:///input/A.java", "changed", "text-a", "UTF-8"],
            ["file:///input/A.java", "raw-a", "changed", "UTF-8"],
            ["file:///input/A.java", "raw-a", "text-a", "ISO-8859-1"],
            ["file:///input/C.java", "raw-a", "text-a", "UTF-8"],
            ["file:///input/%41.java", "raw-a", "text-a", "UTF-8"],
        ] {
            invalid.push([receipt("SOURCEv2", &fields), b.clone(), dep.clone(), summary.clone()].join("\n"));
        }
        for observations in invalid {
            assert!(validate_source_v2_observations(&observations, &expected).is_err(), "{observations}");
        }
    }
}

#[cfg(test)]
mod source_type_observation_index_contracts {
    use super::*;
    use crate::java_ir::Member;
    const SOURCE: &str = "// 😀 é \\u0061 raw escape\r\nclass Query { String field; String echo(String value, String... rest){return value;} }";
    const STRING: &str = "DECLARED[java.lang.String;module=java.base;origin=CLASS;enclosing=<none>;args=[]]";
    fn environment(path: &Path, types: Vec<OwnedBinding>, formals: Vec<OwnedFormalBinding>) -> VerifiedOriginalEnvironment {
        // Query-only test data. No owned execution/context is minted or used.
        VerifiedOriginalEnvironment {
            source_constants:None,constructor_edges: Vec::new(),constructor_argument_adaptations:None,executable_edges:Vec::new(),executable_type_rows:Vec::new(),invocation_adaptations:Vec::new(),field_selections:Vec::new(),conditional_selections:Vec::new(),
            result_uses: None,functional_selections:None,catch_selections:None,type_operations:None,iterations:None,
            execution: OwnedAnalysisExecution(Arc::new(())), encoding: OwnedEncodingPolicy::UniformV1(OriginalEncoding::Utf8),
            source_plan: None, observations: String::new(), input_bytes: BTreeMap::new(),
            sources: BTreeMap::from([(path.to_path_buf(), SOURCE.into())]), source_request_count: 1,
            bindings: vec![], type_bindings: types, formal_bindings: formals, hierarchy_bindings: vec![],
            object_equals: vec![], object_hash: vec![], anonymous_classes: vec![], initializer_scopes: vec![], initializer_types: vec![], initializer_binders:vec![],callable_scopes:vec![],callable_types:vec![],callable_binders:vec![],
        }
    }
    fn utf16(offset: usize) -> usize { SOURCE[..offset].encode_utf16().count() }
    fn type_row(path: &Path, origin: &OriginalTypeUseId) -> OwnedBinding {
        OwnedBinding { source: path.to_path_buf(), role: origin.role.clone(), start_utf16: utf16(origin.start),
            end_utf16: utf16(origin.end), slice: origin.original_slice().into(), selected_type: STRING.into(),
            java_declaration: "Query#field".into(), binder_kind: "CLASS".into() }
    }
    fn formal_rows(path: &Path, index: &OriginalSyntaxIndex) -> Vec<OwnedFormalBinding> {
        index.formals.iter().map(|formal| OwnedFormalBinding {
            source: path.to_path_buf(), callable: (utf16(formal.callable.0), utf16(formal.callable.1)),
            declaration: (utf16(formal.original.declaration.start), utf16(formal.original.declaration.end)),
            slice: SOURCE[formal.original.declaration.start..formal.original.declaration.end].into(),
            raw_name: formal.original.declaration.raw_name.clone(),
            selected_type: if formal.parameter.is_varargs { format!("ARRAY[{STRING}]") } else { STRING.into() },
            java_declaration: "Query#echo".into(), binder_kind: "PARAMETER".into(),
        }).collect()
    }
    #[test]
    fn utf16_boundary_index_matches_legacy_for_every_scalar_surrogate_and_invalid_offset() {
        for source in ["", "ascii", "😀é\r\n\\uu0061𝄞", SOURCE] {
            let index = OriginalUtf16BoundaryIndex::new(source);
            for offset in 0..=source.encode_utf16().count() + 3 {
                assert_eq!(index.byte(offset), utf16_to_original_utf8(source, offset), "{source:?}/{offset}");
            }
            assert_eq!(index.byte(usize::MAX), None);
        }
    }
    #[test]
    fn indexed_type_rows_preserve_legacy_slice_role_source_range_and_duplicate_law() {
        let parsed = crate::parser::parse_java_source(SOURCE); assert!(!parsed.diagnostics.has_errors());
        let field = parsed.program.types[0].members.iter().find_map(|m| match m { Member::Field(f) => Some(f), _ => None }).unwrap();
        let origin = field.original_type_use.as_ref().unwrap(); let path = Path::new("/query/Query.java");
        let valid = type_row(path, origin); let mut cases = vec![vec![], vec![valid.clone()], vec![valid.clone(), valid.clone()]];
        for kind in 0..8 {
            let mut row = valid.clone();
            match kind {
                0 => row.source = "/foreign/Query.java".into(), 1 => row.role = "RETURN:foreign".into(),
                2 => row.start_utf16 = SOURCE[..SOURCE.find('😀').unwrap()].encode_utf16().count() + 1,
                3 => row.end_utf16 = usize::MAX, 4 => row.slice = "wrong slice".into(),
                5 => row.selected_type = "INVALID".into(), 6 => row.start_utf16 += 1,
                _ => row.selected_type = format!("ARRAY[{STRING}]"),
            }
            cases.push(vec![row.clone()]); cases.push(vec![valid.clone(), row]);
        }
        for rows in cases {
            let env = environment(path, rows, vec![]);
            let indexed = SourceTypeObservationIndex::new(path, &parsed.original_syntax, &env.type_bindings, &env.formal_bindings);
            assert_eq!(indexed.selected_type_use(origin, &field.ty), env.selected_type_use(path, &parsed.original_syntax, origin, &field.ty));
        }
        let env = environment(path, vec![valid.clone(), valid], vec![]);
        let indexed = SourceTypeObservationIndex::new(path, &parsed.original_syntax, &env.type_bindings, &env.formal_bindings);
        assert!(indexed.selected_type_use(origin, &field.ty).is_none(), "duplicate witnesses are not first-match authority");
    }
    #[test]
    fn indexed_formal_rows_preserve_order_param_guards_and_current_mutated_observations() {
        let parsed = crate::parser::parse_java_source(SOURCE); assert!(!parsed.diagnostics.has_errors());
        let method = parsed.program.types[0].members.iter().find_map(|m| match m { Member::Method(m) if m.name == "echo" => Some(m), _ => None }).unwrap();
        let path = Path::new("/query/Query.java"); let valid = formal_rows(path, &parsed.original_syntax); assert_eq!(valid.len(), 2);
        let mut cases = vec![vec![], valid.clone(), {let mut v=valid.clone();v.reverse();v}];
        for kind in 0..11 {
            let mut changed = valid[0].clone();
            match kind {
                0 => changed.source = "/foreign/Query.java".into(), 1 => changed.callable.0 += 1,
                2 => changed.callable.1 = usize::MAX, 3 => changed.declaration.0 += 1, 4 => changed.declaration.1 += 1,
                5 => changed.raw_name = "different".into(), 6 => changed.slice = "wrong slice".into(),
                7 => changed.selected_type = "INVALID".into(), 8 => changed.selected_type = format!("ARRAY[{STRING}]"),
                9 => changed.callable.0 = SOURCE[..SOURCE.find('😀').unwrap()].encode_utf16().count() + 1,
                _ => {}, // An exact duplicate must remain an ambiguity.
            }
            let mut replaced=valid.clone();replaced[0]=changed.clone();cases.push(replaced);
            let mut appended=valid.clone();appended.push(changed);cases.push(appended);
        }
        for rows in cases {
            let env = environment(path, vec![], rows);
            let indexed = SourceTypeObservationIndex::new(path, &parsed.original_syntax, &env.type_bindings, &env.formal_bindings);
            for kind in 0..6 {
                let mut params = method.params.clone();
                match kind {
                    1 => params[0].name.push_str("wrong"), 2 => params[0].source_name.push_str("wrong"),
                    3 => params[1].is_varargs = false,
                    4 => params[0].binding = Some(crate::binding_id::BindingId::new(crate::binding_id::BindingKind::Param, "value", 0)),
                    5 => { params.pop(); }, _ => {},
                }
                assert_eq!(indexed.selected_formals(method.span, &params), env.selected_formals(path, &parsed.original_syntax, method.span, &params));
            }
        }
        let mut env = environment(path, vec![], valid);
        let positive = SourceTypeObservationIndex::new(path, &parsed.original_syntax, &env.type_bindings, &env.formal_bindings)
            .selected_formals(method.span, &method.params);
        assert!(positive.iter().all(Option::is_some));
        env.formal_bindings.push(env.formal_bindings[0].clone());
        let duplicated = SourceTypeObservationIndex::new(path, &parsed.original_syntax, &env.type_bindings, &env.formal_bindings)
            .selected_formals(method.span, &method.params);
        assert!(duplicated[0].is_none() && duplicated[1].is_some(), "each new context sees mutations to the current vector");
        // A raw declaration with the same callable range but reordered formal
        // rows preserves the legacy positional parameter matching behavior.
        let mut altered = parsed.original_syntax.clone(); altered.formals.reverse();
        let indexed = SourceTypeObservationIndex::new(path, &altered, &env.type_bindings, &env.formal_bindings);
        assert_eq!(indexed.selected_formals(method.span, &method.params), env.selected_formals(path, &altered, method.span, &method.params));
    }
}

#[cfg(test)]
mod named_method_receipt_contracts {
    use super::*;
    use crate::java_ir::Member;
    #[test]
    fn named_method_candidates_keep_full_original_identity_and_duplicate_rejection() {
        const SOURCE: &str = "class Receipts { int first(int x) { return x; } int second(int x) { return x + 1; } }";
        let parsed = crate::parser::parse_java_source(SOURCE);
        let reparsed = crate::parser::parse_java_source(SOURCE);
        assert!(!parsed.diagnostics.has_errors() && !reparsed.diagnostics.has_errors());
        let methods = |program: &crate::java_ir::Program| program.types[0].members.iter()
            .filter_map(|member| match member { Member::Method(method) => Some(method.clone()), _ => None })
            .collect::<Vec<_>>();
        let originals = methods(&parsed.program);
        let queries = methods(&reparsed.program);
        assert!(!Arc::ptr_eq(originals[0].original_type_context.as_ref().unwrap(), queries[0].original_type_context.as_ref().unwrap()));
        // Query-only snapshots contain no selected TYPE evidence or execution.
        let mut snapshot = OriginalTypeSelectionUnitSnapshot {
            path: "/query/Receipts.java".into(), role: OriginalTypeUnitRole::Primary,
            source: SOURCE.into(), captures_value_origins: parsed.original_syntax.captures_value_origins(), program: parsed.program, fields: vec![],
            methods: originals.into_iter().map(|original| OriginalMethodTypeSelections {
                original, result: None, parameters: vec![], locals: BTreeMap::new(),
            }).collect(), constructors: vec![], anonymous: vec![], hierarchy: vec![], local_hierarchy:vec![], hierarchy_anonymous: vec![],
            initializers: Vec::new(),callables:Vec::new(),
        };
        for query in &queries {
            assert_eq!(OriginalTypeSelectionUnit { snapshot: &snapshot,environment:None,all_units:&[] }.method(query).unwrap().original, *query);
        }
        let mut changed = queries[0].clone(); changed.body = queries[1].body.clone();
        assert!(OriginalTypeSelectionUnit { snapshot: &snapshot,environment:None,all_units:&[] }.method(&changed).is_none(), "matching name/span cannot authorize a changed body");
        let other = crate::parser::parse_java_source(&SOURCE.replace("x + 1", "x + 2"));
        let changed = methods(&other.program).remove(0);
        assert_eq!(changed.name, queries[0].name); assert_eq!(changed.span, queries[0].span);
        assert_eq!(changed.body, queries[0].body);
        assert!(OriginalTypeSelectionUnit { snapshot: &snapshot,environment:None,all_units:&[] }.method(&changed).is_none(), "unchanged method still needs the exact original whole-unit context");
        snapshot.methods.push(snapshot.methods[0].clone());
        assert!(OriginalTypeSelectionUnit { snapshot: &snapshot,environment:None,all_units:&[] }.method(&queries[0]).is_none(), "duplicate exact snapshots must remain ambiguous");
        assert!(OriginalTypeSelectionUnit { snapshot: &snapshot,environment:None,all_units:&[] }.method(&queries[1]).is_some(), "an unrelated unique receipt remains available");
    }
}

#[cfg(test)]
mod named_callable_local_type_selection_contracts {
    use super::*;
    use crate::java_ir::{Member, Stmt};

    fn locals(body: &crate::java_ir::Block) -> Vec<Stmt> {
        let mut result = Vec::new();
        crate::semantic_analysis::walk_block_stmts(body, &mut |statement| {
            if matches!(statement, Stmt::VarDecl { .. }) { result.push(statement.clone()); }
        });
        result
    }

    #[test]
    fn named_method_and_constructor_locals_require_exact_owned_callable_and_slot() {
        let source = "/* 🌍 */ class NamedLocals extends java.util.ArrayList<String> { NamedLocals() { String[] temp = new String[]{\"x\"}; } String pick(boolean b) { String LocalName = \"value\"; if (b) { String branch = \"yes\"; } else { String branch = \"no\"; } Runnable action = () -> { String nested = \"lambda\"; }; Object inner = new Object() { String text() { String nested = \"anonymous\"; return nested; } }; return LocalName; } String other() { String LocalName = \"other\"; return LocalName; } }";
        let root = std::env::temp_dir().join(format!("owned-named-locals-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("NamedLocals.java"); std::fs::write(&path, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let environment = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"), source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("analysis"),
        }).unwrap();
        let ty = &parsed.program.types[0];
        let method = ty.members.iter().find_map(|member| match member { Member::Method(method) if method.name == "pick" => Some(method), _ => None }).unwrap();
        let other = ty.members.iter().find_map(|member| match member { Member::Method(method) if method.name == "other" => Some(method), _ => None }).unwrap();
        let constructor = ty.members.iter().find_map(|member| match member { Member::Constructor(constructor) => Some(constructor), _ => None }).unwrap();
        let method_locals = locals(method.body.as_ref().unwrap());
        let constructor_locals = locals(constructor.body.as_ref().unwrap());
        assert_eq!(method_locals.len(), 5, "statement collector must not enter lambda or anonymous methods");
        assert_eq!(constructor_locals.len(), 1);
        let Stmt::VarDecl { original_span, .. } = &method_locals[0] else { unreachable!() };
        let origin = parsed.original_syntax.declaration_at(*original_span).unwrap();
        let row = environment.type_bindings.iter().find(|row| row.source == path && row.role == origin.role
            && utf16_to_original_utf8(source, row.start_utf16) == Some(origin.start)
            && utf16_to_original_utf8(source, row.end_utf16) == Some(origin.end)).unwrap().clone();
        for duplicate in [false, true] {
            let mut current = environment.clone();
            if duplicate { current.type_bindings.push(row.clone()); }
            let context = Arc::new(current).type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
            let census = context.validate_raw_units(&[OriginalTypeSelectionInput { path: Some(&path), role: OriginalTypeUnitRole::Primary, source, program: &parsed.program }]).unwrap();
            let unit = census.unit(0).unwrap();
            let selected_method = unit.method_locals(method).unwrap();
            assert_eq!(selected_method.local(&method_locals[0]).is_none(), duplicate, "duplicate current TYPE row remains ambiguous");
            assert!(method_locals[1..].iter().all(|statement| selected_method.local(statement).is_some()));
            assert!(unit.constructor_locals(constructor).unwrap().local(&constructor_locals[0]).is_some());
            assert!(unit.constructor_locals(constructor).unwrap().local(&method_locals[0]).is_none());
            assert!(unit.method_locals(other).unwrap().local(&method_locals[0]).is_none());
            assert!(unit.method_return(method).is_some(), "a duplicate local cannot erase unrelated return evidence");
            for mutation in 0..6 {
                let mut changed = constructor_locals[0].clone();
                let Stmt::VarDecl { ty, name, source_name, original_span, binding, initializer, .. } = &mut changed else { unreachable!() };
                match mutation {
                    0 => *original_span = crate::diagnostics::Span::new(original_span.start() + 1, original_span.end()),
                    1 => name.push_str("_changed"),
                    2 => source_name.push_str("Changed"),
                    3 => *ty = crate::java_ir::JavaType::String,
                    4 => *binding = Some(crate::binding_id::BindingId::new(crate::binding_id::BindingKind::Local, name.clone(), 0)),
                    _ => *initializer = None,
                }
                assert!(unit.constructor_locals(constructor).unwrap().local(&changed).is_none(), "changed local {mutation}");
            }
            let mut changed_method = method.clone(); changed_method.body = None;
            assert!(unit.method_locals(&changed_method).is_none());
            let mut changed_constructor = constructor.clone(); changed_constructor.body = None;
            assert!(unit.constructor_locals(&changed_constructor).is_none());
            let reparsed = crate::parser::parse_java_source(source);
            let reparsed_method = reparsed.program.types[0].members.iter().find_map(|member| match member { Member::Method(method) if method.name == "pick" => Some(method), _ => None }).unwrap();
            assert!(unit.method_locals(reparsed_method).is_some(), "independently allocated equal original syntax is accepted");
            assert!(context.validate_raw_units(&[OriginalTypeSelectionInput { path: Some(&path), role: OriginalTypeUnitRole::Context, source, program: &parsed.program }]).is_err());
            let changed_source = format!("{source} ");
            assert!(context.validate_raw_units(&[OriginalTypeSelectionInput { path: Some(&path), role: OriginalTypeUnitRole::Primary, source: &changed_source, program: &parsed.program }]).is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

pub(crate) fn bind_original_initializers_in_unit(program:&mut crate::java_ir::Program,unit:Option<&OriginalTypeSelectionUnit<'_>>,names:&std::collections::HashMap<String,Option<String>>)->Vec<String>{initializer_types::bind_initializers_in_unit(program,unit,names)}

#[cfg(test)]
mod owned_object_hash_tests {
    use super::*;
    #[test]
    fn original_hash_dispatch_requires_exact_root_method_and_source_census() {
        let root=std::env::temp_dir().join(format!("java2rust-owned-hash-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let file=root.join("HashProof.java");let peer=root.join("Peer.java");
        let source="class HashProof { static class Base { public int hashCode(){return 7;} } static class Child extends Base {} static class Typo {public int hash_code(){return 9;}} static class Overload {public static int hashCode(int ignored){return ignored;}} static class Plain {} static class Native extends java.util.ArrayList<Object> {} }";
        std::fs::write(&file,source).unwrap();std::fs::write(&peer,"class Peer {}").unwrap();
        let parsed=crate::parser::parse_java_source(source);let peer_parsed=crate::parser::parse_java_source("class Peer {}");
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone(),peer.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("analysis")}).unwrap());
        assert!(environment.object_hash_context(&[(file.clone(),&parsed)]).is_err());
        assert!(environment.object_hash_context(&[(file.clone(),&parsed),(file.clone(),&parsed)]).is_err());
        let context=environment.object_hash_context(&[(file.clone(),&parsed),(peer.clone(),&peer_parsed)]).unwrap();
        let nested=|name:&str|parsed.program.types[0].members.iter().find_map(|member|match member{crate::java_ir::Member::Type(ty)if ty.name==name=>Some(ty),_=>None}).unwrap();
        let base=nested("Base");let child=nested("Child");
        let Some(VerifiedObjectHashDispatch::Source{declaration})=context.dispatch_for_type(child)else{panic!("actual inherited hash operation missing: {context:?}")};
        let method=base.members.iter().find_map(|member|match member{crate::java_ir::Member::Method(method)=>Some(method),_=>None}).unwrap();
        assert!(VerifiedObjectHashContext::source_method_matches(declaration,method));
        for name in ["Typo","Overload","Plain"]{assert_eq!(context.dispatch_for_type(nested(name)),Some(&VerifiedObjectHashDispatch::ObjectIdentity),"{name}");}
        assert!(context.dispatch_for_type(nested("Native")).is_none(),"non-SOURCE native override is not Object identity");
        let mut moved=child.clone();moved.span=base.span;assert!(context.dispatch_for_type(&moved).is_none());
        let mut renamed=child.source_names.as_ref().unwrap().clone();renamed.canonical="HashProof.Plain".into();assert!(context.dispatch_for(&renamed).is_none());
        assert!(context.validate_original_sources(&[source,"class Peer {int changed;}"]).is_err());
        let mut merged=crate::facts::FactSet::default();merged.original_object_hash_context=Some(context.clone());
        let equals=environment.object_equals_context(&[(file,&parsed),(peer,&peer_parsed)]).unwrap();merged.original_object_equals_context=Some(equals);
        assert!(context.validate_companion_contexts(&merged).is_ok());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
#[path = "original_comparator_equals_tests.rs"]
mod comparator_class_chain_equals_contracts;

#[cfg(test)]
mod raw_parser_policy_context_contracts {
    use super::*;
    #[test]
    fn owned_type_context_preserves_complete_parser_policy_through_prepared_source_units() {
        let root=std::env::temp_dir().join(format!("owned-raw-policy-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let sources=["class FieldOnly { int initial=1; }", "class Named { int echo(int input){return input+input;} }"];
        let paths=[root.join("FieldOnly.java"),root.join("Named.java")];
        for(path,source)in paths.iter().zip(sources){std::fs::write(path,source).unwrap();}
        let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:std::env::var_os("JAVA_HOME").map(PathBuf::from).unwrap_or_else(||PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
            source_files:paths.to_vec(),encoding:OriginalEncoding::Utf8,workspace:root.join("analysis"),
        }).unwrap());
        assert_eq!(crate::parser::parse_java_source(sources[0]).program,crate::parser::parse_java_source_for_jvm(sources[0]).program,
            "literal-only field unit must exercise indistinguishable Program images with distinct index policies");
        for policy in [false,true] {
            let parsed=sources.iter().map(|source|if policy{crate::parser::parse_java_source_for_jvm(source)}else{crate::parser::parse_java_source(source)}).collect::<Vec<_>>();
            let roles=paths.iter().map(|path|(Some(path.as_path()),OriginalTypeUnitRole::Primary)).collect::<Vec<_>>();
            let context=environment.type_selection_context(&paths.iter().zip(&parsed).map(|(path,unit)|(path.clone(),OriginalTypeUnitRole::Primary,unit)).collect::<Vec<_>>()).unwrap();
            let mut programs=parsed.iter().map(|p|p.program.clone()).collect::<Vec<_>>();
            let receipt={let mut units=programs.iter_mut().zip(sources).map(|(program,source)|(program,source)).collect::<Vec<_>>();
                crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut units,Some(crate::original_string_type_binding::OriginalTypeContextBinding{context:&context,units:&roles})).unwrap()};
            for(program,source)in programs.iter_mut().zip(sources){crate::prepare_program_after_parse(program,source);}
            {let mut units=programs.iter_mut().collect::<Vec<_>>();crate::qualify_duplicate_program_type_names(&mut units);
                let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);for unit in &mut units{assert!(binders.normalize(unit).is_empty());}}
            let mut namespace=crate::java_ir::Program::default();for program in &programs{crate::merge_program_context(&mut namespace,program.clone());}
            let prepared=receipt.seal_prepared(&namespace,&programs.iter().collect::<Vec<_>>(),crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
            assert_eq!(prepared.raw_value_origin_policies(),&sources.map(|source|(source.to_owned(),policy)));
            assert!(crate::resolve::source_symbols_from_prepared_original_types(&namespace,prepared).is_ok());
        }
        let mut hybrid=crate::parser::parse_java_source_for_jvm(sources[1]);
        let crate::java_ir::Member::Method(method)=&mut hybrid.program.types[0].members[0] else{panic!("method")};
        let crate::java_ir::Stmt::Return(Some(crate::java_ir::Expr::Binary{right,..}))=&mut method.body.as_mut().unwrap().statements[0] else{panic!("binary return")};
        let crate::java_ir::Expr::Var(_,origin)=right.as_mut() else{panic!("variable")};*origin=Default::default();
        assert_ne!(hybrid.program,crate::parser::parse_java_source(sources[1]).program);
        assert_ne!(hybrid.program,crate::parser::parse_java_source_for_jvm(sources[1]).program);
        let field=crate::parser::parse_java_source_for_jvm(sources[0]);
        assert!(environment.type_selection_context(&[(paths[0].clone(),OriginalTypeUnitRole::Primary,&field),(paths[1].clone(),OriginalTypeUnitRole::Primary,&hybrid)]).is_err());
        environment.validate_unchanged().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
