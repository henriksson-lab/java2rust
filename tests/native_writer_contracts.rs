mod common;

fn verify_zero(name: &str, class: &str, relative: &str, source: &str) {
    common::verify_java_sources_zero_contract(class, &[(relative, source)]);
    let main = format!(
        r#"
mod native_writer_probe {{
    trait Exit {{ fn code(self) -> i32; }}
    impl Exit for i32 {{ fn code(self) -> i32 {{ self }} }}
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {{ fn code(self) -> i32 {{ self.unwrap() }} }}
    pub fn check() {{ assert_eq!(Exit::code(translated::{class}::run()), 0); }}
}}
fn main() {{ native_writer_probe::check(); }}
"#
    );
    common::cargo_run_translated_batch_sources(
        name,
        &[new_java2rust::BatchSource::new(
            format!("{class}.java"),
            source,
        )],
        &main,
    );
}

#[test]
fn output_stream_writer_uses_selected_charset_and_replaces_unmappable_input() {
    verify_zero(
        "native_writer_charset",
        "CharsetWriterProbe",
        "tests/fixtures/native_writer_charset/CharsetWriterProbe.java",
        include_str!("fixtures/native_writer_charset/CharsetWriterProbe.java"),
    );
}

#[test]
fn output_stream_writer_buffers_bytes_retains_surrogate_and_flushes_through_writer_view() {
    verify_zero(
        "native_writer_buffering",
        "WriterBufferingProbe",
        "tests/fixtures/native_writer_buffering/WriterBufferingProbe.java",
        include_str!("fixtures/native_writer_buffering/WriterBufferingProbe.java"),
    );
}

#[test]
fn buffered_writer_base_view_flushes_and_closes_the_same_delegate() {
    verify_zero(
        "native_writer_view",
        "BufferedWriterViewProbe",
        "tests/fixtures/native_writer_view/BufferedWriterViewProbe.java",
        include_str!("fixtures/native_writer_view/BufferedWriterViewProbe.java"),
    );
}

fn verify_file_zero(
    name: &str,
    class: &str,
    relative: &str,
    source: &str,
    file_name: &str,
    creates_empty_file: bool,
) {
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    assert_eq!(std::fs::read_to_string(&input).unwrap(), source);
    let scratch = std::env::temp_dir().join(format!(
        "native-writer-file-oracle-{name}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ));
    std::fs::create_dir_all(&scratch).unwrap();
    let file = scratch.join(file_name);
    assert!(!file.exists());
    if !creates_empty_file {
        assert!(!file.parent().unwrap().exists());
    }
    let java = common::run_with_watchdog(
        Command::new("javac")
            .args(["-proc:none", "-encoding", "UTF-8", "-d"])
            .arg(&scratch)
            .arg(&input)
            .current_dir(&scratch),
        Duration::from_secs(30),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    let java = common::run_with_watchdog(
        Command::new("java")
            .arg("-cp")
            .arg(&scratch)
            .arg(class)
            .current_dir(&scratch),
        Duration::from_secs(30),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    assert_eq!(java.stdout, "0\n");
    assert_eq!(file.exists(), creates_empty_file);
    if creates_empty_file {
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 0);
    } else {
        assert!(!file.parent().unwrap().exists());
    }
    let main = format!(
        r#"
mod native_writer_probe {{
    trait Exit {{ fn code(self) -> i32; }}
    impl Exit for i32 {{ fn code(self) -> i32 {{ self }} }}
    impl<E: std::fmt::Debug> Exit for Result<i32,E> {{ fn code(self) -> i32 {{ self.unwrap() }} }}
    pub fn check() {{
        let file = std::path::Path::new({file_name:?});
        assert!(!file.exists());
        if !{creates_empty_file} {{ assert!(!file.parent().unwrap().exists()); }}
        assert_eq!(Exit::code(translated::{class}::run()), 0);
        assert_eq!(file.exists(), {creates_empty_file});
        if {creates_empty_file} {{ assert_eq!(std::fs::metadata(file).unwrap().len(), 0); }}
        else {{ assert!(!file.parent().unwrap().exists()); }}
    }}
}}
fn main() {{ native_writer_probe::check(); }}
"#
    );
    common::cargo_run_translated_batch_sources(
        name,
        &[new_java2rust::BatchSource::new(
            format!("{class}.java"),
            source,
        )],
        &main,
    );
    std::fs::remove_dir_all(scratch).unwrap();
}

#[test]
fn file_output_constructor_reports_missing_parent_before_successful_assignment() {
    verify_file_zero(
        "native_writer_file_error",
        "FileOutputConstructorProbe",
        "tests/fixtures/native_writer_file_error/FileOutputConstructorProbe.java",
        include_str!("fixtures/native_writer_file_error/FileOutputConstructorProbe.java"),
        "native-writer-missing-parent/stream.bin",
        false,
    );
}

#[test]
fn output_stream_writer_grows_its_encoder_buffer_and_commits_prior_bytes_before_more_input() {
    verify_zero(
        "native_writer_growth",
        "WriterGrowthProbe",
        "tests/fixtures/native_writer_growth/WriterGrowthProbe.java",
        include_str!("fixtures/native_writer_growth/WriterGrowthProbe.java"),
    );
}

#[test]
fn output_stream_writer_retains_failed_flush_state_retries_and_closes_once() {
    verify_file_zero(
        "native_writer_retry",
        "WriterRetryProbe",
        "tests/fixtures/native_writer_retry/WriterRetryProbe.java",
        include_str!("fixtures/native_writer_retry/WriterRetryProbe.java"),
        "native-writer-retry.bin",
        true,
    );
}

#[test]
fn buffered_writer_partial_string_range_errors_preserve_already_committed_chunks() {
    verify_zero(
        "native_writer_partial_range",
        "BufferedWriterPartialRangeProbe",
        "tests/fixtures/native_writer_partial_range/BufferedWriterPartialRangeProbe.java",
        include_str!("fixtures/native_writer_partial_range/BufferedWriterPartialRangeProbe.java"),
    );
}

#[test]
fn buffered_writer_identity_and_appendable_views_retain_one_buffer_and_close_state() {
    verify_zero(
        "native_writer_identity",
        "BufferedWriterIdentityProbe",
        "tests/fixtures/native_writer_identity/BufferedWriterIdentityProbe.java",
        include_str!("fixtures/native_writer_identity/BufferedWriterIdentityProbe.java"),
    );
}
