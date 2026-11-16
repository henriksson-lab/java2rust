use super::*;

fn named(name: &str, args: Vec<JavaType>) -> JavaType { JavaType::Named { name: name.into(), args } }
fn integer() -> JavaType { named("java.lang.Integer", vec![]) }
fn stream(element: JavaType) -> JavaType { named("java.util.stream.Stream", vec![element]) }
fn infer(source: &str, env: &TypeEnv) -> JavaType { infer_expr_type(&crate::parser::parse_expr(source), env) }

#[test]
fn mapped_reference_stream_boxes_nominal_result_before_comparator_optional_consumer() {
    let mut env = TypeEnv::new(); env.insert_local("words", stream(JavaType::String));
    assert_eq!(infer("words.map(word -> word.length())", &env), stream(integer()));
    assert_eq!(infer("words.map(word -> word.length()).max(Integer::compareTo)", &env), named("java.util.Optional", vec![integer()]));
    assert_eq!(infer("words.map(word -> word.length()).max(Integer::compareTo).orElse(7)", &env), integer());
    assert_eq!(infer("words.map(word -> word.length()).min(Integer::compareTo).get()", &env), integer());
}

#[test]
fn lambda_parameter_shadows_ambient_binding_and_block_return_uses_actual_element_type() {
    let mut env = TypeEnv::new(); env.insert_local("words", stream(JavaType::String));
    env.insert_field("word", JavaType::Primitive(PrimitiveType::Long));
    assert_eq!(infer("words.map(word -> { return word.length(); })", &env), stream(integer()));
    assert_eq!(infer("words.map(word -> word)", &env), stream(JavaType::String));
    assert_eq!(env.field_type("word"), Some(&JavaType::Primitive(PrimitiveType::Long)));
}

#[test]
fn typed_mapper_and_exact_nested_element_arguments_are_preserved() {
    let element = named("sample.Box", vec![named("sample.Item", vec![])]);
    let mut env = TypeEnv::new(); env.insert_local("values", stream(element.clone()));
    env.insert_local("mapper", named("java.util.function.Function", vec![element.clone(), JavaType::String]));
    assert_eq!(infer("values.map(mapper)", &env), stream(JavaType::String));
    assert_eq!(infer("values.max(compare)", &env), named("java.util.Optional", vec![element]));
    assert_eq!(crate::stdlib::known_external_method_return_type_for_call(Some(&stream(JavaType::String)), "map", &[named("java.util.function.Function", vec![JavaType::String, integer()])]), Some(stream(integer())));
}

#[test]
fn source_stream_foreign_stream_and_type_binder_receive_no_new_native_result() {
    let parsed = crate::parser::parse_java_source("class Stream<T> { T value; }");
    let mut emitted = crate::source_emission::SourceEmissionPlan::default(); emitted.add_program(&parsed.program);
    let mut env = TypeEnv::new(); env.set_source_emission(std::sync::Arc::new(emitted));
    env.insert_local("values", named("Stream", vec![JavaType::String]));
    assert!(matches!(infer("values.map(value -> value.length())", &env), JavaType::Unknown(_)));
    assert!(matches!(infer("values.max(compare)", &env), JavaType::Unknown(_)));
    let mut binder = TypeEnv::new(); binder.insert_type_param_declaration("Stream", None);
    binder.insert_local("values", named("Stream", vec![JavaType::String]));
    assert!(matches!(infer("values.max(compare)", &binder), JavaType::Unknown(_)));
    assert_eq!(crate::stdlib::known_external_method_return_type_for_receiver(Some(&named("foreign.Stream", vec![JavaType::String])), "max", 1), None);
    env.insert_static_type_alias("Stream", "foreign.Stream");
    assert!(matches!(infer("values.max(compare)", &env), JavaType::Unknown(_)));
}

#[test]
fn primitive_stream_mapping_and_zero_argument_extrema_remain_primitive_optional() {
    let mut env = TypeEnv::new(); env.insert_local("values", named("java.util.stream.IntStream", vec![]));
    assert_eq!(infer("values.map(value -> value)", &env), named("java.util.stream.IntStream", vec![]));
    assert_eq!(infer("values.max()", &env), named("java.util.OptionalInt", vec![]));
    assert!(!matches!(infer("values.max(compare)", &env), JavaType::Named { name, .. } if name == "java.util.Optional"));
    assert_eq!(infer("values.mapToLong(value -> value)", &env), named("java.util.stream.LongStream", vec![]));
}

#[test]
fn unproved_mapper_result_does_not_invent_object_or_primitive_output() {
    let mut env = TypeEnv::new(); env.insert_local("values", stream(JavaType::String));
    assert!(matches!(infer("values.map(value -> unknown(value))", &env), JavaType::Unknown(_)));
    assert!(matches!(infer("values.map(unknownMapper)", &env), JavaType::Unknown(_)));
}

#[test]
fn raw_mapper_parameter_does_not_shadow_distinct_normalized_peer() {
    let mut env = TypeEnv::new(); env.insert_local("values", stream(JavaType::String));
    env.insert_local("foo_bar", JavaType::Primitive(PrimitiveType::Long));
    // The current parser folds both original Java spellings. That lost
    // association must decline rather than infer from the wrong parameter.
    assert!(matches!(infer("values.map(fooBar -> foo_bar)", &env), JavaType::Unknown(_)));
    assert_eq!(env.local_type("foo_bar"), Some(&JavaType::Primitive(PrimitiveType::Long)));
}

#[test]
fn explicit_raw_mapper_identity_keeps_distinct_outer_peer_when_identity_is_available() {
    let mut env = TypeEnv::new(); env.insert_local("values", stream(JavaType::String));
    env.insert_local("foo_bar", JavaType::Primitive(PrimitiveType::Long));
    let mut expression = crate::parser::parse_expr("values.map(fooBar -> foo_bar)");
    let Expr::Call { args, .. } = &mut expression else { panic!("map call"); };
    let Expr::Lambda { params, .. } = &mut args[0] else { panic!("mapper"); };
    // This unit supplies the distinct raw semantic identity deliberately; it
    // does not assert that the current parser preserves these two Java names.
    params[0].source_name = "fooBar".into();
    assert_eq!(infer_expr_type(&expression, &env), stream(named("java.lang.Long", vec![])));
    assert_eq!(env.local_type("foo_bar"), Some(&JavaType::Primitive(PrimitiveType::Long)));
}

#[test]
fn cast_null_vararg_element_metadata_survives_to_required_extremum_payload() {
    let env = TypeEnv::new();
    let nullable_integer = optional_java_type(integer());
    assert!(is_null_reference_expression(&crate::parser::parse_expr("(Integer)null")));
    assert!(!is_null_reference_expression(&crate::parser::parse_expr("(int)0")));
    assert_eq!(infer("Arrays.asList((java.lang.Integer)null, 9)", &env), named("List", vec![nullable_integer]));
    assert_eq!(infer("Arrays.asList((java.lang.Integer)null, 9).stream().max(compare)", &env), named("java.util.Optional", vec![integer()]));
    assert_eq!(crate::stdlib::arrays_as_list_element_type(&[optional_java_type(integer()), JavaType::Primitive(PrimitiveType::Int)]), optional_java_type(integer()));
}

#[test]
fn single_array_list_backing_and_primitive_array_scalar_are_not_conflated() {
    let mut env = TypeEnv::new();
    env.insert_local("references", JavaType::Array(Box::new(integer())));
    env.insert_local("primitives", JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int))));
    assert_eq!(infer("Arrays.asList(references)", &env), named("List", vec![integer()]));
    assert_eq!(infer("Arrays.asList(primitives)", &env), named("List", vec![JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int)))]));
    assert_eq!(infer("Arrays.asList((java.lang.Integer[])null)", &env), named("List", vec![integer()]));
    assert_eq!(infer("Arrays.asList((int[])null)", &env), named("List", vec![optional_java_type(JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int))))]));
}

#[test]
fn canonical_jdk_collection_metadata_matches_short_owner_without_global_alias() {
    let mut env = TypeEnv::new();
    env.insert_local("values", named("java.util.List", vec![JavaType::String]));
    assert_eq!(infer("values.stream()", &env), named("Stream", vec![JavaType::String]));
    assert_eq!(infer("values.stream().map(text -> text.length()).max(Integer::compareTo)", &env), named("java.util.Optional", vec![integer()]));
    assert_eq!(infer("values.stream().map(text -> text.length()).max(Integer::compareTo).get()", &env), integer());
    assert_eq!(crate::stdlib::canonical_external_receiver_type_key("java.util.List"), "java.util.List", "return metadata is not a global backend-owner alias");
    for owner in ["java.util.Collection", "java.util.Set", "java.util.ArrayList"] {
        assert!(crate::stdlib::known_generic_external_method_return_type(&named(owner, vec![JavaType::String]), "stream", 0).is_some(), "{owner}");
    }
    assert!(crate::stdlib::known_generic_external_method_return_type(&named("other.List", vec![JavaType::String]), "stream", 0).is_none());
}

#[test]
fn canonical_collection_metadata_remains_blocked_for_source_and_binder_scopes() {
    let parsed = crate::parser::parse_java_source("package java.util; class List<T> {} ");
    let mut emitted = crate::source_emission::SourceEmissionPlan::default(); emitted.add_program(&parsed.program);
    let mut env = TypeEnv::new(); env.set_source_emission(std::sync::Arc::new(emitted));
    env.insert_local("values", named("java.util.List", vec![JavaType::String]));
    assert!(matches!(infer("values.stream()", &env), JavaType::Unknown(_)));
    let mut binder = TypeEnv::new(); binder.insert_type_param_declaration("java", None);
    binder.insert_local("values", named("java.util.List", vec![JavaType::String]));
    assert!(matches!(infer("values.stream()", &binder), JavaType::Unknown(_)));
}

#[test]
fn native_boxed_mapper_alternatives_join_selected_endpoints_and_retain_null() {
    let mut env = TypeEnv::new(); env.insert_local("values", stream(integer()));
    let nullable = optional_java_type(integer());
    for expression in [
        "values.map(value -> value == 1 ? (Integer)null : value)",
        "values.map(value -> value == 1 ? value : (java.lang.Integer)null)",
        "values.map(value -> { return value == 1 ? (Integer)null : value; })",
    ] {
        assert_eq!(infer(expression, &env), stream(nullable.clone()), "{expression}");
    }
    assert_eq!(infer("values.map(value -> value)", &env), stream(integer()));
    assert_eq!(common_type(&named("Integer",vec![]), &integer()), JavaType::Unknown("common_type".into()),
        "the mapper's selected endpoint join must not widen the global common-type relation");
}

#[test]
fn boxed_mapper_join_refuses_foreign_alias_and_binder_but_keeps_explicit_native_qname() {
    let mut foreign = TypeEnv::new(); foreign.insert_local("values", stream(integer()));
    foreign.insert_static_type_alias("Integer", "foreign.Integer");
    assert!(matches!(infer("values.map(value -> value == 1 ? (Integer)null : value)", &foreign), JavaType::Unknown(_)));
    assert!(matches!(infer("values.map(value -> value == 1 ? (foreign.Integer)null : value)", &foreign), JavaType::Unknown(_)));
    let mut binder = TypeEnv::new(); binder.insert_local("values", stream(integer()));
    binder.insert_type_param_declaration("Integer", None);
    assert!(matches!(infer("values.map(value -> value == 1 ? (Integer)null : value)", &binder), JavaType::Unknown(_)));
    assert_eq!(infer("values.map(value -> value == 1 ? (java.lang.Integer)null : value)", &binder), stream(optional_java_type(integer())));
}

#[test]
fn boxed_mapper_join_respects_actual_source_and_ambiguous_import_type_scope() {
    for source in [
        "class Integer {} class MapperOwner {}",
        "import p.Integer; import q.Integer; class MapperOwner {}",
        "import foreign.Integer; class MapperOwner {}",
    ] {
        let parsed = crate::parser::parse_java_source(source);
        let symbols = crate::resolve::source_symbols_from_program(&parsed.program);
        let scope = symbols.scoped_type_prefix_bindings("MapperOwner", &parsed.program.imports).unwrap();
        let mut env = TypeEnv::new(); env.insert_local("values", stream(integer()));
        env.set_scoped_type_prefix_bindings(scope);
        assert!(matches!(infer("values.map(value -> value == 1 ? (Integer)null : value)", &env), JavaType::Unknown(_)), "{source}");
    }
    let mut env = TypeEnv::new(); env.insert_local("values", stream(integer()));
    env.insert_static_type_alias("Integer", "java.lang.Integer");
    assert_eq!(infer("values.map(value -> value == 1 ? (Integer)null : value)", &env), stream(optional_java_type(integer())));
}

#[test]
fn nullable_native_collection_stream_retains_required_nominal_result() {
    for owner in ["List", "java.util.List", "Collection", "java.util.Collection", "Set", "java.util.Set"] {
        let required = named(owner, vec![integer()]);
        let mut env = TypeEnv::new();
        env.insert_local("values", nullable_java_type(required.clone()));
        assert_eq!(infer("values.stream()", &env), named("Stream", vec![integer()]), "{owner}");
        assert_eq!(infer("values.stream().max(compare)", &env), named("java.util.Optional", vec![integer()]), "{owner}");
        assert_eq!(env.local_type("values"), Some(&nullable_java_type(required)), "receiver null state is not rewritten");
    }
}

#[test]
fn nullable_collection_metadata_keeps_source_alias_binder_and_foreign_vetoes() {
    for owner in ["List", "java.util.List"] {
        let parsed = crate::parser::parse_java_source(if owner == "List" { "class List<T> {}" } else { "package java.util; class List<T> {}" });
        let mut emission = crate::source_emission::SourceEmissionPlan::default(); emission.add_program(&parsed.program);
        let mut env = TypeEnv::new(); env.set_source_emission(std::sync::Arc::new(emission));
        env.insert_local("values", nullable_java_type(named(owner, vec![integer()])));
        assert!(matches!(infer("values.stream()", &env), JavaType::Unknown(_)), "SOURCE {owner}");
        let mut binder = TypeEnv::new(); binder.insert_type_param_declaration(owner.split('.').next().unwrap(), None);
        binder.insert_local("values", nullable_java_type(named(owner, vec![integer()])));
        assert!(matches!(infer("values.stream()", &binder), JavaType::Unknown(_)), "binder {owner}");
        let mut alias = TypeEnv::new(); alias.insert_static_type_alias(owner, "foreign.List");
        alias.insert_local("values", nullable_java_type(named(owner, vec![integer()])));
        assert!(matches!(infer("values.stream()", &alias), JavaType::Unknown(_)), "alias {owner}");
    }
    let mut foreign = TypeEnv::new(); foreign.insert_local("values", nullable_java_type(named("foreign.List", vec![integer()])));
    assert!(matches!(infer("values.stream()", &foreign), JavaType::Unknown(_)));
}

#[test]
fn nullable_collection_type_metadata_does_not_override_stream_provider() {
    let mut env = TypeEnv::new(); env.insert_local("values", nullable_java_type(named("java.util.List", vec![integer()])));
    let expr = crate::parser::parse_expr("values.stream().max(Integer::compareTo)");
    assert_eq!(infer_expr_type(&expr, &env), named("java.util.Optional", vec![integer()]));
    let mut facts = crate::facts::FactSet::default();
    facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
        receiver_type: Some("java.util.stream.Stream".into()), method_name: "max".into(), arg_count: Some(1),
        returns_result: false, provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(crate::stream::build_stream_plan(&expr, &env, &facts).is_none(), "nominal metadata grants no default runtime operation");
}

#[test]
fn imported_native_collection_alias_preserves_required_and_nullable_stream_metadata() {
    for owner in ["Collection", "java.util.Collection"] {
        for nullable in [false, true] {
            let mut env = TypeEnv::new();
            env.insert_static_type_alias("Collection", "java.util.Collection");
            let required = named(owner, vec![integer()]);
            let actual = if nullable { nullable_java_type(required) } else { required };
            env.insert_local("values", actual.clone());
            assert_eq!(infer("values.stream()", &env), named("Stream", vec![integer()]), "{owner} nullable={nullable}");
            assert_eq!(infer("values.stream().max(compare)", &env), named("java.util.Optional", vec![integer()]));
            assert_eq!(env.local_type("values"), Some(&actual));
        }
    }
}

#[test]
fn selected_source_getter_result_preserves_imported_collection_stream_metadata() {
    let parsed = crate::parser::parse_java_source(
        "import java.util.Collection; class Entry { String getSince(){return null;} } class Entries { Collection<Entry> getOptions(){return null;} }");
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let entries = resolved.program.types.iter().find(|ty| ty.name == "Entries").unwrap();
    let getter = entries.members.iter().find_map(|m| match m {
        crate::java_ir::Member::Method(method) if method.name == "get_options" || method.name == "getOptions" => Some(method), _ => None,
    }).unwrap();
    for nullable in [false, true] {
        let mut env = TypeEnv::new();
        env.insert_static_type_alias("Collection", "java.util.Collection");
        let result = getter.return_type.clone();
        let result = if nullable { nullable_java_type(result) } else { result };
        env.insert_local("options", result);
        let actual = infer("options.stream()", &env);
        assert!(matches!(&actual, JavaType::Named { name, args } if name == "Stream" && args.len() == 1), "{actual:?}");
        let JavaType::Named { args, .. } = without_nullable(&getter.return_type) else { panic!("SOURCE getter Collection<Entry>"); };
        assert_eq!(actual, named("Stream", vec![generic_read_type(&args[0])]));
    }
}
