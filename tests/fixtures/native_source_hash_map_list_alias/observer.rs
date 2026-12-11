fn main() {
    let rows = translated::PinnedListMapAliasControl::probe().unwrap();
    println!("{}", String::from_utf16(rows.units()).unwrap());
}
