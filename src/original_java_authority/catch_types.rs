//! Catch declaration TYPE authority, independent of callable locals and JVM catches.
use super::*;
use crate::java_ir::{Block, CatchClause, JavaType, Member, Stmt};

#[derive(Clone)]
struct Slot {
    ordinal: usize,
    total: usize,
    site: OriginalCatchSiteId,
    written: JavaType,
    selected: JavaType,
}
fn body_mut(member: &mut Member) -> Option<&mut Block> {
    match member {
        Member::Method(m) => m.body.as_mut(),
        Member::Constructor(c) => c.body.as_mut(),
        _ => None,
    }
}
// Deliberately excludes expression lambdas, anonymous bodies and local types.
fn catches(statements: &mut [Stmt], f: &mut impl FnMut(&mut CatchClause)) {
    for stmt in statements {
        match stmt {
            Stmt::Try {
                resources,
                body,
                catches: arms,
                finally_block,
            } => {
                catches(resources, f);
                catches(&mut body.statements, f);
                for arm in arms {
                    f(arm);
                    catches(&mut arm.body.statements, f);
                }
                if let Some(b) = finally_block {
                    catches(&mut b.statements, f);
                }
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                catches(&mut then_block.statements, f);
                if let Some(b) = else_block {
                    catches(&mut b.statements, f);
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::EnhancedFor { body, .. }
            | Stmt::Block(body)
            | Stmt::LabeledBlock { body, .. } => catches(&mut body.statements, f),
            Stmt::For { init, body, .. } => {
                catches(init, f);
                catches(&mut body.statements, f);
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    catches(&mut case.statements, f);
                }
            }
            _ => {}
        }
    }
}
fn demand(ty: &JavaType, canonical: &str) -> bool {
    matches!(ty,JavaType::Named{name,args} if args.is_empty()&&(name==canonical||name==canonical.rsplit('.').next().unwrap()))
}
fn owner_binary<'a>(program: &'a crate::java_ir::Program, original: &Member) -> Option<&'a str> {
    fn visit<'a>(types: &'a [crate::java_ir::TypeDecl], original: &Member, out: &mut Vec<&'a str>) {
        for ty in types {
            for member in &ty.members {
                match member {
                    Member::Type(child) => visit(std::slice::from_ref(child), original, out),
                    _ => {
                        // Method/constructor equality starts with the entire
                        // original syntax index. Narrow candidates first;
                        // these keys never replace the exact member join.
                        let candidate = match (member, original) {
                            (Member::Method(actual), Member::Method(raw)) => {
                                actual.name == raw.name && actual.span == raw.span
                            }
                            (Member::Constructor(actual), Member::Constructor(raw)) => {
                                actual.name == raw.name && actual.span == raw.span
                            }
                            _ => false,
                        };
                        if candidate && member == original {
                            if let Some(names) = &ty.source_names {
                                out.push(&names.binary);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut found = Vec::new();
    visit(&program.types, original, &mut found);
    if found.len() == 1 { found.pop() } else { None }
}
fn plan(
    unit: &OriginalTypeSelectionUnit<'_>,
    original: &Member,
    names: &std::collections::HashMap<String, Option<String>>,
    canonical: &str,
) -> Option<Vec<Slot>> {
    let environment = unit.environment?;
    let owner = owner_binary(&unit.snapshot.program, original)?;
    let (index, span, kind) = match original {
        Member::Method(m) => (
            m.original_type_context.as_ref()?,
            m.span,
            "method_declaration",
        ),
        Member::Constructor(c) => (
            c.original_type_context.as_ref()?,
            c.span,
            "constructor_declaration",
        ),
        _ => return None,
    };
    let callable = index.named_declaration_at(span, kind)?;
    let names = names
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut raw = original.clone();
    let mut sites = index
        .catch_sites
        .iter()
        .filter(|site| {
            site.executable_context() == &OriginalExecutableContext::NamedCallable(callable.clone())
        })
        .collect::<Vec<_>>();
    sites.sort_by_key(|site| site.whole_span().start());
    if sites
        .windows(2)
        .any(|pair| pair[0].whole_span() == pair[1].whole_span())
    {
        return None;
    }
    let mut raw_catches = Vec::new();
    catches(&mut body_mut(&mut raw)?.statements, &mut |catch| {
        raw_catches.push(catch.clone())
    });
    if raw_catches.len() != sites.len() {
        #[cfg(test)]
        callable_types::note(format!(
            "catch TYPE {canonical}: complete census AST={} syntax={}",
            raw_catches.len(),
            sites.len()
        ));
        return None;
    }
    // Native parser deliberately has no catch VALUE origin. TYPE authority is
    // the complete immutable raw syntax census joined to this callable, never
    // an origin fabricated onto its executable AST.
    let total = raw_catches.len();
    let mut result = Vec::new();
    let mut valid = true;
    for (ordinal, (catch, site)) in raw_catches.iter().zip(sites).enumerate() {
        if crate::parser::expression_identifier_name(site.parameter_name()) != catch.source_name
            || crate::parser::to_snake_case(site.parameter_name()) != catch.name
            || catch.binding.is_some()
            || catch
                .origin
                .original_site()
                .is_some_and(|origin| origin != site)
            || site.alternative_spans().len() != catch.types.len()
        {
            #[cfg(test)]
            callable_types::note(format!(
                "catch TYPE {canonical}: raw header ordinal={ordinal} raw={} IR={}/{}",
                site.parameter_name(),
                catch.source_name,
                catch.name
            ));
            return None;
        }
        if !catch.types.iter().any(|ty| demand(ty, canonical)) {
            continue;
        }
        #[cfg(test)]
        let mut joined_stage = "raw declaration identity";
        let joined = (|| {
            let [written] = catch.types.as_slice() else {
                return None;
            };
            if catch.binding.is_some() {
                return None;
            }
            if site.executable_context()
                != &OriginalExecutableContext::NamedCallable(callable.clone())
                || index.catch_sites.iter().filter(|s| *s == site).count() != 1
                || crate::parser::expression_identifier_name(site.parameter_name())
                    != catch.source_name
            {
                return None;
            }
            let mut origins = index.uses.iter().filter(|origin| {
                origin.declaration.kind == "catch_formal_parameter"
                    && origin.declaration.start == site.parameter_span().start()
                    && origin.declaration.end == site.parameter_span().end()
                    && origin.declaration.enclosing_callable == Some((span.start(), span.end()))
                    && origin.declaration.raw_name == site.parameter_name()
                    && origin.role == format!("VARIABLE:{}", site.parameter_name())
            });
            let origin = origins.next()?;
            if origins.next().is_some() {
                return None;
            }
            let [alternative] = site.alternative_spans() else {
                return None;
            };
            if origin.start != alternative.start() || origin.end != alternative.end() {
                return None;
            }
            #[cfg(test)]
            {
                joined_stage = "exact TYPE_BIND row";
            }
            let boundary = OriginalUtf16BoundaryIndex::new(&index.unit);
            let mut rows = environment.type_bindings.iter().filter(|r| {
                r.source == unit.snapshot.path
                    && r.role == origin.role
                    && boundary.byte(r.start_utf16) == Some(origin.start)
                    && boundary.byte(r.end_utf16) == Some(origin.end)
                    && r.slice == origin.original_slice()
            });
            let row = rows.next()?;
            if rows.next().is_some()
                || row.binder_kind != "EXCEPTION_PARAMETER"
                || !row.java_declaration.starts_with(&format!("{owner}#"))
                || !row
                    .java_declaration
                    .ends_with(&format!("#EXCEPTION_PARAMETER:{}", site.parameter_name()))
            {
                return None;
            }
            #[cfg(test)]
            {
                joined_stage = "selected graph/module projection";
            }
            let graph = decode_original_type_selection(&row.selected_type)?;
            let OriginalJavaTypeSelection::Declared {
                arguments,
                enclosing,
                ..
            } = &graph
            else {
                return None;
            };
            if !arguments.is_empty() || enclosing.is_some() {
                return None;
            }
            let selected =
                initializer_types::project_body_type(written, &graph, &BTreeMap::new(), &names)?;
            Some(Slot {
                ordinal,
                total,
                site: site.clone(),
                written: written.clone(),
                selected,
            })
        })();
        if let Some(slot) = joined {
            if result.iter().any(|s: &Slot| s.site == slot.site) {
                valid = false;
            }
            result.push(slot);
        } else {
            #[cfg(test)]
            callable_types::note(format!(
                "catch TYPE {canonical}: {joined_stage} ordinal={ordinal} raw={}",
                site.parameter_name()
            ));
            valid = false;
        }
    }
    valid.then_some(result)
}
fn mask(canonical: &str, slot: &Slot) -> JavaType {
    JavaType::Unknown(format!(
        "__CoveredOriginalCatchType:{canonical}:{}",
        slot.site.whole_span().start()
    ))
}
fn apply(
    member: &mut Member,
    slots: &[Slot],
    mut f: impl FnMut(&Slot, &mut Vec<JavaType>) -> bool,
) -> bool {
    let Some(body) = body_mut(member) else {
        return false;
    };
    let mut used = std::collections::BTreeSet::new();
    let mut good = true;
    let mut ordinal = 0;
    catches(&mut body.statements, &mut |catch| {
        let current = ordinal;
        ordinal += 1;
        if let Some(slot) = slots.iter().find(|slot| slot.ordinal == current) {
            if catch
                .origin
                .original_site()
                .is_some_and(|origin| origin != &slot.site)
                || catch.source_name
                    != crate::parser::expression_identifier_name(slot.site.parameter_name())
                || catch.name != crate::parser::to_snake_case(slot.site.parameter_name())
                || !used.insert(slot.site.whole_span().start())
                || !f(slot, &mut catch.types)
            {
                good = false;
            }
        }
    });
    good && used.len() == slots.len() && slots.first().is_none_or(|slot| slot.total == ordinal)
}
/// Reverse only separately authenticated catch TYPE rewrites for a caller's
/// complete current-body image check. This view grants no authority by itself.
pub(super) fn normalized(
    unit: &OriginalTypeSelectionUnit<'_>,
    current: &Member,
    original: &Member,
    names: &std::collections::HashMap<String, Option<String>>,
) -> Option<Member> {
    let mut result = current.clone();
    for canonical in
        crate::original_string_type_binding::qualified_only_throwable_nominal_families()
            .chain(crate::original_string_type_binding::coder_value_nominal_families())
    {
        let slots = plan(unit, original, names, canonical)?;
        if !apply(&mut result, &slots, |slot, types| {
            if types.as_slice() != [slot.written.clone()]
                && types.as_slice() != [slot.selected.clone()]
            {
                return false;
            }
            *types = vec![slot.written.clone()];
            true
        }) {
            return None;
        }
    }
    Some(result)
}
pub(super) fn bind(
    unit: &OriginalTypeSelectionUnit<'_>,
    current: &mut Member,
    original: &Member,
    names: &std::collections::HashMap<String, Option<String>>,
    canonical: &str,
) -> Option<Member> {
    let slots = plan(unit, original, names, canonical)?;
    let mut candidate = current.clone();
    let mut probe = original.clone();
    if !apply(&mut candidate, &slots, |slot, types| {
        if types.as_slice() != [slot.written.clone()] && types.as_slice() != [slot.selected.clone()]
        {
            return false;
        }
        *types = vec![mask(canonical, slot)];
        true
    }) || !apply(&mut probe, &slots, |slot, types| {
        if types.as_slice() != [slot.written.clone()] {
            return false;
        }
        *types = vec![mask(canonical, slot)];
        true
    }) {
        return None;
    }
    *current = candidate;
    Some(probe)
}
pub(super) fn restore(
    unit: &OriginalTypeSelectionUnit<'_>,
    current: &mut Member,
    original: &Member,
    names: &std::collections::HashMap<String, Option<String>>,
    canonical: &str,
    complete: bool,
) -> bool {
    let Some(slots) = plan(unit, original, names, canonical) else {
        return false;
    };
    apply(current, &slots, |slot, types| {
        if types.as_slice() != [mask(canonical, slot)] {
            return false;
        }
        *types = vec![if complete {
            slot.selected.clone()
        } else {
            crate::java_type_substitution::unproved_original_named_type()
        }];
        true
    })
}

#[cfg(test)]
#[path = "catch_types_tests.rs"]
mod contracts;
