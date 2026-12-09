use std::rc::Rc;
use translated::{DoubleFormat, DoubleFormat_Builder, JavaCodeUnit, JavaString, JavaTextDecimalFormatSymbols};

fn text(value: JavaString) -> String {
    String::from_utf16(value.payload().units()).expect("valid oracle text")
}

fn main() {
    assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
    translated::java_native_process_install_classpath_properties(vec![]).unwrap();
    translated::JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
    let _ = translated::java_class_initialization_register_current_thread_name("main".into());
    let builder = DoubleFormat::SCIENTIFIC.builder();
    DoubleFormat_Builder::always_include_exponent_with_outer(Rc::clone(&builder), true);
    let symbols = JavaTextDecimalFormatSymbols::new_root();
    symbols.set_decimal_separator(JavaCodeUnit(u16::from(b':')));
    symbols.set_minus_sign(JavaCodeUnit(u16::from(b'!')));
    symbols.set_exponent_separator_result(Some(JavaString::from_scalar("exp"))).unwrap();
    symbols.set_infinity(None);
    let check = |label| {
        let exception = match DoubleFormat_Builder::format_symbols_with_outer(
            Rc::clone(&builder), Some(symbols.clone()),
        ) {
            Err(exception) => exception,
            Ok(_) => panic!("the invalid symbol must raise a Java exception"),
        };
        assert_eq!(exception.class_name(), "NullPointerException");
        let formatter = DoubleFormat_Builder::build_with_outer(Rc::clone(&builder)).unwrap();
        println!("{label}|{}|{}|{}|{}",
            text(exception.get_message().unwrap()), text(formatter.apply_result(-1.25).unwrap()),
            text(formatter.apply_result(f64::NEG_INFINITY).unwrap()), text(formatter.apply_result(f64::NAN).unwrap()));
    };
    check("infinity");
    symbols.set_infinity(Some(JavaString::from_scalar("inf")));
    symbols.set_nan(None);
    symbols.set_decimal_separator(JavaCodeUnit(u16::from(b',')));
    check("nan");
}
