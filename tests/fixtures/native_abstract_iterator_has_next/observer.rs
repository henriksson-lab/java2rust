fn main() {
    let value = translated::VirtualHasNextCursor::probe().unwrap();
    println!("{}", String::from_utf16(value.units()).unwrap());
}
