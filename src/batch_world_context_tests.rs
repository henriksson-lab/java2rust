//! Physical world selection must precede Native allocation contracts. These
//! tests confer no JVM operation, member-access, or SOURCE execution authority.
use super::*;
use crate::{
    execution_world::{ExecutionWorld, WorldPlan},
    slot_shape::DispatchShape,
};

const SOURCE: &str = r#"import java.util.Map;
import java.util.HashMap;
interface CastFace<T,E extends Throwable> {}
class SourcePayload implements CastFace<Object,RuntimeException> {}
public class WorldContextProbe {
 private final Map<Class<?>,CastFace<?,? extends Throwable>> values=new HashMap<>();
 public Map<Class<?>,CastFace<?,? extends Throwable>> raw(){return values;}
 @SuppressWarnings("unchecked")
 public <T> Object converter(Class<T> key){return (CastFace<T,?>)values.getOrDefault(key,null);}
}"#;
fn input() -> (Program, WorldPlan) {
    let parsed = parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors());
    let world =
        WorldPlan::for_raw_units(ExecutionWorld::Jvm, &[(&parsed.program, SOURCE)]).unwrap();
    // The world is selected on the genuine raw image, before shared canonical
    // preparation. This fixture has no operation-grant or original-javac receipt.
    let mut program = parsed.program;
    prepare_program_after_parse(&mut program, SOURCE);
    (program, world)
}
fn facts() -> FactSet {
    effective_external_facts_with_stdlib(&FactSet::default(), None)
}
#[test]
fn default_native_batch_retains_empty_interface_allocation_rejection() {
    use crate::original_java_authority::{
        OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment,
    };
    use std::{path::PathBuf, sync::Arc};
    // Use the unchanged genuine three-type/Map counterexample plus its existing
    // shadow and initializer dependencies. The syntax-only test below does not
    // supply the owned TYPE/allocation evidence needed for this Native failure.
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/jvm_type_operations");
    let files = [
        "TypeOperationProbe.java",
        "SourcePayload.java",
        "CastFace.java",
        "String.java",
        "CastCounter.java",
    ]
    .map(|name| fixture.join(name))
    .to_vec();
    let texts = files
        .iter()
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect::<Vec<_>>();
    let work = std::env::temp_dir().join(format!(
        "batch-native-world-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let jdk = std::env::var_os("JAVA2RUST_JVM_JDK")
        .or_else(|| std::env::var_os("JAVA_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: files.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap(),
    );
    let request = jvm_component::Request {
        source_files: files,
        jdk_home: jdk,
        workspace: work.join("context"),
        canonical_owner: String::new(),
        methods: vec![],
    };
    let (built, native_world) =
        jvm_component::prepare_context(&request, &original, &texts, ExecutionWorld::Native)
            .unwrap();
    assert!(!native_world.is_jvm());
    assert_eq!(
        built.context.signatures.execution_world(),
        ExecutionWorld::Native
    );
    assert!(!built.context.representations.world_plan().is_jvm());
    let report = built
        .context
        .signatures
        .native_contract_report()
        .expect("Native contracts still checked");
    assert!(
        report
            .diagnostics
            .iter()
            .any(|issue| issue.code == "native_contract_non_native_position"),
        "{report:?}"
    );
    assert!(
        built
            .context
            .signatures
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == "native_contract_non_native_position"),
        "Native failure must remain visible to emission"
    );
    use crate::signature::SignatureDependencyNode as Node;
    let owner = built
        .context
        .support_program
        .types
        .iter()
        .find(|ty| ty.name == "TypeOperationProbe")
        .unwrap();
    let field = owner
        .members
        .iter()
        .find_map(|member| match member {
            java_ir::Member::Field(field) if field.name == "values" => Some(field),
            _ => None,
        })
        .unwrap();
    let raw = owner
        .members
        .iter()
        .find_map(|member| match member {
            java_ir::Member::Method(method) if method.name == "raw" => Some(method),
            _ => None,
        })
        .unwrap();
    for node in [
        Node::Field {
            field: signature::FieldKey::source_field(owner, field),
        },
        Node::MethodReturn {
            method: signature::MethodKey::source_method(owner, raw),
        },
    ] {
        assert!(
            report
                .diagnostics
                .iter()
                .any(|issue| issue.code == "native_contract_non_native_position"
                    && issue.source.node == node
                    && issue.source.path == [1]),
            "missing actual field/raw allocation witness {node:?}: {report:?}"
        );
    }
    // Reuse the exact same owned inputs, not a different simplified interface,
    // for the successful physical-world counterpart. No callback is emitted.
    let (jvm, world) =
        jvm_component::prepare_context(&request, &original, &texts, ExecutionWorld::Jvm).unwrap();
    assert!(world.is_jvm());
    assert_eq!(
        jvm.context.signatures.execution_world(),
        ExecutionWorld::Jvm
    );
    assert!(jvm.context.signatures.native_contract_report().is_none());
    assert!(!jvm
        .context
        .signatures
        .diagnostics()
        .iter()
        .any(|d| d.code().starts_with("native_contract_")));
    let jvm_owner = jvm
        .context
        .support_program
        .types
        .iter()
        .find(|ty| ty.name == "TypeOperationProbe")
        .unwrap();
    let jvm_raw = jvm_owner
        .members
        .iter()
        .find_map(|member| match member {
            java_ir::Member::Method(method) if method.name == "raw" => Some(method),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        jvm.context
            .signatures
            .field_shape(&jvm_owner.name, "values")
            .unwrap()
            .dispatch,
        DispatchShape::JvmReference
    );
    assert_eq!(
        jvm.context
            .signatures
            .method_return_shape(jvm_owner, jvm_raw)
            .unwrap()
            .dispatch,
        DispatchShape::JvmReference
    );
    original.validate_unchanged().unwrap();
    std::fs::remove_dir_all(work).unwrap();
}
#[test]
fn upfront_jvm_batch_uses_reference_headers_without_native_provider_contracts() {
    let (program, world) = input();
    let built = build_batch_translation_context_with_world(
        program,
        Program::default(),
        true,
        &facts(),
        source_emission::SourceEmissionPlan::empty(),
        None,
        Instant::now(),
        None,
        world,
    );
    assert!(!built.diagnostics.has_errors(), "{:?}", built.diagnostics);
    let context = &built.context;
    assert_eq!(context.signatures.execution_world(), ExecutionWorld::Jvm);
    assert!(context.representations.world_plan().is_jvm());
    assert!(context
        .representations
        .diagnostics_for_program(&context.support_program)
        .is_empty());
    let owner = context
        .support_program
        .types
        .iter()
        .find(|ty| ty.name == "WorldContextProbe")
        .unwrap();
    let raw = owner
        .members
        .iter()
        .find_map(|member| match member {
            java_ir::Member::Method(method) if method.name == "raw" => Some(method),
            _ => None,
        })
        .unwrap();
    let values = context
        .signatures
        .field_shape(&owner.name, "values")
        .unwrap();
    let result = context.signatures.method_return_shape(owner, raw).unwrap();
    for shape in [values, &result] {
        assert_eq!(shape.dispatch, DispatchShape::JvmReference);
        assert_eq!(shape.borrow_target, slot_shape::BorrowTarget::Carrier);
        assert_eq!(shape.ownership, slot_shape::OwnershipShape::Owned);
        assert_eq!(
            shape.native_allocation,
            storage_strategy::StoragePlacement::default()
        );
        assert!(shape.nested_native_allocations.is_empty());
        assert!(shape.nested_collection_views.is_empty());
        assert!(
            matches!(types::without_nullable(shape.nominal_java_type()), java_ir::JavaType::Named {args,..} if args.len()==2),
            "the logical generic descriptor must survive physical projection: {shape:?}"
        );
    }
    for name in ["CastFace", "SourcePayload"] {
        let declaration = context
            .support_program
            .types
            .iter()
            .find(|ty| ty.name == name)
            .unwrap();
        assert_eq!(
            context
                .representations
                .dispatch_for(&java_ir::JavaType::Named {
                    name: declaration.name.clone(),
                    args: vec![]
                }),
            DispatchShape::JvmReference
        );
    }
    assert!(context.signatures.native_contract_report().is_none());
    assert!(
        !context
            .signatures
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code().starts_with("native_contract_")),
        "a JVM solve must not first create then retain Native contract errors"
    );
    let inventory = context.signatures.native_contract_inventory();
    macro_rules! empty { ($($field:ident),* $(,)?) => {$(assert!(inventory.$field.is_empty(), stringify!($field));)*}; }
    empty!(
        source_throwable_owners,
        generic_edges,
        initializer_edges,
        requirements,
        ambiguous_inherited_fields,
        symbolic_occurrences,
        source_protocol_providers,
        source_spliterator_plans,
        retained_source_providers,
        map_source_header_retentions,
        list_source_header_retentions,
        array_source_header_retentions,
        properties_source_header_retentions,
        properties_defaults,
        properties_object_results,
        source_object_query_headers,
        source_storage_instances
    );
}
