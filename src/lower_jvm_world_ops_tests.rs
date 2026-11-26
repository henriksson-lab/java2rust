use crate::{
    jvm_component,
    jvm_source_scaffold::{self as scaffold, CallbackKind, JavacRequest, SourceUnit},
    original_java_authority::{
        OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment,
    },
    source_input::SourceEncoding,
};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

/// Tests the actual owned javac selection and common component lowerer. Runtime
/// short-circuit/null/Throwable checks are also exercised by the maintained
/// callback fixture, rather than interpreting or patching generated Rust here.
#[test]
fn authenticated_boolean_calls_compose_lazily_without_native_result_inference() {
    let root = std::env::temp_dir().join(format!(
        "jvm-bool-composition-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("BoolComposition.java");
    std::fs::write(
        &path,
        r#"class BoolComposition {
 static boolean platform(char c){return Character.isJavaIdentifierPart(c) || Character.isDigit(c);}
 boolean truth(){return true;}
 boolean orLazy(boolean left,BoolComposition rhs){return left || rhs.truth();}
 boolean andLazy(boolean left,BoolComposition rhs){return left && rhs.truth();}
 char[] units;
 char[] getUnits(){return units;}
 boolean arrayLocal(char[] array,char c){return array[0] == c || array.length == 0;}
 boolean arrayField(char c){return units[0] == c || this.units.length == 0;}
 boolean arrayCall(char c){return getUnits()[0] == c || getUnits().length == 0;}
 Boolean[] boxedUnits;
 boolean unprovedArray(){return !boxedUnits[0];}
 static boolean mixed(char[] chars,char c,Object owner){return chars[0]==c && owner!=null;}
 static boolean mixedCall(char[] chars,char c,Object owner){return mixed(chars,c,owner);}
 static String expanded(String text,char c,Object owner){return String.format("%s%s%s",text,c,owner);}
 static final int CONSTANT=7;
 final int instanceConstant=9;
 int value;
 static int staticConstantValue(BoolComposition rhs){return rhs.CONSTANT;}
 static int staticConstantType(){return BoolComposition.CONSTANT;}
 static int instanceConstantValue(BoolComposition rhs){return rhs.instanceConstant;}
 int externalRead(BoolComposition rhs){return rhs.value;}
 void externalWrite(BoolComposition rhs,int input){rhs.value=input;}
 void externalCompound(BoolComposition rhs,int input){rhs.value+=input;}
 static Boolean boxed(){return null;}
 static boolean unprovedUnbox(){return !boxed();}
}"#,
    )
    .unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let plan = scaffold::plan(
        Arc::clone(&original),
        &[SourceUnit::read(&path, SourceEncoding::Utf8).unwrap()],
    )
    .unwrap();
    let expected = Arc::new(
        scaffold::compile_headers(
            &plan,
            &JavacRequest {
                jdk_home: jdk.clone(),
                workspace: root.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap(),
    );
    let ids = plan
        .callbacks()
        .iter()
        .filter(|site| {
            site.kind() == CallbackKind::MethodBody
                && site.declaration().is_some_and(|id| {
                    matches!(
                        id.original_name(),
                        "platform"
                            | "orLazy"
                            | "andLazy"
                            | "arrayLocal"
                            | "arrayField"
                            | "arrayCall"
                            | "mixedCall"
                            | "expanded"
                            | "staticConstantValue"
                            | "staticConstantType"
                            | "instanceConstantValue"
                            | "externalRead"
                            | "externalWrite"
                            | "externalCompound"
                    )
                })
        })
        .map(|site| site.id())
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 14);
    let request = jvm_component::Request {
        source_files: vec![path],
        jdk_home: jdk,
        workspace: root.join("compiler"),
        canonical_owner: "BoolComposition".into(),
        methods: vec![],
    };
    let component = jvm_component::compile_selected_callbacks(
        &request,
        Arc::clone(&original),
        Arc::clone(&expected),
        &ids,
    )
    .unwrap();
    assert!(
        !component.rust.contains("compile_error!"),
        "{}",
        component.rust
    );
    // JNI calls remain syntactically in the lazy Rust RHS. No eager staging
    // prelude is introduced around || or && by the admission gate.
    assert!(
        component.rust.contains(" || ") && component.rust.contains(" && "),
        "{}",
        component.rust
    );
    assert!(component.rust.contains("invoke_static") && component.rust.contains("invoke_virtual"));
    // These come from exact selected external fields rather than the legacy
    // own-this shortcut. The instance constant must keep its null check even
    // though its value is inlined; static qualifiers do not invent a getter.
    assert!(
        component.rust.contains("__jvm_field_receiver"),
        "{}",
        component.rust
    );
    assert!(
        component.rust.contains("check_receiver"),
        "{}",
        component.rust
    );
    assert!(
        component.rust.contains("get_int") && component.rust.contains("set_int"),
        "{}",
        component.rust
    );

    for name in ["unprovedUnbox", "unprovedArray"] {
        let rejected = plan
            .callbacks()
            .iter()
            .find(|site| {
                site.kind() == CallbackKind::MethodBody
                    && site
                        .declaration()
                        .is_some_and(|id| id.original_name() == name)
            })
            .unwrap()
            .id();
        match jvm_component::compile_selected_callbacks(
            &request,
            Arc::clone(&original),
            Arc::clone(&expected),
            &[rejected],
        ) {
            Ok(negative) => assert!(
                negative.rust.contains("compile_error!")
                    && (negative.rust.contains("jvm_reference_fallback")
                        || negative.rust.contains("jvm_unboxing_proof")),
                "{}",
                negative.rust
            ),
            Err(error) => assert!(
                error.contains("jvm_call_current")
                    || error.contains("jvm_unboxing_proof")
                    || (error.contains("jvm_operation_proof")
                        && error.contains("unsupported original result-use: SYNTHETIC_CONSUMER_FRONTIER")),
                "{error}"
            ),
        }
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn call_stage_names_reserve_all_families_without_shadowing_source_locals() {
    use super::*;
    let mut env = ShapeEnv::default();
    for name in [
        "__jvm_operand",
        "__jvm_operand__",
        "__jvm_call_argument_",
        "__jvm_varargs",
        "__jvm_birth_",
    ] {
        env.insert_local(name, JavaType::Primitive(PrimitiveType::Int));
    }
    env.insert_binding_access_name("sourceParam", "__jvm_call_receiver");
    let mut names = CallNames::new(&env);
    let mut allocated = std::collections::HashSet::new();
    for family in [
        "__jvm_call_receiver",
        "__jvm_birth",
        "__jvm_operand",
        "__jvm_call_argument",
        "__jvm_operand",
        "__jvm_call_argument",
        "__jvm_varargs",
        "__jvm_operand",
        "__jvm_call_argument",
        "__jvm_operand",
        "__jvm_call_argument",
        "__jvm_operand__",
    ] {
        let name = names.fresh(family);
        assert!(
            allocated.insert(name.clone()),
            "staging name reused: {name}"
        );
        assert!(
            !env.local_shapes().any(|(source, _)| source == name),
            "source local shadowed: {name}"
        );
        assert_ne!(env.binding_access_name("sourceParam"), Some(name.as_str()));
    }
}
