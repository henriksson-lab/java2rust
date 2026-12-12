//! Declaration contracts for a typed producer viewed through an existential
//! source interface. Storage/null/result qualifiers are supplied by the solved
//! method signature; this index only identifies the Java binder roles.
use crate::java_ir::{JavaType, Member, MethodDecl, Modifier, Program, TypeDecl, TypeKind};

/// These virtual defaults have one unchanged ABI on typed and erased views.
/// Adapters must still delegate them: re-running a default body would lose an
/// override on the original implementing object.
pub(crate) fn independent_default_methods(interface: &TypeDecl) -> Option<Vec<&MethodDecl>> {
    let mut methods = Vec::new();
    for member in &interface.members {
        let Member::Method(method) = member else { continue; };
        if method.body.is_none() || method.modifiers.contains(&Modifier::Static) { continue; }
        if method.modifiers.contains(&Modifier::Private) || !method.type_params.is_empty()
            || interface.type_params.iter().any(|binder| {
                crate::item_assembly::java_type_contains_type_param(&method.return_type, binder)
                    || method.params.iter().any(|param|
                        crate::item_assembly::java_type_contains_type_param(&param.ty, binder))
            })
        {
            return None;
        }
        methods.push(method);
    }
    Some(methods)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProducerErasureContract {
    pub method_name: String,
    pub rust_method_name: String,
    pub result_parameter: usize,
    pub effect_parameters: Vec<usize>,
    pub parameter_types: Vec<JavaType>,
    pub throws: Vec<JavaType>,
}

/// Declaration role proof captured only after the prepared SOURCE alias lease
/// selects this exact current declaration. It grants no storage/copy/call ABI.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceProducerDeclaration {
    owner: crate::original_java_authority::OriginalDeclarationId,
    sam: crate::original_java_authority::OriginalDeclarationId,
    declaration: TypeDecl,
    roles: ProducerErasureContract,
    parent: Option<TypeDecl>,
}
impl SourceProducerDeclaration {
    pub(crate) fn capture(program: &Program, interface: &TypeDecl) -> Option<Self> {
        let roles = producer_contract(program, interface)?;
        Self::from_roles(interface, roles, None)
    }

    pub(crate) fn capture_forwarded(
        program: &Program, interface: &TypeDecl, parent: &Self,
    ) -> Option<Self> {
        let roles = declared_producer_contract(program, interface)?;
        let original_parent = parent.declaration();
        // The entire instance surface is this one abstract method. Both
        // declarations preserve the same argument and checked result ABI.
        if parent.parent.is_some()
            || interface.type_params.len() != 1 || original_parent.type_params.len() != 1
            || !independent_default_methods(interface)?.is_empty()
            || !independent_default_methods(original_parent)?.is_empty()
            || roles != parent.roles
        {
            return None;
        }
        Self::from_roles(interface, roles, Some(original_parent.clone()))
    }

    fn from_roles(
        interface: &TypeDecl, roles: ProducerErasureContract, parent: Option<TypeDecl>,
    ) -> Option<Self> {
        let owner = interface.source_names.as_ref()?.original_declaration.as_ref()?.clone();
        if !owner.matches_type_declaration(interface) { return None; }
        let method = crate::source_callbacks::declared_single_abstract_method(interface)?;
        let sam = method.original_type_context.as_ref()?
            .named_declaration_at(method.span, "method_declaration")?.clone();
        Some(Self { owner, sam, declaration: interface.clone(), roles, parent })
    }
    pub(crate) fn roles(&self) -> &ProducerErasureContract { &self.roles }
    pub(crate) fn declaration(&self) -> &TypeDecl { &self.declaration }
    pub(crate) fn parent(&self) -> Option<&TypeDecl> { self.parent.as_ref() }
    pub(crate) fn has_default_method_backend(&self, facts: &crate::facts::FactSet) -> bool {
        !source_method_backend_replaced(&self.declaration.name, self.method(), facts)
    }
    pub(crate) fn original_owner(&self) -> &crate::original_java_authority::OriginalDeclarationId { &self.owner }
    pub(crate) fn original_sam(&self) -> &crate::original_java_authority::OriginalDeclarationId { &self.sam }
    pub(crate) fn method(&self) -> &MethodDecl {
        crate::source_callbacks::declared_single_abstract_method(&self.declaration)
            .expect("captured producer has one selected SAM")
    }
    pub(crate) fn matches_method(&self, method: &MethodDecl) -> bool {
        self.method() == method && method.original_type_context.as_ref()
            .and_then(|context| context.named_declaration_at(method.span, "method_declaration")) == Some(&self.sam)
    }
    pub(crate) fn result_ordinal(&self) -> usize { self.roles.result_parameter }
    pub(crate) fn effect_ordinals(&self) -> &[usize] { &self.roles.effect_parameters }

    pub(crate) fn matches_current(&self, interface: &TypeDecl) -> bool {
        self.declaration == *interface
            && interface.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) == Some(&self.owner)
            && crate::source_callbacks::declared_single_abstract_method(interface)
                .and_then(|method| method.original_type_context.as_ref()?
                    .named_declaration_at(method.span, "method_declaration")) == Some(&self.sam)
    }
}

/// The selected invocation result carrier, not a field in the callback object.
/// A complete explicit instantiation is required by this first projection.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceProducerResultHeader {
    declaration: SourceProducerDeclaration,
    root: JavaType,
    scope: Vec<String>,
}

/// Immutable selected declaration identity, separate from the mutable inventory
/// endpoint. Equal return types never select another overload or owner.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SelectedProducerResult {
    owner: TypeDecl,
    method: MethodDecl,
}
pub(crate) fn source_method_backend_replaced(owner:&str,method:&MethodDecl,facts:&crate::facts::FactSet)->bool {
    use crate::facts::FactProvenance;
    let replacement=|provenance|matches!(provenance,FactProvenance::UserOverride|FactProvenance::ExternalLibraryPack);
    let args=method.params.iter().map(|param|param.ty.clone()).collect::<Vec<_>>();
    facts.facade_abi_for_external_call(owner,&method.name,args.len(),&args).is_some_and(|fact|replacement(fact.provenance))
        || facts.external_rust_result_for_receiver(Some(owner),&method.name,Some(args.len())).is_some_and(|fact|replacement(fact.provenance))
        || facts.external_rust_return_type_for_receiver(Some(owner),&method.name,Some(args.len())).is_some_and(|fact|replacement(fact.provenance))
        || facts.external_crate_api_mapping_for_receiver(owner,&method.name,Some(args.len())).is_some_and(|fact|replacement(fact.provenance))
}
impl SelectedProducerResult {
    pub(crate) fn capture(owner:&TypeDecl,method:&MethodDecl,program:&Program,
        facts:&crate::facts::FactSet,reps:&crate::representation::RepresentationPlan,
    )->Option<Self>{
        if method.body.is_none() || !owner.type_params.is_empty() || !method.type_params.is_empty()
            || source_method_backend_replaced(&owner.name,method,facts)
            || reps.current_source_owner_in_program(&owner.name,facts,program)!=Some(owner.name.as_str())
            || !owner.members.iter().any(|member|matches!(member,Member::Method(actual)if actual==method))
            || method.original_type_context.as_ref()?.named_declaration_at(method.span,"method_declaration").is_none()
        {return None;}
        Some(Self{owner:owner.clone(),method:method.clone()})
    }
    pub(crate) fn key(&self)->crate::signature::MethodKey{crate::signature::MethodKey::source_method(&self.owner,&self.method)}
    pub(crate) fn return_type(&self)->&JavaType{&self.method.return_type}
    pub(crate) fn current(&self,facts:&crate::facts::FactSet,reps:&crate::representation::RepresentationPlan)->bool{
        reps.matches_current_source_identity(&self.owner,facts)
            && !source_method_backend_replaced(&self.owner.name,&self.method,facts)
    }
}
impl SourceProducerResultHeader {
    pub(crate) fn capture(root: &JavaType, scope: &[String], program: &Program,
        facts: &crate::facts::FactSet, reps: &crate::representation::RepresentationPlan,
    ) -> Option<Self> {
        if reps.world_plan().is_jvm() { return None; }
        let JavaType::Named { name, args } = crate::types::without_nullable(root) else { return None; };
        if scope.iter().any(|binder| binder == name || binder == name.split('.').next().unwrap_or(name)) { return None; }
        let interface = reps.current_source_declaration_in_program(name, facts, program)?;
        let declaration = reps.source_producer_declaration(interface, program, facts)?;
        if args.len() != declaration.declaration().type_params.len() || args.is_empty() { return None; }
        let receipt = Self { declaration: declaration.clone(), root: root.clone(), scope: scope.to_vec() };
        receipt.matches(root, &[receipt.ordinal()], facts, reps).then_some(receipt)
    }
    pub(crate) fn ordinal(&self) -> usize { self.declaration.result_ordinal() }
    pub(crate) fn owner(&self) -> &str { &self.declaration.declaration().name }
    pub(crate) fn matches(&self, root: &JavaType, path: &[usize], facts: &crate::facts::FactSet,
        reps: &crate::representation::RepresentationPlan,
    ) -> bool {
        let canonical=|ty:&JavaType| {
            let ty=crate::types::without_nullable(ty);
            reps.current_source_java_type(ty,facts).unwrap_or_else(||ty.clone())
        };
        if reps.world_plan().is_jvm() || canonical(&self.root)!=canonical(root)
            || path != [self.ordinal()] { return false; }
        let JavaType::Named { name, args } = crate::types::without_nullable(root) else { return false; };
        if self.scope.iter().any(|binder| binder == name || binder == name.split('.').next().unwrap_or(name))
            || args.len() != self.declaration.declaration().type_params.len()
            || reps.source_producer_declaration_for_name(name, facts) != Some(&self.declaration)
            || source_method_backend_replaced(&self.declaration.declaration().name,self.declaration.method(),facts)
        { return false; }
        crate::slot_render::rust_type_for_source_generic_argument(name, self.ordinal(), &args[self.ordinal()],
            &crate::effective_facts::EffectiveFacts::new(facts), reps)
            == crate::rust_ir::RustType::Named("JavaErasedValue".into())
    }
}

/// A fixed-input, generic-result SAM can erase its output without accepting
/// arbitrary values for a hidden input parameter. Dependent inputs/defaults
/// and value-bearing exception parameters need richer protocols.
pub(crate) fn producer_contract(
    program: &Program,
    interface: &TypeDecl,
) -> Option<ProducerErasureContract> {
    if interface.extends.is_some() || !interface.implements.is_empty() {
        return None;
    }
    declared_producer_contract(program, interface)
}

fn declared_producer_contract(
    program: &Program, interface: &TypeDecl,
) -> Option<ProducerErasureContract> {
    if interface.kind != TypeKind::Interface {
        return None;
    }
    independent_default_methods(interface)?;
    let method = crate::source_callbacks::declared_single_abstract_method(interface)?;
    if !method.type_params.is_empty() {
        return None;
    }
    let JavaType::Named { name, args } = &method.return_type else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let result_parameter = interface
        .type_params
        .iter()
        .position(|parameter| parameter == name)?;
    // Bound-bearing results need their upper-bound operations retained as well
    // as their value. Keep that existing capability path separate for now.
    if interface
        .type_param_bounds
        .get(result_parameter)
        .is_some_and(Option::is_some)
    {
        return None;
    }
    let mentions = crate::item_assembly::java_type_contains_type_param;
    if method.params.iter().any(|param| {
        interface
            .type_params
            .iter()
            .any(|parameter| mentions(&param.ty, parameter))
    }) {
        return None;
    }
    let mut effect_parameters = Vec::new();
    for (index, parameter) in interface.type_params.iter().enumerate() {
        if index == result_parameter {
            continue;
        }
        let JavaType::Named { name: bound, args } =
            interface.type_param_bounds.get(index)?.as_ref()?
        else {
            return None;
        };
        if !args.is_empty()
            || crate::inherited_members::find_type_decl_for_owner_context(
                program,
                &interface.name,
                bound,
            )
            .is_some()
            || crate::stdlib::jdk_exception_binary_name(bound).is_none()
            || !method.throws.iter().any(|ty| mentions(ty, parameter))
            || interface
                .type_param_bounds
                .iter()
                .flatten()
                .any(|ty| mentions(ty, parameter))
        {
            return None;
        }
        effect_parameters.push(index);
    }
    Some(ProducerErasureContract {
        method_name: method.name.clone(),
        rust_method_name: crate::java_signature::source_method_rust_name(method),
        result_parameter,
        effect_parameters,
        parameter_types: method.params.iter().map(|param| param.ty.clone()).collect(),
        throws: method.throws.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn contract(source: &str) -> Option<ProducerErasureContract> {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let interface = parsed.program.types.last().unwrap();
        producer_contract(&parsed.program, interface)
    }
    #[test]
    fn checked_producer_keeps_result_and_effect_binders_distinct() {
        let result = contract(
            "interface Producer<T, E extends Throwable> { T apply(String input) throws E; }",
        )
        .unwrap();
        assert_eq!(result.result_parameter, 0);
        assert_eq!(result.effect_parameters, [1]);
        assert_eq!(result.parameter_types, [JavaType::String]);
        let reordered = contract(
            "interface Producer<E extends Throwable, T> { T apply(String input) throws E; }",
        )
        .unwrap();
        assert_eq!(reordered.result_parameter, 1);
        assert_eq!(reordered.effect_parameters, [0]);
        let parsed = crate::parser::parse_java_source(
            "interface Producer<T, E extends Throwable> { T apply(String input) throws E; }",
        );
        let representations =
            crate::representation::plan_representations(&parsed.program, &Default::default());
        assert_eq!(
            representations.producer_erasure_contract(&parsed.program.types[0]),
            Some(&result)
        );
    }
    #[test]
    fn descriptor_retains_real_optional_input_and_checked_throw_types() {
        let result = contract("interface Producer<T> { T apply(java.util.Optional<String> input) throws java.io.IOException; }").unwrap();
        assert!(result.effect_parameters.is_empty());
        assert_eq!(
            result.parameter_types[0],
            crate::parser::parse_type("java.util.Optional<String>")
        );
        assert_eq!(
            result.throws[0],
            crate::parser::parse_type("java.io.IOException")
        );
    }
    #[test]
    fn defaults_with_independent_value_signatures_keep_the_producer_protocol() {
        assert!(contract("interface Producer<T,E extends Throwable> { T apply(String input) throws E; default int count() { return 3; } }").is_some());
        assert!(contract("interface Producer<T,E extends Throwable> { T apply(String input) throws E; default int count(String input) throws E { apply(input); return 3; } }").is_some());
        assert!(contract("interface Producer<T,E extends Throwable> { T apply(String input) throws E; default int count(T input) { return 3; } }").is_none());
        assert!(contract("interface Producer<T,E extends Throwable> { T apply(String input) throws E; default <U> U read(U input) { return input; } }").is_none());
    }

    #[test]
    fn dependent_inputs_value_binders_and_defaults_require_another_protocol() {
        for source in [
            "interface Producer<T,E extends Throwable> { T apply(E error) throws E; }",
            "interface Producer<T,E extends Throwable> { T apply(T value) throws E; }",
            "interface Producer<T,U> { T apply(String value); }",
            "interface Producer<T> { T apply(String value); default T twice(String value) { return apply(value); } }",
            "interface Producer<T extends Number> { T apply(String value); }",
            "class Failure extends RuntimeException {} interface Producer<T,E extends Failure> { T apply(String value) throws E; }",
        ] {
            assert!(contract(source).is_none(), "{source}");
        }
    }
}
