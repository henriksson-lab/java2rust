//! Language-derived iteration authority is separate from original invocation sites.
use super::*;
use crate::binding_id::BindingId;
use crate::original_java_authority::OriginalEnhancedForSiteId;

#[derive(Debug)]
pub(crate) struct IterationPlan<'body> {
    statement: &'body Stmt,
    snapshot: Stmt,
    site: OriginalEnhancedForSiteId,
    binding: BindingId,
    logical_element: JavaType,
    iterable: &'body Expr,
    body: &'body Block,
    iterator: MemberKey,
    has_next: MemberKey,
    next: MemberKey,
    element_helpers: Vec<MemberKey>,
}
impl<'body> IterationPlan<'body> {
    pub(crate) fn binding(&self) -> &BindingId {
        &self.binding
    }
    pub(crate) fn logical_element(&self) -> &JavaType {
        &self.logical_element
    }
    pub(crate) fn iterable(&self) -> &'body Expr {
        self.iterable
    }
    pub(crate) fn body(&self) -> &'body Block {
        self.body
    }
    pub(crate) fn iterator(&self) -> &MemberKey {
        &self.iterator
    }
    pub(crate) fn has_next(&self) -> &MemberKey {
        &self.has_next
    }
    pub(crate) fn next(&self) -> &MemberKey {
        &self.next
    }
    pub(crate) fn element_helpers(&self) -> &[MemberKey] {
        &self.element_helpers
    }
    pub(super) fn members(&self) -> impl Iterator<Item = &MemberKey> {
        [&self.iterator, &self.has_next, &self.next]
            .into_iter()
            .chain(self.element_helpers.iter())
    }
    pub(super) fn matches_current(&self) -> bool {
        self.statement == &self.snapshot
            && matches!(self.statement,
            Stmt::EnhancedFor { origin, binding:Some(binding), var_type, iterable, body, .. }
            if origin.original_site()==Some(&self.site) && binding==&self.binding
                && var_type==&self.logical_element && std::ptr::eq(iterable,self.iterable)
                && std::ptr::eq(body,self.body))
    }
    pub(super) fn is_statement(&self, statement: &Stmt) -> bool {
        std::ptr::eq(statement, self.statement) && self.matches_current()
    }
}

pub(super) fn collect<'a>(fragment: BodyFragment<'a>) -> Vec<&'a Stmt> {
    fn walk<'a>(statements: &'a [Stmt], out: &mut Vec<&'a Stmt>) {
        for statement in statements {
            match statement {
                Stmt::EnhancedFor { body, .. } => {
                    out.push(statement);
                    walk(&body.statements, out);
                }
                Stmt::Block(body)
                | Stmt::LabeledBlock { body, .. }
                | Stmt::While { body, .. }
                | Stmt::DoWhile { body, .. } => walk(&body.statements, out),
                Stmt::For { init, body, .. } => {
                    walk(init, out);
                    walk(&body.statements, out);
                }
                Stmt::If {
                    then_block,
                    else_block,
                    ..
                } => {
                    walk(&then_block.statements, out);
                    if let Some(body) = else_block {
                        walk(&body.statements, out);
                    }
                }
                Stmt::Switch { cases, .. } => {
                    for case in cases {
                        walk(&case.statements, out);
                    }
                }
                Stmt::Try {
                    resources,
                    body,
                    catches,
                    finally_block,
                } => {
                    walk(resources, out);
                    walk(&body.statements, out);
                    for catch in catches {
                        walk(&catch.body.statements, out);
                    }
                    if let Some(body) = finally_block {
                        walk(&body.statements, out);
                    }
                }
                // Deferred algorithms acquire their own current-body lease.
                _ => {}
            }
        }
    }
    let mut out = vec![];
    match fragment {
        BodyFragment::Method(method) => {
            if let Some(body) = &method.body {
                walk(&body.statements, &mut out);
            }
        }
        BodyFragment::ConstructorStatements { statements, .. }
        | BodyFragment::InitializerStatements { statements, .. } => walk(statements, &mut out),
        BodyFragment::StaticBlock { block, .. } => walk(&block.block.statements, &mut out),
        _ => {}
    }
    out
}

fn frontier(message: impl Into<String>) -> Frontier {
    Frontier::new("jvm_iteration", message)
}
fn member(
    selected: &crate::original_java_authority::VerifiedIterationMember,
) -> Result<MemberKey, Frontier> {
    if selected.origin() != "CLASS"
        || selected.module() != "java.base"
        || !selected.owner_is_public()
        || !selected.owner_is_top_level()
        || !selected.member_is_public()
        || selected.is_static()
    {
        return Err(frontier(
            "derived protocol requires an owned public top-level java.base instance member",
        ));
    }
    let mode = if selected.owner_is_interface() {
        InvocationMode::Interface
    } else {
        InvocationMode::Virtual
    };
    let owner = ClassKey::platform(selected.owner_binary(), selected.module());
    let name = selected.name().to_owned();
    let descriptor = selected.declared_erasure_descriptor().to_owned();
    let public_interface = (mode == InvocationMode::Interface).then(|| PublicInterfaceReceipt {
        source_declaration: None,
        owner: owner.clone(),
        name: name.clone(),
        descriptor: descriptor.clone(),
    });
    let key = MemberKey {
        owner,
        name,
        descriptor,
        mode,
        source_declaration: None,
        public_interface,
        source_reference: None,
    };
    key.validate_interface_receipt()?;
    Ok(key)
}
pub(super) fn plan<'a>(
    input: &BodyInput<'a>,
    statement: &'a Stmt,
) -> Result<Option<IterationPlan<'a>>, Frontier> {
    use crate::original_java_authority::{IterationKind, IterationMemberRole};
    let Stmt::EnhancedFor {
        origin,
        binding,
        var_type,
        iterable,
        body,
        ..
    } = statement
    else {
        return Err(frontier("statement is not an original enhanced-for"));
    };
    let site = origin
        .original_site()
        .ok_or_else(|| frontier("loop lost original syntax identity"))?;
    let queries = input
        .queries
        .ok_or_else(|| frontier("loop requires guarded original queries"))?;
    let selected = queries
        .iteration_selection(input.unit, input.context, site)?
        .ok_or_else(|| frontier("loop lacks owned javac derivation"))?;
    if selected.original_site() != site {
        return Err(frontier("loop derivation belongs to a different site"));
    }
    if selected.kind() == IterationKind::Array {
        if !selected.iterable_descriptor().starts_with('[') {
            return Err(frontier("array derivation descriptor mismatch"));
        }
        return Ok(None);
    }
    if input.provenance.is_none() {
        return Err(frontier(
            "derived iteration requires canonical prepared-body provenance",
        ));
    }
    let binding = binding
        .as_ref()
        .ok_or_else(|| frontier("loop variable has no current BindingId"))?;
    if !crate::execution_world::is_java_reference(var_type) {
        return Err(frontier(
            "primitive iteration element conversion remains unsupported",
        ));
    }
    let role = |value: Option<&crate::original_java_authority::VerifiedIterationMember>,
                expected| {
        let value = value.ok_or_else(|| frontier("derived protocol member missing"))?;
        if value.role() != expected {
            return Err(frontier("derived protocol member role mismatch"));
        }
        member(value)
    };
    let iterator = role(selected.iterator_member(), IterationMemberRole::Iterator)?;
    let has_next = role(selected.has_next_member(), IterationMemberRole::HasNext)?;
    let next = role(selected.next_member(), IterationMemberRole::Next)?;
    if iterator.descriptor() != "()Ljava/util/Iterator;"
        || has_next.descriptor() != "()Z"
        || next.descriptor() != "()Ljava/lang/Object;"
    {
        return Err(frontier("derived protocol member ABI mismatch"));
    }
    input
        .census
        .helpers
        .validate_environment(input.environment)?;
    let mut element_helpers = vec![];
    for target in selected.element_targets() {
        use crate::jvm_cast_helpers::HelperOperation;
        let helper = input
            .census
            .helpers
            .method_for_reference_target(target, HelperOperation::CheckCast)
            .ok_or_else(|| {
                frontier("element cast lacks an authenticated helper in this definition closure")
            })?;
        input
            .census
            .helpers
            .validate_member(helper.owner(), helper.name(), helper.descriptor())?;
        if helper.operation() != HelperOperation::CheckCast {
            return Err(frontier("element completion cannot use a predicate helper"));
        }
        element_helpers.push(MemberKey {
            owner: ClassKey::compiler_only(helper.owner()),
            name: helper.name().into(),
            descriptor: helper.descriptor().into(),
            mode: InvocationMode::Static,
            source_declaration: None,
            public_interface: None,
                source_reference: None,
        });
    }
    Ok(Some(IterationPlan {
        statement,
        snapshot: statement.clone(),
        site: site.clone(),
        binding: binding.clone(),
        logical_element: var_type.clone(),
        iterable,
        body,
        iterator,
        has_next,
        next,
        element_helpers,
    }))
}

#[cfg(test)]
mod syntax_contracts {
    use super::*;
    #[test]
    fn loop_origins_are_jvm_only_and_labeled_reconstruction_preserves_each_site() {
        let source = "class Loops { void run(String[] xs) { outer: for (String x : xs) { for (String y : xs) {} } for (String x : xs) {} } }";
        let jvm = crate::parser::parse_java_source_for_jvm(source);
        assert!(!jvm.diagnostics.has_errors());
        let native = crate::parser::parse_java_source(source);
        let method = |program: &Program| match &program.types[0].members[0] {
            Member::Method(method) => method.clone(),
            _ => panic!("method expected"),
        };
        let jvm_method = method(&jvm.program);
        let native_method = method(&native.program);
        let loops = collect(BodyFragment::Method(&jvm_method));
        let native_loops = collect(BodyFragment::Method(&native_method));
        assert_eq!(loops.len(), 3);
        assert_eq!(native_loops.len(), 3);
        let sites = loops
            .iter()
            .map(|statement| match statement {
                Stmt::EnhancedFor { origin, .. } => {
                    origin.original_site().expect("owned syntax").clone()
                }
                _ => unreachable!(),
            })
            .collect::<Vec<_>>();
        assert!(sites[0] != sites[1] && sites[1] != sites[2] && sites[0] != sites[2]);
        for site in &sites {
            assert_eq!(site.original_source(), source);
            assert!(site.whole_span().start() <= site.iterable_span().start());
            assert!(site.iterable_span().end() <= site.whole_span().end());
        }
        assert!(matches!(loops[0],Stmt::EnhancedFor{label:Some(label),..} if label=="outer"));
        for statement in native_loops {
            let Stmt::EnhancedFor { origin, .. } = statement else {
                unreachable!()
            };
            assert!(origin.original_site().is_none());
            assert!(origin.source_span().is_none());
        }
    }
}
