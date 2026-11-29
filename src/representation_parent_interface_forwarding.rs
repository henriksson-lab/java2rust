//! Missing class-carrier methods inherited solely from a SOURCE interface.
//! Declaration contracts select the ABI; actual leaf endpoints execute bodies.
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn forwarding_methods(
    enum_name: &str,
    variants: &[String],
    representations: &RepresentationPlan,
    facts: &FactSet,
    signatures: &SignaturePlan,
    exceptions: &ProgramExceptionPlan,
    ty: &TypeDecl,
    support_program: &Program,
    virtual_dispatch_trait: Option<&str>,
    anonymous_sync: bool,
    analysis: Option<crate::callable_analysis::CallableAnalysis<'_>>,
    runtime_fragments: &crate::runtime_support::FragmentBuilder<'_>,
) -> Vec<String> {
    if ty.kind != TypeKind::Class
        || !ty.type_params.is_empty()
        || variants.is_empty()
        || virtual_dispatch_trait.is_some()
    {
        return Vec::new();
    }
    let mut occupied = ty
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) => Some(
                crate::java_signature::JavaCallableSlotKey::source_method(method),
            ),
            _ => None,
        })
        .collect::<Vec<_>>();
    occupied.extend(
        crate::inherited_members::inherited_instance_method_refs_for_type(ty, support_program)
            .into_iter()
            .map(|method| {
                crate::java_signature::JavaCallableSlotKey::source_method(method.method())
            }),
    );
    let mut out = Vec::new();
    for inherited in implemented_interfaces_for_type(support_program, ty) {
        let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(&inherited) else {
            continue;
        };
        let Some(interface) = find_type_decl_for_owner_context(support_program, &ty.name, &name)
        else {
            continue;
        };
        if interface.kind != TypeKind::Interface || args.len() != interface.type_params.len() {
            continue;
        }
        let substitutions = interface
            .type_params
            .iter()
            .cloned()
            .zip(args)
            .collect::<HashMap<_, _>>();
        for contract in
            specialized_interface_instance_contracts(support_program, interface, &substitutions)
        {
            let key = crate::java_signature::JavaCallableSlotKey::source_method_with_substitutions(
                contract.method,
                &contract.owner_substitutions,
            );
            if occupied
                .iter()
                .any(|prior| prior.matches_with_type_aliases(&key))
            {
                continue;
            }
            // A specialized declaration must have the same solved source
            // callable ABI. Generic owner rebasing needs its own physical
            // contract; do not substitute Java text into a Rust signature.
            if !contract.owner.type_params.is_empty()
                || !contract.owner_substitutions.is_empty()
                || !contract.method.type_params.is_empty()
            {
                continue;
            }
            let method = specialized_interface_contract_method(&contract);
            if method.modifiers.contains(&Modifier::Static)
                || method.modifiers.contains(&Modifier::Private)
            {
                continue;
            }
            let Some(_signature) = signatures.method_signature(contract.owner, contract.method)
            else {
                continue;
            };
            // The generic forwarder would fall back to a method name when a
            // leaf implementation is absent. This additional lane requires
            // every actual payload's selected executable endpoint instead.
            let complete = variants.iter().all(|variant| {
                let Some(payload) = emitted_carrier_payload_type(support_program, variant) else {
                    return false;
                };
                if payload.modifiers.contains(&Modifier::Abstract)
                    || payload.compiler_anonymous_origin.is_some()
                {
                    return false;
                }
                let candidates =
                    implementing_method_candidates_in_hierarchy(payload, &method, support_program);
                let Some((owner, implementation)) = select_compatible_interface_implementation(
                    payload,
                    &method,
                    support_program,
                    &candidates,
                    Some(facts),
                ) else {
                    return false;
                };
                if implementation.body.is_none() {
                    return false;
                }
                let forwarding_owner = trait_impl_forwarding_owner_for_inherited_source_method(
                    payload,
                    owner,
                    implementation,
                );
                signatures
                    .method_signature(forwarding_owner, implementation)
                    .or_else(|| signatures.method_signature(owner, implementation))
                    .is_some()
            });
            if !complete {
                continue;
            }
            // Crucially use the interface DECLARING owner for its real solved
            // params/return/effects. There is no Base.getTokens declaration.
            // Existing forwarder calls each leaf's owning _with_outer entry,
            // releasing/refusing loans exactly as ordinary carrier dispatch.
            if let Some(rendered) = source_hierarchy_carrier_forwarding_method_with_analysis(
                enum_name,
                variants,
                representations,
                facts,
                signatures,
                exceptions.method_plan(contract.owner, contract.method),
                contract.owner,
                &method,
                support_program,
                signatures,
                virtual_dispatch_trait,
                anonymous_sync,
                analysis,
                runtime_fragments,
            ) {
                occupied.push(key);
                out.push(rendered);
            }
        }
    }
    out
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
import java.util.List;import java.util.ArrayList;
class P {
 interface API {int value();List<String> getTokens();}
 abstract static class Base implements API {int state;public int bump(){return ++state;}public int dispatch(){return value();}}
 static class Child extends Base {final List<String> tokens=new ArrayList<>();public Child(){}public int value(){return 100+state;}public List<String> getTokens(){return tokens;}}
 static class Other extends Base {final List<String> tokens=new ArrayList<>();public Other(){}public int value(){return 200+state;}public List<String> getTokens(){return tokens;}}
 static Object erase(Child child){return child;}
 static Object eraseOther(Other child){return child;}
 static int run(){Child child=new Child();Other other=new Other();Object first=erase(child);Object second=eraseOther(other);Base b=child;if(first!=b||first==second)return 1;List<String> a=b.getTokens();a.add("x");if(a!=b.getTokens())return 2;b.bump();return b.dispatch();}
}
"#;
    #[test]
    fn original_full_type_carrier_emits_interface_only_getter_with_actual_header_and_leaf_override()
    {
        let rust = crate::lower::publication_test_lower_owner(
            vec![("P.java", SOURCE)],
            "P",
            "run",
            "P.Base",
        );
        let carrier = rust
            .split_once("impl P_BaseValue {")
            .expect("actual source carrier impl")
            .1;
        let start = carrier
            .find("pub fn get_tokens")
            .expect("interface-only contract forwarded on carrier");
        let method = &carrier[start..];
        let end = method
            .find("\n    }")
            .expect("complete generated carrier method");
        let method = &method[..end];
        let owning_companions = method.contains("P_Child::get_tokens_with_outer")
            && method.contains("P_Other::get_tokens_with_outer");
        let immutable_headers = rust.contains("P_Child(std::rc::Rc<P_Child>)")
            && rust.contains("P_Other(std::rc::Rc<P_Other>)");
        assert!(owning_companions || (immutable_headers
            && method.matches("__java_carrier_payload.get_tokens()").count() == 2),
            "each selected owning leaf endpoint must execute without a payload loan: {method}\n{rust}");
        assert!(
            method.contains("JavaNativeCollection") && method.contains("Rc<"),
            "actual owning collection header: {method}"
        );
        assert!(
            !method.contains(".borrow()") && !method.contains(".lock()"),
            "owning companion executes outside guard: {method}"
        );
        assert!(
            carrier.contains("pub fn value") && (carrier.contains("P_Child::value_with_outer")
                || (immutable_headers && carrier.contains("__java_carrier_payload.value()"))),
            "virtual override remains: {carrier}"
        );
        assert!(
            !rust.contains("impl P_API for P_Base {"),
            "abstract raw payload must stay suppressed"
        );
    }
}
