//! Callable-local structural paths. Only the exact final body may interpret a
//! path; paths alone, local names and copied original IDs convey no authority.
use crate::java_ir::*;
#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
pub(super) struct BodyPath(pub(super) Vec<usize>);
pub(super) enum Site<'a> { Expression(&'a Expr), Local(&'a Stmt), EnhancedVariable(&'a Stmt) }
fn child(path:&BodyPath,tag:usize,index:usize)->BodyPath {let mut path=path.0.clone();path.extend([tag,index]);BodyPath(path)}
pub(super) fn sites<'a>(body:&'a Block,visit:&mut impl FnMut(BodyPath,Site<'a>)) {
    block(body,&BodyPath(Vec::new()),visit);
}
fn block<'a>(body:&'a Block,path:&BodyPath,visit:&mut impl FnMut(BodyPath,Site<'a>)) {
    for(index,value)in body.statements.iter().enumerate(){statement(value,&child(path,0,index),visit);}
}
fn statement<'a>(value:&'a Stmt,path:&BodyPath,visit:&mut impl FnMut(BodyPath,Site<'a>)) {
    match value {
        Stmt::VarDecl{initializer,..}=>{visit(path.clone(),Site::Local(value));if let Some(expr)=initializer{expression(expr,&child(path,1,0),visit);}},
        Stmt::Expr(expr)|Stmt::Throw(expr)=>expression(expr,&child(path,1,0),visit),
        Stmt::Return(expr)=>if let Some(expr)=expr{expression(expr,&child(path,1,0),visit);},
        Stmt::Assign{target,value}=>{expression(target,&child(path,1,0),visit);expression(value,&child(path,1,1),visit);},
        Stmt::If{condition,then_block,else_block}=>{expression(condition,&child(path,1,0),visit);block(then_block,&child(path,2,0),visit);if let Some(body)=else_block{block(body,&child(path,2,1),visit);}},
        Stmt::While{condition,body,..}=>{expression(condition,&child(path,1,0),visit);block(body,&child(path,2,0),visit);},
        Stmt::DoWhile{body,condition,..}=>{block(body,&child(path,2,0),visit);expression(condition,&child(path,1,0),visit);},
        Stmt::For{init,condition,update,body,..}=>{for(i,value)in init.iter().enumerate(){statement(value,&child(path,3,i),visit);}if let Some(value)=condition{expression(value,&child(path,1,0),visit);}for(i,value)in update.iter().enumerate(){expression(value,&child(path,4,i),visit);}block(body,&child(path,2,0),visit);},
        Stmt::EnhancedFor{iterable,body,..}=>{visit(path.clone(),Site::EnhancedVariable(value));expression(iterable,&child(path,1,0),visit);block(body,&child(path,2,0),visit);},
        Stmt::Switch{selector,cases}=>{expression(selector,&child(path,1,0),visit);for(i,case)in cases.iter().enumerate(){let case_path=child(path,5,i);for(j,label)in case.labels.iter().enumerate(){if let SwitchLabel::Expr(value)=label{expression(value,&child(&case_path,6,j),visit);}}for(j,value)in case.statements.iter().enumerate(){statement(value,&child(&case_path,0,j),visit);}}},
        Stmt::Try{resources,body,catches,finally_block}=>{for(i,value)in resources.iter().enumerate(){statement(value,&child(path,7,i),visit);}block(body,&child(path,2,0),visit);for(i,catch)in catches.iter().enumerate(){block(&catch.body,&child(path,8,i),visit);}if let Some(body)=finally_block{block(body,&child(path,2,1),visit);}},
        Stmt::ConstructorInvocation{args,..}=>for(i,value)in args.iter().enumerate(){expression(value,&child(path,9,i),visit);},
        Stmt::Block(body)|Stmt::LabeledBlock{body,..}=>block(body,&child(path,2,0),visit),
        Stmt::LocalType(_)|Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
    }
}
fn expression<'a>(value:&'a Expr,path:&BodyPath,visit:&mut impl FnMut(BodyPath,Site<'a>)) {
    visit(path.clone(),Site::Expression(value));
    match value {
        Expr::FieldAccess(value,_, _)|Expr::Unary{expr:value,..}|Expr::Cast{expr:value,..}|Expr::InstanceOf{expr:value,..}=>expression(value,&child(path,10,0),visit),
        Expr::ArrayAccess(a,b)|Expr::Binary{left:a,right:b,..}=>{expression(a,&child(path,10,0),visit);expression(b,&child(path,10,1),visit);},
        Expr::Ternary{origin: _,condition,then_expr,else_expr}=>{expression(condition,&child(path,10,0),visit);expression(then_expr,&child(path,10,1),visit);expression(else_expr,&child(path,10,2),visit);},
        Expr::ArrayCreation{dimensions,initializer,..}=>{for(i,value)in dimensions.iter().enumerate(){expression(value,&child(path,11,i),visit);}if let Some(values)=initializer{for(i,value)in values.iter().enumerate(){expression(value,&child(path,12,i),visit);}}},
        Expr::ArrayInitializer(values)=>for(i,value)in values.iter().enumerate(){expression(value,&child(path,12,i),visit);},
        Expr::Call{receiver,args,..}|Expr::New{qualifier:receiver,args,..}=>{if let Some(value)=receiver{expression(value,&child(path,10,0),visit);}for(i,value)in args.iter().enumerate(){expression(value,&child(path,13,i),visit);}},
        Expr::MethodReference{receiver,..}=>if let Some(value)=receiver{expression(value,&child(path,10,0),visit);},
        Expr::Switch{selector,cases}=>{expression(selector,&child(path,10,0),visit);for(i,case)in cases.iter().enumerate(){let case_path=child(path,14,i);for(j,label)in case.labels.iter().enumerate(){if let SwitchLabel::Expr(value)=label{expression(value,&child(&case_path,6,j),visit);}}expression(&case.value,&child(&case_path,10,0),visit);}},
        Expr::Lambda{body,..}=>match body{LambdaBody::Expr(value)=>expression(value,&child(path,15,0),visit),LambdaBody::Block(body)=>block(body,&child(path,15,1),visit)},
        Expr::Literal(_)|Expr::Var(_, _)|Expr::This|Expr::Super|Expr::ClassLiteral(_, _)|Expr::Unsupported{..}|Expr::Raw(_)=>{},
    }
}
pub(super) fn role_expression(value:&Expr)->bool {matches!(value,Expr::Cast{..}|Expr::InstanceOf{..}|Expr::ArrayCreation{..}|Expr::ClassLiteral(_, _)|Expr::Call{..}|Expr::New{..}|Expr::FieldAccess(..)|Expr::MethodReference{..})}
