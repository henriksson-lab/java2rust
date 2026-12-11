//! Candidate-local diamond OWNER inference. No raw/explicit constructor path
//! enters here, and no inferred owner is a physical allocation permission.
use super::*;

fn nominal(name: impl Into<String>) -> JavaType {
    JavaType::Named {
        name: name.into(),
        args: vec![],
    }
}
fn variable_in(ty: &JavaType, variables: &HashSet<String>) -> bool {
    variables
        .iter()
        .any(|name| contains_type_parameter(ty, name))
}
fn proof(proof: Proof) -> Result<bool, String> {
    match proof {
        Proof::Yes => Ok(true),
        Proof::No => Ok(false),
        Proof::Unproven(e) => Err(format!("unproven diamond owner constraint: {e}")),
    }
}
fn dedup(bounds: &mut HashMap<String, Bounds>, symbols: &ProgramSymbols, facts: &FactSet) {
    for bound in bounds.values_mut() {
        for rows in [&mut bound.equalities, &mut bound.lowers] {
            let mut unique = vec![];
            for ty in rows.drain(..) {
                if !unique
                    .iter()
                    .any(|prior| invariant_equal(prior, &ty, symbols, facts))
                {
                    unique.push(ty);
                }
            }
            *rows = unique;
        }
    }
}
fn count(bounds: &HashMap<String, Bounds>) -> usize {
    bounds
        .values()
        .map(|b| b.equalities.len() + b.lowers.len())
        .sum()
}

/// Context is projected through the actual generic hierarchy before matching
/// argument equations. An unbounded wildcard contributes NO Object witness.
fn expected_constraints(
    projected: &JavaType,
    expected: &JavaType,
    variables: &HashSet<String>,
    bounds: &mut HashMap<String, Bounds>,
    upper: &mut Vec<(JavaType, JavaType)>,
    rigid: &HashMap<String, JavaType>,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> Result<bool, String> {
    match expected {
        JavaType::Wildcard(None) => Ok(true),
        JavaType::Wildcard(Some(WildcardBound::Extends(target))) => {
            upper.push((projected.clone(), *target.clone()));
            Ok(true)
        }
        JavaType::Wildcard(Some(WildcardBound::Super(actual))) => proof(constrain(
            actual, projected, variables, bounds, rigid, symbols, facts, false,
        )),
        _ => proof(constrain(
            expected, projected, variables, bounds, rigid, symbols, facts, true,
        )),
    }
}
fn choose_solutions(
    names: &[String],
    bounds: &HashMap<String, Bounds>,
    variables: &HashSet<String>,
    prior: &HashMap<String, JavaType>,
    rigid: &HashMap<String, JavaType>,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> Result<HashMap<String, JavaType>, String> {
    let mut out = prior.clone();
    for name in names {
        let Some(b) = bounds.get(name) else {
            continue;
        };
        let equalities = b
            .equalities
            .iter()
            .map(|t| substitute_method_type_variables(t, prior))
            .collect::<Vec<_>>();
        let lowers = b
            .lowers
            .iter()
            .map(|t| substitute_method_type_variables(t, prior))
            .collect::<Vec<_>>();
        let Some(mut chosen) = equalities.first().or_else(|| lowers.first()).cloned() else {
            continue;
        };
        if variable_in(&chosen, variables) {
            continue;
        }
        if equalities.is_empty() {
            for lower in &lowers {
                if variable_in(lower, variables) {
                    continue;
                }
                match (
                    subtype(lower, &chosen, rigid, symbols, facts, 0),
                    subtype(&chosen, lower, rigid, symbols, facts, 0),
                ) {
                    (Proof::Yes, _) => {}
                    (_, Proof::Yes) => chosen = lower.clone(),
                    _ => {
                        return Err(
                            "unproven diamond owner inference: least upper bound required".into(),
                        );
                    }
                }
            }
        }
        if equalities
            .iter()
            .filter(|t| !variable_in(t, variables))
            .any(|t| !invariant_equal(t, &chosen, symbols, facts))
        {
            return Err("refuted conflicting diamond owner equalities".into());
        }
        for lower in lowers.iter().filter(|t| !variable_in(t, variables)) {
            if !proof(subtype(lower, &chosen, rigid, symbols, facts, 0))? {
                return Err("refuted diamond owner lower bound".into());
            }
        }
        if matches!(
            chosen,
            JavaType::Primitive(_) | JavaType::Unknown(_) | JavaType::Wildcard(_)
        ) {
            return Err("unproven non-reference diamond owner solution".into());
        }
        out.insert(name.clone(), chosen);
    }
    Ok(out)
}

fn lambda_results(
    block: &Block,
    current: &str,
    symbols: &ProgramSymbols,
    facts: &FactSet,
    scope: &TypeEnv,
) -> Result<Vec<JavaType>, String> {
    let mut local = scope.clone();
    let mut results = vec![];
    for stmt in &block.statements {
        match stmt {
            Stmt::VarDecl {
                name,
                ty,
                initializer,
                ..
            } => {
                let ty = if matches!(ty, JavaType::Unknown(_)) {
                    initializer
                        .as_ref()
                        .map(|e| {
                            infer_resolver_expr_type_with_facts(
                                e,
                                current,
                                symbols,
                                &local,
                                &ResolverExternalFacts::new(facts),
                            )
                        })
                        .unwrap_or(ty.clone())
                } else {
                    ty.clone()
                };
                local.insert_local(name.clone(), ty);
            }
            Stmt::Return(Some(value)) => results.push(infer_resolver_expr_type_with_facts(
                value,
                current,
                symbols,
                &local,
                &ResolverExternalFacts::new(facts),
            )),
            Stmt::Return(None) | Stmt::Throw(_) | Stmt::Expr(_) => {}
            Stmt::Block(block) => {
                results.extend(lambda_results(block, current, symbols, facts, &local)?)
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                results.extend(lambda_results(then_block, current, symbols, facts, &local)?);
                if let Some(block) = else_block {
                    results.extend(lambda_results(block, current, symbols, facts, &local)?);
                }
            }
            _ => return Err("unproven diamond owner inference from complex lambda block".into()),
        }
    }
    Ok(results)
}
// Only proved non-functional kinds are refutations. An unknown nominal,
// binder or unsupported interface descriptor remains Unproven; it cannot be
// discarded merely because this implementation cannot yet obtain its SAM.
pub(super) fn definitely_nonfunctional(ty: &JavaType, symbols: &ProgramSymbols) -> bool {
    match ty {
        JavaType::Primitive(_) | JavaType::Void | JavaType::Array(_) | JavaType::String => true,
        JavaType::Named { name, .. } => matches!(
            symbols.source_type_kind(name),
            Some(TypeKind::Class | TypeKind::Record | TypeKind::Enum)
        ),
        _ => false,
    }
}

pub(super) fn poly_results(
    expr: &Expr,
    target: &JavaType,
    current: &str,
    symbols: &ProgramSymbols,
    facts: &FactSet,
    scope: &TypeEnv,
    variables: &HashSet<String>,
    bounds: &mut HashMap<String, Bounds>,
    rigid: &HashMap<String, JavaType>,
) -> Result<Option<(JavaType, Vec<JavaType>)>, String> {
    let Some((inputs, result)) = sam(target, symbols, facts) else {
        return Err("unproven diamond owner functional descriptor".into());
    };
    match expr {
        Expr::Lambda { params, body , ..} => {
            if params.len() != inputs.len() {
                return Err("refuted diamond lambda arity".into());
            }
            // An explicitly written lambda parameter contributes an invariant
            // equation before owner defaults. It is not a subtype hint and
            // cannot narrow an already rigid/context-fixed parameter.
            for (param, input) in params.iter().zip(&inputs) {
                if let Some(written) = &param.ty {
                    if !proof(constrain(
                        written, input, variables, bounds, rigid, symbols, facts, true,
                    ))? {
                        return Err("refuted explicit diamond lambda parameter type".into());
                    }
                }
            }
            // Explicit parameter equations above remain inference inputs even
            // for Consumer<T>. A fixed/void result contributes no equation,
            // so do not traverse its body with the result-inference walker.
            // The selected invocation still completes ordinary lambda body,
            // return/completion and checked-throws validation in finish_poly.
            if !variable_in(&result, variables) {
                return Ok(Some((result, Vec::new())));
            }
            // Unresolved input variables remain symbolic. Only independent
            // results can contribute; Unknown bodies do not become evidence.
            let mut local = scope.clone();
            let params = params
                .iter()
                .zip(&inputs)
                .map(|(p, t)| Param {
                    name: p.name.clone(),
                    source_name: p.source_name.clone(),
                    ty: t.clone(),
                    is_varargs: false,
                    binding: p.binding.clone(),
                })
                .collect::<Vec<_>>();
            insert_resolver_parameter_types(&mut local, &params);
            let values = match body {
                LambdaBody::Expr(e) => vec![infer_resolver_expr_type_with_facts(
                    e,
                    current,
                    symbols,
                    &local,
                    &ResolverExternalFacts::new(facts),
                )],
                LambdaBody::Block(b) => lambda_results(b, current, symbols, facts, &local)?,
            };
            Ok(Some((result, values)))
        }
        Expr::MethodReference {
            target: owner,
            method,
            ..
        } => {
            if inputs.iter().any(|t| variable_in(t, variables)) {
                return Ok(None);
            }
            let selected = if method == "new" {
                let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(owner)
                else {
                    return Ok(None);
                };
                let Some(selected_owner) = symbols.source_type_name_in_body(&name, current, scope)
                else {
                    return Ok(None);
                };
                if symbols.source_type_kind(&selected_owner).is_none() {
                    return Ok(None);
                }
                resolve_same_class_constructor(
                    &inputs,
                    &symbols.constructors_for_new_in_body(&name, current, scope),
                    symbols,
                    facts,
                    Some(&JavaType::Named {
                        name: selected_owner,
                        args,
                    }),
                    scope,
                )?
                .map(|c| c.constructed_type)
            } else {
                resolve_source_method_reference_with_symbols(
                    owner, method, &inputs, current, symbols, scope, facts,
                )
                .map(|c| c.return_type)
            };
            // A constructor/method selection used for constraints does NOT
            // certify reference applicability. finish_poly replays full proof.
            Ok(selected.map(|ty| (result, vec![ty])))
        }
        _ => Ok(None),
    }
}

fn candidate(
    c: &ConstructorSymbol,
    actual: &[JavaType],
    args: &[Expr],
    expected: Option<&JavaType>,
    current: &str,
    symbols: &ProgramSymbols,
    facts: &FactSet,
    scope: &TypeEnv,
    phase: InvocationPhase,
) -> Result<Option<SelectedInvocation>, String> {
    let owner_names = symbols.type_params_for(&c.declaring_type).unwrap_or(&[]);
    let alpha_names = (0..owner_names.len())
        .map(|i| format!("__constructor#owner#{i}"))
        .collect::<Vec<_>>();
    let method_alpha_names = (0..c.type_params.len())
        .map(|i| format!("__constructor#method#{i}"))
        .collect::<Vec<_>>();
    let all_names = alpha_names
        .iter()
        .chain(&method_alpha_names)
        .cloned()
        .collect::<Vec<_>>();
    let variables = all_names.iter().cloned().collect::<HashSet<_>>();
    let owner_alpha = owner_names
        .iter()
        .cloned()
        .zip(alpha_names.iter().cloned().map(nominal))
        .collect::<HashMap<_, _>>();
    // Distinct frames survive even when a constructor binder shadows a class
    // spelling. Only the constructor's formal/bound interpretation is overlaid.
    let mut formal_alpha = owner_alpha.clone();
    formal_alpha.extend(
        c.type_params
            .iter()
            .cloned()
            .zip(method_alpha_names.iter().cloned().map(nominal)),
    );
    let symbolic = c
        .params
        .iter()
        .map(|p| {
            let mut p = p.clone();
            p.ty = substitute_method_type_variables(&p.ty, &formal_alpha);
            p
        })
        .collect::<Vec<_>>();
    let Some(params) = aligned(&symbolic, actual.len(), phase) else {
        return Ok(None);
    };
    let rigid = scope
        .type_parameter_names()
        .into_iter()
        .map(|n| {
            let b = scope
                .type_param_bound(&n)
                .cloned()
                .unwrap_or(nominal("java.lang.Object"));
            (n, b)
        })
        .collect::<HashMap<_, _>>();
    let mut bounds = HashMap::<String, Bounds>::new();
    let mut upper = vec![];
    for (a, p) in actual.iter().zip(&params) {
        if matches!(a,JavaType::Unknown(n)if matches!(n.as_str(),"lambda"|"method_reference"|"null"))
        {
            continue;
        }
        if !variable_in(&p.ty, &variables) {
            continue;
        }
        let actual = if matches!(a, JavaType::Primitive(_)) {
            if phase == InvocationPhase::StrictFixed {
                return Ok(None);
            }
            boxed(a, symbols, facts).ok_or("unproven diamond primitive boxing")?
        } else {
            a.clone()
        };
        if !proof(constrain(
            &actual,
            &p.ty,
            &variables,
            &mut bounds,
            &rigid,
            symbols,
            facts,
            false,
        ))? {
            return Ok(None);
        }
    }
    if let Some(JavaType::Named {
        name,
        args: expected_args,
    }) = expected
    {
        if !expected_args.is_empty() {
            let owner = JavaType::Named {
                name: c.declaring_type.clone(),
                args: alpha_names.iter().cloned().map(nominal).collect(),
            };
            let projected = if projection_owner(name) == Some("java.util.Iterator")
                && allows_native_owner(name, symbols, facts)
            {
                reference_projection(&owner, name, symbols, facts)?
            } else {
                symbols.source_supertype_args(&owner, name)
            }
            .ok_or("unproven diamond expected generic hierarchy projection")?;
            if projected.len() != expected_args.len() {
                return Err("unproven diamond expected hierarchy arity".into());
            }
            for (projected, expected) in projected.iter().zip(expected_args) {
                if !expected_constraints(
                    projected,
                    expected,
                    &variables,
                    &mut bounds,
                    &mut upper,
                    &rigid,
                    symbols,
                    facts,
                )? {
                    return Ok(None);
                }
            }
        }
    }
    let mut solutions = HashMap::new();
    // Dependency chain length is finite in this supported slice. Failure to
    // settle is Unproven, never a bound/default/permission fallback.
    let mut settled = false;
    for _ in 0..(all_names.len() + args.len() + 2) {
        dedup(&mut bounds, symbols, facts);
        let prior = solutions.clone();
        let prior_count = count(&bounds);
        solutions = choose_solutions(
            &all_names, &bounds, &variables, &solutions, &rigid, symbols, facts,
        )?;
        for (expr, param) in args.iter().zip(&params) {
            if !matches!(expr, Expr::Lambda { .. } | Expr::MethodReference { .. }) {
                continue;
            }
            let target = substitute_method_type_variables(&param.ty, &solutions);
            if definitely_nonfunctional(&target, symbols) {
                return Ok(None);
            }
            let Some((result, values)) = poly_results(
                expr,
                &target,
                current,
                symbols,
                facts,
                scope,
                &variables,
                &mut bounds,
                &rigid,
            )?
            else {
                continue;
            };
            if result == JavaType::Void {
                continue;
            }
            for value in values {
                if matches!(&value,JavaType::Unknown(n)if n=="null") {
                    continue;
                }
                if matches!(value, JavaType::Unknown(_)) {
                    continue;
                }
                let value = if matches!(value, JavaType::Primitive(_)) {
                    boxed(&value, symbols, facts).ok_or("unproven diamond lambda boxing")?
                } else {
                    value
                };
                if variable_in(&result, &variables)
                    && !proof(constrain(
                        &value,
                        &result,
                        &variables,
                        &mut bounds,
                        &rigid,
                        symbols,
                        facts,
                        false,
                    ))?
                {
                    return Ok(None);
                }
            }
        }
        dedup(&mut bounds, symbols, facts);
        if solutions == prior && count(&bounds) == prior_count {
            settled = true;
            break;
        }
    }
    if !settled {
        return Err("unproven cyclic diamond owner/poly dependency".into());
    }
    solutions = choose_solutions(
        &all_names, &bounds, &variables, &solutions, &rigid, symbols, facts,
    )?;
    // Defaults happen only AFTER all independent argument/context/SAM result
    // constraints. They are not recorded as inference witnesses.
    let defaults = alpha_names
        .iter()
        .enumerate()
        .map(|(i, alpha)| {
            let bound = symbols
                .type_param_bounds_for(&c.declaring_type)
                .and_then(|b| b.get(i))
                .and_then(Clone::clone)
                .unwrap_or(nominal("java.lang.Object"));
            (
                alpha,
                substitute_method_type_variables(&bound, &owner_alpha),
            )
        })
        .chain(method_alpha_names.iter().enumerate().map(|(i, alpha)| {
            let bound = c
                .type_param_bounds
                .get(i)
                .and_then(Clone::clone)
                .unwrap_or(nominal("java.lang.Object"));
            (
                alpha,
                substitute_method_type_variables(&bound, &formal_alpha),
            )
        }))
        .collect::<Vec<_>>();
    for (alpha, bound) in defaults {
        if solutions.contains_key(alpha) {
            continue;
        }
        let bound = substitute_method_type_variables(&bound, &solutions);
        if variable_in(&bound, &variables) {
            return Err("unproven dependent diamond default bound".into());
        }
        solutions.insert(alpha.clone(), bound);
    }
    for (actual, target) in upper {
        let actual = substitute_method_type_variables(&actual, &solutions);
        if !proof(subtype(&actual, &target, &rigid, symbols, facts, 0))? {
            return Ok(None);
        }
    }
    let owner = owner_names
        .iter()
        .cloned()
        .zip(alpha_names.iter().map(|n| solutions[n].clone()))
        .collect::<HashMap<_, _>>();
    for (i, name) in owner_names.iter().enumerate() {
        let bound = symbols
            .type_param_bounds_for(&c.declaring_type)
            .and_then(|b| b.get(i))
            .and_then(Clone::clone)
            .unwrap_or(nominal("java.lang.Object"));
        let bound = substitute_method_type_variables(&bound, &owner);
        if !proof(subtype(&owner[name], &bound, &rigid, symbols, facts, 0))? {
            return Ok(None);
        }
    }
    let declaration = InvocationDeclaration {
        rust_name: c.rust_name.clone(),
        declaring_type: c.declaring_type.clone(),
        java_name: "<init>".into(),
        declared_params: c.params.clone(),
        owner_type_params: owner_names.to_vec(),
        owner_type_param_bounds: symbols
            .type_param_bounds_for(&c.declaring_type)
            .unwrap_or(&[])
            .to_vec(),
        type_params: c.type_params.clone(),
        type_param_bounds: c.type_param_bounds.clone(),
    };
    let formal_owner = owner
        .iter()
        .filter(|(n, _)| !c.type_params.contains(n))
        .map(|(n, t)| (n.clone(), t.clone()))
        .collect();
    let method_inferred = c
        .type_params
        .iter()
        .cloned()
        .zip(
            method_alpha_names
                .iter()
                .map(|name| solutions[name].clone()),
        )
        .collect();
    let Some(mut receipt) = evaluate(
        &declaration,
        &formal_owner,
        &method_inferred,
        actual,
        scope,
        symbols,
        facts,
        phase,
        None,
    )?
    else {
        return Ok(None);
    };
    receipt.inference_witnesses.retain(|name| {
        c.type_params
            .iter()
            .position(|n| n == name)
            .is_none_or(|i| {
                bounds
                    .get(&method_alpha_names[i])
                    .is_some_and(|b| !b.equalities.is_empty() || !b.lowers.is_empty())
            })
    });
    finish_poly(&mut receipt, args, current, symbols, scope, facts)?;
    receipt.owner_substitutions = owner.iter().map(|(n, t)| (n.clone(), t.clone())).collect();
    receipt.owner_substitutions.sort_by(|a, b| a.0.cmp(&b.0));
    for (i, name) in owner_names.iter().enumerate() {
        if bounds
            .get(&alpha_names[i])
            .is_some_and(|b| !b.equalities.is_empty() || !b.lowers.is_empty())
        {
            receipt
                .inference_witnesses
                .push(format!("constructor-owner:{i}:{name}"));
        }
    }
    let constructed = JavaType::Named {
        name: c.declaring_type.clone(),
        args: owner_names.iter().map(|n| owner[n].clone()).collect(),
    };
    if let Some(expected) = expected {
        if !scoped_argument_compatible(&constructed, expected, scope, symbols, facts)? {
            return Ok(None);
        }
        match argument_conversion(&constructed, expected, scope, symbols, facts)? {
            Some((
                OverloadArgumentConversion::UnknownFallback
                | OverloadArgumentConversion::GenericInference
                | OverloadArgumentConversion::LambdaToFunctionalInterface
                | OverloadArgumentConversion::MethodReferenceToFunctionalInterface,
                _,
            )) => return Err("unproven diamond expected-result conversion".into()),
            None => return Ok(None),
            Some(_) => {}
        }
    }
    Ok(Some(receipt))
}

pub(crate) fn constructors_with_diamond<'a>(
    candidates: &[&'a ConstructorSymbol],
    actual: &[JavaType],
    args: &[Expr],
    expected: Option<&JavaType>,
    current: &str,
    symbols: &ProgramSymbols,
    facts: &FactSet,
    scope: &TypeEnv,
) -> Result<Option<(&'a ConstructorSymbol, SelectedInvocation)>, String> {
    if actual.len() != args.len() {
        return Err("unproven diamond actual/expression census mismatch".into());
    }
    let logical_expected = expected.map(crate::types::generic_read_type);
    choose(
        candidates,
        actual,
        symbols,
        facts,
        |c, phase| match candidate(
            c,
            actual,
            args,
            logical_expected.as_ref(),
            current,
            symbols,
            facts,
            scope,
            phase,
        ) {
            Err(reason) if reason.starts_with("refuted ") => Ok(None),
            result => result,
        },
    )
}
