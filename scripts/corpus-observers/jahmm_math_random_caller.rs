mod probe {
    use translated::JahmmMathRandomCaller;

    pub fn run() {
        println!(
            "stock={}|{}",
            JahmmMathRandomCaller::short_name_in_range(),
            JahmmMathRandomCaller::qualified_in_range()
        );
    }
}

fn main() {
    probe::run();
}
