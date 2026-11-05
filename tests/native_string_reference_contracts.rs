#[path = "common/mod.rs"]
mod common;

mod probe {
    use super::common;
    use std::{fs, process::Command, time::{SystemTime, UNIX_EPOCH}};

    const ENTRY_OBSERVER: &str = r#"
mod __java_reference_probe_entry {
    pub trait EntryOutcome { fn require_success(self); }
    impl EntryOutcome for () { fn require_success(self) {} }
    impl<E: std::fmt::Debug> EntryOutcome for Result<(), E> {
        fn require_success(self) { self.unwrap(); }
    }
}
"#;
    fn observer_main(owner: &str, library: &str) -> String {
        format!("{ENTRY_OBSERVER}\nfn main() {{ __java_reference_probe_entry::EntryOutcome::require_success({library}::{owner}::main(&[])); }}\n")
    }

    pub fn standalone(owner: &str, source: &str, expected: &str) {
        let translated = new_java2rust::translate_source(source);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let declaration = translated.rust.find(&format!("impl {owner}")).expect("actual source implementation");
        if owner.contains("Identity") {
            assert!(translated.rust[declaration..].contains("java_reference_equals"), "actual source identity must use canonical reference semantics");
        }
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("native_string_reference_{owner}_{nonce}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        // Exact tool output is the library; the separate caller only invokes
        // the unchanged Java entrypoint and observes its streams.
        fs::write(dir.join("src/lib.rs"), &translated.rust).unwrap();
        fs::write(dir.join("src/main.rs"), observer_main(owner,"fixture")).unwrap();
        let mut manifest = format!("[package]\nname=\"native-string-reference-{nonce}\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[lib]\nname=\"fixture\"\npath=\"src/lib.rs\"\n[dependencies]\n");
        for bundle in new_java2rust::runtime_assets::RuntimeBundle::required_by_rust(&translated.rust) {
            let target=dir.join(format!("java-runtime-{}",bundle.name()));
            bundle.write_to(&target).unwrap();
            manifest.push_str(&format!("{}={{path={:?}}}\n",bundle.cargo_package_name(),bundle.cargo_path_at(&target)));
        }
        fs::write(dir.join("Cargo.toml"),manifest).unwrap();
        let mut command=Command::new(env!("CARGO"));
        command.args(["run","--quiet","--offline","-j","2"])
            .current_dir(&dir).env("CARGO_TARGET_DIR",dir.join("target"))
            .env_remove("CARGO_MAKEFLAGS").env_remove("MAKEFLAGS");
        let output=common::run_with_watchdog(&mut command,common::generated_crate_verify_timeout());
        if !output.status.is_some_and(|status|status.success()) || output.stdout!=expected {
            common::keep_sources_discard_build_artifacts(&dir);
            panic!("{owner} exact standalone observation failed\nstdout:{}\nstderr:{}\nfixture:{}",output.stdout,output.stderr,dir.display());
        }
        fs::remove_dir_all(dir).unwrap();
    }
    pub fn production(owner:&str,source:&str,expected:&str) {
        let (output,_)=common::cargo_observe_translated_batch_sources(owner,
            &[new_java2rust::BatchSource::new(format!("{owner}.java"),source)],
            &observer_main(owner,"translated"));
        assert_eq!(output.stdout,expected,"unchanged original Java observation");
    }
}

const CAST:&str=include_str!("fixtures/NativeStringCastBoundaryProbe.java");
const CAST_EXPECTED:&str=include_str!("support/native_string_cast_boundary_reference.txt");
const DISTINCT:&str=include_str!("fixtures/QualifiedStringIdentityProbe.java");
const DISTINCT_EXPECTED:&str=include_str!("support/qualified_string_identity_reference.txt");
const LOCAL:&str=include_str!("fixtures/ReferenceIdentityStagingProbe.java");
const LOCAL_EXPECTED:&str=include_str!("support/reference_identity_staging_reference.txt");
const STATIC:&str=include_str!("fixtures/StaticReferenceIdentityStagingProbe.java");
const STATIC_EXPECTED:&str=include_str!("support/static_reference_identity_staging_reference.txt");

#[test]fn native_string_checked_cast_boundaries_standalone(){probe::standalone("NativeStringCastBoundaryProbe",CAST,CAST_EXPECTED);}
#[test]fn native_string_checked_cast_boundaries_production(){probe::production("NativeStringCastBoundaryProbe",CAST,CAST_EXPECTED);}
#[test]fn qualified_string_distinct_identity_standalone(){probe::standalone("QualifiedStringIdentityProbe",DISTINCT,DISTINCT_EXPECTED);}
#[test]fn qualified_string_distinct_identity_production(){probe::production("QualifiedStringIdentityProbe",DISTINCT,DISTINCT_EXPECTED);}
#[test]fn native_text_identity_rhs_staging_standalone(){probe::standalone("ReferenceIdentityStagingProbe",LOCAL,LOCAL_EXPECTED);}
#[test]fn native_text_identity_rhs_staging_production(){probe::production("ReferenceIdentityStagingProbe",LOCAL,LOCAL_EXPECTED);}
// Static input is an actual JVM contract; its generated Local/Sync domain is
// observed at runtime-gate entry, never inferred from the source's static flag.
#[test]fn native_text_identity_static_rhs_staging_standalone(){probe::standalone("StaticReferenceIdentityStagingProbe",STATIC,STATIC_EXPECTED);}
#[test]fn native_text_identity_static_rhs_staging_production(){probe::production("StaticReferenceIdentityStagingProbe",STATIC,STATIC_EXPECTED);}

const FORMAT_SNAPSHOT:&str=include_str!("fixtures/FormatterArgumentReferenceSnapshotProbe.java");
const FORMAT_SNAPSHOT_EXPECTED:&str=include_str!("support/formatter_argument_reference_snapshot_reference.txt");
#[test]fn formatter_indexed_argument_reference_snapshot_standalone(){probe::standalone("FormatterArgumentReferenceSnapshotProbe",FORMAT_SNAPSHOT,FORMAT_SNAPSHOT_EXPECTED);}
#[test]fn formatter_indexed_argument_reference_snapshot_production(){probe::production("FormatterArgumentReferenceSnapshotProbe",FORMAT_SNAPSHOT,FORMAT_SNAPSHOT_EXPECTED);}

#[test] fn native_string_constructor_field_retention_standalone(){probe::standalone("ConstructorNativeViewFieldProbe",include_str!("fixtures/ConstructorNativeViewFieldProbe.java"),include_str!("support/ConstructorNativeViewFieldProbe_reference.txt"));}
#[test] fn native_string_constructor_field_retention_production(){probe::production("ConstructorNativeViewFieldProbe",include_str!("fixtures/ConstructorNativeViewFieldProbe.java"),include_str!("support/ConstructorNativeViewFieldProbe_reference.txt"));}

#[test] fn qualified_native_string_static_initial_values_standalone(){probe::standalone("QualifiedStaticStringFieldProbe",include_str!("fixtures/QualifiedStaticStringFieldProbe.java"),include_str!("support/QualifiedStaticStringFieldProbe_reference.txt"));}
#[test] fn qualified_native_string_static_initial_values_production(){probe::production("QualifiedStaticStringFieldProbe",include_str!("fixtures/QualifiedStaticStringFieldProbe.java"),include_str!("support/QualifiedStaticStringFieldProbe_reference.txt"));}

#[test] fn native_string_compound_field_location_standalone(){probe::standalone("NativeStringCompoundFieldOrderProbe",include_str!("fixtures/NativeStringCompoundFieldOrderProbe.java"),include_str!("support/NativeStringCompoundFieldOrderProbe_reference.txt"));}
#[test] fn native_string_compound_field_location_production(){probe::production("NativeStringCompoundFieldOrderProbe",include_str!("fixtures/NativeStringCompoundFieldOrderProbe.java"),include_str!("support/NativeStringCompoundFieldOrderProbe_reference.txt"));}

#[test] fn native_string_plain_field_location_standalone(){probe::standalone("NativeStringPlainFieldOrderProbe",include_str!("fixtures/NativeStringPlainFieldOrderProbe.java"),include_str!("support/NativeStringPlainFieldOrderProbe_reference.txt"));}
#[test] fn native_string_plain_field_location_production(){probe::production("NativeStringPlainFieldOrderProbe",include_str!("fixtures/NativeStringPlainFieldOrderProbe.java"),include_str!("support/NativeStringPlainFieldOrderProbe_reference.txt"));}

#[test] fn compound_assignment_original_semantics_standalone(){probe::standalone("CompoundAssignmentSemanticsProbe",include_str!("fixtures/CompoundAssignmentSemanticsProbe.java"),include_str!("support/CompoundAssignmentSemanticsProbe_reference.txt"));}
#[test] fn compound_assignment_original_semantics_production(){probe::production("CompoundAssignmentSemanticsProbe",include_str!("fixtures/CompoundAssignmentSemanticsProbe.java"),include_str!("support/CompoundAssignmentSemanticsProbe_reference.txt"));}

#[test] fn compound_assignment_numeric_conversion_standalone(){probe::standalone("CompoundNumericConversionProbe",include_str!("fixtures/CompoundNumericConversionProbe.java"),include_str!("support/CompoundNumericConversionProbe_reference.txt"));}

#[test] fn compound_assignment_numeric_conversion_production(){probe::production("CompoundNumericConversionProbe",include_str!("fixtures/CompoundNumericConversionProbe.java"),include_str!("support/CompoundNumericConversionProbe_reference.txt"));}

#[test] fn native_string_compound_result_header_alias_standalone(){probe::standalone("NativeStringCompoundValueProbe",include_str!("fixtures/NativeStringCompoundValueProbe.java"),include_str!("support/NativeStringCompoundValueProbe_reference.txt"));}

#[test] fn native_string_compound_result_header_alias_production(){probe::production("NativeStringCompoundValueProbe",include_str!("fixtures/NativeStringCompoundValueProbe.java"),include_str!("support/NativeStringCompoundValueProbe_reference.txt"));}

#[test] fn native_boxed_compound_old_snapshot_standalone(){probe::standalone("NativeBoxedCompoundProbe",include_str!("fixtures/NativeBoxedCompoundProbe.java"),include_str!("support/NativeBoxedCompoundProbe_reference.txt"));}

#[test] fn native_boxed_compound_old_snapshot_production(){probe::production("NativeBoxedCompoundProbe",include_str!("fixtures/NativeBoxedCompoundProbe.java"),include_str!("support/NativeBoxedCompoundProbe_reference.txt"));}

#[test] fn array_row_capture_preserves_original_selected_row_standalone(){probe::standalone("ArrayRowCaptureProbe",include_str!("fixtures/ArrayRowCaptureProbe.java"),include_str!("support/ArrayRowCaptureProbe_reference.txt"));}

#[test] fn array_row_capture_preserves_original_selected_row_production(){probe::production("ArrayRowCaptureProbe",include_str!("fixtures/ArrayRowCaptureProbe.java"),include_str!("support/ArrayRowCaptureProbe_reference.txt"));}

#[test] fn constructor_compound_preserves_declaration_initialization_phase_standalone(){probe::standalone("ConstructorCompoundInitializationProbe",include_str!("fixtures/ConstructorCompoundInitializationProbe.java"),include_str!("support/ConstructorCompoundInitializationProbe_reference.txt"));}

#[test] fn constructor_compound_preserves_declaration_initialization_phase_production(){probe::production("ConstructorCompoundInitializationProbe",include_str!("fixtures/ConstructorCompoundInitializationProbe.java"),include_str!("support/ConstructorCompoundInitializationProbe_reference.txt"));}

#[test] fn native_string_equals_receiver_argument_order_standalone(){probe::standalone("NativeStringEqualsOrderProbe",include_str!("fixtures/NativeStringEqualsOrderProbe.java"),include_str!("support/NativeStringEqualsOrderProbe_reference.txt"));}

#[test] fn native_string_equals_receiver_argument_order_production(){probe::production("NativeStringEqualsOrderProbe",include_str!("fixtures/NativeStringEqualsOrderProbe.java"),include_str!("support/NativeStringEqualsOrderProbe_reference.txt"));}

#[test] fn boxed_numeric_identity_snapshots_original_headers_standalone(){probe::standalone("BoxedIdentitySnapshotProbe",include_str!("fixtures/BoxedIdentitySnapshotProbe.java"),include_str!("support/BoxedIdentitySnapshotProbe_reference.txt"));}

#[test] fn boxed_numeric_identity_snapshots_original_headers_production(){probe::production("BoxedIdentitySnapshotProbe",include_str!("fixtures/BoxedIdentitySnapshotProbe.java"),include_str!("support/BoxedIdentitySnapshotProbe_reference.txt"));}

#[test] fn native_string_equals_temp_preserves_source_argument_standalone(){probe::standalone("NativeStringEqualsNameProbe",include_str!("fixtures/NativeStringEqualsNameProbe.java"),include_str!("support/NativeStringEqualsNameProbe_reference.txt"));}

#[test] fn native_string_equals_temp_preserves_source_argument_production(){probe::production("NativeStringEqualsNameProbe",include_str!("fixtures/NativeStringEqualsNameProbe.java"),include_str!("support/NativeStringEqualsNameProbe_reference.txt"));}

#[test] fn native_string_class_metadata_preserves_receiver_evaluation_standalone(){probe::standalone("NativeStringClassProbe",include_str!("fixtures/NativeStringClassProbe.java"),include_str!("support/NativeStringClassProbe_reference.txt"));}

#[test] fn native_string_class_metadata_preserves_receiver_evaluation_production(){probe::production("NativeStringClassProbe",include_str!("fixtures/NativeStringClassProbe.java"),include_str!("support/NativeStringClassProbe_reference.txt"));}
