//! Complete IR initializer census, including independent nested callable/type
//! bodies. Mutation is private traversal plumbing, never a permission to mint a
//! TYPE or a current-body receipt.
use crate::java_ir::*;
pub(super) fn visit(program:&Program,visit:&mut impl FnMut(&InstanceInitializerDecl)) {
    for ty in &program.types{immutable_declaration(ty,visit);}
}
pub(super) fn mutate(program:&mut Program,visit:&mut impl FnMut(&mut InstanceInitializerDecl)) {
    for ty in &mut program.types{declaration(ty,visit);}
}
fn declaration(ty:&mut TypeDecl,visit:&mut impl FnMut(&mut InstanceInitializerDecl)) {
    for item in &mut ty.members{member(item,visit);}for value in &mut ty.static_init_blocks{block(&mut value.block,visit);}
}
fn member(item:&mut Member,visit:&mut impl FnMut(&mut InstanceInitializerDecl)) {
    match item {
        Member::InstanceInitializer(init)=>{visit(init);if let Some(body)=&mut init.frame.body{block(body,visit);}},
        Member::Field(field)=>if let Some(expr)=&mut field.initializer{expression(expr,visit);},
        Member::Method(method)=>if let Some(body)=&mut method.body{block(body,visit);},
        Member::Constructor(ctor)=>if let Some(body)=&mut ctor.body{block(body,visit);},
        Member::Type(ty)=>declaration(ty,visit),Member::Unsupported{..}=>{},
    }
}
fn block(body:&mut Block,visit:&mut impl FnMut(&mut InstanceInitializerDecl)){for stmt in &mut body.statements{statement(stmt,visit);}}
fn statement(stmt:&mut Stmt,visit:&mut impl FnMut(&mut InstanceInitializerDecl)) {
    match stmt {
        Stmt::VarDecl{initializer,..}|Stmt::Return(initializer)=>if let Some(expr)=initializer{expression(expr,visit);},
        Stmt::Assign{target,value}=>{expression(target,visit);expression(value,visit);},
        Stmt::Expr(expr)|Stmt::Throw(expr)=>expression(expr,visit),
        Stmt::If{condition,then_block,else_block}=>{expression(condition,visit);block(then_block,visit);if let Some(body)=else_block{block(body,visit);}},
        Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>{expression(condition,visit);block(body,visit);},
        Stmt::For{init,condition,update,body,..}=>{for stmt in init{statement(stmt,visit);}if let Some(expr)=condition{expression(expr,visit);}for expr in update{expression(expr,visit);}block(body,visit);},
        Stmt::EnhancedFor{iterable,body,..}=>{expression(iterable,visit);block(body,visit);},
        Stmt::Switch{selector,cases}=>{expression(selector,visit);for case in cases{for label in &mut case.labels{if let SwitchLabel::Expr(expr)=label{expression(expr,visit);}}for stmt in &mut case.statements{statement(stmt,visit);}}},
        Stmt::Try{resources,body,catches,finally_block}=>{for stmt in resources{statement(stmt,visit);}block(body,visit);for catch in catches{block(&mut catch.body,visit);}if let Some(body)=finally_block{block(body,visit);}},
        Stmt::LocalType(ty)=>declaration(ty,visit),
        Stmt::ConstructorInvocation{args,..}=>for expr in args{expression(expr,visit);},
        Stmt::Block(body)|Stmt::LabeledBlock{body,..}=>block(body,visit),
        Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
    }
}
fn expression(expr:&mut Expr,visit:&mut impl FnMut(&mut InstanceInitializerDecl)) {
    match expr {
        Expr::FieldAccess(expr,_, _)|Expr::Unary{expr,..}|Expr::Cast{expr,..}|Expr::InstanceOf{expr,..}=>expression(expr,visit),
        Expr::ArrayAccess(a,b)|Expr::Binary{left:a,right:b,..}=>{expression(a,visit);expression(b,visit);},
        Expr::ArrayCreation{dimensions,initializer,..}=>{for expr in dimensions{expression(expr,visit);}if let Some(values)=initializer{for expr in values{expression(expr,visit);}}},
        Expr::ArrayInitializer(values)=>for expr in values{expression(expr,visit);},
        Expr::Ternary{origin: _,condition,then_expr,else_expr}=>{expression(condition,visit);expression(then_expr,visit);expression(else_expr,visit);},
        Expr::Switch{selector,cases}=>{expression(selector,visit);for case in cases{for label in &mut case.labels{if let SwitchLabel::Expr(expr)=label{expression(expr,visit);}}expression(&mut case.value,visit);}},
        Expr::Call{receiver,args,..}=>{if let Some(expr)=receiver{expression(expr,visit);}for expr in args{expression(expr,visit);}},
        Expr::New{qualifier,args,body,..}=>{if let Some(expr)=qualifier{expression(expr,visit);}for expr in args{expression(expr,visit);}if let Some(items)=body{for item in items{member(item,visit);}}},
        Expr::Lambda{body,..}=>match body{LambdaBody::Expr(expr)=>expression(expr,visit),LambdaBody::Block(body)=>block(body,visit)},
        Expr::MethodReference{receiver,..}=>if let Some(expr)=receiver{expression(expr,visit);},
        Expr::Literal(_)|Expr::Var(_, _)|Expr::This|Expr::Super|Expr::ClassLiteral(_, _)|Expr::Unsupported{..}|Expr::Raw(_)=>{},
    }
}

fn immutable_declaration(ty:&TypeDecl,visit:&mut impl FnMut(&InstanceInitializerDecl)) {
    for item in &ty.members{immutable_member(item,visit);}for value in &ty.static_init_blocks{immutable_block(&value.block,visit);}
}
fn immutable_member(item:&Member,visit:&mut impl FnMut(&InstanceInitializerDecl)) {
    match item {
        Member::InstanceInitializer(init)=>{visit(init);if let Some(body)=&init.frame.body{immutable_block(body,visit);}},
        Member::Field(field)=>if let Some(expr)=&field.initializer{immutable_expression(expr,visit);},
        Member::Method(method)=>if let Some(body)=&method.body{immutable_block(body,visit);},
        Member::Constructor(ctor)=>if let Some(body)=&ctor.body{immutable_block(body,visit);},
        Member::Type(ty)=>immutable_declaration(ty,visit),Member::Unsupported{..}=>{},
    }
}
fn immutable_block(body:&Block,visit:&mut impl FnMut(&InstanceInitializerDecl)){for stmt in &body.statements{immutable_statement(stmt,visit);}}
fn immutable_statement(stmt:&Stmt,visit:&mut impl FnMut(&InstanceInitializerDecl)) {
    match stmt {
        Stmt::VarDecl{initializer,..}|Stmt::Return(initializer)=>if let Some(expr)=initializer{immutable_expression(expr,visit);},
        Stmt::Assign{target,value}=>{immutable_expression(target,visit);immutable_expression(value,visit);},
        Stmt::Expr(expr)|Stmt::Throw(expr)=>immutable_expression(expr,visit),
        Stmt::If{condition,then_block,else_block}=>{immutable_expression(condition,visit);immutable_block(then_block,visit);if let Some(body)=else_block{immutable_block(body,visit);}},
        Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>{immutable_expression(condition,visit);immutable_block(body,visit);},
        Stmt::For{init,condition,update,body,..}=>{for stmt in init{immutable_statement(stmt,visit);}if let Some(expr)=condition{immutable_expression(expr,visit);}for expr in update{immutable_expression(expr,visit);}immutable_block(body,visit);},
        Stmt::EnhancedFor{iterable,body,..}=>{immutable_expression(iterable,visit);immutable_block(body,visit);},
        Stmt::Switch{selector,cases}=>{immutable_expression(selector,visit);for case in cases{for label in &case.labels{if let SwitchLabel::Expr(expr)=label{immutable_expression(expr,visit);}}for stmt in &case.statements{immutable_statement(stmt,visit);}}},
        Stmt::Try{resources,body,catches,finally_block}=>{for stmt in resources{immutable_statement(stmt,visit);}immutable_block(body,visit);for catch in catches{immutable_block(&catch.body,visit);}if let Some(body)=finally_block{immutable_block(body,visit);}},
        Stmt::LocalType(ty)=>immutable_declaration(ty,visit),
        Stmt::ConstructorInvocation{args,..}=>for expr in args{immutable_expression(expr,visit);},
        Stmt::Block(body)|Stmt::LabeledBlock{body,..}=>immutable_block(body,visit),
        Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
    }
}
fn immutable_expression(expr:&Expr,visit:&mut impl FnMut(&InstanceInitializerDecl)) {
    match expr {
        Expr::FieldAccess(expr,_, _)|Expr::Unary{expr,..}|Expr::Cast{expr,..}|Expr::InstanceOf{expr,..}=>immutable_expression(expr,visit),
        Expr::ArrayAccess(a,b)|Expr::Binary{left:a,right:b,..}=>{immutable_expression(a,visit);immutable_expression(b,visit);},
        Expr::ArrayCreation{dimensions,initializer,..}=>{for expr in dimensions{immutable_expression(expr,visit);}if let Some(values)=initializer{for expr in values{immutable_expression(expr,visit);}}},
        Expr::ArrayInitializer(values)=>for expr in values{immutable_expression(expr,visit);},
        Expr::Ternary{origin: _,condition,then_expr,else_expr}=>{immutable_expression(condition,visit);immutable_expression(then_expr,visit);immutable_expression(else_expr,visit);},
        Expr::Switch{selector,cases}=>{immutable_expression(selector,visit);for case in cases{for label in &case.labels{if let SwitchLabel::Expr(expr)=label{immutable_expression(expr,visit);}}immutable_expression(&case.value,visit);}},
        Expr::Call{receiver,args,..}=>{if let Some(expr)=receiver{immutable_expression(expr,visit);}for expr in args{immutable_expression(expr,visit);}},
        Expr::New{qualifier,args,body,..}=>{if let Some(expr)=qualifier{immutable_expression(expr,visit);}for expr in args{immutable_expression(expr,visit);}if let Some(items)=body{for item in items{immutable_member(item,visit);}}},
        Expr::Lambda{body,..}=>match body{LambdaBody::Expr(expr)=>immutable_expression(expr,visit),LambdaBody::Block(body)=>immutable_block(body,visit)},
        Expr::MethodReference{receiver,..}=>if let Some(expr)=receiver{immutable_expression(expr,visit);},
        Expr::Literal(_)|Expr::Var(_, _)|Expr::This|Expr::Super|Expr::ClassLiteral(_, _)|Expr::Unsupported{..}|Expr::Raw(_)=>{},
    }
}

pub(super) fn mutate_expression(expr:&mut Expr,visit:&mut impl FnMut(&mut InstanceInitializerDecl)){expression(expr,visit)}

pub(super) fn mutate_member(value:&mut Member,visit:&mut impl FnMut(&mut InstanceInitializerDecl)){member(value,visit)}
