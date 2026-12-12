fn main() {
    let result = translated::JahmmRandomStaticCaller::exercise().unwrap();
    println!("{}", result.scalar_string().unwrap());
}
