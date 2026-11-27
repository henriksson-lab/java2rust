//! Genuine functional body frames. No synthetic Java callable is constructed.
use super::*;
use crate::original_java_authority::{FunctionalBodyKind, OriginalFunctionalSiteId};

#[derive(Debug)]
pub(super) struct LambdaBodyScope {
    site: OriginalFunctionalSiteId,
    parameters: Vec<BodyParameterView>,
    result: JavaType,
    reference_returns: Vec<(usize, Expr)>,
}
impl LambdaBodyScope {
    pub(super) fn parameters(&self) -> &[BodyParameterView] {
        &self.parameters
    }
    pub(super) fn result_type(&self) -> &JavaType {
        &self.result
    }
    pub(super) fn is_reference_return(&self, expression:&Expr)->bool {
        self.reference_returns.iter().any(|(pointer,snapshot)|*pointer==expression as *const Expr as usize && snapshot==expression)
    }
    pub(super) fn matches_current(&self, lambda: &Expr) -> bool {
        matches!(lambda,Expr::Lambda {origin,..} if origin.original_site()==Some(&self.site))
    }
}
fn fail(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_lambda_body", detail)
}
/// Syntax frontier only; this returns the original borrowed operand, never a
/// functional authority token. `plan` still requires the opaque owned receipt.
fn expression_body(lambda: &Expr) -> Result<&Expr, Frontier> {
    match lambda {Expr::Lambda {body:LambdaBody::Expr(value),..}=>Ok(value),_=>Err(fail("expression body required"))}
}
fn return_operands(lambda:&Expr)->Result<Vec<&Expr>,Frontier>{
    fn block<'a>(statements:&'a [Stmt],out:&mut Vec<&'a Expr>){
        for statement in statements {match statement {
            Stmt::Return(Some(value))=>out.push(value),
            Stmt::Block(b)|Stmt::LabeledBlock{body:b,..}|Stmt::While{body:b,..}|Stmt::DoWhile{body:b,..}|Stmt::EnhancedFor{body:b,..}=>block(&b.statements,out),
            Stmt::If{then_block,else_block,..}=>{block(&then_block.statements,out);if let Some(b)=else_block{block(&b.statements,out)}},
            Stmt::For{init,body,..}=>{block(init,out);block(&body.statements,out)},
            Stmt::Switch{cases,..}=>for case in cases{block(&case.statements,out)},
            Stmt::Try{body,catches,finally_block,..}=>{block(&body.statements,out);for catch in catches{block(&catch.body.statements,out)};if let Some(b)=finally_block{block(&b.statements,out)}},
            _=>{},
        }}
    }
    let Expr::Lambda{body,..}=lambda else{return Err(fail("lambda body required"))};
    let mut operands=vec![];match body{LambdaBody::Expr(value)=>operands.push(value.as_ref()),LambdaBody::Block(b)=>block(&b.statements,&mut operands)};Ok(operands)
}
pub(super) fn plan(input: &BodyInput<'_>) -> Result<Option<LambdaBodyScope>, Frontier> {
    let BodyFragment::LambdaBody { lambda } = input.fragment else {
        return Ok(None);
    };
    if input.provenance.is_none() {
        return Err(fail("lambda bodies require canonical prepared provenance"));
    }
    let Expr::Lambda { origin, params, .. } = lambda else {
        unreachable!()
    };
    let site = origin
        .original_site()
        .ok_or_else(|| fail("lambda has no genuine functional site"))?;
    // Membership is proved in the actual owner field or named method. A
    // noncapturing lambda may be lexically inside an instance method; its
    // genuine generated implementation must still be static.
    let mut members=Vec::new();
    for member in &input.owner.members {match member {
        Member::Field(field)=>{
            if let (Some(value),OriginalExecutableContext::FieldInitializer{field:id,..})=(&field.initializer,input.context) {
                if field.original_type_use.as_ref().is_some_and(|ty|ty.declaration()==id){members.push(value)}
            }
        }
        Member::Method(method)=>{
            if let OriginalExecutableContext::NamedCallable(id)=input.context {
                if id.matches_declaration_span(method.span){if let Some(body)=&method.body{statement_roots(&body.statements,&mut members)}}
            }
        }
        _=>{},
    }}
    let mut nodes=Vec::new();for root in members{collect_expression(root,&mut nodes)}
    if nodes.iter().filter(|node|std::ptr::eq(**node,lambda)).count()!=1 {
        return Err(fail("lambda is not an exact original-context owner operand"));
    }
    let selected = if let Some(queries) = input.queries {
        queries.functional_selection(input.unit, input.context, site)?
    } else {
        input
            .environment
            .functional_selection(input.unit, input.context, site)?
    }
    .ok_or_else(|| fail("missing owned functional selection"))?;
    if selected.source() != input.unit
        || selected.original_site() != site
        || selected.context() != input.context
        || selected.caller_binary_owner()
            != input
                .owner
                .source_names
                .as_ref()
                .ok_or_else(|| fail("missing lexical owner"))?
                .binary
        || !selected.is_supported_static_body()
        || selected.lexical_this()
        || !selected.captures().is_empty()
        || selected.body_kind() == FunctionalBodyKind::Reference
    {
        return Err(fail(
            "lambda needs a genuine noncapturing static implementation",
        ));
    }
    let grounded = classfile::method_descriptor(selected.grounded_descriptor())?;
    if !(grounded.result()==&ValueType::Void || grounded.result().is_reference())
        || grounded.parameters().len() != params.len()
        || selected.parameters().len() != params.len()
    {
        return Err(fail(
            "ground SAM and actual lambda parameter inventories differ",
        ));
    }
    let result=if grounded.result()==&ValueType::Void {JavaType::Void}
        else {functional_reference_type(input,&selected,selected.result_graph())?};
    let mut reference_returns=Vec::new();
    if grounded.result().is_reference() {
        let adaptation=selected.return_adaptation().ok_or_else(||fail("reference lambda lacks original return-conversion receipt"))?;
        if adaptation.target_graph()!=selected.result_graph() || adaptation.target_descriptor()!=selected.result_descriptor(){return Err(fail("lambda return target differs from original SAM"))}
        let operands=return_operands(lambda)?;
        if operands.len()!=adaptation.sites().len(){return Err(fail("canonical lambda return inventory differs"))}
        // Preparation may rewrite reference expression structure, but genuine
        // return operands keep original value/call spans. The whole body has
        // independently passed canonical provenance validation above.
        for (operand,site) in operands.into_iter().zip(adaptation.sites()) {
            let span=match operand {
                Expr::Call{origin,..}=>origin.original_site().map(|site|site.source_span()),
                _=>operand.value_origin().and_then(|origin|origin.source_span()),
            };
            // Null literals have no value origin; the single expression body
            // or exact ordered original Return-site census supplies membership.
            if span.is_some_and(|span|span!=site.operand_span()){return Err(fail("lambda return operand origin differs"))}
            reference_returns.push((operand as *const Expr as usize,operand.clone()));
        }
    } else if matches!(lambda,Expr::Lambda{body:LambdaBody::Expr(_),..}) && !matches!(expression_body(lambda)?,Expr::Call{..}|Expr::New{..}|Expr::Binary{..}|Expr::Unary{..}) {
        return Err(fail("void expression lambda requires a legal statement expression"));
    }
    let mut parameters = vec![];
    let mut bindings = BTreeSet::new();
    for (index, (current, original)) in params.iter().zip(selected.parameters()).enumerate() {
        let binding = current
            .binding
            .as_ref()
            .ok_or_else(|| fail("lambda parameter has no canonical binding"))?;
        if original.index() != index
            || original.name() != current.source_name
            || !bindings.insert(binding.clone())
            || grounded.parameters()[index].descriptor() != original.descriptor()
        {
            return Err(fail("lambda parameter identity/ground descriptor mismatch"));
        }
        let ty = method_reference_type::project(input,original.selected_type())?;
        if !compatible_java(&grounded.parameters()[index], &ty)
            || current
                .ty
                .as_ref()
                .is_some_and(|current| !same_java_family(current, &ty))
        {
            return Err(fail(
                "lambda parameter changed genuine primitive/reference family",
            ));
        }
        parameters.push(BodyParameterView {
            name: current.name.clone(),
            source_name: current.source_name.clone(),
            binding: Some(binding.clone()),
            ty,
        });
    }
    Ok(Some(LambdaBodyScope {
        site: site.clone(),
        parameters,
        result,
        reference_returns,
    }))
}

#[cfg(test)]
mod contracts {
    use super::*;
    #[test]
    fn reference_expression_frame_borrows_real_operand() {
        let lambda=crate::parser::parse_expr("s -> s.trim()");
        let operand=expression_body(&lambda).unwrap();
        let returns=return_operands(&lambda).unwrap();
        assert_eq!(returns.len(),1);assert!(std::ptr::eq(returns[0],operand));
        assert!(!std::ptr::eq(returns[0],&operand.clone()));
    }
    #[test]
    fn block_return_inventory_keeps_original_order_and_excludes_deferred_scopes() {
        let lambda=crate::parser::parse_expr("s -> { if(s==null) return null; return s.trim(); }");
        let operands=return_operands(&lambda).unwrap();assert_eq!(operands.len(),2);
        assert!(matches!(operands[0],Expr::Literal(Literal::Null)));
        assert!(matches!(operands[1],Expr::Call{..}));
        let throwing=crate::parser::parse_expr("s -> { throw new IllegalArgumentException(s); }");
        assert!(return_operands(&throwing).unwrap().is_empty());
    }
}
