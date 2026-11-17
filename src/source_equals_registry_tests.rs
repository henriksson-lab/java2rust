use super::*;

#[test]
fn standalone_registry_without_emission_recipe_has_no_missing_trait_call_or_identity_grant() {
    let parsed = crate::parser::parse_java_source("class MissingEquality { }");
    let mut facts = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics).facts;
    facts.storage_strategies.insert("MissingEquality".into(), crate::storage_strategy::TypeStorageFacts::default().with_escape(crate::storage_strategy::Escape::Stored));
    let arms = source_erased_object_equals_downcasts(&[&parsed.program], &facts, None, None);
    assert!(arms.contains("PendingReceiverOperation"), "known SOURCE operation must remain explicitly unproved: {arms}");
    assert!(!arms.contains("JavaObjectEquals::"), "no emitted impl means no trait reference: {arms}");
    let translation = crate::translate_source("import java.util.*; class EqualityRegistryRuntimeAnchor {static final List<String> values=new ArrayList<String>();static boolean query(String value){return values.contains(value);}}");
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let body = format!(r#"
mod missing_equals_registry_probe {{
use super::*;
struct MissingEquality;
fn dispatch(left:&dyn std::any::Any)->JavaObjectEqualsDispatch {{
{arms}
    JavaObjectEqualsDispatch::NotApplicable
}}
pub fn run() {{
    let value=std::rc::Rc::new(MissingEquality);
    assert!(matches!(dispatch(&value),JavaObjectEqualsDispatch::PendingReceiverOperation));
}}
}}
fn main() {{ missing_equals_registry_probe::run(); }}
"#);
    let source = format!("{}\n{body}", translation.rust);
    let directory = std::env::temp_dir().join(format!("java2rust-equals-registry-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&directory).unwrap();
    let path=directory.join("probe.rs");let executable=directory.join("probe");std::fs::write(&path,source).unwrap();
    let mut libraries=Vec::new();
    for bundle in translation.runtime_bundles() {
        let export=directory.join(format!("runtime-{}",bundle.name()));bundle.write_to(&export).unwrap();
        let name=bundle.cargo_package_name().replace('-',"_");let library=directory.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name)
            .args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");
    command.args(["--edition=2024","--crate-name","missing_equals_registry_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&executable);
    for (name,library) in &libraries { command.arg("--extern").arg(format!("{name}={}",library.display())); }
    let compiled=command.output().unwrap();
    assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());
    let observed=std::process::Command::new(&executable).output().unwrap();
    assert!(observed.status.success(),"{}; retained {}",String::from_utf8_lossy(&observed.stderr),directory.display());
    std::fs::remove_dir_all(directory).unwrap();
}
