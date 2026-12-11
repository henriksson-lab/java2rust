use translated::{
    Exp4jValueTokenCaller, JavaCodeUnit, JavaString, NumberToken, Token, VariableToken,
};

fn chars(input: &str) -> Vec<JavaCodeUnit> {
    input.encode_utf16().map(JavaCodeUnit).collect()
}

fn failure(label: &str, expression: Option<Vec<JavaCodeUnit>>, offset: i32, len: i32) {
    let error = NumberToken::new_char_array_int_int(expression, offset, len)
        .err()
        .expect("Java construction must fail");
    println!("{label}={}", error.get_class().get_name());
}

fn main() {
    println!(
        "tags={}|{}|{}|{}|{}|{}|{}",
        Token::TOKEN_NUMBER,
        Token::TOKEN_OPERATOR,
        Token::TOKEN_FUNCTION,
        Token::TOKEN_PARENTHESES_OPEN,
        Token::TOKEN_PARENTHESES_CLOSE,
        Token::TOKEN_VARIABLE,
        Token::TOKEN_SEPARATOR,
    );
    let zero = NumberToken::new_double(-0.0);
    let sliced = NumberToken::new_char_array_int_int(Some(chars("xx12.5yy")), 2, 4).unwrap();
    println!(
        "number={:x}|{:x}|{}",
        zero.get_value().to_bits(),
        sliced.get_value().to_bits(),
        Exp4jValueTokenCaller::tag(sliced.into()),
    );
    let smallest = NumberToken::new_char_array_int_int(Some(chars("x4.9e-324")), 1, 8).unwrap();
    println!("subnormal={:x}", smallest.get_value().to_bits());
    let name = JavaString::from("coordinate");
    let variable = VariableToken::new(Some(name.clone()));
    let retained = variable.get_name().unwrap();
    println!(
        "variable={}|{}|{}",
        String::from_utf16(retained.units()).unwrap(),
        retained.java_identity_eq(&name),
        Exp4jValueTokenCaller::tag(variable.into()),
    );
    assert_eq!(
        Exp4jValueTokenCaller::number_tag(0.0),
        i32::from(Token::TOKEN_NUMBER)
    );
    assert_eq!(
        Exp4jValueTokenCaller::variable_tag(name),
        i32::from(Token::TOKEN_VARIABLE)
    );
    println!("null-name={}", Exp4jValueTokenCaller::null_name());
    let slice_order = Exp4jValueTokenCaller::slice_order().unwrap();
    println!(
        "slice-order={}",
        String::from_utf16(slice_order.units()).unwrap()
    );
    failure("bad-number", Some(chars("x")), 0, 1);
    failure("bounds", Some(chars("1")), 1, 1);
    failure("null-array", None, 0, 0);
}
