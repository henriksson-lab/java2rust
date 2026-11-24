//! Raw parser observations for initializer TYPE roles. No owned compiler or
//! current-body authority is minted here. The caller must join a complete exact
//! raw block, all source anchors, and the actual owned scope observations.
use super::*;

pub(crate) struct InitializerSyntaxExpr {
    pub span: (usize,usize),
    pub expression: Expr,
    pub roles: Vec<InitializerSyntaxRole>,
}
pub(crate) struct InitializerSyntaxRole {
    pub role: &'static str,
    pub written: (usize,usize),
    pub anchor: (usize,usize),
}
pub(crate) struct InitializerSyntaxLocal {
    pub declaration: Stmt,
    pub written: (usize,usize),
    pub container: (usize,usize),
    pub inferred: bool,
}
pub(crate) struct InitializerSyntaxBinder {
    pub declaration: (usize,usize),
    pub owner: (usize,usize),
    pub owner_kind: &'static str,
    pub name: String,
}
pub(crate) struct InitializerSyntax {
    pub body: Block,
    pub expressions: Vec<InitializerSyntaxExpr>,
    pub locals: Vec<InitializerSyntaxLocal>,
    pub child_scopes: Vec<(usize,usize)>,
    pub binders: Vec<InitializerSyntaxBinder>,
}

pub(crate) fn original_initializer_syntax(
    index:&crate::original_java_authority::OriginalSyntaxIndex, span:(usize,usize),
)->Option<InitializerSyntax> { original_body_syntax(index, span, false) }

/// Named callable body syntax is a separate exact owner/role census. No
/// initializer identity or owned TYPE permission is manufactured here.
pub(crate) fn original_callable_body_syntax(
    index:&crate::original_java_authority::OriginalSyntaxIndex, span:(usize,usize), kind:&str,
)->Option<((usize,usize),InitializerSyntax)> {
    if !index.valid_original_syntax() || !matches!(kind,"method_declaration"|"constructor_declaration") {return None;}
    let source=index.original_source_text();
    let normalized=crate::java_literal::normalize_unicode_escape_spelling(source).ok()?;
    let mut diagnostics=DiagnosticBag::new();let mut tree=parse_tree(normalized.source.as_ref(),&mut diagnostics)?;
    normalized.restore_tree_ranges(&mut tree);
    fn find<'a>(node:tree_sitter::Node<'a>,span:(usize,usize),kind:&str,out:&mut Vec<tree_sitter::Node<'a>>){
        if node.kind()==kind && (node.start_byte(),node.end_byte())==span {out.push(node);}
        let mut cursor=node.walk();for child in node.named_children(&mut cursor){find(child,span,kind,out);}
    }
    let mut found=Vec::new();find(tree.root_node(),span,kind,&mut found);
    let [callable]=found.as_slice()else{return None;};
    let body=callable.child_by_field_name("body")?;
    let range=(body.start_byte(),body.end_byte());
    Some((range,original_body_syntax(index,range,true)?))
}
fn original_body_syntax(
    index:&crate::original_java_authority::OriginalSyntaxIndex,
    span:(usize,usize), allow_lambdas:bool,
)->Option<InitializerSyntax> {
    let _mode = ValueOriginMode::enter(index.captures_value_origins());
    let source=index.original_source_text();
    if !index.valid_original_syntax(){return None;}
    let normalized=crate::java_literal::normalize_unicode_escape_spelling(source).ok()?;
    let mut diagnostics=DiagnosticBag::new();
    let mut tree=parse_tree(normalized.source.as_ref(),&mut diagnostics)?;
    normalized.restore_tree_ranges(&mut tree);
    fn find<'a>(node:tree_sitter::Node<'a>,span:(usize,usize),found:&mut Vec<tree_sitter::Node<'a>>) {
        if (node.start_byte(),node.end_byte())==span && matches!(node.kind(),"block"|"constructor_body") {found.push(node);}
        let mut cursor=node.walk();for child in node.named_children(&mut cursor){find(child,span,found);}
    }
    let mut found=Vec::new();find(tree.root_node(),span,&mut found);
    let [block]=found.as_slice()else{return None;};
    let mut body=parse_block_like(*block,source,&mut diagnostics);
    if diagnostics.has_errors(){return None;}
    index.attach_original_block(&mut body);
    let mut result=InitializerSyntax{body,expressions:Vec::new(),locals:Vec::new(),child_scopes:Vec::new(),binders:Vec::new()};
    let mut ancestor=block.parent();
    while let Some(owner)=ancestor {
        let owner_kind=match owner.kind(){
            "method_declaration"=>Some("METHOD"),"constructor_declaration"=>Some("CONSTRUCTOR"),
            "class_declaration"|"interface_declaration"|"record_declaration"|"enum_declaration"=>Some("CLASS"),_=>None,
        };
        if let Some(owner_kind)=owner_kind {
            for parameter in type_parameter_nodes(owner) {
                result.binders.push(InitializerSyntaxBinder{declaration:(parameter.start_byte(),parameter.end_byte()),
                    owner:(owner.start_byte(),owner.end_byte()),owner_kind,name:type_parameter_name(parameter,source)?});
            }
        }
        ancestor=owner.parent();
    }
    fn walk(node:tree_sitter::Node<'_>,root:tree_sitter::Node<'_>,source:&str,index:&crate::original_java_authority::OriginalSyntaxIndex,out:&mut InitializerSyntax,allow_lambdas:bool){
        if node!=root && ((node.kind()=="lambda_expression"&&!allow_lambdas)||matches!(node.kind(),"class_body"|"class_declaration"|"interface_declaration"|"record_declaration"|"enum_declaration")) {
            out.child_scopes.push((node.start_byte(),node.end_byte()));return;
        }
        if node.kind()=="local_variable_declaration" {
            if let Some(ty)=node.child_by_field_name("type") {
                for mut declaration in parse_local_var_decls(node,source) {
                    index.attach_original_statement(&mut declaration);
                    out.locals.push(InitializerSyntaxLocal{declaration,written:(ty.start_byte(),ty.end_byte()),
                        container:(node.start_byte(),node.end_byte()),inferred:text(ty,source)=="var"});
                }
            }
        }
        let mut roles=Vec::new();
        let mut add=|role,written:tree_sitter::Node<'_>,anchor:(usize,usize)|roles.push(InitializerSyntaxRole{role,written:(written.start_byte(),written.end_byte()),anchor});
        let full=(node.start_byte(),node.end_byte());
        match node.kind() {
            "cast_expression"=>{
                let mut cursor=node.walk();let types=node.children_by_field_name("type",&mut cursor).collect::<Vec<_>>();
                if let(Some(first),Some(last))=(types.first(),types.last()) {roles.push(InitializerSyntaxRole{role:"CAST",written:(first.start_byte(),last.end_byte()),anchor:full});}
            },
            "instanceof_expression"=>if let Some(ty)=node.child_by_field_name("right"){add("INSTANCEOF",ty,full);},
            "array_creation_expression"=>if let Some(ty)=node.child_by_field_name("type"){add("ARRAY_ELEMENT",ty,full);},
            "class_literal"=>if let Some(ty)=first_named_child(node){add("CLASS_LITERAL",ty,full);},
            "object_creation_expression"=>{
                if let Some(ty)=node.child_by_field_name("type"){add("NEW_WRITTEN",ty,full);}
                if let Some(args)=node.child_by_field_name("type_arguments") {for arg in named_children(args){add("NEW_TYPE_ARGUMENT",arg,full);}}
            },
            "method_invocation"=>{
                if let(Some(receiver),Some(name))=(node.child_by_field_name("object"),node.child_by_field_name("name")) {
                    add("QUALIFIER",receiver,(node.start_byte(),name.end_byte()));
                }
                if let Some(args)=node.child_by_field_name("type_arguments") {for arg in named_children(args){add("CALL_TYPE_ARGUMENT",arg,full);}}
            },
            "field_access"=>if let Some(receiver)=node.child_by_field_name("object"){add("QUALIFIER",receiver,full);},
            "method_reference"=>{
                let children=named_children(node);
                if let Some(receiver)=children.first(){add("REFERENCE_QUALIFIER",*receiver,full);}
                for arguments in children.iter().filter(|n|n.kind()=="type_arguments") {for arg in named_children(*arguments){add("REFERENCE_TYPE_ARGUMENT",arg,full);}}
            },
            _=>{},
        }
        if matches!(node.kind(),"cast_expression"|"instanceof_expression"|"array_creation_expression"|"class_literal"|"object_creation_expression"|"method_invocation"|"field_access"|"method_reference") {
            let mut expression=parse_expr_node(node,source);index.attach_original_expression(&mut expression);
            out.expressions.push(InitializerSyntaxExpr{span:full,expression,roles});
        }
        let mut cursor=node.walk();for child in node.named_children(&mut cursor){walk(child,root,source,index,out,allow_lambdas);}
    }
    walk(*block,*block,source,index,&mut result,allow_lambdas);Some(result)
}
