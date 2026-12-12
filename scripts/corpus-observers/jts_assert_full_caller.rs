mod probe {
    use translated::{JavaString, JtsAssertFullCaller};

    fn scalar(value: JavaString) -> String {
        String::from_utf16(value.payload().units()).expect("scalar oracle output")
    }

    pub fn run() {
        let cases = [
            "true",
            "true-message",
            "false",
            "false-message",
            "equals-success",
            "equals-failure",
            "equals-failure-no-message",
            "equals-null-receiver",
            "never",
            "never-message",
        ];
        for (scenario, name) in (0..).zip(cases) {
            let output = JtsAssertFullCaller::observe(scenario).expect("caught RuntimeException");
            println!("{name}={}", scalar(output));
        }
        let output = JtsAssertFullCaller::constructors().expect("exception constructors");
        println!("construct={}", scalar(output));
    }
}

fn main() {
    probe::run();
}
