mod probe {
    use translated::{
        MathStaticImportChecked as Math, MathStaticImportChecked_Shadow as Shadow,
        MathStaticImportChecked_Trace as Trace, java_double_to_string,
    };

    pub fn run() {
        println!(
            "pow={}",
            String::from_utf16(Math::power_with_trace().units()).unwrap()
        );
        println!("nested={}", java_double_to_string(Math::nested()));
        println!(
            "integral={}|{}",
            Math::int_abs(i32::MIN),
            Math::long_abs(i64::MIN)
        );
        println!(
            "signedZero={}|{}",
            Math::float_abs(-0.0).to_bits(),
            Math::double_abs(-0.0).to_bits()
        );
        println!("shadow={}", java_double_to_string(Shadow::own_abs(-3.0)));
    }
}

fn main() {
    probe::run();
}
