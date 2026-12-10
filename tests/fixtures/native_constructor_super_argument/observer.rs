mod probe {
    use translated::{ConstructorChildState, JavaString};

    pub fn run() {
        let checked = ConstructorChildState::<JavaString>::new(None)
            .err()
            .is_some_and(|error| error.is_instance(&["IllegalArgumentException"]));
        let present = ConstructorChildState::new(Some(JavaString::fresh("value"))).unwrap();
        println!("{checked}|{}", present.same());
    }
}

fn main() {
    probe::run();
}
