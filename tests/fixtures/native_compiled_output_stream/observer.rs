fn main() {
    let value = translated::StreamReferenceCaller::probe().unwrap();
    println!("{}", String::from_utf16(value.units()).unwrap());
}
