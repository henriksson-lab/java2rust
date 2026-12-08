use translated::CodecHexSuccessfulCharsetOracle;
fn main() {
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    translated::java_native_process_install_classpath_properties(vec![])
        .expect("native custom Charset classpath bootstrap");
    translated::JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath
        .install()
        .expect("explicit JDK19 ordinary-classpath deployment");
    let _ = translated::java_class_initialization_register_current_thread_name("main".into());
    CodecHexSuccessfulCharsetOracle::main(&[]).expect("translated custom Charset observer");
}
