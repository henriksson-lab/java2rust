//! Java applicability of a SOURCE constructor reference. This is not an
//! allocation, source-header or native-backend permission.
use super::*;

#[derive(Debug, Clone)]
pub(crate) enum ConstructorReferenceResult {
    Value(JavaCoercionEvidence),
    Discard,
}

#[derive(Debug, Clone)]
pub(crate) struct SourceConstructorReferenceSelection {
    constructor: ResolvedConstructor,
    result: ConstructorReferenceResult,
    declared_throws: Vec<JavaType>,
}
impl SourceConstructorReferenceSelection {
    pub(crate) fn into_constructor(self) -> ResolvedConstructor {
        // The typed New callback consumer performs this same result conversion
        // and retains the ordinary constructor's physical/effect obligations.
        if let ConstructorReferenceResult::Value(evidence) = self.result {
            debug_assert_eq!(evidence.actual, self.constructor.constructed_type);
        }
        let _ = self.declared_throws;
        self.constructor
    }
}

fn nest_root<'a>(owner: &'a str, symbols: &'a ProgramSymbols) -> Option<&'a str> {
    let mut owner = symbols.source_type_name(owner);
    if !symbols.kind_by_type.contains_key(owner)
        || symbols.current_unique_original_owner(owner).is_none()
    {
        return None;
    }
    let mut seen = HashSet::new();
    while let Some(parent) = symbols.outer_by_type.get(owner) {
        if !seen.insert(owner) {
            return None;
        }
        if symbols.current_unique_original_owner(parent).is_none() {
            return None;
        }
        owner = parent;
    }
    Some(owner)
}
fn same_nest(a: &str, b: &str, symbols: &ProgramSymbols) -> bool {
    matches!((nest_root(a,symbols),nest_root(b,symbols)),(Some(a),Some(b)) if a==b)
}
fn same_package(a: &str, b: &str, symbols: &ProgramSymbols) -> bool {
    matches!((symbols.package_by_owner.get(symbols.source_type_name(a)),symbols.package_by_owner.get(symbols.source_type_name(b))),(Some(a),Some(b)) if a==b)
}
fn accessible(
    modifiers: &[Modifier],
    owner: &str,
    current: &str,
    symbols: &ProgramSymbols,
) -> bool {
    if modifiers.contains(&Modifier::Public) {
        return true;
    }
    if modifiers.contains(&Modifier::Private) {
        return same_nest(owner, current, symbols);
    }
    // A protected constructor reference is not a super-constructor invocation.
    // Cross-package protected access needs a separate, explicit Java proof.
    same_package(owner, current, symbols)
}
fn original_java_name(owner: &str, symbols: &ProgramSymbols) -> Option<String> {
    let mut cursor = owner;
    let mut names = vec![];
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(cursor) {
            return None;
        }
        names.push(
            symbols
                .current_unique_original_owner(cursor)?
                .original_name()
                .to_owned(),
        );
        let Some(parent) = symbols.outer_by_type.get(cursor) else {
            break;
        };
        cursor = parent;
    }
    names.reverse();
    let package = symbols.package_by_owner.get(cursor)?;
    let name = names.join(".");
    Some(if package.is_empty() {
        name
    } else {
        format!("{package}.{name}")
    })
}
fn written_source_binding(
    name: &str,
    owner: &str,
    current: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
) -> bool {
    if symbols.current_unique_original_owner(owner).is_none() {
        return false;
    }
    let first = name.split('.').next().unwrap_or(name);
    if let Some(scope) = env.scoped_type_prefix_bindings()
        && matches!(scope.get(first), Some(Some(_)))
    {
        // The private scope product came from real Java TYPE imports; a stale
        // symbol association cannot reuse that publication in a new frame.
        return scope.symbols.current_unique_original_owner(owner)
            == symbols.current_unique_original_owner(owner)
            && scope.symbols.current_unique_original_owner(
                scope.symbols.source_type_name(&scope.lexical_owner),
            ) == symbols.current_unique_original_owner(symbols.source_type_name(current));
    }
    if env.active_local_type_owner(first).is_some() {
        return false;
    } // enclosing/capture recipe not established here
    if symbols.lexical_source_type_name(name, current).as_deref() == Some(owner) {
        return true;
    }
    let Some(original) = original_java_name(owner, symbols) else {
        return false;
    };
    if original == name {
        return true;
    }
    if same_package(owner, current, symbols) {
        let package = &symbols.package_by_owner[owner];
        let relative = if package.is_empty() {
            original.as_str()
        } else {
            original.strip_prefix(&format!("{package}.")).unwrap_or("")
        };
        return relative == name;
    }
    false
}
fn owner_is_constructible(
    owner: &str,
    current: &str,
    symbols: &ProgramSymbols,
) -> Result<(), String> {
    if !matches!(
        symbols.kind_by_type.get(owner),
        Some(TypeKind::Class | TypeKind::Record)
    ) {
        return Err("refuted source constructor-reference target is not a class/record".into());
    }
    let modifiers = symbols
        .declaration_modifiers_by_type
        .get(owner)
        .ok_or("unproven constructor owner declaration")?;
    if modifiers.contains(&Modifier::Abstract) {
        return Err("refuted abstract constructor-reference target".into());
    }
    if symbols.outer_by_type.contains_key(owner) && !modifiers.contains(&Modifier::Static) {
        return Err("unproven enclosing-instance capture for constructor reference".into());
    }
    let mut cursor = owner;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(cursor) {
            return Err("unproven cyclic constructor-reference owner".into());
        }
        symbols
            .current_unique_original_owner(cursor)
            .ok_or("unproven current constructor-reference owner association")?;
        let modifiers = symbols
            .declaration_modifiers_by_type
            .get(cursor)
            .ok_or("unproven constructor owner access")?;
        if !accessible(modifiers, cursor, current, symbols) {
            return Err("refuted inaccessible constructor-reference owner".into());
        }
        let Some(parent) = symbols.outer_by_type.get(cursor) else {
            break;
        };
        cursor = parent;
    }
    Ok(())
}

pub(super) fn sam_throws(
    target: &JavaType,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> Result<Vec<JavaType>, String> {
    let Some(method) = symbols.source_functional_interface_method(target) else {
        // sam() admits only the guarded standard java.lang/util/function
        // descriptors here; those declare no checked throws. It does not
        // admit Callable or an arbitrary external same-leaf interface.
        return sam(target, symbols, facts)
            .map(|_| vec![])
            .ok_or("unproven SAM throws descriptor".into());
    };
    let JavaType::Named { name, .. } = target else {
        return Err("unproven source SAM owner".into());
    };
    let mut todo = vec![symbols.source_type_name(name).to_owned()];
    let mut visited = HashSet::new();
    let mut declarations = 0;
    while let Some(owner) = todo.pop() {
        if !visited.insert(owner.clone()) {
            continue;
        }
        for candidate in symbols.methods_by_type.get(&owner).into_iter().flatten() {
            if candidate.java_name == method.java_name
                && !candidate.is_static
                && !candidate.inherited_contract
                && symbols
                    .source_method_body_contracts
                    .get(&(owner.clone(), candidate.rust_name.clone()))
                    .is_some_and(|contract| matches!(contract, Some((true, _))))
            {
                declarations += 1;
            }
        }
        if let Some(parent) = symbols.extends_by_type.get(&owner) {
            todo.push(symbols.source_type_name(parent).to_owned());
        }
        for parent in symbols.implements_by_type.get(&owner).into_iter().flatten() {
            todo.push(symbols.source_type_name(parent).to_owned());
        }
    }
    if declarations > 1 {
        return Err("unproven inherited SAM throws intersection".into());
    }
    let substitutions = functional_interface_type_substitutions(target, symbols);
    Ok(method
        .declared_throws
        .iter()
        .map(|ty| {
            let qualified = symbols.member_type_in_owner(
                ty,
                &method.declaring_type,
                &method.method_type_params,
            );
            substitute_method_type_variables(&qualified, &substitutions)
        })
        .collect())
}
pub(super) fn check_throws(
    thrown: &[JavaType],
    permitted: &[JavaType],
    env: &TypeEnv,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> Result<(), String> {
    let rigid = env
        .type_parameter_names()
        .into_iter()
        .filter_map(|name| {
            env.type_param_bound(&name)
                .cloned()
                .map(|bound| (name, bound))
        })
        .collect();
    let throwable = JavaType::Named {
        name: "java.lang.Throwable".into(),
        args: vec![],
    };
    for target in permitted {
        if !matches!(
            subtype(target, &throwable, &rigid, symbols, facts, 0),
            Proof::Yes
        ) {
            return Err("unproven SAM declared Throwable bound".into());
        }
    }
    for actual in thrown {
        let throwable = JavaType::Named {
            name: "java.lang.Throwable".into(),
            args: vec![],
        };
        if !matches!(
            subtype(actual, &throwable, &rigid, symbols, facts, 0),
            Proof::Yes
        ) {
            return Err(format!(
                "unproven constructor-reference Throwable bound {actual:?}"
            ));
        }
        if permitted.iter().any(|target| {
            matches!(
                subtype(actual, target, &rigid, symbols, facts, 0),
                Proof::Yes
            )
        }) {
            continue;
        }
        let unchecked = ["java.lang.RuntimeException", "java.lang.Error"]
            .into_iter()
            .any(|name| {
                let target = JavaType::Named {
                    name: name.into(),
                    args: vec![],
                };
                matches!(
                    subtype(actual, &target, &rigid, symbols, facts, 0),
                    Proof::Yes
                )
            });
        if !unchecked {
            return Err(format!(
                "unproven checked constructor-reference throw {actual:?} is not permitted by the SAM"
            ));
        }
    }
    Ok(())
}

pub(super) fn select(
    target: &str,
    functional: &JavaType,
    inputs: &[JavaType],
    current: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Result<Option<SourceConstructorReferenceSelection>, String> {
    let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(target) else {
        return Ok(None);
    };
    if env.is_type_parameter_name(&name) {
        return Err("refuted type-variable constructor reference".into());
    }
    let first = name.split('.').next().unwrap_or(&name);
    if env.local_type_prefix_blocks(first)
        || env
            .scoped_type_prefix_bindings()
            .is_some_and(|scope| scope.get(first) == Some(None))
    {
        return Err("unproven blocked constructor-reference TYPE prefix".into());
    }
    let Some(owner) = symbols.source_type_name_in_body(&name, current, env) else {
        return Ok(None);
    };
    if !symbols.kind_by_type.contains_key(&owner) {
        return Ok(None);
    }
    if !written_source_binding(&name, &owner, current, symbols, env) {
        return Err("unproven exact Java SOURCE constructor-reference binding".into());
    }
    owner_is_constructible(&owner, current, symbols)?;
    let (sam_inputs, result) = sam(functional, symbols, facts)
        .ok_or("unproven constructor-reference functional descriptor")?;
    if sam_inputs.len() != inputs.len()
        || sam_inputs
            .iter()
            .zip(inputs)
            .any(|(a, b)| !invariant_equal(a, b, symbols, facts))
    {
        return Err("unproven constructor-reference SAM input replay".into());
    }
    let mut candidates = symbols.constructors_for_new_in_body(&name, current, env);
    candidates.retain(|ctor| accessible(&ctor.modifiers, &ctor.declaring_type, current, symbols));
    let mut seen = HashMap::<String, &ConstructorSymbol>::new();
    let mut refs = vec![];
    for candidate in &candidates {
        if !params_accept_arg_count(&candidate.params, inputs.len()) {
            continue;
        }
        let key = constructor_signature_key(candidate);
        if let Some(previous) = seen.get(&key) {
            if **previous != *candidate {
                return Err("unproven conflicting source constructor declarations".into());
            }
            continue;
        }
        seen.insert(key, candidate);
        refs.push(candidate);
    }
    let constructed = JavaType::Named {
        name: owner.clone(),
        args,
    };
    let Some((selected, receipt)) =
        constructors(&refs, inputs, symbols, facts, Some(&constructed), env)?
    else {
        return Err("refuted source constructor-reference applicability or access".into());
    };
    if selected.implicit_default && symbols.extends_by_type.contains_key(&owner) {
        return Err("unproven default constructor-reference superclass contract".into());
    }
    if !receipt.structurally_valid() {
        return Err("unproven selected constructor-reference invocation".into());
    }
    let mut substitutions = receipt
        .owner_substitutions
        .iter()
        .cloned()
        .collect::<HashMap<_, _>>();
    substitutions.extend(receipt.substitutions.iter().cloned());
    let declared_throws = selected
        .declared_throws
        .iter()
        .map(|ty| {
            let qualified =
                symbols.member_type_in_owner(ty, &selected.declaring_type, &selected.type_params);
            substitute_method_type_variables(&qualified, &substitutions)
        })
        .collect::<Vec<_>>();
    check_throws(
        &declared_throws,
        &sam_throws(functional, symbols, facts)?,
        env,
        symbols,
        facts,
    )?;
    let result_mode = if result == JavaType::Void {
        ConstructorReferenceResult::Discard
    } else {
        let Some((conversion, _)) =
            argument_conversion(&constructed, &result, env, symbols, facts)?
        else {
            return Err("refuted source constructor-reference result conversion".into());
        };
        if matches!(
            conversion,
            OverloadArgumentConversion::UnknownFallback
                | OverloadArgumentConversion::GenericInference
                | OverloadArgumentConversion::LambdaToFunctionalInterface
                | OverloadArgumentConversion::MethodReferenceToFunctionalInterface
        ) {
            return Err("unproven source constructor-reference result conversion".into());
        }
        ConstructorReferenceResult::Value(JavaCoercionEvidence {
            arg_index: 0,
            actual: constructed.clone(),
            target: result,
            kind: java_coercion_kind_from_overload_conversion(conversion),
        })
    };
    let constructor = ResolvedConstructor {
        declaring_type: selected.declaring_type.clone(),
        rust_name: selected.rust_name.clone(),
        constructed_type: constructed,
        params: receipt.instantiated_params.clone(),
        arg_coercions: receipt.argument_coercions.clone(),
        invocation: Some(Box::new(receipt)),
    };
    Ok(Some(SourceConstructorReferenceSelection {
        constructor,
        result: result_mode,
        declared_throws,
    }))
}

/// Logical array-factory permission. It carries no constructor/header authority.
#[derive(Debug, Clone)]
pub(crate) struct ArrayConstructorReferenceSelection {
    pub(crate) array_type: JavaType,
    pub(crate) input_type: JavaType,
}

fn array_component_accessible(
    owner: &str,
    current: &str,
    symbols: &ProgramSymbols,
) -> Result<(), String> {
    let mut owner = owner;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(owner) {
            return Err("unproven cyclic array component owner".into());
        }
        symbols
            .current_unique_original_owner(owner)
            .ok_or("unproven current array component owner")?;
        let modifiers = symbols
            .declaration_modifiers_by_type
            .get(owner)
            .ok_or("unproven array component access")?;
        if !accessible(modifiers, owner, current, symbols) {
            return Err("refuted inaccessible array component".into());
        }
        let Some(parent) = symbols.outer_by_type.get(owner) else {
            break;
        };
        owner = parent;
    }
    Ok(())
}

fn modeled_native_array_component(
    ty: &JavaType,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> bool {
    let JavaType::Named { name, .. } = ty else {
        return false;
    };
    if !allows_native_owner(name, symbols, facts) {
        return false;
    }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if effective
        .external_rust_crate_mapping_pack_for_type(name)
        .is_some()
        || facts
            .external_crate_type_mapping_for(name)
            .is_some_and(|m| m.provenance != crate::facts::FactProvenance::BuiltinExternalModel)
        || facts.hierarchy_overrides.iter().any(|m| {
            m.type_name == *name
                && m.provenance != crate::facts::FactProvenance::BuiltinExternalModel
        })
    {
        return false;
    }
    // These existing products own concrete native identity/element backends.
    // A qualified spelling and absence of vetoes alone never proves a model.
    effective.native_jdk_string_owner(ty).is_some()
        || effective.native_boxed_boolean(ty)
        || effective.native_boxed_number_primitive(ty).is_some()
        || effective.native_erased_object_carrier(ty)
        || effective.native_shared_reference_carrier(ty)
        || ((name
            .strip_prefix("java.util.function.")
            .is_some_and(|suffix| !suffix.contains('.'))
            || name == "java.util.Comparator"
            || name == "java.lang.Comparable"
            || name == "java.lang.Runnable")
            && effective.native_functional_carrier(ty).is_some())
}

fn unchecked_array_result(
    actual: &JavaType,
    target: &JavaType,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> bool {
    match (
        crate::types::without_nullable(actual),
        crate::types::without_nullable(target),
    ) {
        (JavaType::Array(a), JavaType::Array(b)) => unchecked_array_result(a, b, symbols, facts),
        (JavaType::Named { name: a, args: aa }, JavaType::Named { name: b, args: ba })
            if aa.is_empty() && !ba.is_empty() =>
        {
            let raw = JavaType::Named {
                name: b.clone(),
                args: vec![],
            };
            invariant_equal(
                &JavaType::Named {
                    name: a.clone(),
                    args: vec![],
                },
                &raw,
                symbols,
                facts,
            ) && (symbols
                .type_params_for(a)
                .is_some_and(|params| params.len() == ba.len())
                || crate::effective_facts::EffectiveFacts::new(facts)
                    .native_functional_carrier(&raw)
                    .is_some_and(|sam| {
                        sam.inputs()
                            .iter()
                            .copied()
                            .chain(sam.returns())
                            .filter_map(|source| source.type_argument_index())
                            .max()
                            .map_or(0, |index| index + 1)
                            == ba.len()
                    }))
        }
        _ => false,
    }
}

pub(super) fn select_array(
    target: &str,
    functional: &JavaType,
    inputs: &[JavaType],
    current: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Result<Option<ArrayConstructorReferenceSelection>, String> {
    let mut component = target.trim();
    let mut rank = 0;
    while let Some(base) = component.strip_suffix("[]") {
        rank += 1;
        component = base.trim_end();
    }
    if rank == 0 {
        return Ok(None);
    }
    if symbols.current_unique_original_owner(current).is_none() {
        return Err("unproven array constructor current SOURCE namespace".into());
    }
    let compact = component
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();
    if compact.contains(">.") {
        return Err("unproven parameterized enclosing array component".into());
    }
    let parsed = crate::parser::parse_hierarchy_type(component);
    let raw_name = component.split('<').next().unwrap_or(component).trim();
    if env.is_type_parameter_name(raw_name) {
        return Err("refuted non-reifiable array constructor component".into());
    }
    let mut base = match parsed {
        JavaType::Primitive(_) => parsed,
        JavaType::String | JavaType::Named { .. } => {
            let args = match &parsed {
                JavaType::Named { args, .. } => args.clone(),
                _ => vec![],
            };
            if args
                .iter()
                .any(|arg| !matches!(arg, JavaType::Wildcard(None)))
            {
                return Err("refuted non-reifiable parameterized array component".into());
            }
            if let Some(owner) = symbols
                .source_type_name_in_body(raw_name, current, env)
                .filter(|owner| symbols.kind_by_type.contains_key(owner))
            {
                if !written_source_binding(raw_name, &owner, current, symbols, env) {
                    return Err("unproven array component SOURCE identity".into());
                }
                array_component_accessible(&owner, current, symbols)?;
                JavaType::Named { name: owner, args }
            } else {
                let first = raw_name.split('.').next().unwrap_or(raw_name);
                if env.local_type_prefix_blocks(first) || env.is_type_parameter_name(first) {
                    return Err("unproven array component TYPE prefix".into());
                }
                let scoped = env
                    .scoped_type_prefix_bindings()
                    .and_then(|scope| scope.get(first));
                let native = if let Some(Some(owner)) = scoped {
                    if raw_name == first {
                        owner.to_string()
                    } else {
                        format!("{}{}", owner, &raw_name[first.len()..])
                    }
                } else if scoped == Some(None) {
                    return Err("unproven ambiguous array component TYPE".into());
                } else if raw_name.contains('.') {
                    raw_name.to_string()
                } else if matches!(
                    raw_name,
                    "String"
                        | "Object"
                        | "Boolean"
                        | "Byte"
                        | "Short"
                        | "Character"
                        | "Integer"
                        | "Long"
                        | "Float"
                        | "Double"
                ) {
                    // Without the actual prepared prefix product, inspect only
                    // this owner's original imports, never merged imports.
                    if env.scoped_type_prefix_bindings().is_none() {
                        let original = symbols
                            .current_unique_original_owner(current)
                            .ok_or("missing original array namespace")?
                            .original_source_arc();
                        let unit = crate::parser::parse_java_source(&original);
                        if unit.program.imports.iter().any(|import| {
                            !import.is_static
                                && (import.is_wildcard
                                    || import.path.rsplit('.').next() == Some(raw_name))
                        }) {
                            return Err(
                                "unproven imported array component without scoped TYPE receipt"
                                    .into(),
                            );
                        }
                    }
                    format!("java.lang.{raw_name}")
                } else {
                    return Err("unproven unbound array component TYPE".into());
                };
                if !modeled_native_array_component(
                    &JavaType::Named {
                        name: native.clone(),
                        args: args.clone(),
                    },
                    symbols,
                    facts,
                ) {
                    return Err("unproven native array component backend".into());
                }
                JavaType::Named { name: native, args }
            }
        }
        _ => return Err("refuted array constructor component".into()),
    };
    for _ in 0..rank {
        base = JavaType::Array(Box::new(base));
    }
    let (sam_inputs, result) = sam(functional, symbols, facts)
        .ok_or("unproven array constructor functional descriptor")?;
    if inputs.len() != 1
        || sam_inputs.len() != 1
        || !invariant_equal(&inputs[0], &sam_inputs[0], symbols, facts)
    {
        return Err("refuted array constructor SAM arity or replay".into());
    }
    let int = JavaType::Primitive(PrimitiveType::Int);
    let admitted = |conversion: Option<(OverloadArgumentConversion, u32)>| {
        conversion.is_some_and(|(kind, _)| {
            !matches!(
                kind,
                OverloadArgumentConversion::UnknownFallback
                    | OverloadArgumentConversion::GenericInference
                    | OverloadArgumentConversion::LambdaToFunctionalInterface
                    | OverloadArgumentConversion::MethodReferenceToFunctionalInterface
            )
        })
    };
    if !admitted(argument_conversion(&inputs[0], &int, env, symbols, facts)?) {
        return Err("refuted array constructor length conversion".into());
    }
    // Raw-to-parameterized array assignment requires a real generic owner.
    // The general conversion scorer also carries erasure compatibility, which
    // cannot make String<Object> a legal Java component declaration.
    fn invalid_raw_arguments(a: &JavaType, b: &JavaType, symbols: &ProgramSymbols, facts: &FactSet) -> bool {
        match (crate::types::without_nullable(a), crate::types::without_nullable(b)) {
            (JavaType::Array(a), JavaType::Array(b)) => invalid_raw_arguments(a,b,symbols,facts),
            (JavaType::Named {name:a,args:aa},JavaType::Named {name:b,args:ba}) if aa.is_empty() && !ba.is_empty() => {
                invariant_equal(&JavaType::Named{name:a.clone(),args:vec![]},&JavaType::Named{name:b.clone(),args:vec![]},symbols,facts)
                    && !unchecked_array_result(&JavaType::Named{name:a.clone(),args:aa.clone()},&JavaType::Named{name:b.clone(),args:ba.clone()},symbols,facts)
            }
            _ => false,
        }
    }
    if invalid_raw_arguments(&base,&result,symbols,facts) {
        return Err("refuted array constructor result generic owner".into());
    }
    if result != JavaType::Void
        && !admitted(argument_conversion(&base, &result, env, symbols, facts)?)
        && !unchecked_array_result(&base, &result, symbols, facts)
    {
        return Err("refuted array constructor result conversion".into());
    }
    Ok(Some(ArrayConstructorReferenceSelection {
        array_type: base,
        input_type: inputs[0].clone(),
    }))
}
