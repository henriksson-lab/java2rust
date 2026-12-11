use translated::PeekIteratorCaller as Caller;

fn main() {
    println!(
        "interface-cache={}",
        Caller::interface_shares_cache().unwrap()
    );
    let removal = Caller::interface_remove().unwrap_err();
    println!("interface-remove={}", removal.get_class().get_name());
    println!("null-backing={}", Caller::retains_null_backing());
    let error = Caller::null_backing_has_next().unwrap_err();
    println!(
        "null-has-next={}|{}",
        error.get_class().get_name(),
        error.message().scalar_string().unwrap()
    );
}
