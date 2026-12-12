mod probe {
    use translated::JtsAssertCaller;

    pub fn run() {
        for scenario in 0..5 {
            let result = JtsAssertCaller::exercise(scenario).expect("caught RuntimeException");
            let output =
                String::from_utf16(result.payload().units()).expect("scalar oracle output");
            println!("{output}");
        }
    }
}

fn main() {
    probe::run();
}
