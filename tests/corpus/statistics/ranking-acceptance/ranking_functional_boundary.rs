use translated::RankingFunctionalBoundaryOracle;

trait Exit {
    fn code(self) -> i32;
}
impl Exit for i32 {
    fn code(self) -> i32 {
        self
    }
}
impl<E: std::fmt::Debug> Exit for Result<i32, E> {
    fn code(self) -> i32 {
        self.expect("original Ranking functional observer")
    }
}

fn main() {
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    translated::java_native_process_install_classpath_properties(vec![])
        .expect("native Ranking bootstrap");
    let _ = translated::java_class_initialization_register_current_thread_name("main".into());
    println!("{}", RankingFunctionalBoundaryOracle::run().code());
}
