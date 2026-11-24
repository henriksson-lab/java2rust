#[path="common/mod.rs"] mod common;
#[test]
fn field_only() {
 let source=include_str!("fixtures/class_initialization/FieldOnlyEntry.java");
 common::verify_java_sources_zero_contract("FieldOnlyEntry",&[("tests/fixtures/class_initialization/FieldOnlyEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_field_only",&[new_java2rust::BatchSource::new("FieldOnlyEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::FieldOnlyEntry::run().value(),12);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn failure() {
 let source=include_str!("fixtures/class_initialization/FailureEntry.java");
 common::verify_java_sources_zero_contract("FailureEntry",&[("tests/fixtures/class_initialization/FailureEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_failure",&[new_java2rust::BatchSource::new("FailureEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::FailureEntry::run().value(),12);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn defaults() {
 let source=include_str!("fixtures/class_initialization/DefaultEntry.java");
 common::verify_java_sources_zero_contract("DefaultEntry",&[("tests/fixtures/class_initialization/DefaultEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_defaults",&[new_java2rust::BatchSource::new("DefaultEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::DefaultEntry::run().value(),7);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn allocation_order() {
 let source=include_str!("fixtures/class_initialization/AllocationOrderEntry.java");
 common::verify_java_sources_zero_contract("AllocationOrderEntry",&[("tests/fixtures/class_initialization/AllocationOrderEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_allocation_order",&[new_java2rust::BatchSource::new("AllocationOrderEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::AllocationOrderEntry::run().value(),12);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn write() {
 let source=include_str!("fixtures/class_initialization/WriteEntry.java");
 common::verify_java_sources_zero_contract("WriteEntry",&[("tests/fixtures/class_initialization/WriteEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_write",&[new_java2rust::BatchSource::new("WriteEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::WriteEntry::run().value(),1);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn reference_defaults() {
 let source=include_str!("fixtures/class_initialization/ReferenceDefaultsEntry.java");
 common::verify_java_sources_zero_contract("ReferenceDefaultsEntry",&[("tests/fixtures/class_initialization/ReferenceDefaultsEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_reference_defaults",&[new_java2rust::BatchSource::new("ReferenceDefaultsEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::ReferenceDefaultsEntry::run().value(),1);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn source_error_identity_and_nonvirtual_diagnostic() {
 let source=include_str!("fixtures/class_initialization/SourceErrorEntry.java");
 common::verify_java_sources_zero_contract("SourceErrorEntry",&[("tests/fixtures/class_initialization/SourceErrorEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_source_error",&[new_java2rust::BatchSource::new("SourceErrorEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::SourceErrorEntry::run().value(),0);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn prepared_generic_producer_headers() {
 let source=include_str!("fixtures/class_initialization/PreparedProducerEntry.java");
 common::verify_java_sources_zero_contract("PreparedProducerEntry",&[("tests/fixtures/class_initialization/PreparedProducerEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_prepared_producers",&[new_java2rust::BatchSource::new("PreparedProducerEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::PreparedProducerEntry::run().value(),0);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn superclass_and_default_interface_order() {
 let source=include_str!("fixtures/class_initialization/HierarchyOrderEntry.java");
 common::verify_java_sources_zero_contract("HierarchyOrderEntry",&[("tests/fixtures/class_initialization/HierarchyOrderEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_hierarchy_order",&[new_java2rust::BatchSource::new("HierarchyOrderEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::HierarchyOrderEntry::run().value(),41235);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn clone_default_field_origins_preserve_shallow_headers() {
 let source=include_str!("fixtures/CloneDefaultsEntry.java");
 common::verify_java_sources_zero_contract("CloneDefaultsEntry",&[("tests/fixtures/CloneDefaultsEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_clone_defaults",&[new_java2rust::BatchSource::new("CloneDefaultsEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::CloneDefaultsEntry::run().value(),0);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn completed_initialized_assignment_keeps_one_original_header() {
 let source=include_str!("fixtures/class_initialization/CompletedAssignmentEntry.java");
 common::verify_java_sources_zero_contract("CompletedAssignmentEntry",&[("tests/fixtures/class_initialization/CompletedAssignmentEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_completed_assignment",&[new_java2rust::BatchSource::new("CompletedAssignmentEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::CompletedAssignmentEntry::run().value(),0);}}
 fn main(){probe::run();}
 "#);
}

#[test]
fn completed_nullable_header_recovery_preserves_value_and_error() {
 let source=include_str!("fixtures/class_initialization/CompletedRecoveryEntry.java");
 common::verify_java_sources_zero_contract("CompletedRecoveryEntry",&[("tests/fixtures/class_initialization/CompletedRecoveryEntry.java",source)]);
 common::cargo_run_translated_batch_sources("class_initialization_completed_recovery",&[new_java2rust::BatchSource::new("CompletedRecoveryEntry.java",source)],r#"
 mod probe { trait Exit {fn value(self)->i32;} impl Exit for i32{fn value(self)->i32{self}} impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}} pub fn run(){assert_eq!(translated::CompletedRecoveryEntry::run().value(),0);}}
 fn main(){probe::run();}
 "#);
}
