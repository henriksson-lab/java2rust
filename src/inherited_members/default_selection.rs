//! Select Java implementation declarations before assigning emitted Rust names.
use super::*;
use crate::java_ir::TypeKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InheritedSelectionIssue {
    pub(crate) code: &'static str,
    pub(crate) message: String,
}

pub(crate) struct InheritedMethodSelection<'a> {
    pub(crate) methods: Vec<InheritedInstanceMethodRef<'a>>,
    pub(crate) issues: Vec<InheritedSelectionIssue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct OverrideSlot {
    name: String,
    parameters: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MethodShape {
    slot: OverrideSlot,
    parameters: Vec<JavaType>,
    method_bounds: Vec<JavaType>,
    nongeneric_erasure_signature: bool,
    raw_return: JavaType,
    normalized_return: JavaType,
}

fn real_instance_declaration(method: &MethodDecl) -> bool {
    !is_static_method(method)
        && !method.modifiers.contains(&Modifier::Private)
        && !method.modifiers.contains(&Modifier::InheritedContract)
}

// Comparison types are independent of Rust mangling and retain source identity.
fn normalized_type(
    ty: &JavaType,
    owner: &TypeDecl,
    program: &Program,
    is_binder: &impl Fn(&str) -> bool,
) -> JavaType {
    let recurse = |ty: &JavaType| normalized_type(ty, owner, program, is_binder);
    match ty {
        JavaType::Nullable(inner) => recurse(inner),
        JavaType::String => JavaType::Named {
            name: "#external:String".into(),
            args: vec![],
        },
        JavaType::Named { name, args } if args.is_empty() && is_binder(name) => {
            ty.clone()
        }
        JavaType::Named { name, args } => {
            let name = if let Some(source) =
                find_type_decl_for_owner_context(program, &owner.name, name).filter(|source| {
                    if !name.contains('.') && !name.contains('$') {
                        return true;
                    }
                    source.name == *name
                        || source.source_names.as_ref().is_some_and(|identity| {
                            identity.canonical == *name
                                || identity.binary == *name
                                || identity.canonical
                                    == format!("{}.{}", package(owner, program), name)
                                || identity.binary
                                    == format!("{}.{}", package(owner, program), name)
                        })
                }) {
                format!(
                    "#source:{}",
                    source
                        .source_names
                        .as_ref()
                        .map(|n| n.binary.as_str())
                        .unwrap_or(&source.name)
                )
            } else {
                format!(
                    "#external:{}",
                    crate::stdlib::canonical_external_receiver_type_key(name)
                )
            };
            JavaType::Named {
                name,
                args: args.iter().map(recurse).collect(),
            }
        }
        JavaType::Array(inner) => JavaType::Array(Box::new(recurse(inner))),
        JavaType::Intersection(bounds) => {
            JavaType::Intersection(bounds.iter().map(recurse).collect())
        }
        JavaType::Wildcard(bound) => JavaType::Wildcard(bound.as_ref().map(|bound| match bound {
            WildcardBound::Extends(ty) => WildcardBound::Extends(Box::new(recurse(ty))),
            WildcardBound::Super(ty) => WildcardBound::Super(Box::new(recurse(ty))),
        })),
        _ => ty.clone(),
    }
}

fn method_shape(
    program: &Program,
    target: &TypeDecl,
    owner: &TypeDecl,
    method: &MethodDecl,
) -> MethodShape {
    let substitutions = source_ancestor_type_arguments(program, target, owner).unwrap_or_default();
    let substitutions = crate::java_type_substitution::without_shadowed_binders(
        &substitutions,
        &method.type_params,
    );
    let substitute =
        |ty: &JavaType| crate::resolve::substitute_method_type_variables(ty, &substitutions);
    // Arguments written on an interface edge use that edge's lexical
    // namespace. A type substituted into an ancestor formal can be entirely
    // invisible in the ancestor's package.
    let comparison_substitutions = if owner.kind == TypeKind::Interface && owner.name != target.name {
        crate::representation_lowering::interface_ancestor_instantiations_with(
            program, target, |edge_owner, actual| {
                normalized_type(actual, edge_owner, program, &|name| {
                    edge_owner.type_params.iter().any(|binder| binder == name)
                })
            },
        )
        .into_iter()
        .find(|edge| edge.interface.name == owner.name)
        .map(|edge| owner.type_params.iter().cloned().zip(edge.args)
            .filter(|(name, _)| !method.type_params.contains(name))
            .collect::<HashMap<_, _>>())
    } else {
        None
    };
    let object = JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    };
    let mut bounds = HashMap::new();
    for declaration in [owner, target] {
        for (index, name) in declaration.type_params.iter().enumerate() {
            let bound = declaration.type_param_bounds.get(index)
                .and_then(Option::as_ref).unwrap_or(&object);
            bounds.insert(name.clone(), (declaration, bound));
        }
    }
    for (index, name) in method.type_params.iter().enumerate() {
        let bound = method.type_param_bounds.get(index)
            .and_then(Option::as_ref).unwrap_or(&object);
        bounds.insert(name.clone(), (owner, bound));
    }
    let is_binder = |name: &str| bounds.contains_key(name);
    let normalize = |authored: &JavaType, frame: &TypeDecl| {
        if let Some(substitutions) = &comparison_substitutions {
            let normalized = normalized_type(authored, frame, program, &is_binder);
            if frame.name == owner.name {
                crate::resolve::substitute_method_type_variables(&normalized, substitutions)
            } else {
                normalized
            }
        } else {
            normalized_type(&substitute(authored), owner, program, &is_binder)
        }
    };
    let normalized_bounds = bounds.iter()
        .map(|(name, (frame, bound))| (name.clone(), normalize(bound, frame)))
        .collect::<HashMap<_, _>>();
    let parameters = method
        .params
        .iter()
        .map(|param| normalize(&param.ty, owner))
        .collect::<Vec<_>>();
    let slot = OverrideSlot {
        name: method.name.clone(),
        // The parser already represents a varargs formal as an array.
        parameters: parameters
            .iter()
            .map(|ty| crate::java_signature::erased_type_name_with_bounds(ty, &normalized_bounds))
            .collect(),
    };
    fn plain_erased_type(ty: &JavaType, is_binder: &impl Fn(&str) -> bool) -> bool {
        match ty {
            JavaType::Named { name, args } => args.is_empty() && !is_binder(name),
            JavaType::Array(inner) => plain_erased_type(inner, is_binder),
            JavaType::Primitive(_) => true,
            _ => false,
        }
    }
    let nongeneric_erasure_signature =
        method.type_params.is_empty() && parameters.iter().all(|ty| plain_erased_type(ty, &is_binder));
    let alpha = method
        .type_params
        .iter()
        .enumerate()
        .map(|(index, name)| {
            (
                name.clone(),
                JavaType::Named {
                    name: format!("#method:{index}"),
                    args: vec![],
                },
            )
        })
        .collect::<HashMap<_, _>>();
    let rename = |ty: &JavaType| crate::resolve::substitute_method_type_variables(ty, &alpha);
    MethodShape {
        slot,
        parameters: parameters.iter().map(rename).collect(),
        method_bounds: method
            .type_params
            .iter()
            .map(|name| rename(&normalized_bounds[name]))
            .collect(),
        nongeneric_erasure_signature,
        raw_return: substitute(&method.return_type),
        normalized_return: rename(&normalize(&method.return_type, owner)),
    }
}

fn is_subsignature(child: &MethodShape, parent: &MethodShape) -> bool {
    child.slot == parent.slot
        && ((child.parameters == parent.parameters && child.method_bounds == parent.method_bounds)
            || child.nongeneric_erasure_signature)
}

fn package(ty: &TypeDecl, program: &Program) -> String {
    // Binary names, unlike canonical nested names, separate the actual package
    // from the top-level owner with their last dot. Preparation preserves them.
    if let Some(names) = &ty.source_names {
        return names
            .binary
            .rsplit_once('.')
            .map(|(package, _)| package)
            .unwrap_or("")
            .into();
    }
    if let Some(origin) = &ty.compiler_anonymous_origin {
        return origin
            .binary_name()
            .rsplit_once('.')
            .map(|(package, _)| package)
            .unwrap_or("")
            .into();
    }
    // Legacy manually constructed IR has no original declaration identity.
    // Its qualified name is an explicit fixture premise, not a merged package.
    ty.name
        .rsplit_once('.')
        .map(|(package, _)| package.to_string())
        .unwrap_or_else(|| program.package.clone().unwrap_or_default())
}

fn accessible_through_class_path(
    method: &MethodDecl,
    owner: &TypeDecl,
    descendants: &[&TypeDecl],
    program: &Program,
) -> bool {
    method.modifiers.contains(&Modifier::Public)
        || method.modifiers.contains(&Modifier::Protected)
        || descendants
            .iter()
            .all(|child| package(child, program) == package(owner, program))
}

fn strict_subinterface(program: &Program, child: &TypeDecl, parent: &TypeDecl) -> bool {
    if child.name == parent.name {
        return false;
    }
    let mut pending = vec![child];
    let mut visited = HashSet::new();
    while let Some(current) = pending.pop() {
        if !visited.insert(current.name.clone()) {
            continue;
        }
        for edge in current.extends.iter().chain(&current.implements) {
            let Some(next) = find_type_decl_for_owner_context(program, &current.name, edge) else {
                continue;
            };
            if next.kind != TypeKind::Interface {
                continue;
            }
            if next.name == parent.name {
                return true;
            }
            pending.push(next);
        }
    }
    false
}

struct Candidate<'a> {
    owner: &'a TypeDecl,
    method: &'a MethodDecl,
    shape: MethodShape,
}

pub(crate) fn checked_inherited_instance_method_selection<'a>(
    ty: &TypeDecl,
    program: &'a Program,
) -> InheritedMethodSelection<'a> {
    let mut result = InheritedMethodSelection {
        methods: vec![],
        issues: vec![],
    };
    let names = direct_instance_method_rust_names(ty);
    let mut claimed = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method)
                if !is_static_method(method)
                    && !method.modifiers.contains(&Modifier::InheritedContract) =>
            {
                let shape = method_shape(program, ty, ty, method);
                Some((shape.slot.clone(), shape))
            }
            _ => None,
        })
        .collect::<HashMap<_, _>>();
    let mut roots = ty
        .implements
        .iter()
        .map(|edge| (ty.name.clone(), edge.clone()))
        .collect::<Vec<_>>();
    if ty.kind == TypeKind::Interface {
        roots.extend(
            ty.extends
                .iter()
                .map(|edge| (ty.name.clone(), edge.clone())),
        );
    } else {
        let mut current = ty.extends.as_deref();
        let mut context = ty.name.clone();
        let mut visited = HashSet::new();
        let mut descendants = vec![ty];
        while let Some(edge) = current {
            let Some(owner) = find_type_decl_for_owner_context(program, &context, edge) else {
                break;
            };
            if owner.kind == TypeKind::Interface || !visited.insert(owner.name.clone()) {
                break;
            }
            roots.extend(
                owner
                    .implements
                    .iter()
                    .map(|edge| (owner.name.clone(), edge.clone())),
            );
            for member in &owner.members {
                let Member::Method(method) = member else {
                    continue;
                };
                if !real_instance_declaration(method)
                    || !accessible_through_class_path(method, owner, &descendants, program)
                {
                    continue;
                }
                let shape = method_shape(program, ty, owner, method);
                if claimed.contains_key(&shape.slot) {
                    continue;
                }
                claimed.insert(shape.slot.clone(), shape);
                if !method.modifiers.contains(&Modifier::Abstract)
                    && (method.body.is_some() || method.modifiers.contains(&Modifier::Native))
                {
                    result.methods.push(InheritedInstanceMethodRef::new(
                        &owner.name,
                        owner,
                        method,
                        inherited_method_rust_name_for_child(method, &names),
                    ));
                }
            }
            descendants.push(owner);
            context = owner.name.clone();
            current = owner.extends.as_deref();
        }
    }
    let mut surface = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) if !is_static_method(method) => {
                Some(method_shape(program, ty, ty, method).slot)
            }
            _ => None,
        })
        .collect::<HashSet<_>>();
    let mut candidates = Vec::new();
    let mut interface_owners = Vec::new();
    let mut visited = HashSet::new();
    while let Some((context, edge)) = roots.pop() {
        let Some(owner) = find_type_decl_for_owner_context(program, &context, &edge) else {
            continue;
        };
        if owner.kind != TypeKind::Interface || !visited.insert(owner.name.clone()) {
            continue;
        }
        interface_owners.push(owner);
        roots.extend(
            owner
                .extends
                .iter()
                .chain(&owner.implements)
                .map(|edge| (owner.name.clone(), edge.clone())),
        );
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            if !real_instance_declaration(method) {
                continue;
            }
            candidates.push(Candidate {
                owner,
                method,
                shape: method_shape(program, ty, owner, method),
            });
        }
    }
    candidates.sort_by(|a, b| {
        a.owner
            .name
            .cmp(&b.owner.name)
            .then_with(|| format!("{:?}", a.shape.slot).cmp(&format!("{:?}", b.shape.slot)))
    });
    let mut handled = HashSet::new();
    for candidate in &candidates {
        let slot = &candidate.shape.slot;
        if !handled.insert(slot.clone()) {
            continue;
        }
        let family = candidates
            .iter()
            .filter(|candidate| &candidate.shape.slot == slot)
            .collect::<Vec<_>>();
        if let Some(class) = claimed.get(slot) {
            if family
                .iter()
                .any(|parent| !is_subsignature(class, &parent.shape))
            {
                result.issues.push(InheritedSelectionIssue {
                    code: "inherited_method_name_clash",
                    message: format!(
                        "{} has incompatible class/interface declarations for {slot:?}",
                        ty.name
                    ),
                });
            }
            continue;
        }
        let mut clash = false;
        let maximal = family
            .iter()
            .copied()
            .filter(|parent| {
                !family.iter().any(|child| {
                    if strict_subinterface(program, child.owner, parent.owner) {
                        if is_subsignature(&child.shape, &parent.shape) {
                            return true;
                        }
                        clash = true;
                    }
                    false
                })
            })
            .collect::<Vec<_>>();
        let incompatible_abstracts = maximal.iter().any(|left| {
            maximal.iter().any(|right| {
                !is_subsignature(&left.shape, &right.shape)
                    && !is_subsignature(&right.shape, &left.shape)
            })
        });
        if clash
            || incompatible_abstracts
            || (maximal.len() > 1
                && maximal
                    .iter()
                    .any(|candidate| candidate.method.body.is_some()))
        {
            let owners = maximal
                .iter()
                .map(|candidate| candidate.owner.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            result.issues.push(InheritedSelectionIssue {
                code: "inherited_interface_default_conflict",
                message: format!(
                    "{} has incompatible maximal declarations for {slot:?}: {owners}",
                    ty.name
                ),
            });
            continue;
        }
        if let [selected] = maximal.as_slice() {
            if selected.method.body.is_some() {
                surface.insert(slot.clone());
                result.methods.push(InheritedInstanceMethodRef::new(
                    &selected.owner.name,
                    selected.owner,
                    selected.method,
                    inherited_method_rust_name_for_child(selected.method, &names),
                ));
                continue;
            }
        }
        if ty.kind == TypeKind::Interface && surface.insert(slot.clone()) {
            // The abstract surface is chosen from maximal declarations too;
            // an old ancestor must never reintroduce a suppressed body/alias.
            if let Some(mut selected) = maximal.first().copied() {
                for candidate in maximal.iter().copied().skip(1) {
                    if candidate.shape.normalized_return != selected.shape.normalized_return
                        && crate::representation_lowering::interface_contract_return_refines(
                            program,
                            &candidate.shape.raw_return,
                            &selected.shape.raw_return,
                        )
                    {
                        selected = candidate;
                    }
                }
                result.methods.push(InheritedInstanceMethodRef::new(
                    &selected.owner.name,
                    selected.owner,
                    selected.method,
                    inherited_method_rust_name_for_child(selected.method, &names),
                ));
            }
        }
    }
    if ty.kind == TypeKind::Interface {
        // Native-only derived contracts have no source declaration in this
        // graph. Keep their signature surface without granting body priority.
        interface_owners.sort_by(|a, b| a.name.cmp(&b.name));
        for owner in interface_owners {
            for member in &owner.members {
                let Member::Method(method) = member else {
                    continue;
                };
                if !method.modifiers.contains(&Modifier::InheritedContract)
                    || method.body.is_some()
                    || is_static_method(method)
                    || method.modifiers.contains(&Modifier::Private)
                {
                    continue;
                }
                let slot = method_shape(program, ty, owner, method).slot;
                if handled.contains(&slot) || !surface.insert(slot) {
                    continue;
                }
                result.methods.push(InheritedInstanceMethodRef::new(
                    &owner.name,
                    owner,
                    method,
                    inherited_method_rust_name_for_child(method, &names),
                ));
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(source: &str) -> Program {
        let mut unit = crate::parser::parse_java_source(source);
        assert!(!unit.diagnostics.has_errors(), "{:?}", unit.diagnostics);
        crate::prepare_program_after_parse(&mut unit.program, source);
        unit.program
    }

    fn select<'a>(program: &'a Program, name: &str) -> InheritedMethodSelection<'a> {
        checked_inherited_instance_method_selection(find_type_decl(program, name).unwrap(), program)
    }

    fn owner<'a>(selection: &'a InheritedMethodSelection<'_>, name: &str) -> &'a str {
        let methods = selection
            .methods
            .iter()
            .filter(|m| m.method().name == name)
            .collect::<Vec<_>>();
        assert_eq!(methods.len(), 1, "{methods:?}");
        methods[0].declaring_type()
    }

    #[test]
    fn superclass_interface_cannot_mask_more_specific_default_in_either_order() {
        for leaf in [
            "class Leaf extends Core implements S {}",
            "class Leaf extends Core implements S,R {}",
            "class Leaf extends Core implements R,S {}",
        ] {
            let program = parsed(&format!(
                "interface U {{default int f(long x){{return 1;}}}} interface R extends U {{}} interface S extends U {{default int f(long x){{return 2;}}}} class Core implements R {{}} {leaf}"
            ));
            let selected = select(&program, "Leaf");
            assert!(selected.issues.is_empty(), "{:?}", selected.issues);
            assert_eq!(owner(&selected, "f"), "S");
        }
    }

    #[test]
    fn real_class_override_and_abstract_redeclaration_precede_interface_defaults() {
        let program = parsed(
            "interface U {default int f(){return 1;}} interface S extends U {default int f(){return 2;}} class Core implements U {public int f(){return 3;}} class Leaf extends Core implements S {} abstract class Block extends Core {public abstract int f();} abstract class BlockLeaf extends Block implements S {}",
        );
        assert_eq!(owner(&select(&program, "Leaf"), "f"), "Core");
        let blocked = select(&program, "BlockLeaf");
        assert!(blocked.issues.is_empty());
        assert!(blocked.methods.iter().all(|m| m.method().name != "f"));
    }

    #[test]
    fn real_reabstract_interface_suppresses_old_body_but_synthetic_surface_does_not() {
        let mut program = parsed(
            "interface U {default int f(){return 1;}} interface S extends U {int f();} abstract class C implements S {} interface V {int f();} interface R extends V {} interface D extends V {default int f(){return 2;}} abstract class Core implements R {} class Leaf extends Core implements D {}",
        );
        assert!(
            select(&program, "C")
                .methods
                .iter()
                .all(|m| m.method().name != "f")
        );
        let s = select(&program, "S");
        assert!(
            s.methods
                .iter()
                .all(|m| m.method().name != "f" || m.method().body.is_none()),
            "reabstracted surface may not resurrect U's body"
        );
        let v = find_type_decl(&program, "V").unwrap();
        let Member::Method(method) = &v.members[0] else {
            panic!()
        };
        let mut derived = method.clone();
        derived.modifiers.push(Modifier::InheritedContract);
        let r = program.types.iter_mut().find(|t| t.name == "R").unwrap();
        r.members.push(Member::Method(derived));
        let selected = select(&program, "Leaf");
        assert!(selected.issues.is_empty());
        assert_eq!(owner(&selected, "f"), "D");
    }

    #[test]
    fn shared_origin_diamond_is_unique_and_unrelated_defaults_report_conflict() {
        let program = parsed(
            "interface U {default int f(){return 1;}} interface R extends U {} interface S extends U {} class C implements R,S {} interface V {default int f(){return 2;}} abstract class Bad implements U,V {} interface Abstract {int f();} abstract class Mixed implements U,Abstract {}",
        );
        let shared = select(&program, "C");
        assert_eq!(owner(&shared, "f"), "U");
        assert!(shared.issues.is_empty());
        for name in ["Bad", "Mixed"] {
            let bad = select(&program, name);
            assert!(bad.methods.iter().all(|m| m.method().name != "f"));
            assert_eq!(bad.issues.len(), 1);
            assert_eq!(bad.issues[0].code, "inherited_interface_default_conflict");
        }
    }

    #[test]
    fn owner_specialization_keeps_generic_and_primitive_overloads_separate() {
        let program = parsed(
            "interface U<T>{default T f(T x){return x;} default int f(long x){return 1;}} interface R<T> extends U<T>{} interface S<A> extends U<A>{default A f(A x){return x;}} class Core<X> implements R<X>{} class Leaf extends Core<String> implements S<String>{}",
        );
        let selected = select(&program, "Leaf");
        assert!(selected.issues.is_empty(), "{:?}", selected.issues);
        let mut owners = selected
            .methods
            .iter()
            .filter(|m| m.method().name == "f")
            .map(|m| m.declaring_type())
            .collect::<Vec<_>>();
        owners.sort();
        assert_eq!(owners, vec!["S", "U"]);
    }

    #[test]
    fn renamed_method_binders_and_varargs_arrays_share_override_slots() {
        for source in [
            "interface U {default <T> T f(T x){return x;}} interface S extends U {default <A> A f(A x){return x;}} class C implements S {}",
            "interface U {default int f(String... xs){return 1;}} interface S extends U {default int f(String[] xs){return 2;}} class C implements S {}",
            "interface U {default <T extends Number> T f(T x){return x;}} interface S extends U {default <A extends Number> A f(A x){return x;}} class C implements S {}",
        ] {
            let program = parsed(source);
            let selected = select(&program, "C");
            assert!(selected.issues.is_empty(), "{:?}", selected.issues);
            assert_eq!(owner(&selected, "f"), "S");
        }
    }

    #[test]
    fn same_erasure_different_parameterization_is_not_an_override_proof() {
        let program = parsed(
            "interface U {default void f(java.util.List<String> x){}} interface S extends U {default void f(java.util.List<Integer> x){}} abstract class C implements S {}",
        );
        let selected = select(&program, "C");
        assert!(!selected.issues.is_empty());
        assert!(selected.methods.iter().all(|m| m.method().name != "f"));
    }

    #[test]
    fn package_private_methods_do_not_reappear_after_a_cross_package_hop() {
        let a = parsed(
            "package p; public class A {int f(){return 1;} protected int g(){return 3;} public native int n();}",
        );
        let b = parsed("package q; public class B extends p.A {}");
        let c = parsed("package p; public class C extends q.B {}");
        let d = parsed("package p; public class D extends p.A {}");
        let mut program = Program::default();
        for unit in [a, b, c, d] {
            program.types.extend(unit.types);
        }
        let outside = select(&program, "C");
        assert!(outside.methods.iter().all(|m| m.method().name != "f"));
        assert_eq!(owner(&outside, "g"), "A");
        let native = outside
            .methods
            .iter()
            .find(|m| m.method().name == "n")
            .unwrap();
        assert!(native.method().modifiers.contains(&Modifier::Native));
        assert_eq!(owner(&select(&program, "D"), "f"), "A");
    }

    #[test]
    fn conflict_is_visible_in_translation_diagnostics() {
        let translated = crate::translate_source(
            "interface A {default int f(){return 1;}} interface B {default int f(){return 2;}} abstract class C implements A,B {}",
        );
        assert!(
            translated
                .diagnostics
                .iter()
                .any(|d| d.code() == "inherited_interface_default_conflict")
        );
    }
    #[test]
    fn implicit_object_erasure_does_not_borrow_a_source_object_bound() {
        let program = parsed(
            "class Object {} interface U {default <T> T f(T value){return value;}} interface S extends U {default <A extends Object> A f(A value){return value;}} class C implements S {}",
        );
        let selected = select(&program, "C");
        assert!(selected.issues.is_empty(), "{:?}", selected.issues);
        let mut owners = selected
            .methods
            .iter()
            .filter(|m| m.method().name == "f")
            .map(|m| m.declaring_type())
            .collect::<Vec<_>>();
        owners.sort();
        assert_eq!(
            owners,
            vec!["S", "U"],
            "different erased bounds are an overload family, not one override"
        );
    }
    #[test]
    fn inherited_interface_surface_uses_the_same_normalized_override_family() {
        for source in [
            "interface A {<T> T f(T value);} interface B extends A {default <U> U f(U value){return value;}} interface C extends B {}",
            "interface A {int f(String... values);} interface B extends A {default int f(String[] values){return 2;}} interface C extends B {}",
        ] {
            let program = parsed(source);
            let selected = select(&program, "C");
            assert!(selected.issues.is_empty(), "{:?}", selected.issues);
            assert_eq!(owner(&selected, "f"), "B");
        }
    }
    #[test]
    fn target_binder_bound_survives_same_named_ancestor_binder() {
        let program = parsed(
            "interface A<T>{default int f(T value){return 1;}} interface B<U extends Number> extends A<U>{default int f(U value){return 2;}} class C<T extends Number> implements B<T>{}",
        );
        let selected = select(&program, "C");
        assert!(selected.issues.is_empty(), "{:?}", selected.issues);
        assert_eq!(owner(&selected, "f"), "B");
    }

    #[test]
    fn interface_edge_arguments_keep_their_lexical_namespace() {
        let mut program = parsed(
            "package api;
             public class Token {}
             public interface Handler<T> { void handle(java.util.List<T> first, java.util.List<api.Token> second); }
             public interface Bridge<U> extends Handler<U> {}",
        );
        let client = parsed(
            "class Client {
                 static class Token {}
                 static class Correct implements api.Bridge<Client.Token> {
                     public void handle(java.util.List<Client.Token> first, java.util.List<api.Token> second) {}
                 }
                 static class Conflict implements api.Bridge<Client.Token> {
                     public void handle(java.util.List<Client.Token> first, java.util.List<Client.Token> second) {}
                 }
             }",
        );
        crate::merge_program_context(&mut program, client);
        let select_client = |name| {
            let ty = find_type_decl_for_owner_context(&program, "Client", name)
                .expect("nested class in the default-package Client");
            checked_inherited_instance_method_selection(ty, &program)
        };
        let correct = select_client("Client.Correct");
        assert!(correct.issues.is_empty(), "{:?}", correct.issues);
        let conflict = select_client("Client.Conflict");
        assert!(conflict.issues.iter().any(|issue| issue.code == "inherited_method_name_clash"));
    }
}
