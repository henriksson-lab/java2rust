use translated::JtsQuadtreeIntervalBitsCaller as Caller;

fn main() {
    let error = Caller::null_peer().unwrap_err();
    println!(
        "null-peer={}|{}",
        error.get_class().get_name(),
        error.message().scalar_string().unwrap()
    );
    let display = Caller::masked_display();
    println!("masked-display={}", display.scalar_string().unwrap());
}
