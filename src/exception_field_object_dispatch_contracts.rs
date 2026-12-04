use super::*;

const SOURCE: &str = r#"
import java.util.function.Supplier;
class BirthEffects {
    static class FieldBirth { String initial = super.toString(); }
    static class Explicit {
        String initial = super.toString();
        Explicit() { }
    }
    static class VirtualBirth {
        String initial = super.toString();
        @Override public int hashCode() { throw new IllegalStateException("hash"); }
    }
    static class BlockBirth { String initial; { initial = super.toString(); } }
    static class CaughtConstructor {
        String initial;
        CaughtConstructor() { try { initial = super.toString(); } catch (Throwable expected) { initial = "caught"; } }
    }
    static class Deferred { Supplier<String> initial = () -> super.toString(); }
    static class Plain { String initial = "plain"; }
    static void drive() {
        new FieldBirth(); new Explicit(); new VirtualBirth(); new BlockBirth();
    }
}
"#;

#[test]
fn virtual_object_field_effects_reach_implicit_explicit_and_transitive_constructors() {
    let (program, facts, representations, _, _, signatures) =
        crate::lower::publication_test_planning_context_with_signatures(
            vec![("BirthEffects.java", SOURCE)],
            "BirthEffects",
            "drive",
        );
    let graph = crate::usage::build_call_graph_with_facts(program, facts);
    let plan = plan_program_fallibility_with_cast_context(
        program,
        &graph,
        facts,
        Some(signatures),
        Some(representations),
    );
    let mut owners = Vec::new();
    for owner in &program.types {
        collect_type_decls(owner, &mut owners);
    }
    let owner = |name: &str| {
        *owners
            .iter()
            .find(|ty| ty.name.rsplit('.').next() == Some(name))
            .unwrap()
    };
    for name in ["FieldBirth", "Explicit", "VirtualBirth"] {
        let ty = owner(name);
        let field = CallableKey::FieldInitializer {
            type_name: crate::java_signature::JavaOwnerKey::source_type(ty),
            field_name: "initial".into(),
        };
        let effect = plan
            .callable(&field)
            .expect("the original field remains a callable root");
        assert!(effect.returns_result(), "{name}: {effect:?}");
        assert!(
            effect
                .reasons()
                .contains(&FallibilityReason::VirtualObjectDispatchThrow),
            "{name}: {effect:?}"
        );
        let constructor = ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Constructor(ctor) => {
                    Some(CallableKey::source_constructor_for_type(ty, ctor))
                }
                _ => None,
            })
            .unwrap_or_else(|| CallableKey::constructor_identity(ty.name.clone(), "new"));
        assert!(
            plan.returns_result(&constructor),
            "{name}: the real ctor must propagate its field effect"
        );
    }
    let block = owner("BlockBirth");
    let init = block
        .members
        .iter()
        .find_map(|member| match member {
            Member::InstanceInitializer(init) => Some(init),
            _ => None,
        })
        .unwrap();
    assert!(plan.returns_result(&CallableKey::source_method_for_type(
        block,
        init.analysis_frame()
    )));
    assert!(plan.returns_result(&CallableKey::constructor_identity(
        block.name.clone(),
        "new"
    )));
    let root = owner("BirthEffects");
    let drive = root
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "drive" => Some(method),
            _ => None,
        })
        .unwrap();
    assert!(plan.returns_result(&CallableKey::source_method_for_type(root, drive)));
    for name in ["CaughtConstructor", "Deferred", "Plain"] {
        let ty = owner(name);
        let constructor = CallableKey::constructor_identity(ty.name.clone(), "new");
        assert!(
            !plan.returns_result(&constructor),
            "{name}: handled/deferred/plain work must not acquire an immediate virtual callback effect: {:?}",
            plan.callable(&constructor)
        );
    }
}
