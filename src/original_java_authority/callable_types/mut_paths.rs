use crate::java_ir::*;
use super::paths::BodyPath;
pub(super) enum SiteMut<'a> { Expression(&'a mut Expr), Local(&'a mut Stmt), EnhancedVariable(&'a mut Stmt) }
fn child(path:&BodyPath,tag:usize,index:usize)->BodyPath {let mut path=path.0.clone();path.extend([tag,index]);BodyPath(path)}
pub(super) fn sites_mut(body:&mut Block,visit:&mut impl FnMut(BodyPath,SiteMut<'_>)) {
    block(body,&BodyPath(Vec::new()),visit);
}
fn block(body:&mut Block,path:&BodyPath,visit:&mut impl FnMut(BodyPath,SiteMut<'_>)) {
    for(index,value)in body.statements.iter_mut().enumerate(){statement(value,&child(path,0,index),visit);}
}
fn statement(value:&mut Stmt,path:&BodyPath,visit:&mut impl FnMut(BodyPath,SiteMut<'_>)) {
    if matches!(value,Stmt::VarDecl{..}){visit(path.clone(),SiteMut::Local(value));}
    if matches!(value,Stmt::EnhancedFor{..}){visit(path.clone(),SiteMut::EnhancedVariable(value));}
    match value {
        Stmt::VarDecl{initializer,..}=>{if let Some(expr)=initializer{expression(expr,&child(path,1,0),visit);}},
        Stmt::Expr(expr)|Stmt::Throw(expr)=>expression(expr,&child(path,1,0),visit),
        Stmt::Return(expr)=>if let Some(expr)=expr{expression(expr,&child(path,1,0),visit);},
        Stmt::Assign{target,value}=>{expression(target,&child(path,1,0),visit);expression(value,&child(path,1,1),visit);},
        Stmt::If{condition,then_block,else_block}=>{expression(condition,&child(path,1,0),visit);block(then_block,&child(path,2,0),visit);if let Some(body)=else_block{block(body,&child(path,2,1),visit);}},
        Stmt::While{condition,body,..}=>{expression(condition,&child(path,1,0),visit);block(body,&child(path,2,0),visit);},
        Stmt::DoWhile{body,condition,..}=>{block(body,&child(path,2,0),visit);expression(condition,&child(path,1,0),visit);},
        Stmt::For{init,condition,update,body,..}=>{for(i,value)in init.iter_mut().enumerate(){statement(value,&child(path,3,i),visit);}if let Some(value)=condition{expression(value,&child(path,1,0),visit);}for(i,value)in update.iter_mut().enumerate(){expression(value,&child(path,4,i),visit);}block(body,&child(path,2,0),visit);},
        Stmt::EnhancedFor{iterable,body,..}=>{expression(iterable,&child(path,1,0),visit);block(body,&child(path,2,0),visit);},
        Stmt::Switch{selector,cases}=>{expression(selector,&child(path,1,0),visit);for(i,case)in cases.iter_mut().enumerate(){let case_path=child(path,5,i);for(j,label)in case.labels.iter_mut().enumerate(){if let SwitchLabel::Expr(value)=label{expression(value,&child(&case_path,6,j),visit);}}for(j,value)in case.statements.iter_mut().enumerate(){statement(value,&child(&case_path,0,j),visit);}}},
        Stmt::Try{resources,body,catches,finally_block}=>{for(i,value)in resources.iter_mut().enumerate(){statement(value,&child(path,7,i),visit);}block(body,&child(path,2,0),visit);for(i,catch)in catches.iter_mut().enumerate(){block(&mut catch.body,&child(path,8,i),visit);}if let Some(body)=finally_block{block(body,&child(path,2,1),visit);}},
        Stmt::ConstructorInvocation{args,..}=>for(i,value)in args.iter_mut().enumerate(){expression(value,&child(path,9,i),visit);},
        Stmt::Block(body)|Stmt::LabeledBlock{body,..}=>block(body,&child(path,2,0),visit),
        Stmt::LocalType(_)|Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
    }
}
fn expression(value:&mut Expr,path:&BodyPath,visit:&mut impl FnMut(BodyPath,SiteMut<'_>)) {
    visit(path.clone(),SiteMut::Expression(value));
    match value {
        Expr::FieldAccess(value,_, _)|Expr::Unary{expr:value,..}|Expr::Cast{expr:value,..}|Expr::InstanceOf{expr:value,..}=>expression(value,&child(path,10,0),visit),
        Expr::ArrayAccess(a,b)|Expr::Binary{left:a,right:b,..}=>{expression(a,&child(path,10,0),visit);expression(b,&child(path,10,1),visit);},
        Expr::Ternary{origin: _,condition,then_expr,else_expr}=>{expression(condition,&child(path,10,0),visit);expression(then_expr,&child(path,10,1),visit);expression(else_expr,&child(path,10,2),visit);},
        Expr::ArrayCreation{dimensions,initializer,..}=>{for(i,value)in dimensions.iter_mut().enumerate(){expression(value,&child(path,11,i),visit);}if let Some(values)=initializer{for(i,value)in values.iter_mut().enumerate(){expression(value,&child(path,12,i),visit);}}},
        Expr::ArrayInitializer(values)=>for(i,value)in values.iter_mut().enumerate(){expression(value,&child(path,12,i),visit);},
        Expr::Call{receiver,args,..}|Expr::New{qualifier:receiver,args,..}=>{if let Some(value)=receiver{expression(value,&child(path,10,0),visit);}for(i,value)in args.iter_mut().enumerate(){expression(value,&child(path,13,i),visit);}},
        Expr::MethodReference{receiver,..}=>if let Some(value)=receiver{expression(value,&child(path,10,0),visit);},
        Expr::Switch{selector,cases}=>{expression(selector,&child(path,10,0),visit);for(i,case)in cases.iter_mut().enumerate(){let case_path=child(path,14,i);for(j,label)in case.labels.iter_mut().enumerate(){if let SwitchLabel::Expr(value)=label{expression(value,&child(&case_path,6,j),visit);}}expression(&mut case.value,&child(&case_path,10,0),visit);}},
        Expr::Lambda{body,..}=>match body{LambdaBody::Expr(value)=>expression(value,&child(path,15,0),visit),LambdaBody::Block(body)=>block(body,&child(path,15,1),visit)},
        Expr::Literal(_)|Expr::Var(_, _)|Expr::This|Expr::Super|Expr::ClassLiteral(_, _)|Expr::Unsupported{..}|Expr::Raw(_)=>{},
    }
}
