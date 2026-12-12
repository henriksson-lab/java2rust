//! Finite original ArrayList<String> base storage for directly constructed SOURCE classes.
use crate::{
    execution_world::WorldPlan,
    facts::FactSet,
    java_ir::{
        Expr, JavaType, Member, Modifier, Program, SourceTypeNames, Stmt, TypeDecl, TypeKind,
    },
    original_java_authority::{
        ConstructorTargetOrigin, InvocationMode, OriginalExecutableContext,
        OriginalHierarchySelectedOwner, OriginalJavaTypeSelection, OriginalSelectedTypeOrigin,
        ReceiverRole, source_declaration_sites,
    },
    original_string_type_binding::{
        PreparedConstructorBodyScope, PreparedOriginalTypeReplay, named_executable_context,
    },
};

pub(crate) const ARRAY_LIST: &str = "java.util.ArrayList";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Catalog {
    layouts: Vec<Layout>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    names: SourceTypeNames,
    wire: String,
    extends: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    SuperIsEmpty,
    IsEmpty,
    Add,
    Get,
    Clear,
}

impl Layout {
    fn matches(&self, owner: &TypeDecl) -> bool {
        candidate(owner)
            && owner.source_names.as_ref() == Some(&self.names)
            && owner.name == self.wire
            && owner.extends.as_ref() == Some(&self.extends)
    }

    pub(crate) fn base_owner(&self) -> &'static str {
        ARRAY_LIST
    }

    pub(crate) fn field_type(&self) -> JavaType {
        JavaType::Named {
            name: ARRAY_LIST.into(),
            args: vec![crate::types::nullable_java_type(JavaType::String)],
        }
    }
}

impl Catalog {
    pub(crate) fn extend_from(&mut self, other: Self) {
        for layout in other.layouts {
            if !self.layouts.contains(&layout) {
                self.layouts.push(layout);
            }
        }
    }

    pub(crate) fn lookup(&self, owner: &TypeDecl, facts: &FactSet) -> Option<&Layout> {
        if !backend_current(facts) {
            return None;
        }
        let mut matches = self.layouts.iter().filter(|layout| layout.matches(owner));
        let layout = matches.next()?;
        matches.next().is_none().then_some(layout)
    }

    /// Certify the selected stock method and its concrete SOURCE carrier.
    /// A SOURCE override never takes the base route through a virtual call.
    pub(crate) fn stock_operation(
        &self,
        caller: &TypeDecl,
        expr: &Expr,
        scope: &PreparedConstructorBodyScope<'_>,
        prepared: &PreparedOriginalTypeReplay,
        facts: &FactSet,
    ) -> Option<(&Layout, Operation)> {
        let Expr::Call {
            receiver,
            args,
            type_args,
            ..
        } = expr
        else {
            return None;
        };
        if !type_args.is_empty() || !backend_current(facts) {
            return None;
        }
        let selected = scope.method_selection(caller, expr).ok().flatten()?;
        let selected = selected.original_selection();
        if selected.target_binary_owner() != ARRAY_LIST
            || selected.target_module() != "java.base"
            || selected.target_origin() != "CLASS"
            || selected.target_source_owner().is_some()
            || selected.target_source_declaration().is_some()
            || selected.declared_varargs()
        {
            return None;
        }
        let name = selected.java_name();
        let operation = match (
            name,
            args.len(),
            selected.declared_erasure_descriptor(),
            selected.instantiated_descriptor(),
            selected.invocation_result_descriptor(),
        ) {
            ("isEmpty", 0, "()Z", "()Z", "Z") => Operation::IsEmpty,
            ("add", 1, "(Ljava/lang/Object;)Z", "(Ljava/lang/String;)Z", "Z") => Operation::Add,
            ("get", 1, "(I)Ljava/lang/Object;", "(I)Ljava/lang/String;", "Ljava/lang/String;") => {
                Operation::Get
            }
            ("clear", 0, "()V", "()V", "V") => Operation::Clear,
            _ => return None,
        };
        if !crate::native_operation_backend::default_member(
            ARRAY_LIST,
            name,
            args.len(),
            &[],
            facts,
        ) {
            return None;
        }
        use InvocationMode::{Special, Virtual};
        use ReceiverRole::{Expression, Super};
        match (
            receiver.as_deref(),
            selected.invocation_mode(),
            selected.receiver_role(),
        ) {
            (Some(Expr::Super), Special, Super) if operation == Operation::IsEmpty => {
                Some((self.lookup(caller, facts)?, Operation::SuperIsEmpty))
            }
            (None, Virtual, ReceiverRole::None) | (Some(Expr::This), Virtual, Expression) => {
                Some((self.lookup(caller, facts)?, operation))
            }
            (Some(Expr::Var(receiver, _)), Virtual, Expression) => {
                let qualifier = selected.receiver_span()?;
                let spelling = selected
                    .original_site()
                    .original_source()
                    .get(qualifier.start()..qualifier.end())?;
                let graph = local_receiver_graph(
                    caller,
                    selected.context(),
                    receiver,
                    spelling,
                    qualifier.start(),
                    scope,
                    prepared,
                )?;
                let OriginalJavaTypeSelection::Declared {
                    binary_name,
                    origin: OriginalSelectedTypeOrigin::Source,
                    enclosing: None,
                    arguments,
                    ..
                } = graph
                else {
                    return None;
                };
                if !arguments.is_empty() {
                    return None;
                }
                let mut layouts = self
                    .layouts
                    .iter()
                    .filter(|layout| layout.names.binary == *binary_name);
                let layout = layouts.next()?;
                if layouts.next().is_some() {
                    return None;
                }
                let declarations = source_declaration_sites(scope.current_program());
                let mut owners = declarations
                    .iter()
                    .map(|site| site.owner())
                    .filter(|owner| layout.matches(owner) && scope.contains_current_type(owner));
                owners.next()?;
                owners.next().is_none().then_some((layout, operation))
            }
            _ => None,
        }
    }
}

fn local_receiver_graph(
    caller: &TypeDecl,
    context: &OriginalExecutableContext,
    receiver: &str,
    original_spelling: &str,
    receiver_start: usize,
    scope: &PreparedConstructorBodyScope<'_>,
    prepared: &PreparedOriginalTypeReplay,
) -> Option<OriginalJavaTypeSelection> {
    let mut members = caller
        .members
        .iter()
        .filter(|member| named_executable_context(member).as_ref() == Some(context));
    let Member::Method(method) = members.next()? else {
        return None;
    };
    if members.next().is_some() {
        return None;
    }
    // A named local in the method's own top-level block has lexical scope
    // from its declaration onward. Java cannot redeclare that name inside
    // the same local scope or a nested lambda. Selections in a nested class's
    // method cannot use the containing named callable receipt.
    let mut locals = method.body.as_ref()?.statements.iter().filter(|stmt| {
        matches!(stmt, Stmt::VarDecl { name, source_name, original_span, .. }
            if name == receiver && source_name == original_spelling
                && original_span.end() <= receiver_start)
    });
    let local = locals.next()?;
    if locals.next().is_some() {
        return None;
    }
    prepared
        .member_type_transport_scope(prepared.namespace())?
        .local_declaration_graph(scope, caller, method, local)
        .cloned()
}

fn candidate(owner: &TypeDecl) -> bool {
    owner.kind == TypeKind::Class
        && owner.modifiers.contains(&Modifier::Final)
        && !owner.modifiers.contains(&Modifier::Abstract)
        && owner.compiler_anonymous_origin.is_none()
        && owner.type_params.is_empty()
        && owner.implements.is_empty()
        && !owner
            .members
            .iter()
            .any(|member| matches!(member, Member::Constructor(_) | Member::Unsupported { .. }))
}

fn backend_current(facts: &FactSet) -> bool {
    [
        ARRAY_LIST,
        "java.util.AbstractList",
        "java.util.AbstractCollection",
        "java.util.List",
        "java.util.Collection",
        "java.lang.String",
    ]
    .into_iter()
    .all(|owner| crate::native_operation_backend::default_owner(owner, facts))
        && crate::native_operation_backend::default_member(ARRAY_LIST, "new", 0, &[], facts)
}

pub(crate) fn collect(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    world: &WorldPlan,
) -> Catalog {
    if world.is_jvm() || !backend_current(facts) {
        return Catalog::default();
    }
    let Some(prepared) =
        prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
    else {
        return Catalog::default();
    };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
        return Catalog::default();
    };
    let declarations = source_declaration_sites(program);
    let layouts = declarations
        .iter()
        .filter_map(|site| {
            let owner = site.owner();
            if !candidate(owner) {
                return None;
            }
            let names = owner.source_names.as_ref()?;
            let declaration = names.original_declaration.as_ref()?;
            let extends = owner.extends.as_ref()?;
            if !declaration.matches_type_declaration(owner) {
                return None;
            }
            let OriginalHierarchySelectedOwner::Class {
                canonical,
                binary,
                module,
            } = prepared.original_selected_string_superclass_owner(names, 1)?
            else {
                return None;
            };
            if canonical != ARRAY_LIST || binary != canonical || module != "java.base" {
                return None;
            }
            let selected = scope
                .default_super_selection_for_type(owner)
                .ok()
                .flatten()?;
            if selected.target_binary_owner() != ARRAY_LIST
                || selected.target_module() != "java.base"
                || selected.target_origin() != ConstructorTargetOrigin::Class
                || selected.target_source_owner().is_some()
                || selected.target_source_declaration().is_some()
                || selected.declared_erasure_descriptor() != "()V"
            {
                return None;
            }
            Some(Layout {
                names: names.clone(),
                wire: owner.name.clone(),
                extends: extends.clone(),
            })
        })
        .collect();
    Catalog { layouts }
}
