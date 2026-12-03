use translated::CodecBinaryOracle;

fn main() {
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    translated::java_native_process_install_classpath_properties(vec![])
        .expect("native Codec bootstrap");
    let _ = translated::java_class_initialization_register_current_thread_name("main".into());
    CodecBinaryOracle::run().expect("translated original Codec observer");
}
