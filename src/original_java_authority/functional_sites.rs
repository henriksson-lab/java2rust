//! Parser-owned identity for original lambda and method-reference syntax.
//! Identity never certifies a rewritten body, target selection or emitter.
use super::OriginalSyntaxIndex;
use crate::diagnostics::Span;
use std::sync::Arc;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FunctionalSiteKind { Lambda, MethodReference }
impl FunctionalSiteKind {
    fn syntax(self)->&'static str {match self {Self::Lambda=>"lambda_expression",Self::MethodReference=>"method_reference"}}
}
#[derive(Clone,PartialEq,Eq)]
pub struct OriginalFunctionalSiteId {
    unit:Arc<str>, kind:FunctionalSiteKind, start:usize, end:usize,
    lexical_owners:Vec<String>,
}
impl std::fmt::Debug for OriginalFunctionalSiteId {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        f.debug_struct("OriginalFunctionalSiteId").field("kind",&self.kind)
            .field("span",&self.source_span()).field("owners",&self.lexical_owners).finish()
    }
}
impl OriginalFunctionalSiteId {
    pub fn kind(&self)->FunctionalSiteKind {self.kind}
    pub fn source_span(&self)->Span {Span::new(self.start,self.end)}
    pub fn original_source(&self)->&str {&self.unit}
    pub fn original_expression(&self)->&str {&self.unit[self.start..self.end]}
    pub fn lexical_owners(&self)->&[String] {&self.lexical_owners}
    /// Exact internal identity, not a guessed JVM lambda class display name.
    /// Encoding all unit bytes avoids hash/TypeId/capture-value collisions.
    pub fn runtime_class_key(&self)->String {
        use std::fmt::Write;
        let mut out=format!("__java_functional_site${}${}_{}$",self.kind.syntax(),self.start,self.end);
        for byte in self.unit.as_bytes(){write!(&mut out,"{byte:02x}").expect("String formatting");}
        out.push_str("$owners");
        for owner in &self.lexical_owners {
            out.push('$');for byte in owner.as_bytes(){write!(&mut out,"{byte:02x}").expect("String formatting");}
        }
        out
    }
}
#[derive(Clone,Default,Debug,PartialEq,Eq)]
pub struct FunctionalExprOrigin {
    source_span:Option<Span>, site:Option<OriginalFunctionalSiteId>, attached:bool,
}
impl FunctionalExprOrigin {
    pub(crate) fn parsed(span:Span)->Self {Self{source_span:Some(span),site:None,attached:false}}
    pub fn source_span(&self)->Option<Span> {self.source_span}
    /// A syntax-only site. Consumers still require their own current body,
    /// selected-target and source-emission proofs before emitting operations.
    pub fn original_site(&self)->Option<&OriginalFunctionalSiteId> {
        self.site.as_ref().filter(|site|self.source_span==Some(site.source_span()))
    }
    pub(crate) fn matches_syntax(&self,index:&OriginalSyntaxIndex)->bool {
        self.original_site().is_some_and(|site|
            index.functional_site_at(site.source_span(),site.kind())==Some(site))
    }
    pub(super) fn attach(&mut self,index:&OriginalSyntaxIndex,kind:FunctionalSiteKind) {
        if self.source_span.is_none(){return;}
        let selected=self.source_span.and_then(|span|index.functional_site_at(span,kind).cloned());
        if self.attached {
            // Reattaching a copied identity cannot re-own it in another unit
            // merely because that unit contains a same-range expression.
            if self.site.as_ref()!=selected.as_ref(){self.site=None;}
            return;
        }
        self.attached=true;self.site=selected;
    }
}
pub(super) fn capture(root:tree_sitter::Node<'_>,unit:&Arc<str>)->Vec<OriginalFunctionalSiteId> {
    fn walk(node:tree_sitter::Node<'_>,unit:&Arc<str>,out:&mut Vec<OriginalFunctionalSiteId>) {
        let kind=match node.kind(){"lambda_expression"=>Some(FunctionalSiteKind::Lambda),"method_reference"=>Some(FunctionalSiteKind::MethodReference),_=>None};
        if let Some(kind)=kind {
            let mut owners=Vec::new();let mut at=node.parent();
            while let Some(parent)=at {
                if matches!(parent.kind(),"class_declaration"|"interface_declaration"|"annotation_type_declaration"|"record_declaration"|"enum_declaration"|"method_declaration"|"constructor_declaration"|"lambda_expression"|"variable_declarator"|"static_initializer"|"object_creation_expression") {
                    let name=parent.child_by_field_name("name").and_then(|name|unit.get(name.byte_range())).unwrap_or("");
                    owners.push(format!("{}:{}@{}..{}",parent.kind(),name,parent.start_byte(),parent.end_byte()));
                }
                at=parent.parent();
            }
            owners.reverse();
            out.push(OriginalFunctionalSiteId{unit:unit.clone(),kind,start:node.start_byte(),end:node.end_byte(),lexical_owners:owners});
        }
        let mut cursor=node.walk();for child in node.named_children(&mut cursor){walk(child,unit,out);}
    }
    let mut sites=Vec::new();if !root.has_error(){walk(root,unit,&mut sites);}sites
}

#[cfg(test)]
#[path="functional_sites_tests.rs"]
mod tests;
