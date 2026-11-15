//! Tests exercise the actual CLI pack loader and Rust API observer. No logical
//! overload descriptor is supplied manually by these tests.
use super::*;
use new_java2rust::facts::{FactProvenance, FactSet, TypePattern};
use new_java2rust::java_ir::{Expr, JavaType, Member, PrimitiveType, Stmt};

fn load_manifest(path: &Path) -> FactSet {
    let inputs = ExternalInputPaths {
        facts_paths: vec![],
        pack_manifest_paths: vec![path.to_string_lossy().into_owned()],
        builtin_pack_names: vec![],
        enable_builtin_external_packs: false,
    };
    let (facts, diagnostics) = load_external_inputs(&inputs).unwrap();
    assert!(!diagnostics.has_errors(), "{diagnostics:?}");
    facts
}
fn real_math_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/java-math/manifests/big-integer.facts")
}
fn int() -> JavaType {
    JavaType::Primitive(PrimitiveType::Int)
}
fn long() -> JavaType {
    JavaType::Primitive(PrimitiveType::Long)
}

#[test]
fn real_math_pack_publishes_typed_value_of_descriptor_and_logical_source_argument() {
    let facts = load_manifest(&real_math_manifest());
    let abi = facts
        .facade_abi_for_external_call("java.math.BigInteger", "valueOf", 1, &[int()])
        .unwrap();
    assert_eq!(abi.key.params(), &[TypePattern::exact("long")]);
    assert_eq!(abi.rust_path, "java_math_runtime::BigInteger::value_of");
    assert_eq!(abi.provenance, FactProvenance::ExternalLibraryPack);
    for literal in ["3", "3L", "(byte)3", "'x'"] {
        let source = format!(
            "class P{{static int sink(java.math.BigInteger x){{return x.intValue();}}static int run(){{return sink(java.math.BigInteger.valueOf({literal}));}}}}"
        );
        let parsed = new_java2rust::parser::parse_java_source(&source);
        let resolved = new_java2rust::resolve::resolve_program_with_source_program_and_facts(
            &parsed.program,
            parsed.diagnostics.clone(),
            &parsed.program,
            &facts,
        );
        assert!(
            !resolved.diagnostics.has_errors(),
            "{literal}: {:?}",
            resolved.diagnostics
        );
        let method = resolved.program.types[0]
            .members
            .iter()
            .find_map(|m| match m {
                Member::Method(m) if m.name == "run" => Some(m),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(Expr::Call {
            resolved: Some(call),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("actual SOURCE sink call must have a selected receipt");
        };
        assert!(call.invocation_is_consistent());
        assert!(
            matches!(&call.arg_coercions[0].actual, JavaType::Named { name, .. } if name == "java.math.BigInteger")
        );
        let translation = new_java2rust::translate_source_with_facts(&source, &facts);
        assert!(
            !translation.diagnostics.has_errors(),
            "{literal}: {:?}",
            translation.diagnostics
        );
        assert!(!translation.rust.is_empty());
    }
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = env::temp_dir().join(format!(
            "java2rust-typed-ingestion-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(path.join("facade/src")).unwrap();
        fs::write(path.join("facade/src/lib.rs"),
            "pub struct Native;\nimpl Native {\n pub fn take(value: impl Into<i64>) -> i64 { value.into() }\n pub fn arity(value: i64) -> i64 { value }\n}\n").unwrap();
        fs::write(path.join("model.facts"),
            "external-pack test q.Native rust-crate-mapping mapped target=fixture_runtime path=facade rust-type=Native\n\
             external-pack-api test q.Native take mapped getter read-only definitely-non-null params=int return=long rust=take\n\
             external-pack-api test q.Native take mapped getter read-only definitely-non-null params=long return=long rust=take\n\
             external-pack-api test q.Native arity mapped getter read-only definitely-non-null args=1 return=long rust=arity\n").unwrap();
        Self(path)
    }
    fn manifest(&self) -> PathBuf {
        self.0.join("model.facts")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn actual_observed_shared_runtime_keeps_both_same_arity_java_overloads() {
    let fixture = Fixture::new();
    let facts = load_manifest(&fixture.manifest());
    let rows = facts
        .facade_abi_facts
        .iter()
        .filter(|a| a.key.owner_type() == "q.Native" && a.key.member_name() == "take")
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    for (actual, expected) in [
        (int(), "int"),
        (long(), "long"),
        (JavaType::Primitive(PrimitiveType::Byte), "int"),
        (JavaType::Primitive(PrimitiveType::Char), "int"),
    ] {
        let selected = facts
            .facade_abi_for_external_call("q.Native", "take", 1, &[actual])
            .unwrap();
        assert_eq!(selected.key.params(), &[TypePattern::exact(expected)]);
        assert_eq!(selected.rust_path, "fixture_runtime::Native::take");
    }
    let arity = facts
        .facade_abi_for_external_call("q.Native", "arity", 1, &[int()])
        .unwrap();
    assert_eq!(arity.key.params(), &[TypePattern::Any]);
}

#[test]
fn actual_ingestion_is_idempotent_per_complete_descriptor_and_keeps_explicit_authority() {
    let fixture = Fixture::new();
    let path = fixture.manifest();
    let text = fs::read_to_string(&path).unwrap();
    let mut facts = load_manifest(&path);
    let before = facts.facade_abi_facts.clone();
    enrich_external_pack_facade_abi(path.to_str().unwrap(), &text, &mut facts);
    assert_eq!(facts.facade_abi_facts, before);
    for row in &mut facts.facade_abi_facts {
        if row.key.member_name() == "take" {
            row.provenance = FactProvenance::UserOverride;
            row.rust_path = "explicit::take".into();
        }
    }
    let before = facts.facade_abi_facts.clone();
    enrich_external_pack_facade_abi(path.to_str().unwrap(), &text, &mut facts);
    assert_eq!(facts.facade_abi_facts, before);
    assert_eq!(
        facts
            .facade_abi_for_external_call("q.Native", "take", 1, &[int()])
            .unwrap()
            .rust_path,
        "explicit::take"
    );
}

#[test]
fn conflicting_observed_recipes_are_retained_for_the_logical_join_veto() {
    let fixture = Fixture::new();
    let path = fixture.manifest();
    let text = fs::read_to_string(&path).unwrap();
    let mut facts = load_manifest(&path);
    // Observe a conflicting actual Rust API on a second ingestion, rather than
    // fabricating a FacadeAbiFact. Existing logical schema join must decline it.
    fs::write(fixture.0.join("facade/src/lib.rs"),
        "pub struct Native;\nimpl Native {\n pub fn take(value: impl Into<i64>) -> Result<i64, ()> { Ok(value.into()) }\n pub fn arity(value:i64)->i64 {value}\n}\n").unwrap();
    enrich_external_pack_facade_abi(path.to_str().unwrap(), &text, &mut facts);
    let rows = facts
        .facade_abi_facts
        .iter()
        .filter(|a| a.key.member_name() == "take")
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 4);
    // int exact effect exists; use byte so this specifically exercises the new
    // selected descriptor/effect widening join, including its conflict veto.
    let source = "class P{static long sink(long x){return x;} static long run(){return sink(q.Native.take((byte)3));}}";
    let translation = new_java2rust::translate_source_with_facts(source, &facts);
    assert!(
        translation.diagnostics.has_errors(),
        "conflicting observed recipes cannot grant a logical widened result"
    );
}

#[test]
fn distinct_rust_names_without_declared_mapping_identity_cannot_mint_typed_descriptors() {
    let fixture = Fixture::new();
    let path = fixture.manifest();
    let text = fs::read_to_string(&path)
        .unwrap()
        .replace(
            "params=int return=long rust=take",
            "params=int return=long rust=take_int",
        )
        .replace(
            "params=long return=long rust=take",
            "params=long return=long rust=take_long",
        );
    fs::write(&path, text).unwrap();
    fs::write(fixture.0.join("facade/src/lib.rs"),
        "pub struct Native;\nimpl Native {\n pub fn take_int(value:i32)->i64 {value as i64}\n pub fn take_long(value:i64)->i64 {value}\n pub fn arity(value:i64)->i64 {value}\n}\n").unwrap();
    let facts = load_manifest(&path);
    let rows = facts
        .facade_abi_facts
        .iter()
        .filter(|a| a.key.member_name() == "take")
        .collect::<Vec<_>>();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|a| a.key.params() == [TypePattern::Any]));
    let source = "class P{static long sink(long x){return x;}static long run(){return sink(q.Native.take((byte)3));}}";
    let translated = new_java2rust::translate_source_with_facts(source, &facts);
    assert!(
        translated.diagnostics.has_errors(),
        "an arity-only competing mapping cannot certify byte-to-declared-int/long widening"
    );
}
