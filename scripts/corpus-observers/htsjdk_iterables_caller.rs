mod probe {
    use translated::{IterablesCaller as Caller, JavaException, JavaIterator, JavaString};

    fn failure<T>(label: &str, result: Result<T, JavaException>) {
        let error = result.err().expect("Java cursor access must fail");
        println!("{label}|{}", error.get_class().get_name());
    }

    pub fn run() {
        let cursor = JavaIterator::new_live(
            || Ok(false),
            || Err(JavaException::new("NoSuchElementException", "empty")),
            || {
                Err(JavaException::new(
                    "UnsupportedOperationException",
                    "remove",
                ))
            },
        );
        let independent = Caller::independent(Some(cursor), JavaString::fresh("extra")).unwrap();
        println!("independent|{independent}");

        failure("null-iterator", Caller::null_iterator());
        failure("null-iterable", Caller::null_iterable());
        failure("missing-cursor", Caller::missing_cursor());
    }
}

fn main() {
    probe::run();
}
