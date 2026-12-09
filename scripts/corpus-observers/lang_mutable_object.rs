mod result {
    pub trait CheckedMain {
        fn finish(self);
    }

    impl CheckedMain for () {
        fn finish(self) {}
    }

    impl CheckedMain for Result<(), translated::JavaException> {
        fn finish(self) {
            self.expect("translated MutableObject observer");
        }
    }
}

fn main() {
    use result::CheckedMain;
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    translated::java_native_process_install_classpath_properties(vec![]).unwrap();
    translated::JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
    let _ = translated::java_class_initialization_register_current_thread_name("main".into());
    translated::LangMutableObjectOracle::main(&[]).finish();
}
