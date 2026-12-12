use translated::IterableOnceCaller;

fn main() {
    for value in [
        IterableOnceCaller::direct().expect("checked direct path"),
        IterableOnceCaller::for_loop().expect("checked enhanced-for path"),
    ] {
        print!(
            "{}",
            String::from_utf16(value.payload().units()).expect("scalar oracle output")
        );
    }
}
