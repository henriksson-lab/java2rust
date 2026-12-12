//! Current-body identity layered over original constructor declaration metadata.
//! Full snapshots are intentional: retaining an origin alone does not preserve
//! constructor operands, evaluation order, allocation type or chain semantics.
use super::*;
use crate::original_java_authority::{ConstructorEdgeKind, OriginalDeclarationId,
    OriginalExecutableContext, PreparedOriginalConstructorSelection};

#[derive(Debug)]
pub(crate) struct PreparedConstructorBodyScope<'a> {
    replay: &'a PreparedOriginalTypeUnits,
    current: &'a Program,
}
/// No public constructor. This proves current body identity and original
/// selection only; a native operation/effects contract is still required.
#[derive(Debug)]
pub(crate) struct PreparedCurrentConstructorSelection<'a> {
    original: &'a PreparedOriginalConstructorSelection,
    current: &'a Program,
}
/// A current expression joined to immutable original METHOD metadata. This
/// certifies declaration selection, never an executable backend or SOURCE ABI.
#[derive(Debug)]
pub(crate) struct PreparedCurrentMethodSelection<'a> {
    original: &'a crate::original_java_authority::PreparedOriginalMethodSelection,
}
/// A current expression joined to immutable FIELD selection metadata.
/// The result grants no field read, initialization or backend implementation.
#[derive(Debug)]
pub(crate) struct PreparedCurrentFieldSelection<'a> {
    original: &'a crate::original_java_authority::PreparedOriginalFieldSelection,
}
impl PreparedCurrentFieldSelection<'_> {
    pub(crate) fn original_selection(&self) -> &crate::original_java_authority::PreparedOriginalFieldSelection {
        self.original
    }
}
impl<'a> PreparedCurrentMethodSelection<'a> {
    pub(crate) fn original_selection(&self) -> &'a crate::original_java_authority::PreparedOriginalMethodSelection {
        self.original
    }
}
impl PreparedCurrentConstructorSelection<'_> {
    pub(crate) fn original_selection(&self) -> &PreparedOriginalConstructorSelection { self.original }
    pub(crate) fn current_program(&self) -> &Program { self.current }
}
impl PreparedOriginalTypeUnits {
    /// METHOD observation only across the compiler's sealed capture append.
    /// The actual logical named owner must still have its complete registered
    /// resolver image. No scope or captured constructor replay is returned.
    pub(crate) fn capture_preserved_named_method_selection<'a>(
        &'a self, current: &'a Program, owner: &TypeDecl, expr: &Expr,
    ) -> Result<Option<PreparedCurrentMethodSelection<'a>>, String> {
        let projection=crate::original_java_authority::current_capture_declaration_projection(current)?;
        if owner.source_names.is_none()
            || !projection.logical_owner(owner).is_some_and(|logical|std::ptr::eq(logical,owner))
            || !self.matches_current_declaration_census(current)
        {return Ok(None);}
        let Expr::Call {origin,..}=expr else{return Ok(None);};
        let Some(site)=origin.original_site() else{return Ok(None);};
        let mut occurrences=0;
        crate::semantic_analysis::walk_type_exprs(owner,&mut |candidate|
            if std::ptr::eq(candidate,expr){occurrences+=1;});
        if occurrences!=1{return Ok(None);}
        let try_saved=|saved:&Program|->Result<bool,String>{
            if !projection.shares_capture_universe(saved){return Ok(false);}
            let Some(scope)=self.constructor_body_scope(saved)? else{return Ok(false);};
            let matching=crate::original_java_authority::source_declaration_sites(saved)
                .into_iter().map(|site|site.owner())
                .filter(|candidate|candidate.source_names==owner.source_names).collect::<Vec<_>>();
            if matching.len()!=1 || !crate::original_java_authority::exact_type_image(matching[0],owner){return Ok(false);}
            let mut calls=0;
            let mut selected=false;
            let mut error=None;
            crate::semantic_analysis::walk_type_exprs(matching[0],&mut |candidate|
                if matches!(candidate,Expr::Call{origin,..} if origin.original_site()==Some(site))
                    && crate::original_java_authority::exact_expr_image(candidate,expr){
                    calls+=1;
                    match scope.method_selection(matching[0],candidate) {
                        Ok(Some(_))=>selected=true,
                        Ok(None)=>{},
                        Err(reason)=>error=Some(reason),
                    }
                });
            if let Some(error)=error{return Err(error);}
            Ok(calls==1&&selected)
        };
        let mut proved=false;
        for saved in std::iter::once(&self.namespace).chain(self.inputs.iter()) {
            if try_saved(saved)? {proved=true;break;}
        }
        if !proved {
            let published=self.resolved_constructor_programs.lock()
                .map_err(|_|"constructor resolver publication is poisoned")?
                .iter().map(|(_,saved)|std::sync::Arc::clone(saved)).collect::<Vec<_>>();
            for saved in &published {
                if try_saved(saved)? {proved=true;break;}
            }
        }
        if !proved{return Ok(None);}
        // The saved ordinary scope selected this exact immutable catalogue
        // site. Requery it independently of the borrowed snapshot lock; only
        // original METHOD metadata escapes, never its body replay scope.
        let Some(catalogue)=self.method_selections() else{return Ok(None);};
        Ok(catalogue.selection_for_call_snapshot(site)?.map(|original|PreparedCurrentMethodSelection {original}))
    }

    fn constructor_input_key(&self, input: &Program) -> Option<usize> {
        if exact_program_image(input,&self.namespace) { return Some(usize::MAX); }
        self.inputs.iter().position(|saved| exact_program_image(saved,input))
    }
    pub(crate) fn publish_resolved_constructor_replay(&self,
        permit: crate::resolve::ResolvedConstructorReplayPublication<'_>,
    ) -> Result<(), String> {
        if self.constructor_selections().is_none() { return Ok(()); }
        let key = self.constructor_input_key(permit.input())
            .ok_or("constructor resolver publication differs from its prepared input")?;
        let mut published = self.resolved_constructor_programs.lock()
            .map_err(|_| "constructor resolver publication is poisoned")?;
        // Different real resolver contexts may decorate one input differently.
        // Only the resolver can mint the publication; retaining each actual
        // output grants structural identity, never backend/facts permission.
        if !published.iter().any(|(input, previous)| *input == key && exact_program_image(previous.as_ref(),permit.resolved())) {
            published.push((key, std::sync::Arc::new(permit.resolved().clone())));
        }
        Ok(())
    }
    pub(crate) fn constructor_body_scope<'a>(&'a self, current: &'a Program)
        -> Result<Option<PreparedConstructorBodyScope<'a>>, String> {
        let Some(catalogue) = self.constructor_selections() else { return Ok(None); };
        catalogue.validate_environment()?;
        let exact_input = self.constructor_input_key(current).is_some();
        let exact_resolved = self.resolved_constructor_programs.lock()
            .map_err(|_| "constructor resolver publication is poisoned")?
            .iter().any(|(_, published)| exact_program_image(published.as_ref(),current));
        if !exact_input && !exact_resolved { return Ok(None); }
        Ok(Some(PreparedConstructorBodyScope { replay: self, current }))
    }
}
impl<'a> PreparedConstructorBodyScope<'a> {
    /// Explicit emitting context prevents a genuine saved field node in a
    /// different callable of this same SOURCE owner from donating authority.
    pub(crate) fn field_selection_in_context(
        &self, owner: &TypeDecl, emitting: &OriginalExecutableContext, current: &Expr,
    ) -> Result<Option<PreparedCurrentFieldSelection<'a>>, String> {
        let origin = match current {
            Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => origin,
            _ => return Ok(None),
        };
        if origin.field_selection_site().is_none_or(|site| site.executable_context() != emitting) { return Ok(None); }
        self.field_selection(owner, current)
    }
    pub(crate) fn field_selection(
        &self, owner: &TypeDecl, current: &Expr,
    ) -> Result<Option<PreparedCurrentFieldSelection<'a>>, String> {
        if !self.contains_current_type(owner) { return Ok(None); }
        let origin = match current {
            Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => origin,
            _ => return Ok(None),
        };
        let Some(site) = origin.field_selection_site() else { return Ok(None); };
        let context = site.executable_context();
        let belongs = owner.members.iter().any(|member| {
            named_executable_context(member).as_ref() == Some(context)
                || matches!((context, member),
                    (OriginalExecutableContext::FieldInitializer { field, .. }, Member::Field(current))
                    if current.original_type_use.as_ref().map(|origin| origin.declaration()) == Some(field))
        }) || matches!(context, OriginalExecutableContext::InitializerBlock { owner: id, .. }
            if owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(id));
        if !belongs { return Ok(None); }
        let mut occurrences = 0;
        let roots = visit_context(self.current, context, &mut |expression| {
            if expression.value_origin().and_then(|origin| origin.field_selection_site()) == Some(site)
                && exact_expr_image(expression,current) { occurrences += 1; }
        });
        if roots != 1 || occurrences != 1 { return Ok(None); }
        let Some(catalogue) = self.replay.field_selections() else { return Ok(None); };
        let original = catalogue.selection_for_field_snapshot(site)?;
        Ok(original.map(|original| PreparedCurrentFieldSelection { original }))
    }
    pub(crate) fn method_selection(&self, owner: &TypeDecl, current: &Expr)
        -> Result<Option<PreparedCurrentMethodSelection<'a>>, String> {
        if !self.contains_current_type(owner) { return Ok(None); }
        let Expr::Call { origin, .. } = current else { return Ok(None); };
        let Some(site) = origin.original_site() else { return Ok(None); };
        let context = site.executable_context();
        let belongs = owner.members.iter().any(|member| {
            named_executable_context(member).as_ref() == Some(context)
                || matches!((context, member),
                    (OriginalExecutableContext::FieldInitializer { field, .. }, Member::Field(current))
                    if current.original_type_use.as_ref().map(|origin| origin.declaration()) == Some(field))
        }) || matches!(context, OriginalExecutableContext::InitializerBlock { owner: id, .. }
            if owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(id));
        if !belongs { return Ok(None); }
        let mut occurrences = 0;
        let roots = visit_context(self.current, context, &mut |expression| {
            if exact_expr_image(expression,current) { occurrences += 1; }
        });
        if roots != 1 || occurrences != 1 { return Ok(None); }
        let Some(catalogue) = self.replay.method_selections() else { return Ok(None); };
        let original = catalogue.selection_for_call_snapshot(site)?;
        Ok(original.map(|original| PreparedCurrentMethodSelection { original }))
    }

    pub(crate) fn written_type_operation_target(
        &self, owner: &TypeDecl, current: &Expr,
    ) -> Option<crate::original_java_authority::OriginalJavaTypeSelection> {
        if !self.contains_current_type(owner) {
            return None;
        }
        let origin = match current {
            Expr::Cast { origin, .. } | Expr::InstanceOf { origin, .. } => origin,
            _ => return None,
        };
        let site = origin.original_site()?;
        let context = site.executable_context();
        if !owner.members.iter().any(|member| {
            named_executable_context(member).as_ref() == Some(context)
        }) {
            return None;
        }
        let mut occurrences = 0;
        let roots = visit_context(self.current, context, &mut |expression| {
            if exact_expr_image(expression, current) {
                occurrences += 1;
            }
        });
        if roots != 1 || occurrences != 1 {
            return None;
        }
        self.replay.method_selections()?.environment().written_type_operation_target_snapshot(site)
    }

    /// The invocation is itself a direct return operand in the current
    /// method. Its original declared result gives the target-typing context
    /// independently of the invocation's erased result descriptor.
    pub(crate) fn original_direct_method_return(
        &self, owner: &TypeDecl, current: &Expr,
    ) -> Option<(JavaType, OwnedClassTypeMask)> {
        let Expr::Call { origin, .. } = current else { return None; };
        let context @ OriginalExecutableContext::NamedCallable(id) =
            origin.original_site()?.executable_context() else { return None; };
        if !self.contains_current_type(owner) { return None; }
        let Member::Method(method) = owner.members.iter()
            .find(|member| named_executable_context(member).as_ref() == Some(context))?
        else { return None; };
        if !method.body.as_ref()?.statements.iter().any(|stmt| {
            matches!(stmt, Stmt::Return(Some(value)) if exact_expr_image(value, current))
        }) {
            return None;
        }
        let names = owner.source_names.as_ref()?;
        if !id.is_direct_method_of(names.original_declaration.as_ref()?) { return None; }
        // The declared-type transport belongs to the immutable batch
        // namespace. A per-file original image is not the same lease.
        let namespace = self.replay.namespace();
        let mut owners = crate::original_java_authority::source_declaration_sites(namespace)
            .into_iter().map(|site| site.owner())
            .filter(|saved| saved.source_names.as_ref() == Some(names));
        let saved_owner = owners.next()?;
        if owners.next().is_some() { return None; }
        let mut members = saved_owner.members.iter()
            .filter(|member| named_executable_context(member).as_ref() == Some(context));
        let member = members.next()?;
        let Member::Method(saved) = member else { return None; };
        if members.next().is_some() { return None; }
        let java = &saved.return_type;
        let mask = self.replay.member_type_transport_scope(namespace)?
            .member_type_transport(saved_owner, member, MemberTypePosition::MethodReturn, java)?;
        Some((java.clone(), mask))
    }

    pub(crate) fn default_super_selection_for_type(&self, owner: &TypeDecl)
        -> Result<Option<crate::original_java_authority::PreparedDefaultSuperSelection<'a>>, String> {
        if owner.members.iter().any(|member| matches!(member, Member::Constructor(_)))
            || !self.contains_current_type(owner)
        {
            return Ok(None);
        }
        let Some(declaration) = owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) else {
            return Ok(None);
        };
        if !declaration.matches_type_declaration(owner) {
            return Ok(None);
        }
        self.replay.constructor_selections().expect("scope has catalogue")
            .default_super_for_class_snapshot(declaration)
    }

    pub(crate) fn new_selection_for_type(&self, owner: &TypeDecl, current: &Expr)
        -> Result<Option<PreparedCurrentConstructorSelection<'a>>, String> {
        if !self.contains_current_type(owner) { return Ok(None); }
        let Some(declaration) = owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) else { return Ok(None); };
        if !declaration.matches_type_declaration(owner) { return Ok(None); }
        let Expr::New { origin, .. } = current else { return Ok(None); };
        let Some(site) = origin.source_span() else { return Ok(None); };
        let Some(context) = self.replay.constructor_selections().expect("scope has catalogue")
            .new_context_for_owner_snapshot(declaration, site)? else { return Ok(None); };
        self.new_selection(context, current)
    }

    pub(crate) fn anonymous_allocation_descriptor(
        &self, owner: &TypeDecl, context: &OriginalExecutableContext, current: &Expr,
        anonymous: &crate::original_java_authority::VerifiedAnonymousClass,
    ) -> Result<Option<&str>, String> {
        let Expr::New { origin, body: Some(_), .. } = current else { return Ok(None); };
        let Some(site) = origin.source_span() else { return Ok(None); };
        if !self.contains_current_type(owner) || origin.anonymous_class() != Some(anonymous.original())
            || !owner.members.iter().any(|member| named_executable_context(member).as_ref() == Some(context))
        {
            return Ok(None);
        }
        let mut exact = 0;
        let roots = visit_context(self.current, context, &mut |expression| {
            exact += usize::from(exact_expr_image(expression, current));
        });
        if roots != 1 || exact != 1 { return Ok(None); }
        self.replay.constructor_selections().expect("scope has catalogue")
            .anonymous_allocation_descriptor_snapshot(context, site, anonymous)
    }

    /// Replay from a direct anonymous method in the complete registered
    /// program. The emitted base payload is a representation detail and
    /// cannot vouch for the lexical owner of this constructor expression.
    pub(crate) fn new_selection_for_anonymous_method(
        &self,
        creation: &Expr,
        method: &MethodDecl,
        current: &Expr,
    ) -> Result<Option<PreparedCurrentConstructorSelection<'a>>, String> {
        let Expr::New { origin, body: Some(members), .. } = creation else { return Ok(None); };
        let Some(owner) = origin.anonymous_class() else { return Ok(None); };
        let Some(index) = &method.original_type_context else { return Ok(None); };
        let Some(id) = index.named_declaration_at(method.span, "method_declaration") else { return Ok(None); };
        if !owner.has_direct_method(id) {
            return Ok(None);
        }
        let Some(body) = &method.body else { return Ok(None); };
        let mut methods = members.iter().filter_map(|member| {
            let Member::Method(saved) = member else { return None; };
            let original = saved.original_type_context.as_ref()?.named_declaration_at(saved.span, "method_declaration")?;
            (original == id).then_some(saved)
        });
        let Some(saved) = methods.next() else { return Ok(None); };
        if methods.next().is_some() || saved != method
            || saved.body.as_ref().is_none_or(|saved| !crate::original_java_authority::exact_block_image(saved, body))
        {
            return Ok(None);
        }
        let Expr::New { origin: selected_origin, .. } = current else { return Ok(None); };
        let Some(site) = selected_origin.source_span() else { return Ok(None); };
        let context = OriginalExecutableContext::NamedCallable(id.clone());
        let Some(original) = self.replay.constructor_selections().expect("scope has catalogue")
            .new_selection_for_anonymous_method_snapshot(owner, &context, site)?
        else { return Ok(None); };
        let mut occurrences = 0;
        crate::semantic_analysis::walk_block_exprs(body, &mut |candidate| {
            if exact_expr_image(candidate, current) { occurrences += 1; }
        });
        if occurrences != 1 {
            return Ok(None);
        }
        let Some(mut enclosing_context) = origin.source_span().and_then(|span| index.executable_new_context_at(span)) else {
            return Ok(None);
        };
        // A nested anonymous method has no named TYPE member in the replay
        // program. Recover its nearest registered lexical root through the
        // strictly enclosing anonymous creations from the original syntax.
        while let OriginalExecutableContext::NamedCallable(method) = enclosing_context {
            let mut owners = index.anonymous_classes().iter().filter(|owner| owner.has_direct_method(method));
            let Some(parent) = owners.next() else { break; };
            if owners.next().is_some() {
                return Ok(None);
            }
            let span = parent.construction_byte_range();
            let Some(parent_context) = index.executable_new_context_at(crate::diagnostics::Span::new(span.start, span.end)) else {
                return Ok(None);
            };
            enclosing_context = parent_context;
        }
        let mut creations = 0;
        let mut exact_creations = 0;
        // Static initialization retains both the original Java body and its
        // compiler-owned emission copy. Count only the original executable
        // root, while requiring the emitted creation to match it exactly.
        let roots = visit_context(self.current, enclosing_context, &mut |candidate| {
            if matches!(candidate, Expr::New { origin, .. } if origin.anonymous_class() == Some(owner)) {
                creations += 1;
                exact_creations += usize::from(exact_expr_image(candidate, creation));
            }
        });
        if roots != 1 || creations != 1 || exact_creations != 1 {
            return Ok(None);
        }
        Ok(Some(PreparedCurrentConstructorSelection { original, current: self.current }))
    }

    pub(crate) fn current_program(&self) -> &Program { self.current }
    pub(crate) fn contains_current_type(&self, current: &TypeDecl) -> bool {
        let Some(id) = current.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) else { return false; };
        let (mut declarations, mut exact) = (0, 0);
        visit_types(&self.current.types, &mut |owner| {
            if owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(id) {
                declarations += 1;
                exact += usize::from(exact_type_image(owner,current));
            }
        });
        declarations == 1 && exact == 1
    }
    pub(crate) fn new_selection(&self, context: &OriginalExecutableContext, current: &Expr)
        -> Result<Option<PreparedCurrentConstructorSelection<'a>>, String> {
        let Expr::New { origin, .. } = current else { return Ok(None); };
        let Some(site) = origin.source_span() else { return Ok(None); };
        let mut occurrences = 0;
        let roots = visit_context(self.current, context, &mut |expression| {
            if exact_expr_image(expression,current) { occurrences += 1; }
        });
        if roots != 1 || occurrences != 1 { return Ok(None); }
        let original = self.replay.constructor_selections().expect("scope has catalogue")
            .selection_in_context_snapshot(context, ConstructorEdgeKind::New, Some(site))?;
        Ok(original.map(|original| PreparedCurrentConstructorSelection { original, current: self.current }))
    }
    pub(crate) fn chain_selection(&self, caller: &OriginalDeclarationId,
        current: &crate::java_ir::ConstructorDecl, kind: ConstructorEdgeKind,
    ) -> Result<Option<PreparedCurrentConstructorSelection<'a>>, String> {
        if kind == ConstructorEdgeKind::New { return Ok(None); }
        let context = OriginalExecutableContext::NamedCallable(caller.clone());
        let member = Member::Constructor(current.clone());
        if named_executable_context(&member).as_ref() != Some(&context) { return Ok(None); }
        let mut matches = 0;
        visit_types(&self.current.types, &mut |owner| {
            matches += owner.members.iter().filter(|candidate| *candidate == &member && match candidate {
                Member::Constructor(found) => match (&found.body, &current.body) {
                    (Some(a), Some(b)) => crate::original_java_authority::exact_block_image(a,b),
                    (None,None) => true, _ => false,
                }, _ => false,
            }).count();
        });
        if matches != 1 { return Ok(None); }
        let Some(body) = &current.body else { return Ok(None); };
        let actual_kind = match body.statements.first() {
            Some(Stmt::ConstructorInvocation { kind: crate::java_ir::ConstructorInvocationKind::This, .. }) => ConstructorEdgeKind::This,
            Some(Stmt::ConstructorInvocation { kind: crate::java_ir::ConstructorInvocationKind::Super, .. }) => ConstructorEdgeKind::Super,
            _ => ConstructorEdgeKind::ImplicitSuper,
        };
        if actual_kind != kind { return Ok(None); }
        let original = self.replay.constructor_selections().expect("scope has catalogue")
            .selection_in_context_snapshot(&context, kind, None)?;
        Ok(original.map(|original| PreparedCurrentConstructorSelection { original, current: self.current }))
    }
}

fn visit_types(types: &[TypeDecl], visit: &mut impl FnMut(&TypeDecl)) {
    for owner in types {
        visit(owner);
        for member in &owner.members {
            if let Member::Type(child) = member { visit_types(std::slice::from_ref(child), visit); }
        }
    }
}
// Select actual containing executable roots before comparing expressions. A
// coincident span or identical expression in another unit cannot donate a body.
fn visit_context(program: &Program, context: &OriginalExecutableContext, visit: &mut impl FnMut(&Expr)) -> usize {
    let mut roots = 0;
    visit_types(&program.types, &mut |owner| {
        for (index, member) in owner.members.iter().enumerate() {
            if named_executable_context(member).as_ref() == Some(context) {
                let body = match member { Member::Method(m) => m.body.as_ref(), Member::Constructor(c) => c.body.as_ref(), _ => None };
                if let Some(body) = body { roots += 1; crate::semantic_analysis::walk_block_exprs(body, visit); }
            }
            match (context, member) {
                (OriginalExecutableContext::FieldInitializer { field, .. }, Member::Field(current))
                    if current.original_type_use.as_ref().map(|origin| origin.declaration()) == Some(field) => {
                        if let Some(expression) = &current.initializer { roots += 1; crate::semantic_analysis::walk_expr(expression, visit); }
                    }
                (OriginalExecutableContext::InitializerBlock { owner: id, span, ordinal, is_static: false }, Member::InstanceInitializer(current))
                    if owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(id)
                        && current.span() == *span
                        && owner.members[..index].iter().filter(|member| matches!(member, Member::InstanceInitializer(_))).count()
                            + owner.static_init_blocks.iter().filter(|block| block.member_index <= index).count() == *ordinal => {
                        roots += 1; crate::semantic_analysis::walk_block_exprs(current.body(), visit);
                    }
                _ => {},
            }
        }
        if let OriginalExecutableContext::InitializerBlock { owner: id, ordinal, is_static: true, .. } = context
            && owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(id) {
            for (index, block) in owner.static_init_blocks.iter().enumerate() {
                let instance_count = owner.members[..block.member_index.min(owner.members.len())].iter()
                    .filter(|member| matches!(member, Member::InstanceInitializer(_))).count();
                if index + instance_count == *ordinal { roots += 1; crate::semantic_analysis::walk_block_exprs(&block.block, visit); }
            }
        }
    });
    roots
}
