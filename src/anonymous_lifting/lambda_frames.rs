//! Private preparation-cut capabilities, never serialized source authority.
use super::*;
use crate::original_string_type_binding::OriginalTypeCensusReceipt;

/// Constructed only after the entire ordered bound-unit/source/universe and
/// eligible declaration checks, before any controlled preparation mutation.
pub(super) struct BoundAnonymousLiftRoot<'receipt> {
    _receipt: &'receipt OriginalTypeCensusReceipt,
    snapshots: Vec<Program>,
}
impl<'receipt> BoundAnonymousLiftRoot<'receipt> {
    pub(super) fn admits_retained_anonymous(&self, context: &VerifiedAnonymousClassContext) -> bool {
        self._receipt.admits_retained_anonymous(context)
    }

    pub(super) fn checked(
        units: &[(&Program, &str, crate::original_java_authority::OriginalTypeUnitRole)],
        receipt: &'receipt OriginalTypeCensusReceipt,
    ) -> Result<Self, String> {
        let census=units.iter().map(|(program,source,_)|(*program,*source)).collect::<Vec<_>>();
        if !receipt.matches_current_bound_units(&census) {
            return Err("lambda lift root requires the exact complete bound-unit census".into());
        }
        Ok(Self { _receipt: receipt, snapshots: units.iter().filter(|(_, _, role)|
            *role != crate::original_java_authority::OriginalTypeUnitRole::Summary)
            .map(|(program, _, _)| (*program).clone()).collect() })
    }
    pub(super) fn member_frame<'frame>(&'frame self, owner: &TypeDecl, member: &Member)
        -> Option<LambdaLiftFrame<'frame, 'receipt>>
    {
        // Full owner and member snapshots include original identities, spans,
        // staticness, binders and every pre-mutation body. No ordinal pairing.
        let mut owners=Vec::new();
        for unit in &self.snapshots { all_types(&unit.types, &mut owners); }
        let mut matches=owners.into_iter().filter(|candidate| *candidate==owner);
        let selected=matches.next()?;
        if matches.next().is_some() { return None; }
        if selected.source_names.as_ref()?.original_declaration.is_none()
            || selected.members.iter().filter(|candidate| *candidate==member).count()!=1
        { return None; }
        Some(LambdaLiftFrame { root:self, member:Arc::new(member.clone()), ancestors:Vec::new() })
    }
}

pub(super) struct LambdaLiftFrame<'frame, 'receipt> {
    root: &'frame BoundAnonymousLiftRoot<'receipt>,
    member: Arc<Member>,
    ancestors: Vec<Expr>,
}
impl<'frame,'receipt> LambdaLiftFrame<'frame,'receipt> {
    pub(super) fn enter_lambda(&self, current: &Expr) -> Option<Self> {
        if !matches!(current, Expr::Lambda{..}) { return None; }
        let mut paths=Vec::new();
        let mut snapshot=(*self.member).clone();
        fn visit(expr:&mut Expr, ancestors:&mut Vec<Expr>, paths:&mut Vec<(Vec<Expr>,Expr)>) {
            if let Expr::Lambda {..}=expr {
                let original=expr.clone(); paths.push((ancestors.clone(),original.clone()));
                ancestors.push(original);
                match expr {Expr::Lambda{body:LambdaBody::Expr(body),..}=>visit(body,ancestors,paths),
                    Expr::Lambda{body:LambdaBody::Block(body),..}=>walk_block_exprs(body,&mut |expr|visit(expr,ancestors,paths)),_=>unreachable!()}
                ancestors.pop(); return;
            }
            if let Expr::New{qualifier,args,body:Some(_),..}=expr {
                if let Some(qualifier)=qualifier { visit(qualifier,ancestors,paths); }
                for arg in args { visit(arg,ancestors,paths); }
                return; // A pending anonymous body owns its own callable scope.
            }
            walk_expr_children(expr,&mut |expr|visit(expr,ancestors,paths));
        }
        match &mut snapshot {
            Member::Method(method)=>walk_block_exprs(method.body.as_mut()?,&mut |expr|visit(expr,&mut Vec::new(),&mut paths)),
            Member::Field(field)=>visit(field.initializer.as_mut()?,&mut Vec::new(),&mut paths),
            _=>return None,
        }
        let mut selected=paths.into_iter().filter(|(parents,lambda)|
            parents==&self.ancestors && lambda==current);
        let (_,lambda)=selected.next()?;
        if selected.next().is_some() { return None; } // identical/moved clones do not gain authority
        let mut ancestors=self.ancestors.clone();ancestors.push(lambda);
        Some(Self{root:self.root,member:Arc::clone(&self.member),ancestors})
    }
    pub(super) fn permits_site(&self, original:&OriginalAnonymousClassId)->bool {
        let Some(lambda)=self.ancestors.last() else { return true; }; // existing outer-frame slice
        let mut sites=Vec::new();
        fn visit(expr:&mut Expr, sites:&mut Vec<OriginalAnonymousClassId>) {
            if matches!(expr,Expr::Lambda{..}) { return; }
            if let Expr::New{origin,qualifier,args,body:Some(_),..}=expr {
                if let Some(site)=origin.anonymous_class(){sites.push(site.clone());}
                if let Some(value)=qualifier{visit(value,sites);}for arg in args{visit(arg,sites);}return;
            }
            walk_expr_children(expr,&mut |expr|visit(expr,sites));
        }
        let mut lambda=lambda.clone();
        match &mut lambda {Expr::Lambda{body:LambdaBody::Expr(body),..}=>visit(body,&mut sites),
            Expr::Lambda{body:LambdaBody::Block(body),..}=>walk_block_exprs(body,&mut |expr|visit(expr,&mut sites)),_=>return false}
        original.enclosing_callable().is_some()
            && sites.iter().filter(|site|*site==original).count()==1
            && sites.iter().all(|site|site.enclosing_callable()==original.enclosing_callable())
    }
}
