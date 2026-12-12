fn main() {
    let result = translated::JahmmRandomObjectCaller::exercise().unwrap();
    println!("{}", result.scalar_string().unwrap());
}
