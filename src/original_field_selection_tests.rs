use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const SOURCE: &str = r#"package fields;
class Base<T> {
 int hidden=3; volatile int changed; T value;
 Class<?> kind; Box<?,?> box;
 static final char UNIT='\ud800'; static final String TEXT="A\ud800B";
 final int instanceConstant=7; static final float NEGATIVE_ZERO=-0.0f;
}
class Other {int VALUE;}
class Box<A,B> {}
enum E { A }
class Probe extends Base<String> {
 int hidden=4;
 static Base<String> receiver(){return null;}
 static char staticValueReceiver(){return receiver().UNIT;}
 static char staticTypeReceiver(){return Base.UNIT;}
 static String text(){return Base.TEXT;}
 static float negativeZero(){return Base.NEGATIVE_ZERO;}
 int inherited(){return super.hidden+changed;}
 int own(){return this.hidden;}
 int local(){int hidden=9;return hidden;}
 String generic(){return value;}
 static Class<?> capture(Base<?> input){return input.kind;}
 static Box<?,?> captureBox(Base<?> input){return input.box;}
 static int arrayLength(int[] values){return values.length;}
 int instanceConstant(Probe input){return input.instanceConstant;}
 static int shadow(Other Base){return Base.VALUE;}
 static Object platform(){return System.out;}
 static int platformConstant(){return Integer.MAX_VALUE;}
 static E enumeration(){return E.A;}
}
class Outer {static final int LIMIT=9; static class Nested {static int read(){return LIMIT;}}}
"#;
fn work() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "owned-field-selection-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&p).unwrap();
    p
}
fn in_method<'a>(
    index: &'a OriginalSyntaxIndex,
    method: &str,
    name: &str,
) -> &'a OriginalFieldSiteId {
    index.field_sites().iter().find(|site|site.original_name()==name&&matches!(site.executable_context(),OriginalExecutableContext::NamedCallable(id)if id.original_name()==method)).unwrap()
}
fn select<'a>(
    env: &'a VerifiedOriginalEnvironment,
    source: &Path,
    index: &OriginalSyntaxIndex,
    method: &str,
    name: &str,
) -> VerifiedFieldSelection<'a> {
    // A same-named method declaration is not a field use. Bind the exact
    // original callable body before choosing the intended FIELD/NAME use.
    let contexts = index.executable_contexts().iter().filter(|context| matches!(context, OriginalExecutableContext::NamedCallable(id) if id.original_name() == method)).collect::<Vec<_>>();
    let [context] = contexts.as_slice() else {
        panic!("no unique exact callable for {method}::{name}");
    };
    let OriginalExecutableContext::NamedCallable(id) = context else {
        unreachable!()
    };
    let (range, _) =
        crate::parser::original_callable_body_syntax(index, (id.start, id.end), &id.kind)
            .unwrap_or_else(|| panic!("no genuine original body for {method}::{name}"));
    let sites = index
        .field_sites()
        .iter()
        .filter(|site| {
            site.original_name() == name
                && site.executable_context() == *context
                && range.0 <= site.source_span().start()
                && site.source_span().end() <= range.1
        })
        .collect::<Vec<_>>();
    let site = sites
        .iter()
        .copied()
        .find(|site| site.kind() == FieldSiteKind::Field)
        .or_else(|| sites.first().copied())
        .unwrap_or_else(|| panic!("no original syntax site for {method}::{name}"));
    env.field_selection(source, site.executable_context(), site)
        .unwrap_or_else(|error| {
            panic!(
                "field selection error {method}::{name}, kind={:?}, span={:?}: {error}",
                site.kind(),
                site.source_span()
            )
        })
        .unwrap_or_else(|| {
            panic!(
                "no field selection {method}::{name}, kind={:?}, span={:?}, candidates={sites:?}",
                site.kind(),
                site.source_span()
            )
        })
}
#[test]
fn owned_fields_keep_actual_declaring_owner_qualifier_constants_use_type_and_volatile() {
    let w = work();
    let source = w.join("Probe.java");
    std::fs::write(&source, SOURCE).unwrap();
    let env = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
        source_files: vec![source.clone()],
        encoding: OriginalEncoding::Utf8,
        workspace: w.join("analysis"),
    })
    .unwrap();
    let parsed = crate::parser::parse_java_source_for_jvm(SOURCE);
    assert!(!parsed.diagnostics.has_errors());
    let index = &parsed.original_syntax;
    let inherited = select(&env, &source, index, "inherited", "hidden");
    assert_eq!(inherited.target_binary_owner(), "fields.Base");
    assert_eq!(inherited.receiver_role(), FieldReceiverRole::Super);
    assert!(inherited
        .target_source_declaration()
        .unwrap()
        .is_direct_field_of(inherited.target_source_owner().unwrap()));
    let own = select(&env, &source, index, "own", "hidden");
    assert_eq!(own.target_binary_owner(), "fields.Probe");
    assert_eq!(own.receiver_role(), FieldReceiverRole::Value);
    let volatile = select(&env, &source, index, "inherited", "changed");
    assert!(volatile.is_volatile());
    assert!(!volatile.is_static());
    let constant = select(&env, &source, index, "staticValueReceiver", "UNIT");
    assert!(constant.is_static() && constant.is_final());
    assert_eq!(
        constant.constant_value(),
        Some(&FieldConstantValue::Char(0xd800))
    );
    assert_eq!(constant.receiver_role(), FieldReceiverRole::Value);
    assert!(constant.receiver_span().is_some());
    let type_ = select(&env, &source, index, "staticTypeReceiver", "UNIT");
    assert_eq!(type_.receiver_role(), FieldReceiverRole::Type);
    assert_eq!(
        select(&env, &source, index, "text", "TEXT").constant_value(),
        Some(&FieldConstantValue::String(vec![65, 0xd800, 66]))
    );
    assert_eq!(
        select(&env, &source, index, "negativeZero", "NEGATIVE_ZERO").constant_value(),
        Some(&FieldConstantValue::FloatBits(0x80000000))
    );
    let declaration_name = in_method(index, "instanceConstant", "instanceConstant");
    assert_eq!(declaration_name.kind(), FieldSiteKind::Name);
    assert!(
        env.field_selection(
            &source,
            declaration_name.executable_context(),
            declaration_name
        )
        .unwrap()
        .is_none(),
        "a method declaration name must not inherit its field use's authority"
    );
    let instance = select(&env, &source, index, "instanceConstant", "instanceConstant");
    assert!(!instance.is_static());
    assert_eq!(instance.constant_value(), Some(&FieldConstantValue::Int(7)));
    let generic = select(&env, &source, index, "generic", "value");
    assert_eq!(generic.declared_erasure_descriptor(), "Ljava/lang/Object;");
    assert_eq!(generic.use_erasure_descriptor(), "Ljava/lang/String;");
    assert!(matches!(
        generic.declared_type(),
        OriginalJavaTypeSelection::TypeVariable { .. }
    ));
    assert!(generic.use_type().is_jdk_string());
    // Actual javac wildcard captures differ from declaration TYPE graphs while
    // the frozen assignability/erasure receipt grants only a storage view.
    for (method, name) in [("capture", "kind"), ("captureBox", "box")] {
        let selected = select(&env, &source, index, method, name);
        assert_ne!(selected.declared_type(), selected.use_type());
        assert_eq!(
            selected.declared_erasure_descriptor(),
            selected.use_erasure_descriptor()
        );
        assert!(selected.can_view_as_declared_storage());
    }
    assert_ne!(
        generic.declared_erasure_descriptor(),
        generic.use_erasure_descriptor(),
        "Base<String>.value still needs consumer checkcast despite any assignability facts"
    );
    let captured_wire = env
        .observations()
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            (parts.next()? == "EXECUTABLE_FIELD_V1")
                .then(|| parts.map(decode64).collect::<Result<Vec<_>, _>>().unwrap())
        })
        .find(|f| f[13] == "input.kind")
        .unwrap();
    assert!(
        parse_observation(&captured_wire, &env.sources, &mut BTreeMap::new())
            .unwrap()
            .can_view_as_declared_storage
    );
    let mut absent = captured_wire.clone();
    absent.truncate(45);
    assert!(parse_observation(&absent, &env.sources, &mut BTreeMap::new()).is_err());
    let mut wrong = captured_wire.clone();
    wrong[45] = "false".into();
    assert!(parse_observation(&wrong, &env.sources, &mut BTreeMap::new()).is_err());
    let mut descriptor_changed = captured_wire.clone();
    descriptor_changed[22] = "Ljava/lang/Object;".into();
    assert!(parse_observation(&descriptor_changed, &env.sources, &mut BTreeMap::new()).is_err());
    let mut no_view = captured_wire.clone();
    no_view[45] = "false".into();
    no_view[47] = "NO_DECLARED_STORAGE_VIEW".into();
    assert!(
        !parse_observation(&no_view, &env.sources, &mut BTreeMap::new())
            .unwrap()
            .can_view_as_declared_storage
    );

    // A capitalized lexical parameter is a VALUE, not a guessed type owner.
    let shadow = select(&env, &source, index, "shadow", "VALUE");
    assert_eq!(shadow.target_binary_owner(), "fields.Other");
    assert_eq!(shadow.receiver_role(), FieldReceiverRole::Value);
    let array_length = in_method(index, "arrayLength", "length");
    assert!(
        env.field_selection(&source, array_length.executable_context(), array_length)
            .unwrap()
            .is_none(),
        "array.length must use array authority, not synthetic CLASS field selection"
    );
    let local = in_method(index, "local", "hidden");
    assert!(env
        .field_selection(&source, local.executable_context(), local)
        .unwrap()
        .is_none());
    let platform = select(&env, &source, index, "platform", "out");
    assert_eq!(platform.target_origin(), "CLASS");
    assert_eq!(platform.target_module(), "java.base");
    assert_eq!(platform.target_binary_owner(), "java.lang.System");
    assert!(platform.constant_value().is_none());
    assert!(platform.target_source_declaration().is_none());
    assert_eq!(
        select(&env, &source, index, "platformConstant", "MAX_VALUE").constant_value(),
        Some(&FieldConstantValue::Int(i32::MAX))
    );
    let outer = select(&env, &source, index, "read", "LIMIT");
    assert_eq!(outer.target_binary_owner(), "fields.Outer");
    assert_eq!(outer.caller_binary_owner(), "fields.Outer$Nested");
    assert_eq!(outer.receiver_role(), FieldReceiverRole::Implicit);
    let enumeration = select(&env, &source, index, "enumeration", "A");
    assert!(enumeration.is_enum_constant());
    assert_eq!(
        enumeration.target_source_declaration().unwrap().kind,
        "enum_constant"
    );
    assert!(enumeration.constant_value().is_none());
    // Context and source path still bind selection, regardless of copied IDs.
    assert!(env
        .field_selection(&source, type_.context(), constant.original_site())
        .unwrap()
        .is_none());
    let foreign = crate::parser::parse_java_source_for_jvm(
        &SOURCE.replace("class Probe extends", "class OtherProbe extends"),
    );
    let site = in_method(&foreign.original_syntax, "staticValueReceiver", "UNIT");
    assert!(env
        .field_selection(&source, site.executable_context(), site)
        .unwrap()
        .is_none());
    let mut origin = ValueExprOrigin::parsed_field(constant.original_site().source_span());
    origin.attach(index);
    assert!(origin.original_site().is_some());
    origin.attach(&foreign.original_syntax);
    assert!(origin.original_site().is_none());
    origin.attach(index);
    assert!(origin.original_site().is_none(), "foreign rebind is sticky");
    assert!(ValueExprOrigin::default().original_site().is_none());
    // Untrusted observation edits never reconstruct authority.
    assert!(!env.matches_untrusted_observations(
        &env.observations()
            .replace("EXECUTABLE_FIELD_V1", "FORGED_FIELD_V1")
    ));
    std::fs::write(&source, SOURCE.replace("int hidden=4", "int hidden=5")).unwrap();
    assert!(env
        .field_selection(&source, constant.context(), constant.original_site())
        .is_err());
    std::fs::remove_dir_all(w).unwrap();
}
#[test]
fn field_constant_schema_rejects_mismatched_kind_and_preserves_utf16() {
    assert_eq!(
        constant("STRING", "0041d8000042", "Ljava/lang/String;", true).unwrap(),
        Some(FieldConstantValue::String(vec![65, 0xd800, 66]))
    );
    for (kind, payload, descriptor, final_) in [
        ("I", "7", "C", true),
        ("C", "65536", "C", true),
        ("STRING", "d80", "Ljava/lang/String;", true),
        ("NONE", "7", "I", true),
        ("I", "7", "I", false),
    ] {
        assert!(constant(kind, payload, descriptor, final_).is_err());
    }
}
