//! One ancestry replay for exact, borrowed immutable lowering inputs.
//! This is neither header readiness nor an owner-name membership cache.
use super::*;
use crate::source_throwable_authority::SourceThrowableAncestryProof;

#[derive(Debug)]
pub(in crate::lower) struct AncestryFrame<'a> {
    primary: &'a Program,
    support: &'a Program,
    summaries: &'a Program,
    facts: &'a FactSet,
    prepared: Option<&'a crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    emission: &'a crate::source_emission::SourceEmissionPlan,
    signatures: &'a SignaturePlan,
    symbols: &'a crate::resolve::SourceSymbols,
    proofs: Vec<SourceThrowableAncestryProof>,
}

impl<'a> AncestryFrame<'a> {
    pub(in crate::lower) fn capture(ctx: LowerCtx<'a>) -> Self {
        // These products expose semantic changes only through &mut APIs.
        // Fact lookup RefCells are separate derived indexes, not FactSet;
        // original-unit Arcs and emitter maps contain immutable authority.
        let proofs = if ctx
            .signatures
            .native_contract_inventory()
            .source_throwable_owners
            .is_empty()
        {
            Vec::new()
        } else {
            crate::source_throwable_authority::plan(
                ctx.support_local_type_program,
                ctx.prepared_original_types,
                Some(ctx.source_emission),
                ctx.facts,
            )
        };
        Self {
            primary: ctx.program,
            support: ctx.support_local_type_program,
            summaries: ctx.source_summary_type_program,
            facts: ctx.facts,
            prepared: ctx.prepared_original_types,
            emission: ctx.source_emission.as_ref(),
            signatures: ctx.signatures,
            symbols: ctx.source_symbols,
            proofs,
        }
    }

    pub(in crate::lower) fn matches(&self, ctx: LowerCtx<'_>) -> bool {
        let prepared_matches = match (self.prepared, ctx.prepared_original_types) {
            (Some(saved), Some(current)) => std::ptr::eq(saved, current),
            (None, None) => true,
            _ => false,
        };
        std::ptr::eq(self.primary, ctx.program)
            && std::ptr::eq(self.support, ctx.support_local_type_program)
            && std::ptr::eq(self.summaries, ctx.source_summary_type_program)
            && std::ptr::eq(self.facts, ctx.facts)
            && prepared_matches
            // An Arc handle clone keeps the exact same immutable emitter.
            && std::ptr::eq(self.emission, ctx.source_emission.as_ref())
            && std::ptr::eq(self.signatures, ctx.signatures)
            && std::ptr::eq(self.symbols, ctx.source_symbols)
    }

    pub(super) fn validated(
        &self,
        proof: &SourceThrowableAncestryProof,
        ctx: LowerCtx<'_>,
    ) -> Option<bool> {
        self.matches(ctx)
            .then(|| self.proofs.iter().any(|saved| saved == proof))
    }
}

#[cfg(test)]
#[path = "lower_source_throwable_cache_tests.rs"]
mod tests;
