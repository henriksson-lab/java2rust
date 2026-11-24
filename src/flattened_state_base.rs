//! Construction/header-copy proof, not an early canonical
//! constructor-frame admission and not an arbitrary inherited operation proof.
use crate::facts::FactSet;
use crate::java_ir::{
    ConstructorDecl, ConstructorInvocationKind, Expr, JavaType, Member, Modifier, Program, Stmt,
    TypeDecl, TypeKind,
};
use crate::representation::RepresentationPlan;
use crate::slot_shape::DispatchShape;
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FlattenedStateBaseCertificate {
    pub owner: String,
    /// Lexical owners replayed into ONE final child payload, nearest first.
    pub ancestors: Vec<String>,
    pub constructors: Vec<(String, String)>,
    pub inherited_fields: Vec<(String, String)>,
}

/// Summary identities follow original canonical/binary names, not engine
/// aliases. Missing original identity is not proof of an unrelated summary.
pub(crate) fn replay_owners_have_body_context(
    construction: &FlattenedStateBaseCertificate,
    program: &Program,
    summaries: &Program,
) -> bool {
    let mut required = Vec::new();
    for owner in std::iter::once(&construction.owner).chain(&construction.ancestors) {
        let Some(declaration) = exact_declaration(program, owner) else {
            return false;
        };
        let Some(names) = declaration.source_names.as_ref() else {
            return false;
        };
        required.push(names);
    }
    !summary_intersects_required_owners(&summaries.types, &required)
}

fn summary_intersects_required_owners(types: &[TypeDecl], required: &[&crate::java_ir::SourceTypeNames]) -> bool {
    types.iter().any(|ty| {
        let Some(names) = &ty.source_names else {
            return true;
        };
        required
            .iter()
            .any(|owner| owner.canonical == names.canonical || owner.binary == names.binary)
            || ty.members.iter().any(|member| {
                matches!(member, Member::Type(child)
                if summary_intersects_required_owners(std::slice::from_ref(child), required))
            })
    })
}

/// Body/emission provenance for a direct source payload. This is separate
/// from inherited construction replay and grants no operation/write ABI.
pub(crate) fn direct_root_declaration_with_body_context<'a>(
    owner:&str,program:&'a Program,summaries:&Program,
    emission:&crate::source_emission::SourceEmissionPlan,
)->Option<&'a TypeDecl> {
    let declaration=exact_declaration(program,owner)?;
    if declaration.kind!=TypeKind::Class || declaration.extends.is_some()
        || !declaration.type_params.is_empty()
        || declaration.modifiers.contains(&Modifier::Abstract) {return None;}
    let names=declaration.source_names.as_ref()?;
    names.original_declaration.as_ref()?;
    // Exact Java ownership, not an ambiguous leaf/engine-name alias.
    if !emission.java_owners().any(|owner|owner==names.canonical)
        ||summary_intersects_required_owners(&summaries.types,&[names]) {return None;}
    Some(declaration)
}

/// Canonical resolved declaration identity only. Never select a constructor
/// replay target by a short-name/suffix fallback across source contexts.
fn exact_declaration<'a>(program: &'a Program, name: &str) -> Option<&'a TypeDecl> {
    fn visit<'a>(types: &'a [TypeDecl], name: &str, found: &mut Vec<&'a TypeDecl>) {
        for ty in types {
            if ty.name == name
                || ty
                    .source_names
                    .as_ref()
                    .is_some_and(|names| names.canonical == name || names.binary == name)
            {
                found.push(ty);
            }
            for member in &ty.members {
                if let Member::Type(nested) = member {
                    visit(std::slice::from_ref(nested), name, found);
                }
            }
        }
    }
    let mut found = Vec::new();
    visit(&program.types, name, &mut found);
    (found.len() == 1).then(|| found[0])
}

fn fields(owner: &TypeDecl) -> BTreeMap<&str, &crate::java_ir::FieldDecl> {
    owner
        .members
        .iter()
        .filter_map(|m| match m {
            Member::Field(f) if !f.modifiers.contains(&Modifier::Static) => {
                Some((f.name.as_str(), f))
            }
            _ => None,
        })
        .collect()
}
fn sole_constructor(owner: &TypeDecl) -> Option<Option<&ConstructorDecl>> {
    let mut constructors = owner.members.iter().filter_map(|m| {
        if let Member::Constructor(c) = m {
            Some(c)
        } else {
            None
        }
    });
    let result = constructors.next();
    if constructors.next().is_some() {
        return None;
    }
    Some(result)
}
fn field_target<'a>(target: &'a Expr, params: &BTreeMap<&str, &JavaType>) -> Option<&'a str> {
    match target {
        Expr::FieldAccess(receiver, name, _) if matches!(receiver.as_ref(), Expr::This) => Some(name),
        // A bare target matching a parameter is a local assignment, not a field.
        Expr::Var(name, _) if !params.contains_key(name.as_str()) => Some(name),
        _ => None,
    }
}
fn assignment_only_constructor(owner: &TypeDecl, ctor: Option<&ConstructorDecl>) -> bool {
    if owner.members.iter().any(|m| matches!(m, Member::InstanceInitializer(_))) { return false; }
    let declared = fields(owner);
    if declared.values().any(|f| {
        f.initializer
            .as_ref()
            .is_some_and(|e| !matches!(e, Expr::Literal(_)))
    }) {
        return false;
    }
    let mut assigned: BTreeSet<&str> = declared
        .iter()
        .filter_map(|(name, f)| f.initializer.is_some().then_some(*name))
        .collect();
    let Some(ctor) = ctor else {
        return declared
            .values()
            .all(|f| matches!(f.ty, JavaType::Primitive(_)) || f.initializer.is_some());
    };
    if !ctor.type_params.is_empty() || ctor.params.iter().any(|p| p.is_varargs) {
        return false;
    }
    let Some(body) = &ctor.body else {
        return false;
    };
    let params: BTreeMap<_, _> = ctor
        .params
        .iter()
        .map(|p| (p.source_name.as_str(), &p.ty))
        .collect();
    for (index, stmt) in body.statements.iter().enumerate() {
        match stmt {
            Stmt::ConstructorInvocation {
                kind: ConstructorInvocationKind::Super,
                ..
            } if index == 0 => {}
            Stmt::Assign {
                target,
                value: Expr::Var(value, _),
            } => {
                let Some(name) = field_target(target, &params) else {
                    return false;
                };
                let (Some(field), Some(value_ty)) =
                    (declared.get(name), params.get(value.as_str()))
                else {
                    return false;
                };
                if field.ty != **value_ty || !assigned.insert(name) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    // Java primitive defaults are safe in the unpublished payload. Reference
    // fields must have their actual constructor value before header exposure.
    declared
        .iter()
        .all(|(name, f)| matches!(f.ty, JavaType::Primitive(_)) || assigned.contains(name))
}
fn selected_super_constructor_matches(
    child: &TypeDecl,
    parent: &TypeDecl,
    child_ctor: Option<&ConstructorDecl>,
    parent_ctor: Option<&ConstructorDecl>,
    program: &Program,
) -> bool {
    let parent_params = parent_ctor.map(|c| c.params.as_slice()).unwrap_or(&[]);
    let invocation = child_ctor
        .and_then(|c| c.body.as_ref())
        .and_then(|b| b.statements.first());
    let Some(Stmt::ConstructorInvocation {
        kind: ConstructorInvocationKind::Super,
        args,
        resolved,
        ..
    }) = invocation
    else {
        return parent_params.is_empty();
    };
    if args.len() != parent_params.len() {
        return false;
    }
    if let Some(call) = resolved {
        let Some(selected) = exact_declaration(program, &call.declaring_type) else {
            return false;
        };
        if selected.name != parent.name
            || call
                .params
                .iter()
                .map(|p| &p.ty)
                .ne(parent_params.iter().map(|p| &p.ty))
        {
            return false;
        }
        let expected_name = parent_ctor
            .and_then(|ctor| ctor.rust_name.as_deref())
            .unwrap_or("new");
        if call.rust_name != expected_name {
            return false;
        }
    } else if !args.is_empty() {
        // A selected constructor is required when operands exist. For an
        // implicit/explicit empty super(), the sole noarg source constructor
        // and exact parent identity are sufficient selection evidence.
        return false;
    }
    let params: BTreeMap<_, _> = child_ctor
        .into_iter()
        .flat_map(|c| c.params.iter())
        .map(|p| (p.source_name.as_str(), &p.ty))
        .collect();
    args.iter().zip(parent_params).all(|(arg,param)|matches!(arg,Expr::Var(name, _) if params.get(name.as_str()).is_some_and(|ty| **ty==param.ty)))
}

fn enclosing_kind(types: &[TypeDecl], name: &str) -> Option<TypeKind> {
    for outer in types {
        for member in &outer.members {
            if let Member::Type(child) = member {
                if child.name == name {
                    return Some(outer.kind);
                }
                if let Some(kind) = enclosing_kind(std::slice::from_ref(child), name) {
                    return Some(kind);
                }
            }
        }
    }
    None
}

/// Must receive the complete canonical body-bearing program used by source
/// superclass replay. Reject summaries, generics, external parents, field
/// shadowing and all constructor callbacks/publication; no absence-of-use guess.
pub(crate) fn flattened_state_base_certificate(
    owner: &TypeDecl,
    program: &Program,
    facts: &FactSet,
) -> Option<FlattenedStateBaseCertificate> {
    if owner.extends.is_none() || owner.modifiers.contains(&Modifier::Abstract) {
        return None;
    }
    let mut current = owner;
    let mut seen = HashSet::new();
    let mut ancestors = Vec::new();
    let mut constructors = Vec::new();
    let mut inherited_fields = Vec::new();
    let mut field_names = BTreeSet::new();
    loop {
        if current.kind != TypeKind::Class
            || current
                .members
                .iter()
                .any(|m| matches!(m, Member::Unsupported { .. }))
            || !current.type_params.is_empty()
            || enclosing_kind(&program.types, &current.name)
                .is_some_and(|kind| current.has_enclosing_instance_in(kind))
            || facts.constructor_self_escapes_for(&current.name)
            || facts
                .captures
                .outer_this_type_for_type(&current.name)
                .is_some()
            || !seen.insert(current.name.clone())
        {
            return None;
        }
        // This slice cannot attach a reference-valued base payload/default or
        // replay a receiver-dependent initializer into an unrelated owner.
        let declared = fields(current);
        if current.name != owner.name
            && declared
                .values()
                .any(|f| !matches!(f.ty, JavaType::Primitive(_)))
        {
            return None;
        }
        for name in declared.keys() {
            if !field_names.insert((*name).to_string()) {
                return None;
            }
            if current.name != owner.name {
                inherited_fields.push((current.name.clone(), (*name).to_string()));
            }
        }
        let ctor = sole_constructor(current)?;
        if !assignment_only_constructor(current, ctor) {
            return None;
        }
        constructors.push((
            current.name.clone(),
            ctor.and_then(|c| c.rust_name.clone())
                .unwrap_or_else(|| "new".into()),
        ));
        let Some(parent_ref) = &current.extends else {
            // Only implicit Object/no-arg super at the root is in this proof.
            if ctor.and_then(|c|c.body.as_ref()).and_then(|b|b.statements.first())
                .is_some_and(|s|matches!(s,Stmt::ConstructorInvocation{kind,args,..} if *kind!=ConstructorInvocationKind::Super || !args.is_empty())) {return None;}
            break;
        };
        let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(parent_ref) else {
            return None;
        };
        if !args.is_empty() {
            return None;
        }
        let parent = exact_declaration(program, &name)?;
        let parent_ctor = sole_constructor(parent)?;
        if !selected_super_constructor_matches(current, parent, ctor, parent_ctor, program) {
            return None;
        }
        ancestors.push(parent.name.clone());
        current = parent;
    }
    Some(FlattenedStateBaseCertificate {
        owner: owner.name.clone(),
        ancestors,
        constructors,
        inherited_fields,
    })
}

/// Current root/no-extends helper remains unchanged. This context-aware entry
/// joins the new construction proof with the SAME authoritative final placement
/// and concrete owner representation; do not mark constructor_self_escapes.
pub(crate) fn canonical_header_with_flattened_state_base(
    owner: &TypeDecl,
    program: &Program,
    facts: &FactSet,
    reps: &RepresentationPlan,
) -> Option<(
    crate::representation_lowering::CanonicalSourceHeaderImpl,
    FlattenedStateBaseCertificate,
)> {
    let construction = flattened_state_base_certificate(owner, program, facts)?;
    let java_ty = JavaType::Named {
        name: owner.name.clone(),
        args: vec![],
    };
    if reps.dispatch_for(&java_ty) != DispatchShape::Concrete {
        return None;
    }
    let fact_placement = facts.storage_placement_for(&owner.name);
    let placement = crate::storage_strategy::effective_storage_placement(
        fact_placement,
        reps.storage_placement_for(&owner.name),
    );
    if !placement.shared() || !placement.is_implemented() || placement != fact_placement {
        return None;
    }
    let header = crate::representation_lowering::CanonicalSourceHeaderImpl {
        java_owner: owner.name.clone(),
        physical_header: placement.wrap(crate::item_assembly::rust_use_name_for_source_type(owner)),
        placement,
        implementation: if placement.interior_mutable() {
            crate::representation_lowering::CanonicalSourceHeaderImplKind::SharedCellAdapter
        } else {
            crate::representation_lowering::CanonicalSourceHeaderImplKind::SharedImmutableOwningHandle
        },
    };
    Some((header, construction))
}

/// Header-copy proof cannot establish a guard-free call by itself. Native
/// protocol lowering must ALSO join its exact selected method plan with the
/// actual emitted companion inventory before publishing invocation capability.
/// `required` contains only operation names selected to execute Java calls;
/// scalar inherited metadata may use its separately proved short-borrow path.
pub(crate) fn required_companions_are_emitted(
    required: &[String],
    emitted: &HashSet<String>,
) -> bool {
    required
        .iter()
        .all(|name| emitted.contains(&crate::java_naming::outer_handle_companion_name(name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parsed(source: &str) -> Program {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        crate::resolve::resolve_program(&parsed.program, parsed.diagnostics).program
    }
    fn find<'a>(program: &'a Program, name: &str) -> &'a TypeDecl {
        crate::inherited_members::find_type_decl_for_owner_context(program, name, name)
            .expect("source declaration")
    }
    const GOOD: &str = r#"
class Base {
    protected long position;
    protected final long end;
    Base(long start,long end) { position=start; this.end=end; }
    public long estimateSize() { return end-position; }
}
class Leaf extends Base {
    final Runnable generator;
    Leaf(long start,long end,Runnable generator) { super(start,end); this.generator=generator; }
    void step() { position++; generator.run(); }
}
"#;
    #[test]
    fn flattened_state_base_simple_replay_proves_construction_without_early_header() {
        let p = parsed(GOOD);
        let facts = FactSet::default();
        let leaf = find(&p, "Leaf");
        let proof =
            flattened_state_base_certificate(leaf, &p, &facts).expect("simple state-base replay");
        assert_eq!(proof.ancestors, vec!["Base"]);
        assert_eq!(proof.constructors.len(), 2);
        assert_eq!(proof.inherited_fields.len(), 2);
        assert!(!facts.constructor_self_escapes_for("Leaf"));
    }
    #[test]
    fn flattened_state_base_declines_callbacks_publication_and_receiver_initializers() {
        for body in [
            "super(start,end); this.generator=generator; observe(this);",
            "super(start,end); this.generator=generator; generator.run();",
            "this(start,end,generator,0);",
            "super(start,end); this.generator=wrap(generator);",
        ] {
            let source = GOOD.replace("super(start,end); this.generator=generator;", body);
            let p = parsed(&source);
            assert!(
                flattened_state_base_certificate(find(&p, "Leaf"), &p, &FactSet::default())
                    .is_none(),
                "{body}"
            );
        }
        let p = parsed(&GOOD.replace(
            "position=start; this.end=end;",
            "position=start; this.end=end; hook();",
        ));
        assert!(
            flattened_state_base_certificate(find(&p, "Leaf"), &p, &FactSet::default()).is_none()
        );
        let p = parsed(&GOOD.replace(
            "final Runnable generator;",
            "final Runnable generator; Object observer=publish(this);",
        ));
        assert!(
            flattened_state_base_certificate(find(&p, "Leaf"), &p, &FactSet::default()).is_none()
        );
    }
    #[test]
    fn flattened_state_base_declines_ambiguity_generics_shadowing_and_unregistered_base() {
        for source in [
            GOOD.replace(
                "Base(long start,long end)",
                "Base(int ignored) {} Base(long start,long end)",
            ),
            GOOD.replace("class Base {", "class Base<T> {"),
            GOOD.replace(
                "final Runnable generator;",
                "long position; final Runnable generator;",
            ),
            GOOD.replace("extends Base", "extends UnknownBase"),
        ] {
            let p = parsed(&source);
            assert!(
                flattened_state_base_certificate(find(&p, "Leaf"), &p, &FactSet::default())
                    .is_none(),
                "{source}"
            );
        }
    }
    #[test]
    fn flattened_state_base_does_not_treat_parameter_write_as_field_initialization() {
        let p = parsed(&GOOD.replace("this.generator=generator;", "generator=generator;"));
        assert!(
            flattened_state_base_certificate(find(&p, "Leaf"), &p, &FactSet::default()).is_none()
        );
    }
    #[test]
    fn flattened_state_base_requires_real_companions_for_callback_operations() {
        let required = vec![
            "try_advance".into(),
            "for_each_remaining".into(),
            "try_split".into(),
        ];
        let borrowed_only: HashSet<_> = required.iter().cloned().collect();
        assert!(!required_companions_are_emitted(&required, &borrowed_only));
        let actual: HashSet<_> = required
            .iter()
            .map(|n| crate::java_naming::outer_handle_companion_name(n))
            .collect();
        assert!(required_companions_are_emitted(&required, &actual));
    }
}

#[cfg(test)]
mod finalized_copy_tests {
    use super::*;
    #[test]
    fn flattened_state_base_copy_needs_authoritative_settled_shared_owner() {
        let source = r#"
interface View { long estimateSize(); }
class Base { long position; final long end; Base(long start,long end){position=start;this.end=end;} }
class Leaf extends Base implements View {
    final Runnable generator;
    Leaf(long start,long end,Runnable generator){super(start,end);this.generator=generator;}
    public long estimateSize(){position++;return end-position;}
}
class Bridge { static Object erase(View value){return value;}
    static Object make(Runnable generator){return erase(new Leaf(0,3,generator));} }
"#;
        let parsed = crate::parser::parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let p = resolved.program;
        let semantic =
            crate::semantic_analysis::analyze_program(&p, &resolved.facts, &FactSet::default());
        let mut facts = semantic.facts;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &p,
            &semantic.usage,
            &resolved.facts,
        );
        let mut reps = crate::representation::plan_representations(&p, &facts);
        reps.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures = crate::signature::solve_signatures_and_provider_storage(
            &p,
            &mut reps,
            &semantic.usage,
            &mut facts,
            &p,
            None,
        )
        .into_parts()
        .0;
        reps.source_generic_allocations = signatures.source_generic_allocations.clone();
        reps.install_hierarchy_products(&p, &signatures);
        let leaf =
            crate::inherited_members::find_type_decl_for_owner_context(&p, "Leaf", "Leaf").unwrap();
        assert!(
            canonical_header_with_flattened_state_base(leaf, &p, &FactSet::default(), &reps)
                .is_none()
        );
        let (header, construction) =
            canonical_header_with_flattened_state_base(leaf, &p, &facts, &reps)
                .expect("final canonical shared child");
        assert!(header.placement.shared());
        assert!(header.placement.interior_mutable());
        assert_eq!(construction.ancestors, vec!["Base"]);
        assert!(!facts.constructor_self_escapes_for("Leaf"));
    }
}

#[cfg(test)]
mod flattened_state_base_summary_context_tests {
    use super::*;
    fn names(canonical: &str, binary: &str) -> crate::java_ir::SourceTypeNames {
        crate::java_ir::SourceTypeNames {
            canonical: canonical.into(),
            binary: binary.into(),
            original_declaration: None,
        }
    }
    fn settled(nested: bool) -> (Program, FactSet, RepresentationPlan) {
        let parsed = crate::parser::parse_java_source(
            r#"
interface View { int read(); }
class Base { int value; }
class Leaf extends Base implements View { Leaf() {} public int read(){return ++value;} }
class Bridge { static Object erase(View value){return value;} static Object make(){return erase(new Leaf());} }
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut program = resolved.program;
        let base = program
            .types
            .iter_mut()
            .find(|ty| ty.name == "Base")
            .unwrap();
        base.source_names = Some(if nested {
            names("p.Outer.Base", "p.Outer$Base")
        } else {
            names("p.Base", "p.Base")
        });
        program
            .types
            .iter_mut()
            .find(|ty| ty.name == "Leaf")
            .unwrap()
            .source_names = Some(names("p.Leaf", "p.Leaf"));
        let semantic = crate::semantic_analysis::analyze_program(
            &program,
            &resolved.facts,
            &FactSet::default(),
        );
        let mut facts = semantic.facts;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &program,
            &semantic.usage,
            &resolved.facts,
        );
        let mut reps = crate::representation::plan_representations(&program, &facts);
        reps.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures = crate::signature::solve_signatures_and_provider_storage(
            &program,
            &mut reps,
            &semantic.usage,
            &mut facts,
            &program,
            None,
        )
        .into_parts()
        .0;
        reps.source_generic_allocations = signatures.source_generic_allocations.clone();
        reps.install_hierarchy_products(&program, &signatures);
        (program, facts, reps)
    }
    fn leaf<'a>(program: &'a Program) -> &'a TypeDecl {
        program.types.iter().find(|ty| ty.name == "Leaf").unwrap()
    }
    fn prove(
        program: &Program,
        summaries: &Program,
        facts: &FactSet,
        reps: &RepresentationPlan,
    ) -> bool {
        crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context(
            leaf(program),
            program,
            summaries,
            facts,
            reps,
        )
        .is_some()
    }
    fn summary(package: &str, engine: &str, canonical: &str, binary: &str) -> Program {
        // Deliberately omitted constructor and body: absence must not prove
        // the Java implicit constructor when the owner is a summary.
        let mut program = crate::parser::parse_java_source(&format!(
            "package {package}; class {engine} {{ int value; }}"
        ))
        .program;
        program.types[0].source_names = Some(names(canonical, binary));
        program
    }
    #[test]
    fn flattened_state_base_summary_renamed_ancestor_with_omitted_constructor_blocks() {
        let (p, f, r) = settled(false);
        assert!(
            prove(&p, &Program::default(), &f, &r),
            "actual body-bearing implicit base constructor"
        );
        let s = summary("p", "SummaryBase", "p.Base", "p.Base");
        assert!(
            !prove(&p, &s, &f, &r),
            "same original base owner cannot masquerade as implicit constructor"
        );
    }
    #[test]
    fn flattened_state_base_summary_renamed_leaf_blocks() {
        let (p, f, r) = settled(false);
        assert!(prove(&p, &Program::default(), &f, &r));
        assert!(!prove(
            &p,
            &summary("p", "SummaryLeaf", "p.Leaf", "p.Leaf"),
            &f,
            &r
        ));
    }
    #[test]
    fn flattened_state_base_summary_nested_canonical_binary_alias_blocks() {
        let (p, f, r) = settled(true);
        assert!(prove(&p, &Program::default(), &f, &r));
        assert!(!prove(
            &p,
            &summary("p", "SummaryNestedBase", "p.Outer.Base", "p.Outer$Base"),
            &f,
            &r
        ));
    }
    #[test]
    fn flattened_state_base_summary_other_package_same_leaf_is_unrelated() {
        let (p, f, r) = settled(false);
        let s = summary("q", "Base", "q.Base", "q.Base");
        assert!(
            prove(&p, &s, &f, &r),
            "q.Base is not body-bearing p.Base despite shared short engine name"
        );
    }
    #[test]
    fn flattened_state_base_summary_missing_original_identity_remains_pending() {
        let (p, f, r) = settled(false);
        let mut matching =
            crate::parser::parse_java_source("package p; class Base { int value; }").program;
        let mut unrelated =
            crate::parser::parse_java_source("package q; class Base { int value; }").program;
        matching.types[0].source_names = None;
        unrelated.types[0].source_names = None;
        assert!(
            matching.types[0].source_names.is_none() && unrelated.types[0].source_names.is_none()
        );
        assert!(!prove(&p, &matching, &f, &r));
        assert!(
            !prove(&p, &unrelated, &f, &r),
            "without original identity, a package spelling cannot prove unrelated engine aliases"
        );
    }
}

#[cfg(test)]
mod selected_constructor_evidence_tests {
    use super::*;
    #[test]
    fn flattened_state_base_nonempty_super_requires_selected_constructor() {
        let parsed = crate::parser::parse_java_source(
            "class Base { int value; Base(int value) { this.value=value; } } class Leaf extends Base { Leaf(int value) { super(value); } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut program = resolved.program;
        let leaf = program.types.iter().find(|ty| ty.name == "Leaf").unwrap();
        assert!(flattened_state_base_certificate(leaf, &program, &resolved.facts).is_some());
        let leaf = program
            .types
            .iter_mut()
            .find(|ty| ty.name == "Leaf")
            .unwrap();
        let ctor = leaf
            .members
            .iter_mut()
            .find_map(|member| match member {
                Member::Constructor(ctor) => Some(ctor),
                _ => None,
            })
            .unwrap();
        let Stmt::ConstructorInvocation { resolved, .. } =
            &mut ctor.body.as_mut().unwrap().statements[0]
        else {
            panic!("source super call");
        };
        *resolved = None;
        let leaf = program.types.iter().find(|ty| ty.name == "Leaf").unwrap();
        assert!(flattened_state_base_certificate(leaf, &program, &FactSet::default()).is_none());
    }
    #[test]
    fn flattened_state_base_nonstatic_member_cannot_infer_missing_capture_fact() {
        let parsed = crate::parser::parse_java_source(
            "class Host { static class Base {} class Leaf extends Base {} }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let host = &resolved.program.types[0];
        let leaf = host
            .members
            .iter()
            .find_map(|member| match member {
                Member::Type(ty) if ty.name.ends_with(".Leaf") => Some(ty),
                _ => None,
            })
            .unwrap();
        assert!(
            flattened_state_base_certificate(leaf, &resolved.program, &FactSet::default())
                .is_none()
        );
    }
}

#[cfg(test)]
mod direct_root_body_context_contracts {
    use super::*;
    #[test]
    fn direct_root_requires_actual_emission_and_excludes_summary_owners() {
        let program=crate::parser::parse_java_source("package p; class Root { int state; }").program;
        let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&program);
        assert!(direct_root_declaration_with_body_context("p.Root",&program,&Program::default(),&emission).is_some());
        assert!(direct_root_declaration_with_body_context("p.Root",&program,&Program::default(),crate::source_emission::SourceEmissionPlan::empty()).is_none());
        assert!(direct_root_declaration_with_body_context("p.Root",&program,&program,&emission).is_none());
        let unrelated=crate::parser::parse_java_source("package other; class Root {}").program;
        assert!(direct_root_declaration_with_body_context("p.Root",&program,&unrelated,&emission).is_some());
        let mut unknown=unrelated;unknown.types[0].source_names=None;
        assert!(direct_root_declaration_with_body_context("p.Root",&program,&unknown,&emission).is_none());
    }
    #[test]
    fn rejected_inherited_generic_or_abstract_owner_cannot_borrow_direct_permission() {
        let program=crate::parser::parse_java_source("class Base {} class Child extends Base {} abstract class AbstractRoot {} class GenericRoot<T> {}").program;
        let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&program);
        for owner in ["Child","AbstractRoot","GenericRoot"] {
            assert!(direct_root_declaration_with_body_context(owner,&program,&Program::default(),&emission).is_none(),"{owner}");
        }
    }
    #[test]
    fn duplicate_missing_or_omitted_original_owner_identity_is_not_body_provenance() {
        let program=crate::parser::parse_java_source("class Root {}").program;
        let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&program);
        let mut duplicate=program.clone();duplicate.types.push(program.types[0].clone());
        assert!(direct_root_declaration_with_body_context("Root",&duplicate,&Program::default(),&emission).is_none());
        let mut missing=program.clone();missing.types[0].source_names.as_mut().unwrap().original_declaration=None;
        assert!(direct_root_declaration_with_body_context("Root",&missing,&Program::default(),&emission).is_none());
        assert!(direct_root_declaration_with_body_context("other.Root",&program,&Program::default(),&emission).is_none());
    }
}
