//! Selected SOURCE invocation views. These metadata receipts grant neither a
//! physical native ABI nor executable-method/body authority.
use crate::facts::{FactProvenance, FactSet};
use crate::java_ir::*;
use crate::original_java_authority::OriginalDeclarationId;
use crate::resolve::SourceSymbols;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Header {
    wire_name: String,
    names: SourceTypeNames,
    kind: TypeKind,
    parameters: Vec<String>,
    bounds: Vec<Option<JavaType>>,
    modifiers: Vec<Modifier>,
    extends: Option<String>,
    implements: Vec<String>,
}
impl Header {
    fn of(ty: &TypeDecl) -> Option<Self> {
        Some(Self {
            wire_name: ty.name.clone(),
            names: ty.source_names.clone()?,
            kind: ty.kind,
            parameters: ty.type_params.clone(),
            bounds: ty.type_param_bounds.clone(),
            modifiers: ty.modifiers.clone(),
            extends: ty.extends.clone(),
            implements: ty.implements.clone(),
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Method {
    owner: SourceTypeNames,
    original: OriginalDeclarationId,
    name: String,
    rust_name: Option<String>,
    parameters: Vec<Param>,
    result: JavaType,
    type_parameters: Vec<String>,
    bounds: Vec<Option<JavaType>>,
    throws: Vec<JavaType>,
    modifiers: Vec<Modifier>,
    has_body: bool,
}
impl Method {
    fn of(owner: &TypeDecl, method: &MethodDecl, symbols: &SourceSymbols) -> Option<Self> {
        let original = method
            .original_type_context
            .as_ref()?
            .named_declaration_at(method.span, "method_declaration")?
            .clone();
        let saved = symbols
            .prepared_original_type_replay()?
            .selected_original_method(&original)?;
        // Current signatures must still be the compiler-sealed preparation
        // products, not an unchanged source span on a substituted method.
        if saved.owner.source_names != owner.source_names
            || saved.method.name != method.name
            || saved.method.params.len() != method.params.len()
            || saved
                .method
                .params
                .iter()
                .zip(&method.params)
                .any(|(a, b)| {
                    a.source_name != b.source_name || a.ty != b.ty || a.is_varargs != b.is_varargs
                })
            || saved.method.return_type != method.return_type
            || saved.method.type_params != method.type_params
            || saved.method.type_param_bounds != method.type_param_bounds
            || saved.method.modifiers != method.modifiers
            || saved.method.throws != method.throws
            || saved.method.body.is_some() != method.body.is_some()
        {
            return None;
        }
        Self::snapshot(owner, method)
    }
    fn snapshot(owner: &TypeDecl, method: &MethodDecl) -> Option<Self> {
        let original = method
            .original_type_context
            .as_ref()?
            .named_declaration_at(method.span, "method_declaration")?
            .clone();
        Some(Self {
            owner: owner.source_names.clone()?,
            original,
            name: method.name.clone(),
            rust_name: method.rust_name.clone(),
            parameters: method.params.clone(),
            result: method.return_type.clone(),
            type_parameters: method.type_params.clone(),
            bounds: method.type_param_bounds.clone(),
            throws: method.throws.clone(),
            modifiers: method.modifiers.clone(),
            has_body: method.body.is_some(),
        })
    }
    fn matches(&self, owner: &TypeDecl, method: &MethodDecl) -> bool {
        owner.source_names.as_ref() == Some(&self.owner)
            && method
                .original_type_context
                .as_ref()
                .and_then(|index| index.named_declaration_at(method.span, "method_declaration"))
                == Some(&self.original)
            && method.name == self.name
            && method.rust_name == self.rust_name
            && method.params == self.parameters
            && method.return_type == self.result
            && method.type_params == self.type_parameters
            && method.type_param_bounds == self.bounds
            && method.throws == self.throws
            && method.modifiers == self.modifiers
            && method.body.is_some() == self.has_body
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Dispatch {
    Default,
    SourceMember,
    Unproved,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Selected {
    namespace: (Option<String>, Vec<ImportDecl>),
    all_headers: Vec<Header>,
    overrides: Vec<Method>,
    census: Vec<SourceTypeNames>,
    root: SourceTypeNames,
    chain: Vec<Header>,
    native: JavaType,
    contract: Method,
    implementation: Option<Method>,
    declaration_call: ResolvedCall,
    before: Dispatch,
    after: Dispatch,
}
fn types(program: &Program) -> Vec<&TypeDecl> {
    fn visit<'a>(items: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
        for ty in items {
            out.push(ty);
            for member in &ty.members {
                if let Member::Type(child) = member {
                    visit(std::slice::from_ref(child), out);
                }
            }
        }
    }
    let mut out = Vec::new();
    visit(&program.types, &mut out);
    out
}
fn census(program: &Program) -> Vec<SourceTypeNames> {
    types(program)
        .into_iter()
        .filter_map(|ty| ty.source_names.clone())
        .collect()
}
fn type_backend(name: &str, facts: &FactSet) -> bool {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    !facts
        .external_crate_constructor_mapping_facts
        .iter()
        .any(|row| {
            crate::facts::external_type_name_matches(&row.type_name, name)
                && facts
                    .external_crate_constructor_mapping_for(name, row.arg_count)
                    .is_some_and(|selected| {
                        matches!(
                            selected.provenance,
                            FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack
                        )
                    })
        })
        && !crate::native_jdk_string::replacement_backend_selected(name, &effective)
        && !facts.hierarchy_overrides.iter().any(|row| {
            matches!(
                row.provenance,
                FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack
            ) && crate::facts::external_type_name_matches(&row.type_name, name)
        })
        && !facts.type_capability_overrides.iter().any(|row| {
            matches!(
                row.provenance,
                FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack
            ) && crate::facts::external_type_name_matches(&row.type_name, name)
        })
}
fn method_backend(method: &Method, facts: &FactSet) -> bool {
    let replacement = |p| {
        matches!(
            p,
            FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack
        )
    };
    let owner = &method.owner.canonical;
    let name = method.original.original_name();
    let args = method
        .parameters
        .iter()
        .map(|p| p.ty.clone())
        .collect::<Vec<_>>();
    !facts
        .facade_abi_for_external_call(owner, name, args.len(), &args)
        .is_some_and(|row| replacement(row.provenance))
        && !facts
            .external_rust_result_for_receiver(Some(owner), name, Some(args.len()))
            .is_some_and(|row| replacement(row.provenance))
        && !facts
            .external_rust_return_type_for_receiver(Some(owner), name, Some(args.len()))
            .is_some_and(|row| replacement(row.provenance))
        && !facts
            .external_crate_api_mapping_for_receiver(owner, name, Some(args.len()))
            .is_some_and(|row| replacement(row.provenance))
}
/// Exact default native generic descriptor, independently of SOURCE selection.
pub(crate) fn native_type(ty: &JavaType, scope: &[String], facts: &FactSet) -> Option<JavaType> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return None;
    };
    if scope
        .iter()
        .any(|p| p == name || p == name.split('.').next().unwrap_or(name))
    {
        return None;
    }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
    let key = crate::stdlib::native_functional_owner(&canonical);
    if key.contains('.') {
        return None;
    }
    let sam = effective.native_functional_carrier(ty)?;
    let qualified = if key == "Comparator" {
        "java.util.Comparator".into()
    } else if matches!(key, "Iterable" | "Runnable" | "Comparable") {
        format!("java.lang.{key}")
    } else {
        format!("java.util.function.{key}")
    };
    for owner in [name.as_str(), key, qualified.as_str()] {
        if !effective.allows_platform_hierarchy_fallback(owner)
            || !type_backend(owner, facts)
            || !crate::native_operation_backend::default_member(
                owner,
                sam.method(),
                sam.inputs().len(),
                &sam.input_types(args)?,
                facts,
            )
        {
            return None;
        }
    }
    let arity = sam
        .inputs()
        .iter()
        .copied()
        .chain(sam.returns())
        .filter_map(|role| role.type_argument_index())
        .max()
        .map_or(0, |i| i + 1);
    if args.len() != arity {
        return None;
    }
    Some(JavaType::Named {
        name: key.into(),
        args: args.clone(),
    })
}
fn saved_type<'a>(symbols: &'a SourceSymbols, names: &SourceTypeNames) -> Option<&'a TypeDecl> {
    let saved = symbols.prepared_original_type_replay()?;
    let mut matches = saved
        .units()
        .iter()
        .flat_map(types)
        .filter(|ty| ty.source_names.as_ref() == Some(names));
    let ty = matches.next()?;
    matches.next().is_none().then_some(ty)
}
fn selected_owner<'a>(
    program: &'a Program,
    name: &str,
    symbols: &SourceSymbols,
) -> Option<&'a TypeDecl> {
    let lease = symbols.current_prepared_source_aliases(program)?;
    let selected = lease.aliases_for(program)?.get(name)?.as_ref()?;
    let mut found = types(program).into_iter().filter(|ty| ty.name == *selected);
    let ty = found.next()?;
    found.next().is_none().then_some(ty)
}
enum SamTerminal<'a> {
    AbstractInterface(&'a TypeDecl),
    DirectNativeClass,
}
fn header_chain<'a>(
    owner: &'a TypeDecl,
    program: &'a Program,
    symbols: &SourceSymbols,
    facts: &FactSet,
    chain: &mut Vec<Header>,
) -> Option<(JavaType, SamTerminal<'a>)> {
    use crate::instantiated_native_ancestry::BoundOwner;
    let header = Header::of(owner)?;
    if chain.iter().any(|old| old.names == header.names)
        || !owner.type_params.is_empty()
        || !type_backend(&header.names.canonical, facts)
        || !type_backend(&owner.name, facts)
    {
        return None;
    }
    let saved = saved_type(symbols, &header.names)?;
    // Preparation can retain short SOURCE aliases; original selected parent
    // identity below binds them. Counts/kind/parameters remain immutable.
    if saved.kind != owner.kind
        || saved.type_params != owner.type_params
        || saved.type_param_bounds != owner.type_param_bounds
        || saved.modifiers != owner.modifiers
    {
        return None;
    }
    let current = owner
        .extends
        .iter()
        .chain(&owner.implements)
        .collect::<Vec<_>>();
    let saved_parents = saved
        .extends
        .iter()
        .chain(&saved.implements)
        .collect::<Vec<_>>();
    if current.len() != saved_parents.len() || current.len() != 1 {
        return None;
    }
    let bound = symbols
        .prepared_original_type_replay()?
        .original_parent_declaration_owner(&header.names, 0, current.len())?;
    let current_parent = crate::parser::parse_hierarchy_type(current[0]);
    let saved_parent = crate::parser::parse_hierarchy_type(saved_parents[0]);
    chain.push(header);
    match bound {
        BoundOwner::Source(parent) => {
            let JavaType::Named { name, args } = crate::types::without_nullable(&current_parent)
            else {
                return None;
            };
            let JavaType::Named {
                args: saved_args, ..
            } = crate::types::without_nullable(&saved_parent)
            else {
                return None;
            };
            if !args.is_empty() || args != saved_args {
                return None;
            }
            let next = selected_owner(program, name, symbols)?;
            if next.source_names.as_ref()?.canonical != *parent {
                return None;
            }
            header_chain(next, program, symbols, facts, chain)
        }
        BoundOwner::External(parent) => {
            if !parent.contains('.') {
                return None;
            }
            let JavaType::Named { args, .. } = crate::types::without_nullable(&current_parent)
            else {
                return None;
            };
            let JavaType::Named {
                args: saved_args, ..
            } = crate::types::without_nullable(&saved_parent)
            else {
                return None;
            };
            if args != saved_args {
                return None;
            }
            let written_selected = JavaType::Named {
                name: parent.clone(),
                args: saved_args.clone(),
            };
            let native = native_type(&written_selected, &[], facts)?;
            if native_type(&current_parent, &[], facts)? != native {
                return None;
            }
            let terminal = match owner.kind {
                TypeKind::Interface => SamTerminal::AbstractInterface(owner),
                TypeKind::Class if owner.extends.is_none() && owner.implements.len() == 1 => SamTerminal::DirectNativeClass,
                _ => return None,
            };
            Some((native, terminal))
        }
        _ => None,
    }
}
fn source_reaches(
    owner: &TypeDecl,
    target: &SourceTypeNames,
    program: &Program,
    symbols: &SourceSymbols,
    seen: &mut Vec<SourceTypeNames>,
) -> Option<bool> {
    use crate::instantiated_native_ancestry::BoundOwner;
    let names = owner.source_names.as_ref()?;
    if owner.kind == TypeKind::Interface
        && types(program)
            .iter()
            .any(|ty| ty.source_names.as_ref() == Some(target) && ty.kind == TypeKind::Class)
    {
        return Some(false);
    }
    if names == target {
        return Some(true);
    }
    if seen.contains(names) {
        return None;
    }
    seen.push(names.clone());
    let saved = saved_type(symbols, names)?;
    let count = owner.extends.iter().chain(&owner.implements).count();
    if saved.extends.iter().chain(&saved.implements).count() != count {
        return None;
    }
    let current_parents = owner
        .extends
        .iter()
        .chain(&owner.implements)
        .map(|p| crate::parser::parse_hierarchy_type(p))
        .collect::<Vec<_>>();
    let saved_parents = saved
        .extends
        .iter()
        .chain(&saved.implements)
        .map(|p| crate::parser::parse_hierarchy_type(p))
        .collect::<Vec<_>>();
    if saved.kind != owner.kind
        || saved.type_params != owner.type_params
        || saved.type_param_bounds != owner.type_param_bounds
    {
        return None;
    }
    for index in 0..count {
        let bound = symbols
            .prepared_original_type_replay()?
            .original_parent_declaration_owner(names, index, count)?;
        let (
            JavaType::Named {
                name: current,
                args,
            },
            JavaType::Named { args: old_args, .. },
        ) = (&current_parents[index], &saved_parents[index])
        else {
            return None;
        };
        if args != old_args {
            return None;
        }
        match bound {
            BoundOwner::Source(expected)
                if selected_owner(program, current, symbols)
                    .and_then(|ty| ty.source_names.as_ref())
                    .is_none_or(|names| &names.canonical != expected) =>
            {
                return None;
            }
            BoundOwner::External(expected)
                if current != expected
                    && current != expected.rsplit('.').next().unwrap_or(expected) =>
            {
                return None;
            }
            _ => {}
        }
        match bound {
            BoundOwner::Source(parent) => {
                let next = types(program).into_iter().find(|ty| {
                    ty.source_names
                        .as_ref()
                        .is_some_and(|n| &n.canonical == parent)
                })?;
                if source_reaches(next, target, program, symbols, seen)? {
                    return Some(true);
                }
            }
            BoundOwner::External(parent) if parent == "java.lang.Object" => {}
            BoundOwner::External(parent)
                if crate::stdlib::native_functional_runtime_parent_names(parent).is_some() => {}
            _ => return None,
        }
    }
    seen.pop();
    Some(false)
}

fn override_inventory(program: &Program) -> Option<Vec<Method>> {
    let mut out = Vec::new();
    for owner in types(program) {
        for member in &owner.members {
            if let Member::Method(method) = member {
                let original = method.original_type_context.as_ref().and_then(|index| {
                    index.named_declaration_at(method.span, "method_declaration")
                });
                if original.is_none()
                    && matches!(method.name.as_str(), "compose" | "andThen" | "and_then")
                {
                    return None;
                }
                if original.is_some_and(|id| matches!(id.original_name(), "compose" | "andThen")) {
                    out.push(Method::snapshot(owner, method)?);
                }
            }
        }
    }
    Some(out)
}
fn declaration_signature(mut method: Method) -> Method {
    method.rust_name = None;
    for parameter in &mut method.parameters {
        parameter.binding = None;
        parameter.name = parameter.source_name.clone();
    }
    method
}
impl Selected {
    pub(crate) fn select(
        ty: &JavaType,
        program: &Program,
        symbols: &SourceSymbols,
        facts: &FactSet,
        scope: &[String],
    ) -> Option<Self> {
        let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
            return None;
        };
        if !args.is_empty() || scope.iter().any(|p| p == name) {
            return None;
        }
        let root = selected_owner(program, name, symbols)?;
        let mut chain = Vec::new();
        let (native, terminal) = header_chain(root, program, symbols, facts, &mut chain)?;
        let sam = crate::effective_facts::EffectiveFacts::new(facts)
            .native_functional_carrier(&native)?;
        let JavaType::Named { args, .. } = &native else {
            return None;
        };
        let (contract, declaration_call, implementation) = match terminal {
            SamTerminal::AbstractInterface(interface) => {
                let method = crate::source_callbacks::declared_single_abstract_method(interface)?;
                let contract = Method::of(interface, method, symbols)?;
                if !contract.type_parameters.is_empty() || contract.has_body || !method_backend(&contract, facts) { return None; }
                let call = symbols.source_functional_interface_call(&JavaType::Named { name: interface.name.clone(), args: Vec::new() })?;
                if call.rust_name != crate::java_signature::source_method_rust_name(method) { return None; }
                let implementation = if root.kind == TypeKind::Class {
                    let (owner, implementation) = crate::representation_lowering::selected_interface_implementation_with_facts(root, method, program, facts)?;
                    let selected = Method::of(owner, implementation, symbols)?;
                    if !selected.type_parameters.is_empty() || !selected.has_body || !method_backend(&selected, facts) { return None; }
                    Some(selected)
                } else { None };
                (contract, call, implementation)
            }
            SamTerminal::DirectNativeClass => {
                if root.kind != TypeKind::Class || root.modifiers.contains(&Modifier::Abstract) { return None; }
                // Ask the existing SOURCE overload/hierarchy selector about a
                // bound receiver of the actual root class, not the ancestry
                // terminal. An inherited implementation keeps its REAL owner.
                let mut call = crate::resolve::resolve_source_method_reference_with_input_types(
                    "this", sam.method(), &sam.input_types(args)?, &root.name,
                    symbols, &crate::types::TypeEnv::default(), facts,
                )?;
                if call.kind != CallKind::Instance || !call.invocation_is_consistent() || !call.type_args.is_empty() { return None; }
                let owner = selected_owner(program, &call.declaring_type, symbols)?;
                let mut methods = owner.members.iter().filter_map(|member| match member {
                    Member::Method(method) if crate::java_signature::source_method_rust_name(method) == call.rust_name => Some(method),
                    _ => None,
                });
                let method = methods.next()?;
                if methods.next().is_some() || method.name != sam.method()
                    || !method.modifiers.contains(&Modifier::Public)
                    || method.modifiers.contains(&Modifier::Static)
                    || method.modifiers.contains(&Modifier::Abstract)
                    || method.params.iter().any(|parameter| parameter.is_varargs)
                { return None; }
                let contract = Method::of(owner, method, symbols)?;
                if !contract.has_body || !contract.type_parameters.is_empty() || !method_backend(&contract, facts) { return None; }
                // Retain declaration/descriptor metadata only. A method-reference
                // applicability query is not an invocation in the Java body.
                call.invocation = None;
                call.arg_coercions.clear();
                (contract.clone(), call, Some(contract))
            }
        };
        if contract.original.original_name() != sam.method()
            || sam.input_types(args)?
                != contract
                    .parameters
                    .iter()
                    .map(|p| p.ty.clone())
                    .collect::<Vec<_>>()
            || sam.return_type(args)? != contract.result
        {
            return None;
        }
        if declaration_call.arg_target_types
                != contract
                    .parameters
                    .iter()
                    .map(|p| p.ty.clone())
                    .collect::<Vec<_>>()
            || declaration_call.return_type != contract.result
        {
            return None;
        }
        let overrides = override_inventory(program)?;
        let sealed_overrides = symbols
            .prepared_original_type_replay()?
            .units()
            .iter()
            .map(override_inventory)
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        if overrides
            .iter()
            .cloned()
            .map(declaration_signature)
            .collect::<Vec<_>>()
            != sealed_overrides
                .into_iter()
                .map(declaration_signature)
                .collect::<Vec<_>>()
        {
            return None;
        }
        let all_headers = types(program)
            .into_iter()
            .map(Header::of)
            .collect::<Option<Vec<_>>>()?;
        let mut out = Self {
            namespace: (program.package.clone(), program.imports.clone()),
            all_headers,
            overrides,
            census: census(program),
            root: root.source_names.clone()?,
            chain,
            native,
            contract,
            implementation,
            declaration_call,
            before: Dispatch::Default,
            after: Dispatch::Default,
        };
        // SOURCE overrides must not be replaced by a native default. Scan the
        // finite compiled declaration closure conservatively for both names.
        for ty in types(program) {
            match source_reaches(ty, &out.root, program, symbols, &mut Vec::new()) {
                Some(false) => continue,
                None => {
                    out.before = Dispatch::Unproved;
                    out.after = Dispatch::Unproved;
                    continue;
                }
                Some(true) => {}
            }
            if ty.kind == TypeKind::Class && ty.extends.is_some() {
                use crate::instantiated_native_ancestry::BoundOwner;
                let count = ty.extends.iter().chain(&ty.implements).count();
                let object = matches!(symbols.prepared_original_type_replay()?.original_parent_declaration_owner(
                    ty.source_names.as_ref()?,0,count),Some(BoundOwner::External(name))if name=="java.lang.Object");
                if !object {
                    out.before = Dispatch::Unproved;
                    out.after = Dispatch::Unproved;
                }
            }
            for member in &ty.members {
                if let Member::Method(method) = member {
                    if method.modifiers.contains(&Modifier::Static) || method.params.len() != 1 {
                        continue;
                    }
                    let Some(id) = method.original_type_context.as_ref().and_then(|index| {
                        index.named_declaration_at(method.span, "method_declaration")
                    }) else {
                        out.before = Dispatch::Unproved;
                        out.after = Dispatch::Unproved;
                        continue;
                    };
                    match id.original_name() {
                        "compose" => out.before = Dispatch::SourceMember,
                        "andThen" => out.after = Dispatch::SourceMember,
                        _ => {}
                    }
                }
            }
        }
        Some(out)
    }
    pub(crate) fn native_type(&self) -> &JavaType {
        &self.native
    }
    pub(crate) fn declaring_parent_type(&self, operation: &str) -> Option<JavaType> {
        crate::stdlib::NativeGenericCompositionContract::for_call(&self.native, operation, 1)?;
        Some(
            crate::stdlib::native_functional_parent_type(&self.native)
                .unwrap_or_else(|| self.native.clone()),
        )
    }
    /// SOURCE declaration metadata from the existing symbol selector, not a
    /// fabricated actual invocation or overload-applicability certificate.
    pub(crate) fn contract_call(&self) -> &ResolvedCall {
        &self.declaration_call
    }
    pub(crate) fn dispatch(&self, operation: &str) -> Dispatch {
        match operation {
            "compose" => self.before.clone(),
            "andThen" | "and_then" => self.after.clone(),
            _ => Dispatch::Unproved,
        }
    }
    pub(crate) fn wire_owner(&self) -> &str {
        &self.chain[0].wire_name
    }
    pub(crate) fn owner(&self) -> &SourceTypeNames {
        &self.root
    }
    pub(crate) fn input_node(
        &self,
        index: usize,
    ) -> Option<crate::signature::SignatureDependencyNode> {
        Some(crate::signature::SignatureDependencyNode::MethodParam {
            method: crate::signature::MethodKey::resolved_call(&self.declaration_call),
            name: self.contract.parameters.get(index)?.name.clone(),
            index,
        })
    }
    pub(crate) fn result_node(&self) -> crate::signature::SignatureDependencyNode {
        crate::signature::SignatureDependencyNode::MethodReturn {
            method: crate::signature::MethodKey::resolved_call(&self.declaration_call),
        }
    }

    pub(crate) fn matches_current(&self, program: &Program, facts: &FactSet) -> bool {
        if !self.matches_backend(facts)
            || self.namespace != (program.package.clone(), program.imports.clone())
            || self.census != census(program)
            || types(program)
                .into_iter()
                .map(Header::of)
                .collect::<Option<Vec<_>>>()
                .as_ref()
                != Some(&self.all_headers)
            || override_inventory(program).as_ref() != Some(&self.overrides)
        {
            return false;
        }
        let all = types(program);
        if self.chain.iter().any(|header| {
            all.iter()
                .filter(|ty| ty.source_names.as_ref() == Some(&header.names))
                .count()
                != 1
                || all
                    .iter()
                    .find(|ty| ty.source_names.as_ref() == Some(&header.names))
                    .and_then(|ty| Header::of(ty))
                    .as_ref()
                    != Some(header)
        }) {
            return false;
        }
        for selected in std::iter::once(&self.contract).chain(self.implementation.as_ref()) {
            if !all.iter().any(|owner| {
                    owner.members.iter().any(|member|
                matches!(member,Member::Method(method)if selected.matches(owner,method)))
                })
            {
                return false;
            }
        }
        true
    }

    /// Backend veto replay only. This does not establish a current namespace,
    /// declaration census, original signature or executable body on its own.
    pub(crate) fn matches_backend(&self, facts: &FactSet) -> bool {
        self.chain.iter().all(|header| type_backend(&header.names.canonical, facts)
            && type_backend(&header.wire_name, facts))
            && std::iter::once(&self.contract).chain(self.implementation.as_ref())
                .all(|method| method_backend(method, facts))
            && native_type(&self.native, &[], facts).as_ref() == Some(&self.native)
    }
}

#[cfg(test)]
#[path = "source_native_sam_view_contracts.rs"]
pub(crate) mod contracts;

/// Test-only refusal localization. Never used as selection or emission authority.
#[cfg(test)]
pub(crate) fn explain_selection(
    ty: &JavaType,
    program: &Program,
    symbols: &SourceSymbols,
    facts: &FactSet,
    scope: &[String],
) -> String {
    let mut report = String::new();
    macro_rules! stage {
        ($name:expr,$value:expr) => {{
            let value = $value;
            report.push_str(&format!("{}={}\n", $name, value.is_some()));
            let Some(value) = value else {
                return report;
            };
            value
        }};
    }
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return format!("non_named={ty:?}");
    };
    report.push_str(&format!(
        "type={ty:?} scope={scope:?} args={}\n",
        args.len()
    ));
    if !args.is_empty() || scope.iter().any(|binder| binder == name) {
        return report;
    }
    if let Err(reason) = symbols.current_prepared_source_aliases_diagnostic(program) {
        report.push_str(&format!("prepared_alias_refusal={reason:?}\n"));
    }
    let root = stage!("selected_owner", selected_owner(program, name, symbols));
    report.push_str(&format!("root={} kind={:?}\n", root.name, root.kind));
    if let Some(names) = &root.source_names {
        let saved = saved_type(symbols, names);
        report.push_str(&format!(
            "header={:?} saved_header={:?} root_backend={} canonical_backend={} replay={}\n",
            Header::of(root),
            saved.and_then(Header::of),
            type_backend(&root.name, facts),
            type_backend(&names.canonical, facts),
            symbols.prepared_original_type_replay().is_some()
        ));
    }
    let mut chain = Vec::new();
    let (native, terminal) = stage!(
        "header_chain",
        header_chain(root, program, symbols, facts, &mut chain)
    );
    let interface = match terminal {
        SamTerminal::AbstractInterface(interface) => interface,
        SamTerminal::DirectNativeClass => {
            report.push_str(&format!("native={native:?} direct_class_terminal=true chain={chain:?}\n"));
            report.push_str(&format!("complete_selection={}\n", Selected::select(ty,program,symbols,facts,scope).is_some()));
            return report;
        }
    };
    report.push_str(&format!(
        "native={native:?} interface={} chain={chain:?}\n",
        interface.name
    ));
    let method = stage!(
        "declared_sam",
        crate::source_callbacks::declared_single_abstract_method(interface)
    );
    let contract = stage!(
        "method_original_replay",
        Method::of(interface, method, symbols)
    );
    report.push_str(&format!(
        "contract={contract:?} method_backend={}\n",
        method_backend(&contract, facts)
    ));
    if !contract.type_parameters.is_empty()
        || contract.has_body
        || !method_backend(&contract, facts)
    {
        return report;
    }
    let sam = stage!(
        "native_sam",
        crate::effective_facts::EffectiveFacts::new(facts).native_functional_carrier(&native)
    );
    let JavaType::Named { args, .. } = &native else {
        return report;
    };
    report.push_str(&format!("contract_name={} sam_name={} expected_inputs={:?} actual_inputs={:?} expected_result={:?} actual_result={:?}\n",
        contract.original.original_name(),sam.method(),sam.input_types(args),contract.parameters.iter().map(|p|&p.ty).collect::<Vec<_>>(),sam.return_type(args),contract.result));
    let call = stage!(
        "source_functional_call",
        symbols.source_functional_interface_call(&JavaType::Named {
            name: interface.name.clone(),
            args: vec![]
        })
    );
    report.push_str(&format!(
        "call={call:?} expected_rust_name={}\n",
        crate::java_signature::source_method_rust_name(method)
    ));
    if root.kind == TypeKind::Class {
        let (owner, implementation) = stage!(
            "selected_implementation",
            crate::representation_lowering::selected_interface_implementation_with_facts(
                root, method, program, facts
            )
        );
        let implementation = stage!(
            "implementation_replay",
            Method::of(owner, implementation, symbols)
        );
        report.push_str(&format!(
            "implementation={implementation:?} backend={}\n",
            method_backend(&implementation, facts)
        ));
    }
    let overrides = stage!("current_overrides", override_inventory(program));
    let replay = stage!("prepared_replay", symbols.prepared_original_type_replay());
    let saved = stage!(
        "saved_overrides",
        replay
            .units()
            .iter()
            .map(override_inventory)
            .collect::<Option<Vec<_>>>()
    );
    report.push_str(&format!("current_overrides={:?}\nsaved_overrides={:?}\nall_headers_complete={}\nfinal_selected={}\n",
        overrides.into_iter().map(declaration_signature).collect::<Vec<_>>(),
        saved.into_iter().flatten().map(declaration_signature).collect::<Vec<_>>(),
        types(program).into_iter().all(|owner|Header::of(owner).is_some()),Selected::select(ty,program,symbols,facts,scope).is_some()));
    report
}
