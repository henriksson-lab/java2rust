use translated::IterableOnceCloseCaller;

fn main() {
    let identity =
        IterableOnceCloseCaller::closes_original_receiver().expect("checked close calls");
    println!("close-original|{identity}");
}
