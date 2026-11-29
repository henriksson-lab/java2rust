//! Positive erased projections to an already demanded native SOURCE parent class.
//! Selection proves an existing owning child header; actual typed conversion
//! emission is a separate mandatory join. No parent payload is copied.
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SourceParentClassProjectionPlan {
    source: TypeDecl,
    target: TypeDecl,
    chain: Vec<TypeDecl>,
    actual: RustSlotShape,
    required: RustSlotShape,
    header: crate::representation_lowering::CanonicalSourceHeaderImpl,
    target_rust: String,
    aliases: Vec<JavaType>,
    constructor: String,
    carrier: String,
    variant: String,
}
#[derive(Clone, Debug)]
pub(super) struct EmittedParentClassProjection {
    selected: SourceParentClassProjectionPlan,
}
impl SourceParentClassProjectionPlan {
    pub(super) fn source_owner(&self) -> &str {
        &self.source.name
    }
    pub(super) fn target_owner(&self) -> &str {
        &self.target.name
    }
    pub(super) fn actual_shape(&self) -> &RustSlotShape {
        &self.actual
    }
    pub(super) fn target_shape(&self) -> &RustSlotShape {
        &self.required
    }
    pub(super) fn target_rust_type(&self) -> &str {
        &self.target_rust
    }
    pub(super) fn target_aliases(&self) -> &[JavaType] {
        &self.aliases
    }
    pub(super) fn synchronized(&self) -> bool {
        self.header.placement.sync()
    }

    /// Revalidate immutable source/slot/header dependencies before consuming a
    /// retained candidate. A matching Java owner name alone is insufficient.
    pub(super) fn current(
        &self,
        program: &Program,
        summaries: &Program,
        facts: &FactSet,
        reps: &RepresentationPlan,
        signatures: &SignaturePlan,
        emission: &crate::source_emission::SourceEmissionPlan,
    ) -> bool {
        select(
            &self.source.name,
            &self.target.name,
            program,
            summaries,
            facts,
            reps,
            signatures,
            emission,
        )
        .as_ref()
            == Some(self)
    }

    /// Accept only the exact structured owning-handle From implementation
    /// returned by the ordinary source conversion emitter. No raw-text match,
    /// bare-payload conversion, alternate source allocation or guessed body.
    pub(super) fn confirm_emitted_conversion(
        &self,
        emitted: &[RustItem],
    ) -> Option<EmittedParentClassProjection> {
        let expected_trait = format!("From<{}>", self.header.physical_header);
        let mut matches = emitted.iter().filter_map(|item| match item {
            RustItem::Impl(item)
                if item.target == self.target_rust
                    && item.trait_name.as_deref() == Some(expected_trait.as_str()) =>
            {
                Some(item)
            }
            _ => None,
        });
        let item = matches.next()?;
        if matches.next().is_some()
            || !item.associated_consts.is_empty()
            || item.functions.len() != 1
        {
            return None;
        }
        let function = &item.functions[0];
        if function.name != "from"
            || function.receiver.is_some()
            || !function.type_params.is_empty()
            || !function.where_bounds.is_empty()
            || function.params.len() != 1
            || function.params[0].name != "value"
            || function.params[0].ty != RustType::Named(self.header.physical_header.clone())
            || function.return_type != Some(RustType::Named("Self".into()))
        {
            return None;
        }
        let [RustStmt::Return(Some(RustExpr::Call { function, args }))] = function.body.as_slice()
        else {
            return None;
        };
        if function.as_ref() != &RustExpr::path([self.carrier.as_str(), self.variant.as_str()])
            || args.as_slice() != [RustExpr::Var("value".into())]
        {
            return None;
        }
        Some(EmittedParentClassProjection {
            selected: self.clone(),
        })
    }
}
impl EmittedParentClassProjection {
    pub(super) fn source_owner(&self) -> &str {
        self.selected.source_owner()
    }
    pub(super) fn target_owner(&self) -> &str {
        self.selected.target_owner()
    }
    pub(super) fn target_shape(&self) -> &RustSlotShape {
        self.selected.target_shape()
    }
    pub(super) fn target_aliases(&self) -> &[JavaType] {
        self.selected.target_aliases()
    }
    pub(super) fn target_rust_type(&self) -> &str {
        self.selected.target_rust_type()
    }
    pub(super) fn synchronized(&self) -> bool {
        self.selected.synchronized()
    }
    /// `original` is an existing owned concrete source header. Clone that
    /// header and consume the confirmed From implementation, retaining identity.
    pub(super) fn owned_projection(&self, original: &str) -> String {
        format!(
            "std::convert::Into::<{}>::into(std::clone::Clone::clone(&{original}))",
            self.selected.target_rust
        )
    }
    pub(super) fn current(
        &self,
        program: &Program,
        summaries: &Program,
        facts: &FactSet,
        reps: &RepresentationPlan,
        signatures: &SignaturePlan,
        emission: &crate::source_emission::SourceEmissionPlan,
    ) -> bool {
        self.selected
            .current(program, summaries, facts, reps, signatures, emission)
    }
}

fn select(
    source_name: &str,
    target_name: &str,
    program: &Program,
    summaries: &Program,
    facts: &FactSet,
    reps: &RepresentationPlan,
    signatures: &SignaturePlan,
    emission: &crate::source_emission::SourceEmissionPlan,
) -> Option<SourceParentClassProjectionPlan> {
    if reps.world_plan().is_jvm() {
        return None;
    }
    let source = reps.current_source_declaration_in_program(source_name, facts, program)?;
    let target = reps.current_source_declaration_in_program(target_name, facts, program)?;
    if source.name == target.name
        || source.kind != TypeKind::Class
        || target.kind != TypeKind::Class
        || source.modifiers.contains(&Modifier::Abstract)
        || !source.type_params.is_empty()
        || !target.type_params.is_empty()
    {
        return None;
    }
    let mut current = source;
    let mut chain = vec![];
    let mut seen = BTreeSet::new();
    loop {
        if !seen.insert(current.name.clone()) || !emission.contains_exact_named_declaration(current)
        {
            return None;
        }
        // A declaration-only summary cannot supply the actual native class body.
        let certificate = crate::flattened_state_base::FlattenedStateBaseCertificate {
            owner: current.name.clone(),
            ancestors: vec![],
            constructors: vec![],
            inherited_fields: vec![],
        };
        if !crate::flattened_state_base::replay_owners_have_body_context(
            &certificate,
            program,
            summaries,
        ) {
            return None;
        }
        chain.push(current.clone());
        if current.name == target.name {
            break;
        }
        let JavaType::Named { name, args } =
            crate::parser::parse_hierarchy_type(current.extends.as_deref()?)
        else {
            return None;
        };
        if !args.is_empty() {
            return None;
        }
        current = reps.current_source_declaration_in_program(&name, facts, program)?;
        if current.kind != TypeKind::Class || !current.type_params.is_empty() {
            return None;
        }
    }
    let header=crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
        source,program,summaries,facts,reps,signatures)?;
    let source_ty = JavaType::Named {
        name: source.name.clone(),
        args: vec![],
    };
    let target_ty = JavaType::Named {
        name: target.name.clone(),
        args: vec![],
    };
    let mut actual = crate::shape_projection::storage_shape_for_java_type(reps, source_ty);
    actual.ownership = OwnershipShape::Owned;
    actual.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let mut required = crate::shape_projection::storage_shape_for_java_type(reps, target_ty);
    required.ownership = OwnershipShape::Owned;
    required.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let constructor =
        reps.source_existing_parent_payload_constructor(&actual, &required, facts, program)?;
    let (carrier, variant) =
        reps.source_hierarchy_carrier_parts_for_target(&target.name, &source.name)?;
    let expected = format!(
        "{carrier}::{}",
        crate::representation_lowering::closed_enum_payload_constructor_name(&variant)
    );
    if constructor != expected {
        return None;
    }
    let actual_rust = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &actual, facts, reps,
    ));
    let target_rust = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &required, facts, reps,
    ));
    if actual_rust != header.physical_header || target_rust != carrier {
        return None;
    }
    let names = target.source_names.as_ref()?;
    let mut aliases = vec![
        target.name.clone(),
        names.canonical.clone(),
        names.binary.clone(),
    ];
    aliases.sort();
    aliases.dedup();
    let aliases = aliases
        .into_iter()
        .filter(|name| {
            reps.current_source_owner_in_program(name, facts, program) == Some(target.name.as_str())
        })
        .map(|name| JavaType::Named { name, args: vec![] })
        .collect();
    Some(SourceParentClassProjectionPlan {
        source: source.clone(),
        target: target.clone(),
        chain,
        actual,
        required,
        header,
        target_rust,
        aliases,
        constructor,
        carrier: carrier.into(),
        variant,
    })
}

/// Positive-only current candidates. Every candidate still needs the exact
/// ordinary emitted conversion; enumeration grants neither casts nor negatives.
pub(super) fn plan(
    program: &Program,
    summaries: &Program,
    facts: &FactSet,
    reps: &RepresentationPlan,
    signatures: &SignaturePlan,
    emission: &crate::source_emission::SourceEmissionPlan,
) -> Vec<SourceParentClassProjectionPlan> {
    let mut out = Vec::new();
    for source in program.types.iter().flat_map(type_decl_and_nested_types) {
        for target in program.types.iter().flat_map(type_decl_and_nested_types) {
            if let Some(candidate) = select(
                &source.name,
                &target.name,
                program,
                summaries,
                facts,
                reps,
                signatures,
                emission,
            ) {
                out.push(candidate);
            }
        }
    }
    out.sort_by(|a, b| (&a.source.name, &a.target.name).cmp(&(&b.source.name, &b.target.name)));
    out
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
abstract class Base { int value; int read(){return value;} }
interface RootFactory { Base make(); }
interface ChildFactory extends RootFactory { Child make(); }
class Child extends Base { Child(){} void set(int n){value=n;} }
class Use {
 static Base up(Child child){return child;}
 static Object erase(Child child){return child;}
 static int run(){Child child=new Child();Base alias=child;child.set(3);return alias.read();}
}
"#;
    fn context() -> LowerCtx<'static> {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("Use.java", SOURCE)]);
        native_path_original_contracts::prepared_batch_method(batch, "Use", "run").0
    }
    fn candidate(ctx: LowerCtx) -> SourceParentClassProjectionPlan {
        plan(
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
            ctx.facts,
            ctx.representations,
            ctx.signatures,
            ctx.source_emission,
        )
        .into_iter()
        .find(|p| p.source_owner() == "Child" && p.target_owner() == "Base")
        .expect("genuine selected current parent carrier and canonical child")
    }
    fn emitted(ctx: LowerCtx) -> Vec<RustItem> {
        let source = find_context_type_decl_by_erased_name(ctx, "Child").unwrap();
        let target = find_context_type_decl_by_erased_name(ctx, "Base").unwrap();
        source_supertype_conversion_impls_for_pair(
            source,
            target,
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
            ctx.facts,
            ctx.representations,
        )
        .unwrap()
    }
    #[test]
    fn original_parent_projection_requires_actual_emitted_owning_header_conversion() {
        let ctx = context();
        let selected = candidate(ctx);
        assert!(selected.confirm_emitted_conversion(&[]).is_none());
        let items = emitted(ctx);
        let receipt = selected
            .confirm_emitted_conversion(&items)
            .expect("actual ordinary From implementation");
        assert!(
            receipt
                .owned_projection("original")
                .contains("Clone::clone(&original)")
        );
        assert!(!receipt.owned_projection("original").contains(".borrow()"));
        assert!(receipt.current(
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
            ctx.facts,
            ctx.representations,
            ctx.signatures,
            ctx.source_emission
        ));
        assert!(
            receipt
                .target_aliases()
                .iter()
                .any(|ty| matches!(ty,JavaType::Named{name,..}if name=="Base"))
        );
        let mut changed = items.clone();
        for item in &mut changed {
            if let RustItem::Impl(item) = item {
                if item.trait_name.as_deref()
                    == Some(&format!("From<{}>", selected.header.physical_header))
                {
                    item.functions[0].body = vec![RustStmt::Return(Some(RustExpr::Var(
                        "copied_parent_payload".into(),
                    )))];
                }
            }
        }
        assert!(selected.confirm_emitted_conversion(&changed).is_none());
    }
    #[test]
    fn original_parent_projection_rejects_stale_body_missing_emission_and_backend_override() {
        let ctx = context();
        let selected = candidate(ctx);
        let mut stale = ctx.support_local_type_program.clone();
        stale
            .types
            .iter_mut()
            .find(|ty| ty.name == "Child")
            .unwrap()
            .extends = None;
        assert!(!selected.current(
            &stale,
            ctx.source_summary_type_program,
            ctx.facts,
            ctx.representations,
            ctx.signatures,
            ctx.source_emission
        ));
        assert!(!selected.current(
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
            ctx.facts,
            ctx.representations,
            ctx.signatures,
            crate::source_emission::SourceEmissionPlan::empty()
        ));
        assert!(!selected.current(
            ctx.support_local_type_program,
            ctx.support_local_type_program,
            ctx.facts,
            ctx.representations,
            ctx.signatures,
            ctx.source_emission
        ));
        let mut facts = ctx.facts.clone();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "Base".into(),
                rust_type_name: selected.target_rust.clone(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert!(!selected.current(
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
            &facts,
            ctx.representations,
            ctx.signatures,
            ctx.source_emission
        ));
    }
}
