mod probe {
    use translated::RankingReentry;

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
            self.expect("original Ranking reentry observer")
        }
    }

    pub fn run() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        let arguments = std::env::args().skip(1).collect::<Vec<_>>();
        let [case] = arguments.as_slice() else {
            panic!("one fixed reentry case required");
        };
        assert!(
            matches!(case.as_str(), "primitive" | "ranking"),
            "unknown reentry case"
        );
        translated::java_native_process_install_classpath_properties(vec![])
            .expect("native Ranking bootstrap");
        let _ = translated::java_class_initialization_register_current_thread_name("main".into());
        let code = match case.as_str() {
            "primitive" => RankingReentry::primitive().code(),
            "ranking" => RankingReentry::ranking().code(),
            _ => unreachable!("validated fixed reentry case"),
        };
        println!("{code}");
    }
}

fn main() {
    probe::run();
}
