//! Invocation-local capture conversion. The names never escape resolution;
//! stored call contracts recover the source wildcard after applicability has
//! been checked using distinct identities and their upper/lower bounds.
use super::*;

pub(super) struct CapturedArguments {
    pub types: Vec<JavaType>,
    pub scope: TypeEnv,
    originals: HashMap<String, JavaType>,
    rows: Vec<crate::java_ir::InvocationCaptureRow>,
}

impl CapturedArguments {
    pub fn restore(&self, ty: &JavaType) -> JavaType {
        substitute_method_type_variables(ty, &self.originals)
    }

    pub fn evidence(&self, receipt: &crate::java_ir::SelectedInvocation) -> crate::java_ir::InvocationCaptureEvidence {
        crate::java_ir::InvocationCaptureEvidence { rows: self.rows.clone(), semantic_actuals: self.types.clone(), semantic_substitutions: receipt.substitutions.clone() }
    }

    pub fn restore_receipt(&self, receipt: &mut crate::java_ir::SelectedInvocation) {
        let evidence = self.evidence(receipt);
        for (_,ty) in receipt.substitutions.iter_mut().chain(&mut receipt.owner_substitutions).chain(&mut receipt.caller_type_param_bounds) { *ty = self.restore(ty); }
        for param in &mut receipt.instantiated_params { param.ty = self.restore(&param.ty); }
        for ty in &mut receipt.argument_targets { *ty = self.restore(ty); }
        for e in &mut receipt.argument_coercions { e.actual = self.restore(&e.actual); e.target = self.restore(&e.target); }
        if let crate::java_ir::InvocationLayout::ExpandedVarargs { component_type, erased_component_type, .. } = &mut receipt.layout {
            *component_type = self.restore(component_type); *erased_component_type = self.restore(erased_component_type);
        }
        receipt.capture = Some(evidence);
    }

    pub fn replay(receipt: &crate::java_ir::SelectedInvocation, scope: &TypeEnv, symbols: &ProgramSymbols) -> Result<Option<Self>, String> {
        let Some(evidence) = &receipt.capture else { return Ok(None); };
        if !evidence.matches_public(receipt) { return Err("stale invocation capture evidence".into()); }
        let mut captured = Self { types: evidence.semantic_actuals.clone(), scope: scope.clone(), originals: HashMap::new(), rows: evidence.rows.clone() };
        for row in &evidence.rows {
            if symbols.source_type_kind(&row.id).is_some()
                || (scope.is_type_parameter_name(&row.id) && !scope.is_inference_capture(&row.id)) {
                return Err("invocation capture collides with current source/caller binder".into());
            }
            if scope.is_inference_capture(&row.id) && (scope.type_param_bound(&row.id) != Some(&row.upper)
                || scope.inference_capture_lower_bound(&row.id) != row.lower.as_ref()) {
                return Err("changed caller capture bounds".into());
            }
            captured.originals.insert(row.id.clone(), row.original.clone());
            captured.scope.insert_inference_capture(row.id.clone(), row.upper.clone(), row.lower.clone());
        }
        for row in &evidence.rows {
            let Some(JavaType::Named { name: owner, args }) = captured.types.get(row.actual_index) else { return Err("capture actual owner missing".into()); };
            let substitutions = symbols.type_params_for(owner).unwrap_or(&[]).iter().cloned().zip(args.iter().cloned()).collect();
            let declared = symbols.type_param_bounds_for(owner).unwrap_or(&[]).get(row.type_argument_index).and_then(Option::as_ref)
                .map(|bound| substitute_method_type_variables(bound, &substitutions))
                .unwrap_or(JavaType::Named { name: "java.lang.Object".into(), args: vec![] });
            let (upper, lower) = match &row.original {
                JavaType::Wildcard(Some(WildcardBound::Extends(bound))) => {
                    let object = matches!(&declared, JavaType::Named{name,args} if args.is_empty() && matches!(name.as_str(), "Object" | "java.lang.Object"));
                    (if object || **bound == declared { *bound.clone() } else { JavaType::Intersection(vec![*bound.clone(), declared]) }, None)
                }
                JavaType::Wildcard(Some(WildcardBound::Super(bound))) => (declared, Some(*bound.clone())),
                JavaType::Wildcard(None) => (declared, None),
                _ => return Err("capture original is not wildcard".into()),
            };
            if upper != row.upper || lower != row.lower { return Err("current capture bound recipe changed".into()); }
        }
        Ok(Some(captured))
    }

    pub fn restore_value_type(&self, ty: &JavaType) -> JavaType {
        if let JavaType::Named { name, args } = ty
            && args.is_empty()
            && self.scope.is_inference_capture(name)
            && let Some(upper) = self.scope.type_param_bound(name)
        {
            // Reading a captured value exposes its upper bound, including
            // the declaration's bound for Holder<?>. A wildcard itself is
            // a type argument, not the type of a Java expression value.
            return self.restore(upper);
        }
        self.restore(ty)
    }
}

pub(super) fn capture_arguments(
    arguments: &[JavaType],
    scope: &TypeEnv,
    symbols: &ProgramSymbols,
    candidates: &[&MethodSymbol],
) -> Option<CapturedArguments> {
    // Capture conversion is shallow (JLS 5.1.10), not a recursive widening of
    // every wildcard appearing somewhere inside an argument's type.
    if !arguments.iter().any(|ty| {
        matches!(ty, JavaType::Named { args, .. }
        if args.iter().any(|arg| matches!(arg, JavaType::Wildcard(_))))
    }) {
        return None;
    }
    let mut result = CapturedArguments {
        types: arguments.to_vec(),
        scope: scope.clone(),
        originals: HashMap::new(),
        rows: Vec::new(),
    };
    let reserved = candidates
        .iter()
        .flat_map(|method| {
            method
                .method_type_params
                .iter()
                .chain(&method.owner_type_params)
                .cloned()
        })
        .collect::<HashSet<_>>();
    let mut serial = 0;
    for (actual_index, ty) in result.types.iter_mut().enumerate() {
        let JavaType::Named { name, args } = ty else {
            continue;
        };
        let original_args = args.clone();
        for arg in args.iter_mut() {
            if !matches!(arg, JavaType::Wildcard(_)) {
                continue;
            }
            let capture = loop {
                // Uppercase spelling lets existing overload ranking recognize
                // a type variable. Scoped checking, not that ranking heuristic,
                // decides whether a conversion involving it is actually legal.
                let name = format!("JAVA_INFERENCE_CAPTURE{serial}");
                serial += 1;
                if !scope.is_type_parameter_name(&name)
                    && symbols.source_type_kind(&name).is_none()
                    && !reserved.contains(&name)
                {
                    break name;
                }
            };
            result.originals.insert(capture.clone(), arg.clone());
            *arg = JavaType::Named {
                name: capture,
                args: vec![],
            };
        }
        let owner_substitutions = symbols
            .type_params_for(name)
            .unwrap_or(&[])
            .iter()
            .cloned()
            .zip(args.iter().cloned())
            .collect::<HashMap<_, _>>();
        let declared_bounds = symbols.type_param_bounds_for(name).unwrap_or(&[]);
        for (index, (original, captured)) in original_args.iter().zip(args.iter()).enumerate() {
            let JavaType::Wildcard(bound) = original else {
                continue;
            };
            let JavaType::Named { name, .. } = captured else {
                unreachable!()
            };
            let declared = declared_bounds
                .get(index)
                .and_then(Option::as_ref)
                .map(|bound| substitute_method_type_variables(bound, &owner_substitutions))
                .unwrap_or_else(|| JavaType::Named {
                    name: "java.lang.Object".into(),
                    args: vec![],
                });
            let (upper, lower) = match bound {
                Some(WildcardBound::Extends(upper)) => {
                    let object_bound = matches!(&declared, JavaType::Named { name, args }
                        if args.is_empty() && matches!(name.as_str(), "Object" | "java.lang.Object"));
                    let upper = if object_bound || upper.as_ref() == &declared {
                        upper.as_ref().clone()
                    } else {
                        JavaType::Intersection(vec![upper.as_ref().clone(), declared])
                    };
                    (upper, None)
                }
                Some(WildcardBound::Super(lower)) => (declared, Some(lower.as_ref().clone())),
                None => (declared, None),
            };
            result.rows.push(crate::java_ir::InvocationCaptureRow {
                id: name.clone(), actual_index, type_argument_index: index,
                original: original.clone(), upper: upper.clone(), lower: lower.clone(),
            });
            result.scope.insert_inference_capture(name.clone(), upper, lower);
        }
    }
    Some(result)
}

pub(super) fn public_result_type(receipt: &crate::java_ir::SelectedInvocation, declared: &JavaType) -> JavaType {
    let substitutions = receipt.capture.as_ref().map_or(&receipt.substitutions, |capture| &capture.semantic_substitutions)
        .iter().cloned().collect();
    let result = substitute_method_type_variables(declared, &substitutions);
    fn value(capture: &crate::java_ir::InvocationCaptureEvidence, ty: &JavaType) -> JavaType {
        match ty {
            JavaType::Named { name, args } if args.is_empty() => capture.rows.iter().find(|row| row.id == *name)
                .map_or_else(|| capture.restore(ty), |row| capture.restore(&row.upper)),
            JavaType::Nullable(inner) => JavaType::Nullable(Box::new(value(capture, inner))),
            _ => capture.restore(ty),
        }
    }
    receipt.capture.as_ref().map_or(result.clone(), |capture| value(capture, &result))
}

pub(super) fn contains_capture(ty: &JavaType, scope: &TypeEnv) -> bool {
    match ty {
        JavaType::Named { name, args } => {
            scope.is_inference_capture(name) || args.iter().any(|arg| contains_capture(arg, scope))
        }
        JavaType::Array(inner) | JavaType::Nullable(inner) => contains_capture(inner, scope),
        JavaType::Intersection(bounds) => bounds.iter().any(|bound| contains_capture(bound, scope)),
        JavaType::Wildcard(Some(WildcardBound::Extends(inner) | WildcardBound::Super(inner))) => {
            contains_capture(inner, scope)
        }
        _ => false,
    }
}

/// Invariant positions supply equality constraints. Process them before
/// wildcard inequalities and ordinary argument lower bounds so an earlier
/// `Consumer<? super T>` cannot choose T before `List<T>` supplies its capture.
pub(super) fn collect_invariant_substitutions(
    formal: &JavaType,
    actual: &JavaType,
    invariant: bool,
    substitutions: &mut HashMap<String, JavaType>,
    symbols: &ProgramSymbols,
    binders: &[String],
) {
    match (formal, actual) {
        (JavaType::Named { name, args }, _)
            if invariant && args.is_empty() && binders.contains(name) =>
        {
            collect_method_type_substitutions(
                formal,
                actual,
                substitutions,
                symbols,
                Some(binders),
            );
        }
        (
            JavaType::Named { name, args },
            JavaType::Named {
                name: actual_name,
                args: actual_args,
            },
        ) => {
            let projected = symbols.source_supertype_args(actual, name);
            let actual_args = if let Some(projected) = projected.as_deref() {
                projected
            } else if same_constructor_name(name, actual_name)
                || (symbols.source_type_kind(name).is_none()
                    && symbols.source_type_kind(actual_name).is_none()
                    && crate::stdlib::is_known_java_platform_subtype(actual_name, name))
            {
                actual_args
            } else {
                return;
            };
            if args.len() != actual_args.len() {
                return;
            }
            for (formal, actual) in args.iter().zip(actual_args) {
                collect_invariant_substitutions(
                    formal,
                    actual,
                    true,
                    substitutions,
                    symbols,
                    binders,
                );
            }
        }
        (JavaType::Array(formal), JavaType::Array(actual)) => {
            collect_invariant_substitutions(
                formal,
                actual,
                invariant,
                substitutions,
                symbols,
                binders,
            );
        }
        _ => {}
    }
}
