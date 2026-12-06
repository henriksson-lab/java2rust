//! Logical declarations of one exact current compiler program. Captured local
//! roots remain physical declarations; only recorded actual copies are quotiented.
use super::*;

#[derive(Clone,PartialEq)]
enum Frame {
    Type(Option<OriginalDeclarationId>),
    Callable(Option<OriginalDeclarationId>,crate::diagnostics::Span),
    Field(Option<OriginalDeclarationId>,crate::diagnostics::Span),
    Initializer(crate::diagnostics::Span,bool),
    Static(usize),
    Lambda(Option<OriginalFunctionalSiteId>),
    Anonymous(Option<OriginalAnonymousClassId>),
}

pub(crate) struct SourceDeclarationSite<'a> {
    owner:&'a TypeDecl,
    local:bool,
    path:Vec<Frame>,
}
impl<'a> SourceDeclarationSite<'a> {
    pub(crate) fn owner(&self)->&'a TypeDecl {self.owner}
    pub(crate) fn is_local(&self)->bool {self.local}
    pub(crate) fn same_position(&self,other:&Self)->bool {self.local==other.local&&self.path==other.path}
}

/// Syntax occurrences only; callers still need the owned snapshot/census.
pub(crate) fn source_declaration_sites(program:&Program)->Vec<SourceDeclarationSite<'_>> {
    sites(program,&[])
}
fn sites<'a>(program:&'a Program,skip:&[&TypeDecl])->Vec<SourceDeclarationSite<'a>> {
    fn owner<'a>(ty:&'a TypeDecl,local:bool,path:&[Frame],out:&mut Vec<SourceDeclarationSite<'a>>) {
        out.push(SourceDeclarationSite {owner:ty,local,path:path.to_vec()});
        let mut path=path.to_vec();path.push(Frame::Type(constant_fields::owner_identity(ty).cloned()));
        for value in &ty.members {member(value,&path,out);}
        for (index,init) in ty.static_init_blocks.iter().enumerate() {
            let mut here=path.clone();here.push(Frame::Static(index));block(&init.block,&here,out);
        }
    }
    fn member<'a>(value:&'a Member,path:&[Frame],out:&mut Vec<SourceDeclarationSite<'a>>) {
        let mut here=path.to_vec();
        match value {
            Member::Type(ty)=>owner(ty,false,path,out),
            Member::Method(method)=>{
                let id=method.original_type_context.as_ref().and_then(|index|index.named_declaration_at(method.span,"method_declaration")).cloned();
                here.push(Frame::Callable(id,method.span));if let Some(body)=&method.body{block(body,&here,out);}
            },
            Member::Constructor(ctor)=>{
                let id=ctor.original_type_context.as_ref().and_then(|index|index.named_declaration_at(ctor.span,"constructor_declaration")).cloned();
                here.push(Frame::Callable(id,ctor.span));if let Some(body)=&ctor.body{block(body,&here,out);}
            },
            Member::Field(field)=>{
                here.push(Frame::Field(field.original_type_use.as_ref().map(|use_|use_.declaration().clone()),field.span));
                if let Some(value)=&field.initializer{expr(value,&here,out);}
            },
            Member::InstanceInitializer(init)=>{here.push(Frame::Initializer(init.span(),false));block(init.body(),&here,out);},
            Member::Unsupported{..}=>{},
        }
    }
    fn block<'a>(body:&'a Block,path:&[Frame],out:&mut Vec<SourceDeclarationSite<'a>>) {for value in &body.statements{stmt(value,path,out);}}
    fn stmt<'a>(value:&'a Stmt,path:&[Frame],out:&mut Vec<SourceDeclarationSite<'a>>) {
        match value {
            Stmt::LocalType(ty)=>owner(ty,true,path,out),
            Stmt::VarDecl{initializer,..}|Stmt::Return(initializer)=>if let Some(value)=initializer{expr(value,path,out);},
            Stmt::Assign{target,value}=>{expr(target,path,out);expr(value,path,out);},
            Stmt::Expr(value)|Stmt::Throw(value)=>expr(value,path,out),
            Stmt::If{condition,then_block,else_block}=>{expr(condition,path,out);block(then_block,path,out);if let Some(value)=else_block{block(value,path,out);}},
            Stmt::While{condition,body,..}|Stmt::DoWhile{condition,body,..}=>{expr(condition,path,out);block(body,path,out);},
            Stmt::For{init,condition,update,body,..}=>{for value in init{stmt(value,path,out);}if let Some(value)=condition{expr(value,path,out);}for value in update{expr(value,path,out);}block(body,path,out);},
            Stmt::EnhancedFor{iterable,body,..}=>{expr(iterable,path,out);block(body,path,out);},
            Stmt::Switch{selector,cases}=>{expr(selector,path,out);for case in cases{for label in &case.labels{if let SwitchLabel::Expr(value)=label{expr(value,path,out);}}for value in &case.statements{stmt(value,path,out);}}},
            Stmt::Try{resources,body,catches,finally_block}=>{for value in resources{stmt(value,path,out);}block(body,path,out);for catch in catches{block(&catch.body,path,out);}if let Some(value)=finally_block{block(value,path,out);}},
            Stmt::ConstructorInvocation{args,..}=>for value in args{expr(value,path,out);},
            Stmt::Block(value)|Stmt::LabeledBlock{body:value,..}=>block(value,path,out),
            Stmt::Break(_)|Stmt::Continue(_)|Stmt::Unsupported(_)=>{},
        }
    }
    fn expr<'a>(value:&'a Expr,path:&[Frame],out:&mut Vec<SourceDeclarationSite<'a>>) {
        match value {
            Expr::FieldAccess(value,_,_)|Expr::Unary{expr:value,..}|Expr::Cast{expr:value,..}|Expr::InstanceOf{expr:value,..}=>expr(value,path,out),
            Expr::ArrayAccess(a,b)|Expr::Binary{left:a,right:b,..}=>{expr(a,path,out);expr(b,path,out);},
            Expr::ArrayCreation{dimensions,initializer,..}=>{for value in dimensions{expr(value,path,out);}if let Some(values)=initializer{for value in values{expr(value,path,out);}}},
            Expr::ArrayInitializer(values)=>for value in values{expr(value,path,out);},
            Expr::Ternary{condition,then_expr,else_expr,..}=>{expr(condition,path,out);expr(then_expr,path,out);expr(else_expr,path,out);},
            Expr::Switch{selector,cases}=>{expr(selector,path,out);for case in cases{for label in &case.labels{if let SwitchLabel::Expr(value)=label{expr(value,path,out);}}expr(&case.value,path,out);}},
            Expr::Call{receiver,args,..}=>{if let Some(value)=receiver{expr(value,path,out);}for value in args{expr(value,path,out);}},
            Expr::New{origin,qualifier,args,body,..}=>{
                if let Some(value)=qualifier{expr(value,path,out);}for value in args{expr(value,path,out);}
                if let Some(members)=body{let mut nested=path.to_vec();nested.push(Frame::Anonymous(origin.anonymous_class().cloned()));for value in members{member(value,&nested,out);}}
            },
            Expr::Lambda{origin,body,..}=>{let mut nested=path.to_vec();nested.push(Frame::Lambda(origin.original_site().cloned()));match body{LambdaBody::Expr(value)=>expr(value,&nested,out),LambdaBody::Block(body)=>block(body,&nested,out)}},
            Expr::MethodReference{receiver,..}=>if let Some(value)=receiver{expr(value,path,out);},
            Expr::Literal(_)|Expr::Var(_,_)|Expr::This|Expr::Super|Expr::ClassLiteral(_,_)|Expr::Unsupported{..}|Expr::Raw(_)=>{},
        }
    }
    let mut result=Vec::new();for ty in &program.types{if !skip.iter().any(|copy|std::ptr::eq(*copy,ty)){owner(ty,false,&[],&mut result);}}result
}

pub(crate) struct CurrentCaptureDeclarationProjection<'a> {
    declarations:Vec<SourceDeclarationSite<'a>>,
    copies:Vec<(&'a TypeDecl,&'a TypeDecl)>,
    universe:&'a Arc<InitializerUniverse>,
}
impl<'a> CurrentCaptureDeclarationProjection<'a> {
    pub(crate) fn declarations(&self)->&[SourceDeclarationSite<'a>] {&self.declarations}
    pub(crate) fn logical_owner(&self,actual:&TypeDecl)->Option<&'a TypeDecl> {
        self.declarations.iter().find(|site|std::ptr::eq(site.owner,actual)).map(|site|site.owner)
            .or_else(||self.copies.iter().find(|(copy,_)|std::ptr::eq(*copy,actual)).map(|(_,source)|*source))
    }
    /// Actual capture preserves this private universe allocation. Equal source
    /// bytes from another owned analysis execution are not the same lineage.
    pub(crate) fn shares_capture_universe(&self,saved:&Program)->bool {
        !self.copies.is_empty() && saved.initializer_type_context.as_ref()
            .is_some_and(|origin|Arc::ptr_eq(self.universe,&origin.universe))
    }
}

pub(crate) fn current_capture_declaration_projection(program:&Program)->Result<CurrentCaptureDeclarationProjection<'_>,String> {
    let pass=begin(program);
    if !pass.valid || pass.universe.is_none(){return Err("declaration projection requires its exact owned current program".into());}
    let origin=program.initializer_type_context.as_ref().ok_or("declaration projection has no current continuation")?;
    origin.universe.environment.validate_unchanged()?;
    let mut roots:Vec<&TypeDecl>=Vec::new();
    for derivation in &origin.local_captures {
        let mut matching=program.types.iter().filter(|ty|constant_fields::owner_identity(ty)==Some(&derivation.root));
        let root=matching.next().ok_or("captured declaration root omitted")?;
        if matching.next().is_some() || roots.iter().any(|old|std::ptr::eq(*old,root)){return Err("captured declaration root duplicated".into());}
        roots.push(root);
    }
    let declarations=sites(program,&roots);
    let mut copies=Vec::new();
    for (derivation,root) in origin.local_captures.iter().zip(roots) {
        let mut matching=declarations.iter().filter(|site|site.local&&constant_fields::owner_identity(site.owner)==Some(&derivation.root));
        let source=matching.next().ok_or("captured declaration has no actual lexical local owner")?.owner;
        if matching.next().is_some() || !capture_core_matches(source,root,derivation.prefix){return Err("captured declaration differs from its unique actual lexical derivation".into());}
        copies.push((root,source));
    }
    for site in &declarations {
        if site.owner.compiler_anonymous_origin.is_none()
            && constant_fields::owner_identity(site.owner).is_none(){return Err("logical declaration lacks its exact original identity".into());}
        if site.path.is_empty() && site.owner.source_names.is_none() && site.owner.compiler_anonymous_origin.is_none(){return Err("unrecorded unnamed root declaration cannot be projected".into());}
    }
    Ok(CurrentCaptureDeclarationProjection {declarations,copies,universe:&origin.universe})
}
