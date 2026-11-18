//! Coordinates for an authenticated SOURCE producer's invocation result.
//! These are not fields in its nongeneric concrete implementor.
use super::*;
#[derive(Clone, Debug, Default)]
pub(super) struct Coordinates {
    sources: HashMap<SignatureDependencyNode, (String, usize)>,
    targets: HashMap<SignatureDependencyNode, String>,
    results: HashMap<(String, String), JavaType>,
}
impl Coordinates {
    pub(super) fn collect(program: &Program,
        slots: &[crate::source_generic_allocations::GenericAllocationSlot],
        facts: &FactSet, reps: &RepresentationPlan) -> Self {
        fn types<'a>(decls: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
            for ty in decls { out.push(ty); for member in &ty.members {
                if let Member::Type(inner) = member { types(std::slice::from_ref(inner), out); }
            } }
        }
        let mut all=Vec::new();types(&program.types,&mut all);
        let mut out=Self::default();
        for interface in &all {
            let Some(proof)=reps.source_producer_declaration(interface,program,facts) else { continue; };
            let ordinal=proof.result_ordinal();
            for class in all.iter().copied().filter(|ty|ty.kind==TypeKind::Class && ty.type_params.is_empty()
                && !ty.modifiers.contains(&Modifier::Abstract)) {
                if reps.current_source_owner_in_program(&class.name,facts,program)!=Some(class.name.as_str()) { continue; }
                // Parsed SOURCE capability headers were published independently
                // by resolution. A changed implements/extends edge must not
                // acquire this relation from current names alone.
                let current_implements=class.implements.iter().map(|edge|crate::parser::parse_hierarchy_type(edge)).collect::<Vec<_>>();
                let current_extends=class.extends.as_ref().map(|edge|crate::parser::parse_hierarchy_type(edge));
                let headers=facts.type_capability_overrides.iter().filter(|fact|
                    fact.provenance==crate::facts::FactProvenance::ParsedSource && fact.type_name==class.name).collect::<Vec<_>>();
                if headers.is_empty() || headers.iter().any(|fact|fact.implements!=current_implements||fact.extends!=current_extends)
                    || crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context(
                        class,program,program,facts,reps).is_none() {continue;}
                let Some(args)=crate::representation_lowering::interface_type_arguments_in_target(program,class,interface) else { continue; };
                let substitutions=interface.type_params.iter().cloned().zip(args).collect::<HashMap<_,_>>();
                let mut method=proof.method().clone();
                method.return_type=crate::resolve::substitute_method_type_variables(&method.return_type,&substitutions);
                for param in &mut method.params {
                    param.ty=crate::resolve::substitute_method_type_variables(&param.ty,&substitutions);
                }
                let Some((_,implementation))=crate::representation_lowering::selected_interface_implementation_with_facts(class,&method,program,facts) else { continue; };
                // The existing override equalizer can preserve native result
                // allocation paths. A concrete SOURCE result needs its own
                // provider-domain product; do not silently consume that gap.
                let effective=EffectiveFacts::new(facts);
                let result=&implementation.return_type;
                if !implementation.type_params.is_empty() || effective.has_parsed_source_definition(result)
                    || !(matches!(crate::types::without_nullable(result),JavaType::Array(_))
                        || effective.native_erased_object_carrier(result)) { continue; }
                out.results.insert((interface.name.clone(),class.name.clone()),result.clone());
            }
            for slot in slots {
                let JavaType::Named{name,args}=crate::types::without_nullable(&slot.ty) else { continue; };
                if args.len()!=interface.type_params.len() || ordinal>=args.len()
                    || slot.scope.iter().any(|binder|binder==name)
                    || reps.current_source_owner_in_program(name,facts,program)!=Some(interface.name.as_str()) { continue; }
                out.sources.insert(slot.node.clone(),(interface.name.clone(),ordinal));
            }
        }
        for slot in slots {
            let JavaType::Named{name,args}=crate::types::without_nullable(&slot.ty) else { continue; };
            if !args.is_empty() || slot.scope.iter().any(|binder|binder==name) { continue; }
            let Some(owner)=reps.current_source_owner_in_program(name,facts,program) else { continue; };
            if out.results.keys().any(|(_,class)|class==owner) { out.targets.insert(slot.node.clone(),owner.to_string()); }
        }
        out
    }
    pub(super) fn is_result_to_concrete(&self, source:&SignatureDependencyNode,
        target:&SignatureDependencyNode, path:&[usize]) -> bool {
        let Some((interface,ordinal))=self.sources.get(source) else { return false; };
        let Some(class)=self.targets.get(target) else { return false; };
        let Some(result)=self.results.get(&(interface.clone(),class.clone())) else { return false; };
        let Some((&head,suffix))=path.split_first() else { return false; };
        // Nested native/SOURCE/provider child proof is not supplied by a
        // structural JavaType path. Keep that case explicit until certified.
        head==*ordinal && suffix.is_empty()
            && crate::source_generic_allocations::native_argument_allocation_target(result,suffix)
    }
}
