/// Owning reference to the formatting symbols consumed by Java decimal
/// formatters. Strings retain their original UTF-16 Java header.
#[derive(Clone, Debug)]
pub struct JavaTextDecimalFormatSymbols {
    state: std::rc::Rc<std::cell::RefCell<DecimalFormatSymbolState>>,
}

#[derive(Debug)]
struct DecimalFormatSymbolState {
    zero_digit: JavaCodeUnit,
    decimal_separator: JavaCodeUnit,
    grouping_separator: JavaCodeUnit,
    minus_sign: JavaCodeUnit,
    exponent_separator: JavaString,
    infinity: Option<JavaString>,
    nan: Option<JavaString>,
}

impl JavaTextDecimalFormatSymbols {
    pub fn java_identity_eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.state, &other.state)
    }

    pub fn from_symbols(
        zero_digit: JavaCodeUnit,
        decimal_separator: JavaCodeUnit,
        grouping_separator: JavaCodeUnit,
        minus_sign: JavaCodeUnit,
        exponent_separator: JavaString,
        infinity: Option<JavaString>,
        nan: Option<JavaString>,
    ) -> Self {
        Self {
            state: std::rc::Rc::new(std::cell::RefCell::new(DecimalFormatSymbolState {
                zero_digit,
                decimal_separator,
                grouping_separator,
                minus_sign,
                exponent_separator,
                infinity,
                nan,
            })),
        }
    }

    pub fn new_root() -> Self {
        Self::from_symbols(
            JavaCodeUnit(b'0'.into()),
            JavaCodeUnit(b'.'.into()),
            JavaCodeUnit(b','.into()),
            JavaCodeUnit(b'-'.into()),
            JavaString::intern_literal("E"),
            Some(JavaString::intern_literal("∞")),
            Some(JavaString::intern_literal("NaN")),
        )
    }

    pub fn get_zero_digit(&self) -> JavaCodeUnit {
        self.state.borrow().zero_digit
    }

    pub fn set_zero_digit(&self, value: JavaCodeUnit) {
        self.state.borrow_mut().zero_digit = value;
    }

    pub fn get_decimal_separator(&self) -> JavaCodeUnit {
        self.state.borrow().decimal_separator
    }

    pub fn set_decimal_separator(&self, value: JavaCodeUnit) {
        self.state.borrow_mut().decimal_separator = value;
    }

    pub fn get_grouping_separator(&self) -> JavaCodeUnit {
        self.state.borrow().grouping_separator
    }

    pub fn set_grouping_separator(&self, value: JavaCodeUnit) {
        self.state.borrow_mut().grouping_separator = value;
    }

    pub fn get_minus_sign(&self) -> JavaCodeUnit {
        self.state.borrow().minus_sign
    }

    pub fn set_minus_sign(&self, value: JavaCodeUnit) {
        self.state.borrow_mut().minus_sign = value;
    }

    pub fn get_exponent_separator(&self) -> JavaString {
        self.state.borrow().exponent_separator.clone()
    }

    pub fn set_exponent_separator_result(
        &self,
        value: Option<JavaString>,
    ) -> Result<(), JavaException> {
        let value = value.ok_or_else(|| {
            JavaException::from_open_cause_constructor("NullPointerException", None)
        })?;
        self.state.borrow_mut().exponent_separator = value;
        Ok(())
    }

    pub fn get_infinity(&self) -> Option<JavaString> {
        self.state.borrow().infinity.clone()
    }

    pub fn set_infinity(&self, value: Option<JavaString>) {
        self.state.borrow_mut().infinity = value;
    }

    pub fn get_nan(&self) -> Option<JavaString> {
        self.state.borrow().nan.clone()
    }

    pub fn set_nan(&self, value: Option<JavaString>) {
        self.state.borrow_mut().nan = value;
    }
}

impl JavaReferenceIdentity for JavaTextDecimalFormatSymbols {
    fn java_reference_identity(&self) -> *const () {
        std::rc::Rc::as_ptr(&self.state).cast()
    }
}
