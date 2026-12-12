//! Finite declared-slot TYPE transport. Original observations protect exact
//! named atoms. SOURCE names still need a unique current declaration, and these
//! selections grant no body, backend or ABI.
use super::*;
use crate::original_java_authority::OriginalDeclarationId;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberTypePosition {
    Field,
    MethodReturn,
    MethodParameter(usize),
    ConstructorParameter(usize),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypeTransportStep {
    Argument(usize),
    Array,
    Nullable,
    WildcardExtends,
    WildcardSuper,
    Intersection(usize),
}
#[derive(Debug, Clone)]
pub(crate) struct OwnedClassTypeMask {
    schema: JavaType,
    class_name: Option<String>,
    class_module: Option<String>,
    source_target: Option<crate::java_ir::SourceTypeNames>,
    children: Vec<(TypeTransportStep, OwnedClassTypeMask)>,
}
impl OwnedClassTypeMask {
    pub(crate) fn canonical_class_name(&self, current: &JavaType) -> Option<&str> {
        (current == &self.schema && matches!(current, JavaType::Named { .. }))
            .then_some(self.class_name.as_deref())
            .flatten()
    }
    pub(crate) fn bootstrap_class_name(&self, current: &JavaType) -> Option<&str> {
        (self.class_module.as_deref() == Some("java.base"))
            .then(|| self.canonical_class_name(current))
            .flatten()
    }
    pub(crate) fn source_target(
        &self,
        current: &JavaType,
    ) -> Option<&crate::java_ir::SourceTypeNames> {
        (current == &self.schema && matches!(current, JavaType::Named { .. }))
            .then_some(self.source_target.as_ref())
            .flatten()
    }
    pub(crate) fn preserves_name(&self, current: &JavaType) -> bool {
        self.canonical_class_name(current).is_some()
    }
    pub(crate) fn child(&self, step: TypeTransportStep) -> Option<&Self> {
        self.children
            .iter()
            .find(|(key, _)| *key == step)
            .map(|(_, mask)| mask)
    }
}
#[derive(Debug)]
struct Row {
    owner: OriginalDeclarationId,
    member: OriginalDeclarationId,
    position: MemberTypePosition,
    declared: JavaType,
    graph: OriginalJavaTypeSelection,
    sealed: Option<OwnedClassTypeMask>,
}
#[derive(Debug)]
struct LocalTypeRow {
    owner: OriginalDeclarationId,
    member: OriginalDeclarationId,
    span: crate::diagnostics::Span,
    source_name: String,
    graph: OriginalJavaTypeSelection,
}

#[derive(Debug, Default)]
pub(super) struct MemberTypeTransports {
    rows: Vec<Row>,
    locals: Vec<LocalTypeRow>,
}

fn member_id(member: &Member) -> Option<&OriginalDeclarationId> {
    let (context, span, kind) = match member {
        Member::Field(field) => return Some(field.original_type_use.as_ref()?.declaration()),
        Member::Method(m) => (
            m.original_type_context.as_ref()?,
            m.span,
            "method_declaration",
        ),
        Member::Constructor(c) => (
            c.original_type_context.as_ref()?,
            c.span,
            "constructor_declaration",
        ),
        _ => return None,
    };
    context.named_declaration_at(span, kind)
}
fn slot(member: &Member, position: MemberTypePosition) -> Option<&JavaType> {
    match (member, position) {
        (Member::Field(field), MemberTypePosition::Field) => Some(&field.ty),
        (Member::Method(m), MemberTypePosition::MethodReturn) => Some(&m.return_type),
        (Member::Method(m), MemberTypePosition::MethodParameter(i)) => Some(&m.params.get(i)?.ty),
        (Member::Constructor(c), MemberTypePosition::ConstructorParameter(i)) => {
            Some(&c.params.get(i)?.ty)
        }
        _ => None,
    }
}
fn owners(program: &Program) -> Vec<&TypeDecl> {
    fn visit<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
        out.push(ty);
        for member in &ty.members {
            if let Member::Type(child) = member {
                visit(child, out);
            }
        }
    }
    let mut result = Vec::new();
    for ty in &program.types {
        visit(ty, &mut result);
    }
    result
}
pub(super) fn capture(
    units: &[(&mut Program, &str)],
    binding: Option<OriginalTypeContextBinding<'_>>,
) -> Result<Option<MemberTypeTransports>, String> {
    let Some(binding) = binding else {
        return Ok(None);
    };
    if binding.units.len() != units.len() {
        return Err("member TYPE transport path/role census mismatch".into());
    }
    let inputs = units
        .iter()
        .zip(binding.units)
        .map(
            |((program, source), (path, role))| OriginalTypeSelectionInput {
                path: *path,
                role: *role,
                source,
                program: &**program,
            },
        )
        .collect::<Vec<_>>();
    let census = binding.context.validate_raw_units(&inputs)?;
    let mut result = MemberTypeTransports::default();
    for (index, (program, _)) in units.iter().enumerate() {
        let unit = census
            .unit(index)
            .ok_or("member TYPE transport lacks exact unit")?;
        for owner in owners(program) {
            let Some(owner_id) = owner
                .source_names
                .as_ref()
                .and_then(|n| n.original_declaration.as_ref())
            else {
                continue;
            };
            for member in &owner.members {
                let Some(id) = member_id(member) else {
                    continue;
                };
                let mut add = |position, selected: Option<&VerifiedDeclaredTypeSelection>| {
                    let Some(selected) = selected else {
                        return;
                    };
                    let Some(declared) = slot(member, position) else {
                        return;
                    };
                    if selected.declared_type() != declared {
                        return;
                    }
                    result.rows.push(Row {
                        owner: owner_id.clone(),
                        member: id.clone(),
                        position,
                        declared: declared.clone(),
                        graph: selected.selected().clone(),
                        sealed: None,
                    });
                };
                match member {
                    Member::Field(field)
                        if crate::native_checked_hash_map_field::declaration_candidate(owner, field)
                            && (matches!(&field.ty, JavaType::Named { args, .. } if args.len() == 2)
                                || crate::native_checked_hash_map_field::private_raw_map(field))
                        || static_object_comparator_declaration(field) =>
                    {
                        add(MemberTypePosition::Field, unit.field(field));
                    }
                    Member::Method(m) => {
                        add(MemberTypePosition::MethodReturn, unit.method_return(m));
                        for i in 0..m.params.len() {
                            add(
                                MemberTypePosition::MethodParameter(i),
                                unit.method_parameter(m, i),
                            );
                        }
                    }
                    Member::Constructor(c) => {
                        for i in 0..c.params.len() {
                            add(
                                MemberTypePosition::ConstructorParameter(i),
                                unit.constructor_parameter(c, i),
                            );
                        }
                    }
                    _ => {}
                }
                let Member::Method(method) = member else { continue; };
                let (Some(body), Some(locals)) = (&method.body, unit.method_locals(method)) else {
                    continue;
                };
                for statement in &body.statements {
                    let Stmt::VarDecl { original_span, source_name, is_final, initializer: Some(initializer), .. } = statement else {
                        continue;
                    };
                    let Some(observation) = locals.local(statement) else { continue; };
                    let relevant = match (initializer, observation.selected()) {
                        (producer, OriginalJavaTypeSelection::Declared {
                            binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
                            enclosing: None, arguments,
                        }) if *is_final && module == "java.base" && binary_name == "java.util.Comparator"
                            && arguments.len() == 1 => matches!(producer, Expr::Lambda { .. })
                                || matches!(producer, Expr::Cast { expr, .. }
                                    if matches!(expr.as_ref(), Expr::Lambda { .. })),
                        (Expr::New { args, .. }, OriginalJavaTypeSelection::Declared {
                            origin: OriginalSelectedTypeOrigin::Source, ..
                        }) => args.is_empty(),
                        (Expr::Var(..), OriginalJavaTypeSelection::Declared {
                            binary_name, module, origin: OriginalSelectedTypeOrigin::Class, ..
                        }) => module == "java.base"
                            && matches!(binary_name.as_str(), "java.util.Map" | "java.util.HashMap"),
                        // Preserve the List declaration graph for a checked
                        // Map value producer or read. The consumer must still
                        // prove its exact constructor or selected Map call.
                        (Expr::New { ty: JavaType::Named { name, .. }, args, .. },
                            OriginalJavaTypeSelection::Declared {
                                binary_name, module, origin: OriginalSelectedTypeOrigin::Class, ..
                            }) => module == "java.base" && binary_name == "java.util.List"
                                && matches!(name.as_str(), "ArrayList" | "java.util.ArrayList")
                                && args.is_empty() && crate::call_plan::new_expression_is_plain(initializer),
                        (Expr::Call { receiver: Some(_), name, args, .. },
                            OriginalJavaTypeSelection::Declared {
                                binary_name, module, origin: OriginalSelectedTypeOrigin::Class, ..
                            }) if module == "java.base" && binary_name == "java.util.List"
                                && matches!((name.as_str(), args.len()),
                                    ("get" | "remove", 1) | ("put" | "getOrDefault", 2)) => true,
                        // This remains only a local TYPE observation. The
                        // consumer owns the direct call result and complete
                        // identity-use proof before changing storage.
                        (Expr::Call { .. }, graph) =>
                            crate::native_collection_identity_local::is_stock_string_list(graph),
                        _ => false,
                    };
                    if !relevant {
                        continue;
                    }
                    result.locals.push(LocalTypeRow {
                        owner: owner_id.clone(),
                        member: id.clone(),
                        span: *original_span,
                        source_name: source_name.clone(),
                        graph: observation.selected().clone(),
                    });
                }
            }
        }
    }
    Ok(Some(result))
}

fn static_object_comparator_declaration(field: &crate::java_ir::FieldDecl) -> bool {
    field.modifiers.contains(&crate::java_ir::Modifier::Static)
        && field.modifiers.contains(&crate::java_ir::Modifier::Final)
        && matches!(&field.ty, JavaType::Named { name, args }
            if matches!(name.as_str(), "Comparator" | "java.util.Comparator")
                && matches!(args.as_slice(), [JavaType::Named { name, args }]
                    if matches!(name.as_str(), "Object" | "java.lang.Object") && args.is_empty()))
}

// Match the complete root structure before exposing any CLASS child. Changed
// Native Optional/TYPEVAR shapes decline; an erasure is never a bound graph.
fn mask(
    raw: &JavaType,
    current: &JavaType,
    graph: &OriginalJavaTypeSelection,
    source_targets: &BTreeMap<&str, Option<&crate::java_ir::SourceTypeNames>>,
) -> Option<OwnedClassTypeMask> {
    use OriginalJavaTypeSelection as G;
    let mut result = OwnedClassTypeMask {
        schema: current.clone(),
        class_name: None,
        class_module: None,
        source_target: None,
        children: Vec::new(),
    };
    match (raw, current, graph) {
        (
            JavaType::Named {
                name: raw_name,
                args: raw_args,
            },
            JavaType::Named { name, args },
            G::Declared {
                binary_name,
                module,
                origin,
                enclosing: None,
                arguments,
            },
        ) if raw_args.len() == args.len() && args.len() == arguments.len() => {
            match origin {
                OriginalSelectedTypeOrigin::Class => {
                    // This graph archives a binary, not a separately verified
                    // canonical spelling. Static nested CLASSes can have no
                    // enclosing instance while still using '$'; do not invent
                    // a Java canonical name or rewrite a literal '$' identifier.
                    if binary_name.contains('$') {
                        return None;
                    }
                    if name != raw_name && name != binary_name {
                        return None;
                    }
                    result.class_name = Some(binary_name.clone());
                    result.class_module = Some(module.clone());
                }
                OriginalSelectedTypeOrigin::Source => {
                    if name != raw_name {
                        return None;
                    }
                    result.source_target = source_targets
                        .get(binary_name.as_str())
                        .and_then(|entry| *entry)
                        .cloned();
                }
            }
            for (i, ((raw, current), graph)) in raw_args.iter().zip(args).zip(arguments).enumerate()
            {
                result.children.push((
                    TypeTransportStep::Argument(i),
                    mask(raw, current, graph, source_targets)?,
                ));
            }
        }
        (JavaType::String, JavaType::String, graph) if graph.is_jdk_string() => {}
        (JavaType::Named { args, .. }, JavaType::String, graph)
            if graph.is_jdk_string() && args.is_empty() => {}
        (JavaType::String, JavaType::Named { name, args }, graph)
            if graph.is_jdk_string() && name == "java.lang.String" && args.is_empty() =>
        {
            result.class_name = Some(name.clone());
        }
        (JavaType::Array(raw), JavaType::Array(current), G::Array(graph)) => {
            result.children.push((
                TypeTransportStep::Array,
                mask(raw, current, graph, source_targets)?,
            ))
        }
        (JavaType::Nullable(raw), JavaType::Nullable(current), graph) => result.children.push((
            TypeTransportStep::Nullable,
            mask(raw, current, graph, source_targets)?,
        )),
        (
            JavaType::Wildcard(Some(WildcardBound::Extends(raw))),
            JavaType::Wildcard(Some(WildcardBound::Extends(current))),
            G::Wildcard {
                upper: Some(graph),
                lower: None,
            },
        ) => result.children.push((
            TypeTransportStep::WildcardExtends,
            mask(raw, current, graph, source_targets)?,
        )),
        (
            JavaType::Wildcard(Some(WildcardBound::Super(raw))),
            JavaType::Wildcard(Some(WildcardBound::Super(current))),
            G::Wildcard {
                upper: None,
                lower: Some(graph),
            },
        ) => result.children.push((
            TypeTransportStep::WildcardSuper,
            mask(raw, current, graph, source_targets)?,
        )),
        (JavaType::Wildcard(None), JavaType::Wildcard(None), G::Wildcard { lower: None, .. }) => {}
        (JavaType::Named { args, .. }, _, G::TypeVariable { .. })
            if raw == current && args.is_empty() => {}
        (JavaType::Primitive(_), JavaType::Primitive(_), G::Primitive(_)) if raw == current => {}
        (JavaType::Void, JavaType::Void, G::Void) => {}
        _ => return None,
    }
    Some(result)
}
impl MemberTypeTransports {
    pub(super) fn seal(&mut self, namespace: &Program) {
        let owners = owners(namespace);
        let mut source_targets = BTreeMap::new();
        // The current consumer requires top-level SOURCE method returns.
        // Leave nested graphs and existing constructor receipts to their
        // respective lexical and CLASS authority.
        for owner in &namespace.types {
            if let Some(names) = &owner.source_names
                && names
                    .original_declaration
                    .as_ref()
                    .is_some_and(|id| id.matches_type_declaration(owner))
            {
                source_targets
                    .entry(names.binary.as_str())
                    .and_modify(|previous| *previous = None)
                    .or_insert(Some(names));
            }
        }
        for row in &mut self.rows {
            let matching_owners = owners
                .iter()
                .copied()
                .filter(|ty| {
                    ty.source_names
                        .as_ref()
                        .and_then(|n| n.original_declaration.as_ref())
                        == Some(&row.owner)
                })
                .collect::<Vec<_>>();
            let [owner] = matching_owners.as_slice() else {
                continue;
            };
            let members = owners
                .iter()
                .flat_map(|owner| &owner.members)
                .filter(|member| member_id(member) == Some(&row.member))
                .collect::<Vec<_>>();
            let [member] = members.as_slice() else {
                continue;
            };
            if !owner.members.iter().any(|candidate| candidate == *member) {
                continue;
            }
            if let Some(current) = slot(member, row.position) {
                row.sealed = if row.position == MemberTypePosition::MethodReturn {
                    mask(&row.declared, current, &row.graph, &source_targets)
                } else {
                    mask(&row.declared, current, &row.graph, &BTreeMap::new())
                };
            }
        }
    }
}
impl PreparedOriginalTypeUnits {
    pub(crate) fn member_type_transport_scope<'a>(
        &'a self,
        input: &'a Program,
    ) -> Option<PreparedMemberTypeTransportScope<'a>> {
        if input != &self.namespace
            || self.validate_owned_hierarchy_environment().is_err()
            || self._census.member_type_transports.is_none()
        {
            return None;
        }
        Some(PreparedMemberTypeTransportScope {
            prepared: self,
            input,
        })
    }
}
/// Freshness and exact namespace are checked once at entry; this immutable
/// lease grants no independent refresh after outside filesystem mutations.
pub(crate) struct PreparedMemberTypeTransportScope<'a> {
    prepared: &'a PreparedOriginalTypeUnits,
    input: &'a Program,
}
impl PreparedMemberTypeTransportScope<'_> {
    /// Original TYPE graph for a direct local declaration. The current body
    /// must independently pass the authenticated resolver replay.
    pub(crate) fn local_declaration_graph(
        &self,
        current: &PreparedConstructorBodyScope<'_>,
        owner: &TypeDecl,
        method: &MethodDecl,
        local: &Stmt,
    ) -> Option<&OriginalJavaTypeSelection> {
        if !current.contains_current_type(owner) {
            return None;
        }
        let owner_id = owner.source_names.as_ref()?.original_declaration.as_ref()?;
        let member = method.original_type_context.as_ref()?
            .named_declaration_at(method.span, "method_declaration")?;
        if !member.is_direct_method_of(owner_id)
            || !owner.members.iter().any(|entry| matches!(entry, Member::Method(candidate)
                if candidate == method))
            || !method.body.as_ref()?.statements.iter().any(|candidate| candidate == local)
        {
            return None;
        }
        let Stmt::VarDecl { original_span, source_name, .. } = local else { return None; };
        let mut rows = self.prepared._census.member_type_transports.as_ref()?.locals.iter()
            .filter(|row| row.owner == *owner_id && row.member == *member
                && row.span == *original_span && row.source_name == *source_name);
        let row = rows.next()?;
        rows.next().is_none().then_some(&row.graph)
    }

    pub(crate) fn member_type_transport(
        &self,
        owner: &TypeDecl,
        member: &Member,
        position: MemberTypePosition,
        current: &JavaType,
    ) -> Option<OwnedClassTypeMask> {
        let row = self.current_member_row(owner, member, position, current)?;
        let mask = row.sealed.as_ref()?;
        (&mask.schema == current).then(|| mask.clone())
    }

    /// Full declaration graph for specialized checked runtime contracts.
    /// Callers must certify the selected namespace and every binder they use.
    pub(crate) fn member_declaration_graph(
        &self,
        owner: &TypeDecl,
        member: &Member,
        position: MemberTypePosition,
        current: &JavaType,
    ) -> Option<&OriginalJavaTypeSelection> {
        self.current_member_row(owner, member, position, current).map(|row| &row.graph)
    }

    /// Read the original declaration graph from an independently checked
    /// replayed body image. The original slot remains the authority even if
    /// resolution canonicalized a type spelling in the current member.
    pub(crate) fn replayed_member_declaration_graph(
        &self,
        replay: &PreparedConstructorBodyScope<'_>,
        owner: &TypeDecl,
        member: &Member,
        position: MemberTypePosition,
    ) -> Option<&OriginalJavaTypeSelection> {
        if !replay.contains_current_type(owner)
            || !owner.members.iter().any(|candidate| candidate == member)
        {
            return None;
        }
        let owner_id = owner.source_names.as_ref()?.original_declaration.as_ref()?;
        let id = member_id(member)?;
        let original_owners = owners(self.input);
        let original_owner = original_owners.into_iter().find(|candidate| {
            candidate.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(owner_id)
        })?;
        let original = original_owner.members.iter().find(|candidate| member_id(candidate) == Some(id))?;
        self.member_declaration_graph(original_owner, original, position, slot(original, position)?)
    }

    fn current_member_row(
        &self,
        owner: &TypeDecl,
        member: &Member,
        position: MemberTypePosition,
        current: &JavaType,
    ) -> Option<&Row> {
        let input = self.input;
        let owner_id = owner.source_names.as_ref()?.original_declaration.as_ref()?;
        let id = member_id(member)?;
        let owners = owners(input);
        let matching = owners
            .iter()
            .copied()
            .filter(|candidate| {
                candidate
                    .source_names
                    .as_ref()
                    .and_then(|n| n.original_declaration.as_ref())
                    == Some(owner_id)
            })
            .collect::<Vec<_>>();
        let [actual] = matching.as_slice() else {
            return None;
        };
        if *actual != owner
            || !actual.members.iter().any(|candidate| candidate == member)
            || owners
                .iter()
                .flat_map(|owner| &owner.members)
                .filter(|m| member_id(m) == Some(id))
                .count()
                != 1
            || slot(member, position) != Some(current)
        {
            return None;
        }
        let mut rows = self
            .prepared
            ._census
            .member_type_transports
            .as_ref()?
            .rows
            .iter()
            .filter(|row| &row.owner == owner_id && &row.member == id && row.position == position);
        let row = rows.next()?;
        if rows.next().is_some() {
            return None;
        }
        Some(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_java_authority::{
        OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment,
    };
    use std::{path::PathBuf, sync::Arc};
    struct Case {
        root: PathBuf,
        program: Program,
        replay: PreparedOriginalTypeReplay,
    }
    impl Drop for Case {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
    fn owned(source: &str) -> Case {
        let root = std::env::temp_dir().join(format!(
            "member-type-transport-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("Probe.java");
        std::fs::write(&path, source).unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let environment = Arc::new(
            VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: std::env::var_os("JAVA_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
                source_files: vec![path.clone()],
                encoding: OriginalEncoding::Utf8,
                workspace: root.join("analysis"),
            })
            .unwrap(),
        );
        let context = environment
            .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
            .unwrap();
        let mut program = parsed.program.clone();
        let receipt = bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut program, source)],
            Some(OriginalTypeContextBinding {
                context: &context,
                units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
            }),
        )
        .unwrap();
        let replay = receipt
            .seal_prepared(&program, &[&program], PreparedNamespaceMerge::PrimaryInput)
            .unwrap();
        Case {
            root,
            program,
            replay,
        }
    }
    #[test]
    fn owned_class_member_transport_retains_exact_declared_graph_and_fresh_entry() {
        let source = "import java.nio.charset.*; abstract class Probe extends Charset {\n\
            Probe(java.lang.String n, java.lang.String[] a){super(n,a);}\n\
            CharsetEncoder coder(CharsetDecoder in){return null;}\n\
            java.util.List<java.nio.charset.Charset> nested(java.util.List<java.nio.charset.Charset> in){return in;}\n\
            java.util.Map.Entry<java.lang.String,java.lang.String> entry(){return null;}\n\
        }";
        let case = owned(source);
        assert!(
            case.replay
                ._census
                .member_type_transports
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .any(
                    |row| matches!(&row.graph, OriginalJavaTypeSelection::Declared {
                origin: OriginalSelectedTypeOrigin::Class, binary_name, ..
            } if binary_name == "java.util.Map$Entry")
                ),
            "actual nested CLASS graph must be retained"
        );
        let owner = &case.program.types[0];
        let scope = case
            .replay
            .member_type_transport_scope(&case.program)
            .unwrap();
        for member in &owner.members {
            match member {
                Member::Constructor(c) => {
                    for (i, p) in c.params.iter().enumerate() {
                        let mask = scope
                            .member_type_transport(
                                owner,
                                member,
                                MemberTypePosition::ConstructorParameter(i),
                                &p.ty,
                            )
                            .unwrap();
                        let atom = if i == 1 {
                            let JavaType::Array(element) = &p.ty else {
                                panic!("{:?}", p.ty)
                            };
                            let child = mask.child(TypeTransportStep::Array).unwrap();
                            assert_eq!(
                                child.preserves_name(element),
                                matches!(element.as_ref(), JavaType::Named { name, .. } if name == "java.lang.String")
                            );
                            continue;
                        } else {
                            &p.ty
                        };
                        assert_eq!(
                            mask.preserves_name(atom),
                            matches!(atom, JavaType::Named { name, .. } if name == "java.lang.String")
                        );
                    }
                }
                Member::Method(m) if m.name == "coder" => {
                    let result = scope
                        .member_type_transport(
                            owner,
                            member,
                            MemberTypePosition::MethodReturn,
                            &m.return_type,
                        )
                        .unwrap();
                    assert!(result.preserves_name(&m.return_type));
                    assert_eq!(
                        result.canonical_class_name(&m.return_type),
                        Some("java.nio.charset.CharsetEncoder")
                    );
                    let formal = scope
                        .member_type_transport(
                            owner,
                            member,
                            MemberTypePosition::MethodParameter(0),
                            &m.params[0].ty,
                        )
                        .unwrap();
                    assert!(formal.preserves_name(&m.params[0].ty));
                    assert_eq!(
                        formal.canonical_class_name(&m.params[0].ty),
                        Some("java.nio.charset.CharsetDecoder")
                    );
                    assert!(
                        scope
                            .member_type_transport(
                                owner,
                                member,
                                MemberTypePosition::MethodParameter(0),
                                &m.return_type
                            )
                            .is_none()
                    );
                }
                Member::Method(m) if m.name == "nested" => {
                    let result = scope
                        .member_type_transport(
                            owner,
                            member,
                            MemberTypePosition::MethodReturn,
                            &m.return_type,
                        )
                        .unwrap();
                    assert!(result.preserves_name(&m.return_type));
                    let JavaType::Named { args, .. } = &m.return_type else {
                        unreachable!()
                    };
                    assert!(
                        result
                            .child(TypeTransportStep::Argument(0))
                            .unwrap()
                            .preserves_name(&args[0])
                    );
                    assert!(result.child(TypeTransportStep::Array).is_none());
                }
                Member::Method(m) if m.name == "entry" => {
                    assert!(matches!(&m.return_type, JavaType::Named { name, .. }
                        if name == "java.util.Map.Entry"));
                    assert!(
                        scope
                            .member_type_transport(
                                owner,
                                member,
                                MemberTypePosition::MethodReturn,
                                &m.return_type
                            )
                            .is_none(),
                        "binary Map$Entry is not a canonical TYPE spelling"
                    );
                }
                _ => {}
            }
        }
        drop(scope);
        let mut changed = case.program.clone();
        changed.types[0].members.pop();
        assert!(case.replay.member_type_transport_scope(&changed).is_none());
        std::fs::write(
            case.root.join("Probe.java"),
            format!("{source}\n// stale\n"),
        )
        .unwrap();
        assert!(
            case.replay
                .member_type_transport_scope(&case.program)
                .is_none()
        );
    }
    #[test]
    fn source_canonical_looking_string_never_receives_class_name_transport() {
        let case = owned(
            "class java { static class lang { static class String {} } }\n\
            class Probe { java.lang.String echo(java.lang.String value){return value;} }",
        );
        assert!(
            case.replay
                ._census
                .member_type_transports
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .any(
                    |row| matches!(&row.graph, OriginalJavaTypeSelection::Declared {
                origin: OriginalSelectedTypeOrigin::Source, binary_name, ..
            } if binary_name == "java$lang$String")
                ),
            "actual SOURCE graph must be retained"
        );
        let owner = &case.program.types[1];
        let member = owner
            .members
            .iter()
            .find(|m| matches!(m, Member::Method(_)))
            .unwrap();
        let Member::Method(method) = member else {
            unreachable!()
        };
        let scope = case
            .replay
            .member_type_transport_scope(&case.program)
            .unwrap();
        for (position, ty) in [
            (MemberTypePosition::MethodReturn, &method.return_type),
            (MemberTypePosition::MethodParameter(0), &method.params[0].ty),
        ] {
            assert!(
                !scope
                    .member_type_transport(owner, member, position, ty)
                    .is_some_and(|mask| mask.preserves_name(ty)),
                "SOURCE graph is not CLASS: {ty:?}"
            );
        }
    }
}
