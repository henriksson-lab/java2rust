#[path = "common/mod.rs"]
mod common;

fn owned_translation(class: &str, source: &str) -> new_java2rust::Translation {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    let root = std::env::temp_dir().join(format!(
        "java2rust-anonymous-field-runtime-owned-{}-{}-{}",
        class,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join(format!("{class}.java"));
    std::fs::write(&path, source).unwrap();
    let parsed = new_java2rust::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let environment = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("owned"),
        })
        .unwrap(),
    );
    let context = environment
        .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let output = new_java2rust::translate_source_with_facts_and_original_type_context(
        source,
        &new_java2rust::facts::FactSet::default(),
        new_java2rust::OriginalTypeSelectionBinding {
            context: &context,
            units: &identities,
        },
    );
    std::fs::remove_dir_all(root).unwrap();
    output
}

#[test]
fn emitted_raw_root_header_and_erased_child_parent_capability_keep_original_allocation() {
    const CLASS: &str = "RawRootHeaderCertificateProbe";
    const SOURCE: &str = include_str!("fixtures/RawRootHeaderCertificateProbe.java");
    common::verify_java_sources_zero_contract(
        CLASS,
        &[("tests/fixtures/RawRootHeaderCertificateProbe.java", SOURCE)],
    );
    let output = owned_translation(CLASS, SOURCE);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let owner = output
        .rust
        .split("impl RawRootHeaderCertificateProbe {")
        .skip(1)
        .find(|body| body.contains("fn erase("))
        .expect("actual source owner implementation containing erase");
    let erase = owner
        .split("fn erase(")
        .nth(1)
        .expect("actual source erasure function");
    let erase = erase.split("pub fn ").next().unwrap();
    assert!(
        erase.contains(
            "with_source_interface_projection::<Box<dyn RawRootHeaderCertificateProbe_Parent>"
        ),
        "erasing Child must attach its proven Parent capability: {erase}"
    );
    common::cargo_verify_generated_modules_with_edition(
        "raw_root_header_certificate",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: output.rust,
            tests: r#"
mod raw_root_header_observer {
 use super::*;
 trait Exit { fn value(self)->i32; }
 impl Exit for i32 { fn value(self)->i32 {self} }
 impl<E:std::fmt::Debug> Exit for Result<i32,E> {fn value(self)->i32 {self.unwrap()}}
 #[test]
 fn java_source_contract() {assert_eq!(RawRootHeaderCertificateProbe::run().value(),0);}
 #[test]
 fn raw_root_adapter_copies_the_header_without_cloning_payload() {
  let raw=std::rc::Rc::new(std::cell::RefCell::new(RawRootHeaderCertificateProbe_Root::new()));
  let mut parent:Box<dyn RawRootHeaderCertificateProbe_Parent>=std::convert::Into::into(std::clone::Clone::clone(&raw));
  let mut copied=parent.clone_box();let erased=parent.clone_any();
  let original=erased.downcast_ref::<std::rc::Rc<std::cell::RefCell<RawRootHeaderCertificateProbe_Root>>>().expect("raw owning header");
  assert!(std::rc::Rc::ptr_eq(&raw,original));
  assert_eq!(parent.next(),1);assert_eq!(copied.next(),2);assert_eq!(raw.borrow().state,2);
 }
 trait IntoChild {fn child(self)->Box<dyn RawRootHeaderCertificateProbe_Child>;}
 impl IntoChild for Box<dyn RawRootHeaderCertificateProbe_Child> {fn child(self)->Self {self}}
 impl IntoChild for Option<Box<dyn RawRootHeaderCertificateProbe_Child>> {fn child(self)->Box<dyn RawRootHeaderCertificateProbe_Child>{self.unwrap()}}
 #[test]
 fn actual_erased_child_projects_parent_and_keeps_shared_state() {
  let mut child=RawRootHeaderCertificateProbe::child().child();
  let original=child.clone_any();
  let erased=RawRootHeaderCertificateProbe::erase(child.as_ref());
  let mut parent=java_source_interface_projection::<Box<dyn RawRootHeaderCertificateProbe_Parent>,_>(erased.as_ref()).expect("positive Parent capability");
  assert_eq!(child.next(),11);assert_eq!(parent.next(),12);assert_eq!(child.next(),13);
  let projected=parent.clone_any();
  let a=original.downcast_ref::<std::rc::Rc<std::cell::RefCell<RawRootHeaderCertificateProbe_Leaf>>>().unwrap();
  let b=projected.downcast_ref::<std::rc::Rc<std::cell::RefCell<RawRootHeaderCertificateProbe_Leaf>>>().unwrap();
  assert!(std::rc::Rc::ptr_eq(a,b));
 }
}
"#,
        }],
        "test",
        "2021",
    );
}
