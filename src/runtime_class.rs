//! Runtime class identity and ancestry projected from the existing nominal facts.
use crate::{
    facts::FactSet,
    java_ir::{Expr, JavaType, Member, Modifier, Program, TypeDecl, TypeKind},
};
use std::collections::{BTreeMap, BTreeSet};

// JDK 19 javap verifies String's five direct interfaces; each interface has
// no superinterface. Object plus those five is the COMPLETE transitive
// ancestry, independent of partial subtype facts or whether a String is born.
const CLOSED_NATIVE_STRING_ANCESTORS: &[&str] = &[
    "java.lang.Object",
    "java.io.Serializable",
    "java.lang.Comparable",
    "java.lang.CharSequence",
    "java.lang.constant.Constable",
    "java.lang.constant.ConstantDesc",
];

pub(crate) fn support(programs: &[&Program], facts: &FactSet) -> String {
    // Reuse the same existing reachability calculation for every native target
    // of a source declaration. This index borrows only this invocation's facts.
    let hierarchy = facts.hierarchy_lookup_index();
    support_with_hierarchy_queries(
        programs,
        |actual| hierarchy.reachable_hierarchy_edges_for_type(actual),
        |actual, target| hierarchy.hierarchy_subtype_policy(actual, target).reaches(),
    )
}

/// Origin membership is narrower than the ancestry/name tables. Summary-only
/// declarations and legacy callers retain their existing class metadata but
/// receive no source deployment-origin authority.
pub(crate) fn support_with_source_membership(
    programs: &[&Program],
    facts: &FactSet,
    membership: &crate::source_origin_membership::SourceOriginMembership,
) -> String {
    let mut output = support(programs, facts);
    output.push_str(&crate::runtime_class_origin::support(membership, facts));
    output
}

fn support_with_hierarchy_queries(
    programs: &[&Program],
    reachable: impl Fn(&JavaType) -> Vec<crate::facts::HierarchyEdgeFact>,
    reaches: impl Fn(&JavaType, &JavaType) -> bool,
) -> String {
    let profile = std::env::var_os("NEW_JAVA2RUST_PROFILE_LOWERING").is_some();
    let mut phase_start = std::time::Instant::now();
    let mut record = |phase: &str| {
        if profile {
            eprintln!("new_java2rust_runtime_class_profile\t{phase}\t{}", phase_start.elapsed().as_millis());
        }
        phase_start = std::time::Instant::now();
    };
    fn visit<'a>(
        ty: &'a TypeDecl,
        program: &'a Program,
        out: &mut Vec<(&'a TypeDecl, &'a Program)>,
    ) {
        out.push((ty, program));
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, program, out);
            }
        }
    }
    let mut declarations = Vec::new();
    for program in programs {
        for ty in &program.types {
            visit(ty, program, &mut declarations);
        }
    }
    let mut aliases = BTreeMap::<String, String>::new();
    for name in [
        "Object",
        "Class",
        "String",
        "Runnable",
        "Appendable",
        "AutoCloseable",
        "Number",
        "CharSequence",
        "Cloneable",
        "Comparable",
        "Iterable",
        "Enum",
        "Record",
        "Boolean",
        "Byte",
        "Short",
        "Integer",
        "Long",
        "Float",
        "Double",
        "Character",
        "Void",
    ] {
        aliases.insert(name.into(), format!("java.lang.{name}"));
    }
    aliases.insert("Serializable".into(), "java.io.Serializable".into());
    for (name, binary) in crate::stdlib::JDK_EXCEPTION_BINARY_NAMES {
        aliases.insert((*name).into(), (*binary).into());
    }
    for program in programs {
        for import in &program.imports {
            if !import.is_static && !import.is_wildcard {
                aliases.insert(
                    import
                        .path
                        .rsplit('.')
                        .next()
                        .unwrap_or(&import.path)
                        .into(),
                    import.path.clone(),
                );
            }
        }
    }
    // Original canonical/binary names are authoritative; ambiguous simple
    // aliases cannot select an arbitrary peer from another compilation unit.
    let mut source_aliases = BTreeMap::<String, BTreeSet<String>>::new();
    for (ty, program) in &declarations {
        let binary = crate::java_naming::source_binary_class_name(ty, program.package.as_deref());
        let mut names = vec![binary.clone()];
        if ty.compiler_anonymous_origin.is_none(){names.push(ty.name.clone());}
        if let Some(original) = &ty.source_names {
            names.push(original.canonical.clone());
        }
        for name in names {
            source_aliases
                .entry(name)
                .or_default()
                .insert(binary.clone());
        }
    }
    for (alias, names) in source_aliases {
        if names.len() == 1 {
            aliases.insert(alias, names.into_iter().next().unwrap());
        } else {
            aliases.remove(&alias);
        }
    }
    let canonical = |name: &str| aliases.get(name).cloned().unwrap_or_else(|| name.into());
    // The same source edges feed native boundary discovery and final metadata;
    // imports and observed class literals are not a complete dependency list.
    record("declarations_and_aliases");
    let declarations: Vec<_> = declarations
        .into_iter()
        .map(|(ty, program)| {
            let actual = JavaType::Named {
                name: ty.name.clone(),
                args: vec![],
            };
            let edges = reachable(&actual);
            (ty, program, actual, edges)
        })
        .collect();
    record("initial_source_reachability");
    let mut native = BTreeSet::from([
        "java.lang.Object".to_string(),
        "java.lang.Cloneable".into(),
        "java.io.Serializable".into(),
    ]);
    native.extend(
        aliases
            .values()
            .filter(|name| name.starts_with("java.") || name.starts_with("javax."))
            .cloned(),
    );
    fn literal_names(ty: &JavaType, into: &mut BTreeSet<String>) {
        match ty {
            JavaType::Named { name, .. } | JavaType::Unknown(name) => {
                into.insert(name.clone());
            }
            JavaType::String => {
                into.insert("java.lang.String".into());
            }
            JavaType::Array(element) | JavaType::Nullable(element) => literal_names(element, into),
            _ => {}
        }
    }
    for program in programs {
        crate::semantic_analysis::walk_program_exprs(program, &mut |expr| {
            if let Expr::ClassLiteral(ty, _) = expr {
                let mut names = BTreeSet::new();
                literal_names(ty, &mut names);
                native.extend(
                    names
                        .into_iter()
                        .map(|name| canonical(&name))
                        .filter(|name| name.starts_with("java.") || name.starts_with("javax.")),
                );
            }
        });
    }
    for (_, _, _, edges) in &declarations {
        native.extend(
            edges
                .iter()
                .map(|edge| canonical(&edge.super_name))
                .filter(|name| name.starts_with("java.") || name.starts_with("javax.")),
        );
    }
    let mut parents = BTreeMap::<String, BTreeSet<String>>::new();
    // Direct superclass is declaration metadata, never the first element of
    // a sorted/transitive ancestor set exported by an external provider.
    let mut direct_superclasses = BTreeMap::from([
        ("java.util.Date".to_string(), "java.lang.Object".to_string()),
    ]);
    // A distinct runtime class cannot extend a proved final target, even
    // when the actual class's ancestry has not been registered. This is not
    // permission to mark an incomplete native ancestry table complete.
    let mut final_classes = BTreeSet::from(["java.lang.String".to_string(), "java.lang.Character".to_string()]);
    let mut complete = BTreeSet::from([
        "java.lang.Object".to_string(),
        "java.lang.Cloneable".into(),
        "java.io.Serializable".into(),
    ]);
    let mut pending: Vec<_> = native.iter().cloned().collect();
    while let Some(actual) = pending.pop() {
        if let Some(ancestors) = crate::stdlib::native_functional_runtime_parent_names(&actual) {
            complete.insert(actual.clone());
            for parent in ancestors {
                parents
                    .entry(actual.clone())
                    .or_default()
                    .insert(parent.clone());
                if native.insert(parent.clone()) {
                    pending.push(parent);
                }
            }
        }
    }
    record("native_discovery");
    for actual in &native {
        for target in &native {
            if actual != target && crate::stdlib::is_known_java_platform_subtype(actual, target) {
                parents
                    .entry(actual.clone())
                    .or_default()
                    .insert(target.clone());
            }
        }
    }
    record("native_subtype_pairs");
    // Kind is a positive declaration fact, independent of enum membership,
    // import aliases, ancestry completeness, owner ABI and class loading.
    let mut interface_kinds = BTreeMap::new();
    for name in [
        "java.lang.Object", "java.lang.String", "java.lang.Class", "java.lang.Number",
        "java.lang.Enum", "java.lang.Record", "java.lang.Boolean", "java.lang.Byte",
        "java.lang.Short", "java.lang.Integer", "java.lang.Long", "java.lang.Float",
        "java.lang.Double", "java.lang.Character", "java.lang.Void",
        "java.math.BigInteger", "java.math.BigDecimal", "java.io.File",
        "java.io.InputStream", "java.io.FileInputStream",
        "java.io.Writer", "java.io.PrintWriter",
        "java.util.Date",
        "sun.nio.fs.UnixPath",
    ] { interface_kinds.insert(name.to_string(), false); }
    // This existing finite catalogue names actual native exception CLASSES
    // (and Object). It is not a spelling-based superclass/member inference.
    for (_, binary) in crate::stdlib::JDK_EXCEPTION_BINARY_NAMES {
        interface_kinds.insert((*binary).to_string(), false);
    }
    for name in [
        "java.lang.Runnable", "java.lang.CharSequence", "java.lang.Comparable",
        "java.lang.Cloneable", "java.lang.Iterable", "java.lang.Appendable",
        "java.lang.AutoCloseable", "java.io.Closeable", "java.io.Serializable",
        "java.io.Flushable",
        "java.lang.constant.Constable", "java.lang.constant.ConstantDesc",
        "java.lang.annotation.Annotation", "java.lang.reflect.Type",
        "java.util.Collection", "java.util.List", "java.util.Set", "java.util.Map",
        "java.util.Map$Entry", "java.util.SortedMap", "java.util.NavigableMap",
        "java.util.SortedSet", "java.util.NavigableSet", "java.util.Queue", "java.util.Deque",
        "java.util.Iterator", "java.util.ListIterator", "java.util.Spliterator",
        "java.util.Enumeration", "java.util.Comparator", "java.util.concurrent.Callable",
        "java.nio.file.Path", "java.nio.file.Watchable",
    ] { interface_kinds.insert(name.to_string(), true); }
    // Enumerate candidate names, then require the EXISTING finite modeled
    // JDK declaration catalogue. A grammar match/import alone proves nothing.
    // Callable belongs to java.util.concurrent, never java.util.function.
    let functional_roots = ["Supplier", "Consumer", "Function", "Predicate",
        "BiFunction", "BiConsumer", "BiPredicate", "UnaryOperator", "BinaryOperator"];
    let primitives = ["Int", "Long", "Double", "Boolean"];
    let mut candidates = BTreeSet::new();
    for root in functional_roots {
        candidates.insert(root.to_string());
        for prefix in primitives {
            candidates.insert(format!("{prefix}{root}"));
            candidates.insert(format!("To{prefix}{root}"));
            candidates.insert(format!("Obj{prefix}{root}"));
            for result in primitives { candidates.insert(format!("{prefix}To{result}{root}")); }
        }
    }
    for candidate in candidates {
        let binary = format!("java.util.function.{candidate}");
        if crate::stdlib::native_functional_runtime_parent_names(&binary).is_some() {
            interface_kinds.insert(binary, true);
        }
    }
    let mut enum_kinds = BTreeMap::new();
    for name in [
        "java.io.File",
        "java.lang.Object",
        "java.lang.String",
        "java.lang.Enum",
        "java.lang.Class",
        "java.lang.Number",
        "java.lang.Record",
        "java.lang.Boolean",
        "java.lang.Byte",
        "java.lang.Short",
        "java.lang.Integer",
        "java.lang.Long",
        "java.lang.Float",
        "java.lang.Double",
        "java.lang.Character",
        "java.lang.Void",
        "java.util.Date",
    ] {
        enum_kinds.insert(name.to_string(), false);
    }
    for (ty, program, actual, edges) in declarations {
        if ty.compiler_anonymous_origin.is_none() && (ty.modifiers.contains(&Modifier::Final) || ty.kind == TypeKind::Record) {
            final_classes.insert(crate::java_naming::source_binary_class_name(
                ty,
                program.package.as_deref(),
            ));
        }
        complete.insert(crate::java_naming::source_binary_class_name(
            ty,
            program.package.as_deref(),
        ));
        let binary = crate::java_naming::source_binary_class_name(ty, program.package.as_deref());
        if ty.kind != TypeKind::Interface {
            let superclass = match ty.kind {
                TypeKind::Enum => Some("java.lang.Enum".to_string()),
                TypeKind::Record => Some("java.lang.Record".to_string()),
                _ => match ty.extends.as_deref() {
                    None => Some("java.lang.Object".to_string()),
                    Some(name) => {
                        let name = crate::types::raw_generic_type_head(name).unwrap_or(name);
                        if name.contains('.') {
                            Some(canonical(name))
                        } else {
                            // Resolved headers can retain an unqualified
                            // spelling. Imports belong to this source unit;
                            // a global leaf alias cannot choose a peer from
                            // another package (or an ambiguous merged unit).
                            let imports = program.imports.iter().filter(|import|
                                !import.is_static && !import.is_wildcard
                                && import.path.rsplit('.').next() == Some(name))
                                .map(|import| canonical(&import.path)).collect::<BTreeSet<_>>();
                            match imports.len() {
                                1 => imports.into_iter().next(),
                                0 => program.package.as_deref()
                                    .and_then(|package| aliases.get(&format!("{package}.{name}")))
                                    .or_else(|| aliases.get(name)).cloned(),
                                _ => None,
                            }
                        }
                    }
                },
            };
            if let Some(superclass) = superclass {
                direct_superclasses.insert(binary.clone(), superclass);
            }
        }
        enum_kinds.insert(binary.clone(), ty.kind == TypeKind::Enum);
        // Annotation declarations are represented as Interface by the parser.
        // An anonymous/enum-constant implementation is always a real class.
        interface_kinds.insert(binary.clone(), ty.kind == TypeKind::Interface
            && ty.compiler_anonymous_origin.is_none());
        if ty.kind == TypeKind::Enum {
            let mut anonymous = 0;
            for field in crate::constructor_plan::enum_constant_fields(ty) {
                if matches!(&field.initializer, Some(Expr::New { body: Some(_), .. })) {
                    anonymous += 1;
                    let subclass = format!("{binary}${anonymous}");
                    direct_superclasses.insert(subclass.clone(), binary.clone());
                    enum_kinds.insert(subclass.clone(), false);
                    interface_kinds.insert(subclass.clone(), false);
                    parents
                        .entry(subclass.clone())
                        .or_default()
                        .insert(binary.clone());
                    complete.insert(subclass.clone());
                    final_classes.insert(subclass);
                }
            }
        }
        let ancestry = parents.entry(binary).or_default();
        for edge in edges {
            ancestry.insert(canonical(&edge.super_name));
        }
        match ty.kind {
            TypeKind::Enum => {
                ancestry.insert("java.lang.Enum".into());
            }
            TypeKind::Record => {
                ancestry.insert("java.lang.Record".into());
            }
            _ => {}
        }
        // Platform boundaries use the existing nominal authority, not a new
        // table of source inheritance answers or an all-source pair scan.
        for target in &native {
            if reaches(
                &actual,
                &JavaType::Named { name: target.clone(), args: vec![] },
            ) {
                ancestry.insert(target.clone());
            }
        }
    }
    record("source_native_boundaries");
    let alias_arms = aliases
        .into_iter()
        .map(|(alias, name)| format!("        {alias:?} => {name:?},"))
        .collect::<Vec<_>>()
        .join("\n");
    let parent_arms = parents
        .into_iter()
        .map(|(name, values)| {
            format!(
                "        {name:?} => &[{}],",
                values
                    .into_iter()
                    .map(|v| format!("{v:?}"))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let complete_arms = complete
        .into_iter()
        .map(|name| format!("        {name:?} => true,"))
        .collect::<Vec<_>>()
        .join("\n");
    let runtime = include_str!("runtime_class_support.inc.rs");
    let superclass_arms = direct_superclasses.into_iter().map(|(name, parent)|
        format!("        {name:?} => Some(Some({parent:?})),")
    ).collect::<Vec<_>>().join("\n");
    let enum_arms = enum_kinds
        .into_iter()
        .map(|(name, is_enum)| format!("        {name:?} => Some({is_enum}),"))
        .collect::<Vec<_>>()
        .join("\n");
    let interface_arms = interface_kinds.into_iter()
        .map(|(name, is_interface)| format!("        {name:?} => Some({is_interface}),"))
        .collect::<Vec<_>>().join("\n");
    let final_arms = final_classes
        .into_iter()
        .map(|name| format!("        {name:?} => true,"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut support = runtime
        .replace("/* CLOSED_NATIVE_STRING_ANCESTORS */", &CLOSED_NATIVE_STRING_ANCESTORS.iter().map(|parent|format!("{parent:?}")).collect::<Vec<_>>().join(","))
        .replace("/* CLASS_ALIASES */", &alias_arms)
        .replace("/* CLASS_PARENTS */", &parent_arms)
        .replace("/* CLASS_COMPLETE */", &complete_arms)
        .replace("/* CLASS_FINAL */", &final_arms)
        .replace("/* CLASS_ENUM_KIND */", &enum_arms)
        .replace("/* CLASS_INTERFACE_KIND */", &interface_arms);
    support.push_str(&format!(r#"
// Outer None is unavailable metadata; inner None is a genuine Java null.
fn java_runtime_class_direct_superclass(name: &str) -> Option<Option<&'static str>> {{
    let name = java_runtime_class_canonical_name(name);
    if name == "java.lang.Object" || java_runtime_class_primitive_code(&name).is_some()
        || java_runtime_class_interface_kind(&name) == Some(true) {{ return Some(None); }}
    if java_runtime_class_component(&name).is_some()
        || java_synthetic_runtime_class_metadata(&name).is_some() {{ return Some(Some("java.lang.Object")); }}
    match name.as_str() {{
{superclass_arms}
        _ => None,
    }}
}}
"#));
    record("render_metadata");
    support
}


#[cfg(test)]
mod local_hierarchy_index_metadata_tests {
    use super::*;

    fn parse(source: &str) -> Program {
        let parsed = crate::parser::parse_java_source(source);
        crate::resolve::resolve_program(&parsed.program, parsed.diagnostics).program
    }

    #[test]
    fn superclass_metadata_is_direct_and_distinguishes_unknown_from_null() {
        let program = parse("package p; interface Marker {} class Base {} class Child extends Base implements Marker {} enum Choice { ONE } record Pair(int x) {}");
        let runtime = support(&[&program], &FactSet::default());
        for (owner, parent) in [
            ("java.util.Date", "java.lang.Object"),
            ("p.Base", "java.lang.Object"),
            ("p.Child", "p.Base"),
            ("p.Choice", "java.lang.Enum"),
            ("p.Pair", "java.lang.Record"),
        ] {
            assert!(runtime.contains(&format!("{owner:?} => Some(Some({parent:?})),")), "{owner}");
        }
        assert!(!runtime.contains("\"p.Child\" => Some(Some(\"p.Marker\"))"));
        assert!(!runtime.contains("\"foreign.Date\" => Some(Some("));
        assert!(runtime.contains("java_runtime_class_interface_kind(&name) == Some(true) { return Some(None); }"));
        assert!(runtime.contains("_ => None,"));
        assert!(runtime.contains("\"java.util.Date\" => Some(false),"));
    }

    #[test]
    fn superclass_source_units_resolve_same_leaf_parents_without_false_tokens() {
        let left = parse("package left; class Base {} class Child extends Base {}");
        let right = parse("package right; class Base {} class Child extends Base {}");
        let imported = parse("package third; import left.Base; class Child extends Base {}");
        let unknown = parse("package fourth; class Child extends MissingParent {}");
        let runtime = support(&[&left, &right, &imported, &unknown], &FactSet::default());
        for (owner, parent) in [("left.Child", "left.Base"), ("right.Child", "right.Base"), ("third.Child", "left.Base")] {
            assert!(runtime.contains(&format!("{owner:?} => Some(Some({parent:?})),")), "{owner}");
        }
        assert!(!runtime.contains("\"fourth.Child\" => Some(Some("));
        assert!(!runtime.contains("Some(Some(\"Base\"))"));
    }

    fn compare(programs: &[&Program]) -> (String, FactSet) {
        let mut facts = FactSet::default();
        for program in programs {
            facts.extend_from(crate::resolve::declaration_facts_from_program(program));
        }
        // The old implementation made these two exact direct queries.
        let direct = support_with_hierarchy_queries(
            programs,
            |actual| facts.reachable_hierarchy_edges_for_type(actual),
            |actual, target| facts.hierarchy_subtype_policy(actual, target).reaches(),
        );
        let indexed = support(programs, &facts);
        assert_eq!(indexed, direct, "complete runtime class support must retain every alias, edge, completeness, final and enum arm");
        (indexed, facts)
    }

    #[test]
    fn local_class_index_preserves_nested_source_and_native_boundary_metadata() {
        let program = parse("package p; import java.io.IOException; class Outer { static class Base extends IOException {} static class Child extends Base {} }");
        let (support, _) = compare(&[&program]);
        assert!(support.contains("p.Outer$Base"));
        assert!(support.contains("p.Outer$Child"));
        assert!(support.contains("java.io.IOException"));
    }

    #[test]
    fn local_class_index_preserves_source_shadow_and_qualified_peer_ambiguity() {
        let shadow = parse("package p; import java.io.IOException; class Outer { static class IOException {} static class Child extends IOException {} }");
        let left = parse("package left; class Peer {}");
        let right = parse("package right; class Peer {}");
        let (support, _) = compare(&[&shadow, &left, &right]);
        assert!(support.contains("left.Peer"));
        assert!(support.contains("right.Peer"));
        assert!(!support.contains("\"Peer\" =>"), "ambiguous source aliases must not gain a winner");
        assert!(support.contains("p.Outer$IOException"));
    }

    #[test]
    fn local_class_index_queries_raw_declared_generics_without_mixing_arguments() {
        let program = parse("package p; import java.io.Serializable; class Box<T> implements Serializable {} class Child<T> extends Box<T> {} class Use { Class<?> token(){return Box.class;} }");
        let (_, facts) = compare(&[&program]);
        let hierarchy = facts.hierarchy_lookup_index();
        let output = support_with_hierarchy_queries(
            &[&program],
            |actual| {
                assert!(matches!(actual, JavaType::Named { args, .. } if args.is_empty()));
                hierarchy.reachable_hierarchy_edges_for_type(actual)
            },
            |actual, target| {
                assert!(matches!(actual, JavaType::Named { args, .. } if args.is_empty()));
                assert!(matches!(target, JavaType::Named { args, .. } if args.is_empty()));
                hierarchy.hierarchy_subtype_policy(actual, target).reaches()
            },
        );
        // Keep the complete output check, not only the per-query argument checks.
        assert_eq!(output, support(&[&program], &facts));
    }

    #[test]
    fn local_class_index_preserves_enum_anonymous_record_and_final_metadata() {
        let program = parse("package p; enum Mode { A { int value(){return 1;} }, B; int value(){return 0;} } record Point(int x) {} final class End {}");
        let (support, _) = compare(&[&program]);
        assert!(support.contains("p.Mode"));
        assert!(support.contains("p.Point"));
        assert!(support.contains("p.End"));
    }
}

#[cfg(test)]
mod declaration_kind_contracts {
    use super::*;

    #[test]
    fn kind_inventory_uses_declared_source_and_finite_native_proof_not_import_spelling() {
        let parsed = crate::parser::parse_java_source(
            "package p; import foreign.Runnable; import java.util.function.UnknownCallable; interface Shape {} @interface Marker {} class Plain {} enum Choice { FIRST } record Pair(int n) {}",
        );
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let runtime = support(&[&parsed.program], &FactSet::default());
        for name in ["p.Shape", "p.Marker"] {
            assert!(runtime.contains(&format!("{name:?} => Some(true),")), "{name}");
        }
        for name in ["p.Plain", "p.Choice", "p.Pair", "java.math.BigInteger", "java.math.BigDecimal"] {
            assert!(runtime.contains(&format!("{name:?} => Some(false),")), "{name}");
        }
        for name in ["foreign.Runnable", "java.util.function.UnknownCallable"] {
            assert!(!runtime.contains(&format!("{name:?} => Some(true),")));
            assert!(!runtime.contains(&format!("{name:?} => Some(false),")));
        }
    }
}
