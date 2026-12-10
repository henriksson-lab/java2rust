fn main() {
    let value = translated::RetainedCloseBinding::probe().unwrap();
    println!("{}", String::from_utf16(value.units()).unwrap());
}
