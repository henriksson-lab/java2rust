use super::*;

pub(crate) fn prepared(source: &str) -> (Program, SourceSymbols, FactSet) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
        &mut parsed.program,
        source,
    )])
    .unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = census
        .seal_prepared(
            &parsed.program,
            &[&parsed.program],
            crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput,
        )
        .unwrap();
    let symbols =
        crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, prepared)
            .unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &symbols,
        &facts,
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    facts.extend_from(resolved.facts);
    (resolved.program, symbols, facts)
}
pub(crate) const SOURCE: &str = r#"
import java.util.function.Function;
import java.util.function.UnaryOperator;
interface Rank extends UnaryOperator<double[]> { double[] apply(double[] values); }
class Actor implements Rank {
 int calls; double[] last;
 public double[] apply(double[] values) { calls++; last=values; int n=values.length; if(n>0)values[0]+=calls; return values; }
}
class Probe {
 static Function<double[],double[]> before(Rank ranking,Function<double[],double[]> first){return ranking.compose(first);}
 static Function<double[],double[]> after(Rank ranking,Function<double[],double[]> last){return ranking.andThen(last);}
 static Function<double[],double[]> nested(Rank ranking,Function<double[],double[]> first,Function<double[],double[]> last){return ranking.compose(first).andThen(last);}
 static Function<double[],double[]> concrete(Actor ranking,Function<double[],double[]> first){return ranking.compose(first);}
 static Function<double[],double[]> literal(Rank ranking){return ranking.compose((double[] x)->{return x;}).andThen((double[] y)->y);}
 static Function<double[],double[]> choice(Rank ranking,boolean flag,Function<double[],double[]> first,Function<double[],double[]> last){return ranking.andThen(flag?first:last);}
 static Function<double[],double[]> fresh(Function<double[],double[]> first){return new Actor().compose(first);}
}
"#;
#[test]
fn prepared_interface_and_concrete_views_share_exact_declaring_contract_without_claiming_layout() {
    let (program, symbols, facts) = prepared(SOURCE);
    for name in ["Rank", "Actor"] {
        let view = Selected::select(
            &JavaType::Named {
                name: name.into(),
                args: vec![],
            },
            &program,
            &symbols,
            &facts,
            &[],
        )
        .unwrap();
        assert!(view.matches_current(&program, &facts));
        assert_eq!(view, view.clone());
        assert_eq!(view.dispatch("compose"), Dispatch::Default);
        assert_eq!(view.dispatch("andThen"), Dispatch::Default);
        assert_eq!(view.contract_call().declaring_type, "Rank");
        assert!(
            view.contract_call().invocation.is_none(),
            "metadata is not an actual-call receipt"
        );
        assert_eq!(
            view.declaring_parent_type("compose"),
            Some(crate::parser::parse_hierarchy_type(
                "Function<double[],double[]>"
            ))
        );
        assert!(matches!(
            view.input_node(0),
            Some(crate::signature::SignatureDependencyNode::MethodParam { index: 0, .. })
        ));
    }
    let raw = crate::resolve::source_symbols_from_program(&program);
    assert!(
        Selected::select(
            &crate::parser::parse_hierarchy_type("Rank"),
            &program,
            &raw,
            &facts,
            &[]
        )
        .is_none()
    );
}
#[test]
fn selected_view_rejects_stale_signature_namespace_and_same_rust_backend() {
    let (program, symbols, facts) = prepared(SOURCE);
    let ty = crate::parser::parse_hierarchy_type("Rank");
    let view = Selected::select(&ty, &program, &symbols, &facts, &[]).unwrap();
    let mut changed = program.clone();
    changed.imports.push(ImportDecl {
        path: "foreign.UnaryOperator".into(),
        is_static: false,
        is_wildcard: false,
    });
    assert!(!view.matches_current(&changed, &facts));
    assert!(Selected::select(&ty, &changed, &symbols, &facts, &[]).is_none());
    let mut changed = program.clone();
    let owner = changed
        .types
        .iter_mut()
        .find(|owner| owner.name == "Rank")
        .unwrap();
    let method = owner
        .members
        .iter_mut()
        .find_map(|member| {
            if let Member::Method(method) = member {
                Some(method)
            } else {
                None
            }
        })
        .unwrap();
    method.return_type = JavaType::Primitive(PrimitiveType::Long);
    assert!(!view.matches_current(&changed, &facts));
    assert!(Selected::select(&ty, &changed, &symbols, &facts, &[]).is_none());
    for owner in ["Rank", "java.util.function.UnaryOperator"] {
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: owner.into(),
                rust_type_name: owner.rsplit('.').next().unwrap().into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            },
        );
        assert!(!view.matches_current(&program, &replaced));
        assert!(Selected::select(&ty, &program, &symbols, &replaced, &[]).is_none());
    }
    assert!(Selected::select(&ty, &program, &symbols, &facts, &["Rank".into()]).is_none());
}
#[test]
fn default_dispatch_rejects_inherited_class_override_and_tracks_original_override_inventory() {
    let extra = r#"
class Base { public <V> Function<V,double[]> compose(Function<? super V,? extends double[]> f){return x->null;} }
class Child extends Base implements Rank { public double[] apply(double[] values){return values;} }
"#;
    let (program, symbols, facts) = prepared(&format!("{SOURCE}\n{extra}"));
    let ty = crate::parser::parse_hierarchy_type("Rank");
    let view = Selected::select(&ty, &program, &symbols, &facts, &[]).unwrap();
    assert_ne!(
        view.dispatch("compose"),
        Dispatch::Default,
        "class-inherited compose must win over native Function default"
    );
    let (program, symbols, facts) = prepared(&format!(
        "{SOURCE}\nclass Extra {{ public <V> Function<V,double[]> compose(Function<? super V,? extends double[]> f){{return x->null;}} }}"
    ));
    let view = Selected::select(&ty, &program, &symbols, &facts, &[]).unwrap();
    assert_eq!(view.dispatch("compose"), Dispatch::Default);
    let extra = program
        .types
        .iter()
        .find(|owner| owner.name == "Extra")
        .unwrap()
        .members
        .iter()
        .find_map(|member| {
            if let Member::Method(method) = member {
                Some(method.clone())
            } else {
                None
            }
        })
        .unwrap();
    let mut changed = program.clone();
    changed
        .types
        .iter_mut()
        .find(|owner| owner.name == "Actor")
        .unwrap()
        .members
        .push(Member::Method(extra));
    assert!(
        !view.matches_current(&changed, &facts),
        "added provider override cannot reuse cached Default"
    );
    let mut removed = program.clone();
    removed
        .types
        .iter_mut()
        .find(|owner| owner.name == "Extra")
        .unwrap()
        .members
        .clear();
    assert!(
        Selected::select(&ty, &removed, &symbols, &facts, &[]).is_none(),
        "sealed original override declarations cannot disappear before selection"
    );
}

#[test]
fn default_dispatch_refuses_provider_ancestry_changed_before_selection() {
    let source = SOURCE.replace(
        "class Actor implements Rank",
        "class Actor implements Other",
    );
    let (program, symbols, mut facts) = prepared(&format!(
        "{source}\ninterface Other extends UnaryOperator<double[]> {{ double[] apply(double[] values); }}"
    ));
    let ty = crate::parser::parse_hierarchy_type("Rank");
    let original = Selected::select(&ty, &program, &symbols, &facts, &[]).unwrap();
    assert_eq!(original.dispatch("compose"), Dispatch::Default);
    let mut changed = program.clone();
    let actor = changed
        .types
        .iter_mut()
        .find(|ty| ty.name == "Actor")
        .unwrap();
    actor.implements = vec!["Rank".into()];
    for row in facts
        .type_capability_overrides
        .iter_mut()
        .filter(|row| row.provenance == FactProvenance::ParsedSource && row.type_name == "Actor")
    {
        row.implements = vec![crate::parser::parse_hierarchy_type("Rank")];
    }
    assert!(!original.matches_current(&changed, &facts));
    assert!(
        Selected::select(&ty, &changed, &symbols, &facts, &[])
            .is_none_or(|view| view.dispatch("compose") != Dispatch::Default),
        "current/fact provider subtype edits cannot borrow sealed unrelated ancestry to prove Default"
    );
}

const DIRECT: &str = r#"
import java.util.function.Function;
import java.util.function.UnaryOperator;
class DirectFunction implements Function<int[],int[]> {
 int[] last;
 public int[] apply(int[] input){input[0]++;last=input;return input;}
 public long[] apply(long[] input){return input;}
 int[] last(){return last;}
}
class DirectUnary implements UnaryOperator<double[]> {
 public double[] apply(double[] input){input[0]++;return input;}
}
class Inherited extends DirectFunction {}
class Overridden extends DirectFunction {
 public int[] apply(int[] input){input[0]+=2;return input;}
}
"#;

#[test]
fn direct_native_class_sam_selects_exact_source_implementation_and_domains() {
    let (program, symbols, facts) = prepared(DIRECT);
    for (name, native) in [
        ("DirectFunction", "Function<int[],int[]>"),
        ("DirectUnary", "UnaryOperator<double[]>"),
    ] {
        let ty = crate::parser::parse_hierarchy_type(name);
        let selected = Selected::select(&ty, &program, &symbols, &facts, &[])
            .expect("direct SOURCE implementation");
        assert_eq!(
            selected.native_type(),
            &crate::parser::parse_hierarchy_type(native)
        );
        assert_eq!(selected.contract_call().declaring_type, name);
        assert!(selected.contract.has_body && selected.implementation.is_some());
        assert!(
            selected.contract_call().invocation.is_none(),
            "declaration query is not an actual invocation"
        );
        assert!(selected.matches_current(&program, &facts));
        assert!(
            matches!(selected.input_node(0),Some(crate::signature::SignatureDependencyNode::MethodParam{method,index:0,..})if method.type_name()==name)
        );
        assert!(
            matches!(selected.result_node(),crate::signature::SignatureDependencyNode::MethodReturn{method}if method.type_name()==name)
        );
    }
}

#[test]
fn direct_native_class_overload_and_inherited_declaring_owner_are_preserved() {
    let (program, symbols, facts) = prepared(DIRECT);
    let expected = crate::parser::parse_hierarchy_type("int[]");
    for (name, declaring) in [
        ("DirectFunction", "DirectFunction"),
        ("Inherited", "DirectFunction"),
        ("Overridden", "Overridden"),
    ] {
        let selected = Selected::select(
            &crate::parser::parse_hierarchy_type(name),
            &program,
            &symbols,
            &facts,
            &[],
        )
        .expect("exact root class dispatch");
        assert_eq!(selected.contract_call().declaring_type, declaring);
        assert_eq!(
            selected.contract_call().arg_target_types,
            [expected.clone()]
        );
        assert_eq!(selected.contract_call().return_type, expected);
        assert!(
            matches!(selected.result_node(),crate::signature::SignatureDependencyNode::MethodReturn{method}if method.type_name()==declaring)
        );
    }
    let unsupported = format!(
        "{DIRECT}\nclass UnprovedBase {{ public int[] apply(int[] x){{return x;}} }}\nclass TwoParents extends UnprovedBase implements Function<int[],int[]> {{}}"
    );
    let (program, symbols, facts) = prepared(&unsupported);
    assert!(
        Selected::select(
            &crate::parser::parse_hierarchy_type("TwoParents"),
            &program,
            &symbols,
            &facts,
            &[]
        )
        .is_none(),
        "unproved two-parent ancestry must not guess an implementation"
    );
}

#[test]
fn direct_native_class_sam_refuses_stale_signature_parent_and_backend() {
    let (program, symbols, facts) = prepared(DIRECT);
    let ty = crate::parser::parse_hierarchy_type("DirectFunction");
    let selected = Selected::select(&ty, &program, &symbols, &facts, &[]).unwrap();
    let mut changed = program.clone();
    let owner = changed
        .types
        .iter_mut()
        .find(|owner| owner.name == "DirectFunction")
        .unwrap();
    let method = owner
        .members
        .iter_mut()
        .find_map(|member| match member {
            Member::Method(method)
                if method.name == "apply"
                    && method.return_type == crate::parser::parse_hierarchy_type("int[]") =>
            {
                Some(method)
            }
            _ => None,
        })
        .unwrap();
    method.return_type = crate::parser::parse_hierarchy_type("long[]");
    assert!(!selected.matches_current(&changed, &facts));
    assert!(Selected::select(&ty, &changed, &symbols, &facts, &[]).is_none());
    let mut changed = program.clone();
    changed
        .types
        .iter_mut()
        .find(|owner| owner.name == "DirectFunction")
        .unwrap()
        .implements = vec!["Function<long[],long[]>".into()];
    assert!(Selected::select(&ty, &changed, &symbols, &facts, &[]).is_none());
    for owner in ["DirectFunction", "java.util.function.Function"] {
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: owner.into(),
                rust_type_name: owner.rsplit('.').next().unwrap().into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            },
        );
        assert!(!selected.matches_backend(&replaced));
        assert!(Selected::select(&ty, &program, &symbols, &replaced, &[]).is_none());
    }
    let mut replaced = facts.clone();
    replaced.external_crate_constructor_mapping_facts.push(
        crate::facts::ExternalCrateConstructorMappingFact {
            pack_name: None,
            type_name: "DirectFunction".into(),
            arg_count: 0,
            rust_type_name: Some("DirectFunction".into()),
            rust_name: "new".into(),
            provenance: FactProvenance::UserOverride,
        },
    );
    assert!(!selected.matches_backend(&replaced));
    assert!(Selected::select(&ty, &program, &symbols, &replaced, &[]).is_none());
    assert!(
        Selected::select(&ty, &program, &symbols, &facts, &["DirectFunction".into()]).is_none()
    );
}
