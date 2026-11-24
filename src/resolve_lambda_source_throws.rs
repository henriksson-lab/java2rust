//! Java SOURCE declared exceptions produced when a lambda is invoked. This
//! supplements value adaptation; Rust Result/fallibility is never a throws
//! declaration. Native declaration contracts remain owned by native selection.
use super::*;

pub(super) fn validate(
    body: &LambdaBody,
    functional: &JavaType,
    current: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Result<(), String> {
    let permitted = constructor_reference::sam_throws(functional, symbols, facts)?;
    let mut collector = SourceThrows {
        current,
        symbols,
        facts,
        thrown: vec![],
    };
    match body {
        LambdaBody::Expr(value) => collector.expr(value, env, &[])?,
        LambdaBody::Block(block) => collector.block(block, env, &[])?,
    }
    constructor_reference::check_throws(&collector.thrown, &permitted, env, symbols, facts)
}

struct SourceThrows<'a> {
    current: &'a str,
    symbols: &'a ProgramSymbols,
    facts: &'a FactSet,
    thrown: Vec<JavaType>,
}
impl SourceThrows<'_> {
    fn record(&mut self, thrown: JavaType, env: &TypeEnv, caught: &[JavaType]) {
        let rigid = env
            .type_parameter_names()
            .into_iter()
            .filter_map(|n| env.type_param_bound(&n).cloned().map(|b| (n, b)))
            .collect();
        if !caught.iter().any(|target| {
            matches!(
                subtype(&thrown, target, &rigid, self.symbols, self.facts, 0),
                Proof::Yes
            )
        }) {
            self.thrown.push(thrown);
        }
    }
    fn instantiate(
        &mut self,
        thrown: &[JavaType],
        owner: &str,
        binders: &[String],
        receipt: &SelectedInvocation,
        env: &TypeEnv,
        caught: &[JavaType],
    ) {
        let mut substitutions = receipt
            .owner_substitutions
            .iter()
            .cloned()
            .collect::<HashMap<_, _>>();
        substitutions.extend(receipt.substitutions.iter().cloned());
        for ty in thrown {
            let ty = self.symbols.member_type_in_owner(ty, owner, binders);
            self.record(
                substitute_method_type_variables(&ty, &substitutions),
                env,
                caught,
            );
        }
    }
    fn expr(&mut self, value: &Expr, env: &TypeEnv, caught: &[JavaType]) -> Result<(), String> {
        match value {
            Expr::Lambda { .. } => {} // Its body belongs to a later invocation.
            Expr::MethodReference { receiver, .. } => {
                if let Some(receiver) = receiver {
                    self.expr(receiver, env, caught)?;
                }
            }
            Expr::New {
                ty,
                args,
                qualifier,
                resolved,
                body,
                ..
            } => {
                if let Some(value) = qualifier {
                    self.expr(value, env, caught)?;
                }
                for value in args {
                    self.expr(value, env, caught)?;
                }
                if let JavaType::Named { name, .. } = ty
                    && let Some(owner) =
                        self.symbols
                            .source_type_name_in_body(name, self.current, env)
                    && self.symbols.source_type_kind(&owner).is_some()
                {
                    let constructors =
                        self.symbols
                            .constructors_for_new_in_body(name, self.current, env);
                    let selected = if let Some(selected) = resolved {
                        Some(selected.clone())
                    } else {
                        let actual = args
                            .iter()
                            .map(|e| {
                                infer_resolver_expr_type_with_facts(
                                    e,
                                    self.current,
                                    self.symbols,
                                    env,
                                    &ResolverExternalFacts::new(self.facts),
                                )
                            })
                            .collect::<Vec<_>>();
                        resolve_same_class_constructor(
                            &actual,
                            &constructors,
                            self.symbols,
                            self.facts,
                            Some(ty),
                            env,
                        )?
                    }
                    .ok_or("unproven source lambda constructor exception selection")?;
                    let receipt = selected
                        .invocation
                        .as_deref()
                        .ok_or("unproven source lambda constructor declaration")?;
                    let mut declarations = constructors.iter().filter(|c| {
                        c.declaring_type == receipt.declaration.declaring_type
                            && c.rust_name == receipt.declaration.rust_name
                            && c.params == receipt.declaration.declared_params
                    });
                    let declaration = declarations
                        .next()
                        .ok_or("unproven source lambda selected constructor throws")?;
                    if declarations.next().is_some() {
                        return Err(
                            "unproven duplicate source constructor throws declarations".into()
                        );
                    }
                    if declaration.implicit_default
                        && self
                            .symbols
                            .extends_by_type
                            .contains_key(&declaration.declaring_type)
                    {
                        return Err("unproven source lambda implicit superclass throws".into());
                    }
                    self.instantiate(
                        &declaration.declared_throws,
                        &declaration.declaring_type,
                        &declaration.type_params,
                        receipt,
                        env,
                        caught,
                    );
                }
                if let Some(members) = body {
                    for member in members {
                        match member {
                            Member::Field(field) => {
                                if let Some(value) = &field.initializer {
                                    self.expr(value, env, caught)?;
                                }
                            }
                            Member::InstanceInitializer(init) => {
                                self.block(init.body(), env, caught)?
                            }
                            _ => {} // Nested callable/type bodies do not execute here.
                        }
                    }
                }
            }
            Expr::Call {
                receiver,
                name,
                args,
                type_args,
                resolved,
             .. } => {
                if let Some(value) = receiver {
                    self.expr(value, env, caught)?;
                }
                for value in args {
                    self.expr(value, env, caught)?;
                }
                let selection = if resolved.as_ref().is_some_and(|r| r.invocation.is_some()) {
                    resolved.clone()
                } else {
                    let (methods, actual_receiver) =
                        if receiver.is_none() || matches!(receiver.as_deref(), Some(Expr::This)) {
                            (
                                self.symbols.methods_for_unqualified_call(self.current),
                                None,
                            )
                        } else if let Some(owner) = receiver.as_deref().and_then(|r| {
                            source_static_type_receiver(r, self.current, self.symbols, env)
                        }) {
                            (
                                self.symbols
                                    .methods_for_hierarchy(&owner)
                                    .into_iter()
                                    .filter(|m| m.is_static)
                                    .collect(),
                                None,
                            )
                        } else if let Some((owner, actual)) = receiver.as_deref().and_then(|r| {
                            source_receiver_type_for_method(
                                r,
                                name,
                                args.len(),
                                self.current,
                                self.symbols,
                                env,
                            )
                        }) {
                            (self.symbols.methods_for_hierarchy(&owner), Some(actual))
                        } else {
                            (vec![], None)
                        };
                    if methods.iter().any(|m| m.java_name == *name) {
                        let actual = args
                            .iter()
                            .map(|e| {
                                infer_resolver_expr_type_with_facts(
                                    e,
                                    self.current,
                                    self.symbols,
                                    env,
                                    &ResolverExternalFacts::new(self.facts),
                                )
                            })
                            .collect::<Vec<_>>();
                        resolve_same_class_call_with_type_args_and_exprs(
                            name,
                            &actual,
                            &methods,
                            self.symbols,
                            self.facts,
                            actual_receiver.as_ref(),
                            env,
                            type_args,
                            Some((args, self.current)),
                        )?
                        .map(|s| s.call)
                    } else {
                        None
                    }
                };
                if let Some(selected) = selection {
                    let receipt = selected
                        .invocation
                        .as_deref()
                        .ok_or("unproven source lambda method exception declaration")?;
                    let mut declarations = self
                        .symbols
                        .methods_by_type
                        .get(&receipt.declaration.declaring_type)
                        .into_iter()
                        .flatten()
                        .filter(|m| {
                            m.declaring_type == receipt.declaration.declaring_type
                                && m.rust_name == receipt.declaration.rust_name
                                && m.params == receipt.declaration.declared_params
                        });
                    let method = declarations
                        .next()
                        .ok_or("unproven selected source method throws")?;
                    if declarations.next().is_some() {
                        return Err("unproven duplicate source method throws declarations".into());
                    }
                    self.instantiate(
                        &method.declared_throws,
                        &method.declaring_type,
                        &method.method_type_params,
                        receipt,
                        env,
                        caught,
                    );
                }
            }
            Expr::FieldAccess(value, _, _)
            | Expr::Unary { expr: value, .. }
            | Expr::Cast { expr: value, .. }
            | Expr::InstanceOf { expr: value, .. } => self.expr(value, env, caught)?,
            Expr::ArrayAccess(a, b)
            | Expr::Binary {
                left: a, right: b, ..
            } => {
                self.expr(a, env, caught)?;
                self.expr(b, env, caught)?;
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                self.expr(condition, env, caught)?;
                self.expr(
                    then_expr,
                    &env.scoped_for_condition(condition, true),
                    caught,
                )?;
                self.expr(
                    else_expr,
                    &env.scoped_for_condition(condition, false),
                    caught,
                )?;
            }
            Expr::Switch { selector, cases } => {
                self.expr(selector, env, caught)?;
                for case in cases {
                    self.expr(&case.value, env, caught)?;
                }
            }
            Expr::ArrayCreation {
                dimensions,
                initializer,
                ..
            } => {
                for value in dimensions.iter().chain(initializer.iter().flatten()) {
                    self.expr(value, env, caught)?;
                }
            }
            Expr::ArrayInitializer(values) => {
                for value in values {
                    self.expr(value, env, caught)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn block(&mut self, block: &Block, env: &TypeEnv, caught: &[JavaType]) -> Result<(), String> {
        let mut local = env.clone();
        for stmt in &block.statements {
            self.stmt(stmt, &mut local, caught)?;
            local.learn_stmt(stmt);
        }
        Ok(())
    }
    fn stmt(&mut self, stmt: &Stmt, env: &mut TypeEnv, caught: &[JavaType]) -> Result<(), String> {
        match stmt {
            Stmt::VarDecl {
                initializer: Some(e),
                ..
            }
            | Stmt::Expr(e)
            | Stmt::Return(Some(e)) => self.expr(e, env, caught)?,
            Stmt::Assign { target, value } => {
                self.expr(target, env, caught)?;
                self.expr(value, env, caught)?;
            }
            Stmt::Throw(e) => {
                // Throwing the literal null raises the JVM's unchecked NPE;
                // it does not create an Unknown checked exception witness.
                if matches!(e, Expr::Literal(crate::java_ir::Literal::Null)) { return Ok(()); }
                self.expr(e, env, caught)?;
                self.record(
                    infer_resolver_expr_type_with_facts(
                        e,
                        self.current,
                        self.symbols,
                        env,
                        &ResolverExternalFacts::new(self.facts),
                    ),
                    env,
                    caught,
                );
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
            } => {
                self.expr(condition, env, caught)?;
                self.block(
                    then_block,
                    &env.scoped_for_condition(condition, true),
                    caught,
                )?;
                if let Some(block) = else_block {
                    self.block(block, &env.scoped_for_condition(condition, false), caught)?;
                }
            }
            Stmt::While {
                condition, body, ..
            }
            | Stmt::DoWhile {
                condition, body, ..
            } => {
                self.expr(condition, env, caught)?;
                self.block(body, env, caught)?;
            }
            Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
                self.block(block, env, caught)?
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                if !resources.is_empty() {
                    return Err("unproven lambda resource-close declared throws".into());
                }
                let mut inner = caught.to_vec();
                inner.extend(catches.iter().flat_map(|c| c.types.iter().cloned()));
                self.block(body, env, &inner)?;
                for catch in catches {
                    // A multi-catch binding has a LUB read type and precise
                    // rethrow alternatives. Its first alternative is neither.
                    // Refuse until both are represented by the same proof.
                    if catch.types.len() != 1 {
                        return Err("unproven lambda multi-catch binding and precise rethrow".into());
                    }
                    let mut local = env.clone();
                    local.insert_local(
                        catch.name.clone(),
                        catch
                            .types
                            .first()
                            .cloned()
                            .unwrap_or(JavaType::Unknown("catch".into())),
                    );
                    self.block(&catch.body, &local, caught)?;
                }
                if let Some(block) = finally_block {
                    self.block(block, env, caught)?;
                }
            }
            Stmt::For {
                init,
                condition,
                update,
                body,
                ..
            } => {
                let mut local = env.clone();
                for stmt in init {
                    self.stmt(stmt, &mut local, caught)?;
                    local.learn_stmt(stmt);
                }
                if let Some(value) = condition {
                    self.expr(value, &local, caught)?;
                }
                for value in update {
                    self.expr(value, &local, caught)?;
                }
                self.block(body, &local, caught)?;
            }
            Stmt::EnhancedFor {
                iterable,
                var_type,
                var_name,
                body,
                ..
            } => {
                self.expr(iterable, env, caught)?;
                let mut local = env.clone();
                local.insert_local(var_name.clone(), var_type.clone());
                self.block(body, &local, caught)?;
            }
            Stmt::Switch { selector, cases } => {
                self.expr(selector, env, caught)?;
                for case in cases {
                    let mut local = env.clone();
                    for stmt in &case.statements {
                        self.stmt(stmt, &mut local, caught)?;
                        local.learn_stmt(stmt);
                    }
                }
            }
            Stmt::Unsupported(_) | Stmt::ConstructorInvocation { .. } => {
                return Err("unproven lambda SOURCE throws statement".into());
            }
            _ => {}
        }
        Ok(())
    }
}
