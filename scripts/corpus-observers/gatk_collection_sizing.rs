use translated::{JavaException, SetSizeUtils};

fn observe(result: Result<i32, JavaException>) -> String {
    match result {
        Ok(size) => size.to_string(),
        Err(error) => {
            assert_eq!(error.class_name(), "IllegalArgumentException");
            String::from_utf16(error.get_message().unwrap().units()).unwrap()
        }
    }
}

fn main() {
    let table = SetSizeUtils::__static_legal_sizes().unwrap().unwrap();
    let sizes = table.lock().unwrap().clone();
    for size in sizes {
        let size = i64::from(size);
        println!(
            "table={size}|{}|{}|{}|{}",
            observe(SetSizeUtils::get_legal_size_above_long(size - 1)),
            observe(SetSizeUtils::get_legal_size_above_long(size)),
            observe(SetSizeUtils::get_legal_size_below_long(size)),
            observe(SetSizeUtils::get_legal_size_below_long(size + 1)),
        );
    }
    for size in [-1, 0, 125, 250, 251, 252, 1000, 100000, i64::MAX] {
        for factor in [0.5, 0.75, 1.5] {
            println!(
                "load={size},{factor}|{}|{}",
                observe(SetSizeUtils::get_legal_size_above_long_double(size, factor)),
                observe(SetSizeUtils::get_legal_size_below_long_double(size, factor)),
            );
        }
    }
    let original = std::mem::replace(&mut table.lock().unwrap()[0], 257);
    let above = SetSizeUtils::get_legal_size_above_long(250);
    let below = SetSizeUtils::get_legal_size_below_long(258);
    table.lock().unwrap()[0] = original;
    println!("arrayMutation={}|{}", above.unwrap(), below.unwrap());
}
