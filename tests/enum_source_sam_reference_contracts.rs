#[path = "common/mod.rs"]
mod common;

mod probe {
    use super::common;
    use std::{fs, process::Command, time::{SystemTime, UNIX_EPOCH}};

    const ENTRY_OBSERVER: &str = r#"
mod __java_enum_sam_probe_entry {
    pub trait EntryOutcome { fn require_success(self); }
    impl EntryOutcome for () { fn require_success(self) {} }
    impl<E: std::fmt::Debug> EntryOutcome for Result<(), E> {
        fn require_success(self) { self.unwrap(); }
    }
}
"#;
    fn observer_main(owner: &str, library: &str) -> String {
        format!("{ENTRY_OBSERVER}\nfn main() {{ __java_enum_sam_probe_entry::EntryOutcome::require_success({library}::{owner}::main(&[])); }}\n")
    }

    pub fn standalone(owner: &str, source: &str, expected: &str) {
        let translated = new_java2rust::translate_source(source);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("enum_source_sam_{owner}_{nonce}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        // Exact tool output is the library; the separate caller only invokes
        // the unchanged Java entrypoint and observes its streams.
        fs::write(dir.join("src/lib.rs"), &translated.rust).unwrap();
        fs::write(dir.join("src/main.rs"), observer_main(owner,"fixture")).unwrap();
        let mut manifest = format!("[package]\nname=\"enum-source-sam-{nonce}\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[lib]\nname=\"fixture\"\npath=\"src/lib.rs\"\n[dependencies]\n");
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

const ORIGINAL: &str = include_str!("fixtures/EnumSourceSamFieldProbe.java");
const EXPECTED: &str = include_str!("support/enum_source_sam_field_reference.txt");

#[test]
fn enum_source_sam_defaults_aliases_and_assignment_identity_standalone() {
    probe::standalone("EnumSourceSamFieldProbe", ORIGINAL, EXPECTED);
}

#[test]
fn enum_source_sam_defaults_aliases_and_assignment_identity_production() {
    probe::production("EnumSourceSamFieldProbe", ORIGINAL, EXPECTED);
}
