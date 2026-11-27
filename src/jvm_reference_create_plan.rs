//! Actual original reference syntax -> SAME-world compiled language member.
use super::*;
fn fail(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_reference_factory", detail)
}

pub(super) fn plan(input: &BodyInput<'_>, expression: &Expr) -> Result<Operation, Frontier> {
    let Expr::MethodReference {
        origin,
        method,
        receiver,
        ..
    } = expression
    else {
        return Err(fail("not a method reference"));
    };
    if input.provenance.is_none() {
        return Err(fail("requires canonical prepared program"));
    }
    let site = origin
        .original_site()
        .ok_or_else(|| fail("reference lost original site"))?;
    input
        .census
        .source_members
        .validate_environment(input.environment)?;
    let keys = input
        .census
        .source_members
        .references()
        .iter()
        .filter(|k| k.site() == site && k.selection().source() == input.unit)
        .collect::<Vec<_>>();
    let [key] = keys.as_slice() else {
        return Err(fail("reference lacks unique compiled Source member"));
    };
    let scope = input.context.source_span();
    let span = site.source_span();
    if key.owner() != owner_id(input.owner)?
        || span.start() < scope.start()
        || span.end() > scope.end()
        || (key.selection().mode() == "NEW" && method != "new")
        || (key.selection().mode() != "NEW" && method != key.selection().name())
    {
        return Err(fail(
            "current reference differs from exact original lexical site/member",
        ));
    }
    let descriptor = classfile::method_descriptor(key.descriptor())?;
    if descriptor.parameters().len() > 1 || descriptor.parameters().len() == 1 && receiver.is_none()
    {
        return Err(fail("reference lost actual capture receiver"));
    }
    let class = input
        .census
        .source(key.owner())
        .ok_or_else(|| fail("Source factory owner absent"))?;
    let target = key
        .selection()
        .target_type()
        .ok_or_else(|| fail("unknown logical SAM target"))?;
    let target_type = method_reference_type::project(input, target)?;
    if !compatible_java(descriptor.result(), &target_type) {
        return Err(fail("factory result lost original SAM carrier"));
    }
    Ok(Operation::ReferenceCreate {
        factory: MemberKey {
            owner: class.key.clone(),
            name: key.name().into(),
            descriptor: key.descriptor().into(),
            mode: InvocationMode::Static,
            source_declaration: None,
            public_interface: None,
            source_reference: Some((*key).clone()),
        },
        target_type,
    })
}

pub(super) fn classify_namespaces(entries: &mut [ExpressionPlan<'_>]) {
    let roots = entries
        .iter()
        .filter_map(|entry| {
            let Route::Planned(Operation::ReferenceCreate { factory, .. }) = &entry.route else {
                return None;
            };
            if !matches!(
                classfile::method_descriptor(factory.descriptor())
                    .ok()?
                    .parameters(),
                []
            ) {
                return None;
            }
            let Expr::MethodReference {
                receiver: Some(receiver),
                ..
            } = entry.expression
            else {
                return None;
            };
            Some(receiver.as_ref())
        })
        .collect::<Vec<_>>();
    for root in roots {
        mark_namespace_subtree(entries, root);
    }
}

pub(super) fn validate_member(census: &MetadataCensus, member: &MemberKey) -> Result<(), Frontier> {
    let key = member
        .source_reference
        .as_ref()
        .ok_or_else(|| fail("factory has no per-member proof"))?;
    if !census.source_members.references().contains(key)
        || member.name != key.name()
        || member.descriptor != key.descriptor()
        || member.mode != InvocationMode::Static
        || member.source_declaration.is_some()
        || member.public_interface.is_some()
        || member.owner.source_owner() != Some(key.owner())
        || member.owner.binary_name().as_deref() != Some(key.binary_name())
    {
        return Err(fail("factory member/owner/ABI/catalog differ"));
    }
    Ok(())
}

pub(super) fn validate_closure(bodies: &[&BodyPlan<'_>]) -> Result<(), Frontier> {
    for body in bodies {
        for entry in &body.expressions {
            let Route::Planned(Operation::ReferenceCreate { factory, .. }) = &entry.route else {
                continue;
            };
            let key = factory
                .source_reference
                .as_ref()
                .ok_or_else(|| fail("missing member proof"))?;
            let target = key.selection();
            if target.owner().origin() == "CLASS" {
                continue;
            }
            let declaration = target
                .source_declaration()
                .ok_or_else(|| fail("Source target has no original method body"))?;
            if !bodies.iter().any(|child|child.frontiers().is_empty() && matches!(child.fragment,BodyFragment::Method(_))
                && matches!(&child.context,OriginalExecutableContext::NamedCallable(id)if id==declaration)) {
                return Err(fail(format!("Source target {}.{} requires its complete original Rust callback in the selected closure",target.owner().component_binary(),target.name())));
            }
        }
    }
    Ok(())
}

impl BodyPlan<'_> {
    pub(crate) fn reference_source_targets(&self) -> Result<Vec<&OriginalDeclarationId>, Frontier> {
        if !self.matches_current() {
            return Err(fail("source dependency body changed"));
        }
        let mut targets = vec![];
        for entry in &self.expressions {
            let Route::Planned(Operation::ReferenceCreate { factory, .. }) = &entry.route else {
                continue;
            };
            let key = factory
                .source_reference
                .as_ref()
                .ok_or_else(|| fail("missing language member proof"))?;
            if key.selection().owner().origin() == "SOURCE" {
                let target = key
                    .selection()
                    .source_declaration()
                    .ok_or_else(|| fail("Source target lacks original declaration"))?;
                if !targets.contains(&target) {
                    targets.push(target);
                }
            }
        }
        Ok(targets)
    }
    pub(crate) fn complete_method_for(&self, id: &OriginalDeclarationId) -> bool {
        self.matches_current()
            && self.frontiers().is_empty()
            && matches!(self.fragment, BodyFragment::Method(_))
            && matches!(&self.context,OriginalExecutableContext::NamedCallable(actual)if actual==id)
    }
}
