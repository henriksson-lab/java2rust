#[path = "common/mod.rs"]
mod common;
const SOURCE:&str=include_str!("fixtures/DefaultHeaderProbe.java");
const ADAPTER:&str=r#"
mod default_header_parity_probe {
 use super::*;
 trait ExitValue { fn value(self)->i32; }
 impl ExitValue for i32 { fn value(self)->i32{self} }
 impl<E:std::fmt::Debug> ExitValue for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
 pub fn check(){assert_eq!(DefaultHeaderProbe::run().value(),17);}
}
"#;
#[test]
fn default_producer_local_header_preserves_original_java_standalone(){
 let tests: &'static str=Box::leak(format!("{ADAPTER}\n#[test] fn actual_header_aliases() {{ default_header_parity_probe::check(); }}\n").into_boxed_str());
 common::verify_java_fixture_zero_contract("default_producer_local_header","DefaultHeaderProbe","tests/fixtures/DefaultHeaderProbe.java",SOURCE,tests);
}
#[test]
fn default_producer_local_header_preserves_original_java_production(){
 common::verify_java_sources_zero_contract("DefaultHeaderProbe",&[("tests/fixtures/DefaultHeaderProbe.java",SOURCE)]);
 let harness=format!("use translated::*;\n{ADAPTER}\nfn main() {{default_header_parity_probe::check();println!(\"0\");}}\n");
 let(observed,_)=common::cargo_observe_translated_batch_sources("default_producer_local_header_production",&[new_java2rust::BatchSource::new("DefaultHeaderProbe.java",SOURCE)],&harness);
 assert_eq!(observed.stdout,"0\n");
}
