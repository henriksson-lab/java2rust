
/// An owning Java reference. Rust cloning copies this reference. Java's
/// BitSet.clone creates a new allocation and has its own entry point.
#[derive(Clone, Debug)]
pub struct BitSet {
    words: std::rc::Rc<std::cell::RefCell<BitSetWords>>,
}

pub type JavaUtilBitSet = BitSet;

impl BitSet {
    fn from_words(words: BitSetWords) -> Self {
        Self {
            words: std::rc::Rc::new(std::cell::RefCell::new(words)),
        }
    }

    pub fn new_0() -> Self {
        Self::from_words(BitSetWords::default_capacity())
    }

    pub fn new_1(size: i32) -> Self {
        Self::new_1_result(size)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {error:?}"))
    }

    pub fn new_1_result(size: i32) -> Result<Self, JavaException> {
        BitSetWords::capacity(size)
            .map(Self::from_words)
            .map_err(bit_set_exception)
    }

    pub fn get(&self, index: i32) -> bool {
        self.get_result(index)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {error:?}"))
    }

    pub fn get_result(&self, index: i32) -> Result<bool, JavaException> {
        self.words.borrow().get(index).map_err(bit_set_exception)
    }

    pub fn get_range_result(&self, from: i32, to: i32) -> Result<Self, JavaException> {
        self.words
            .borrow()
            .copy_range(from, to)
            .map(Self::from_words)
            .map_err(bit_set_exception)
    }

    pub fn set(&self, index: i32) {
        self.set_result(index)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {error:?}"));
    }

    pub fn set_result(&self, index: i32) -> Result<(), JavaException> {
        self.words
            .borrow_mut()
            .change_bit(index, BitSetRangeOperation::Set)
            .map_err(bit_set_exception)
    }

    pub fn set_2(&self, index: i32, value: bool) {
        self.set_2_result(index, value)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {error:?}"));
    }

    pub fn set_2_result(&self, index: i32, value: bool) -> Result<(), JavaException> {
        if value {
            self.set_result(index)
        } else {
            self.clear_result(index)
        }
    }

    pub fn set_range_result(&self, from: i32, to: i32) -> Result<(), JavaException> {
        self.set_range_value_result(from, to, true)
    }

    pub fn set_range_value_result(
        &self,
        from: i32,
        to: i32,
        value: bool,
    ) -> Result<(), JavaException> {
        self.words
            .borrow_mut()
            .change_range(
                from,
                to,
                if value {
                    BitSetRangeOperation::Set
                } else {
                    BitSetRangeOperation::Clear
                },
            )
            .map_err(bit_set_exception)
    }

    pub fn clear_all(&self) {
        self.words.borrow_mut().clear_all();
    }

    pub fn clear(&self, index: i32) {
        self.clear_result(index)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {error:?}"));
    }

    pub fn clear_result(&self, index: i32) -> Result<(), JavaException> {
        self.words
            .borrow_mut()
            .change_bit(index, BitSetRangeOperation::Clear)
            .map_err(bit_set_exception)
    }

    pub fn clear_range_result(&self, from: i32, to: i32) -> Result<(), JavaException> {
        self.set_range_value_result(from, to, false)
    }

    pub fn flip(&self, index: i32) {
        self.flip_result(index)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {error:?}"));
    }

    pub fn flip_result(&self, index: i32) -> Result<(), JavaException> {
        self.words
            .borrow_mut()
            .change_bit(index, BitSetRangeOperation::Flip)
            .map_err(bit_set_exception)
    }

    pub fn flip_range_result(&self, from: i32, to: i32) -> Result<(), JavaException> {
        self.words
            .borrow_mut()
            .change_range(from, to, BitSetRangeOperation::Flip)
            .map_err(bit_set_exception)
    }

    pub fn size(&self) -> i32 {
        self.words.borrow().size()
    }

    pub fn length(&self) -> i32 {
        self.words.borrow().length()
    }

    pub fn cardinality(&self) -> i32 {
        self.words.borrow().cardinality()
    }

    pub fn is_empty(&self) -> bool {
        self.words.borrow().is_empty()
    }

    pub fn intersects_result(&self, other: Option<&Self>) -> Result<bool, JavaException> {
        let other = other.ok_or_else(bit_set_null_operand)?;
        Ok(self.words.borrow().intersects(&other.words.borrow()))
    }

    fn combine_result(
        &self,
        other: Option<&Self>,
        operation: BitSetLogicalOperation,
    ) -> Result<(), JavaException> {
        let other = other.ok_or_else(bit_set_null_operand)?;
        if std::rc::Rc::ptr_eq(&self.words, &other.words) {
            if matches!(
                operation,
                BitSetLogicalOperation::AndNot | BitSetLogicalOperation::Xor
            ) {
                self.clear_all();
            }
            return Ok(());
        }
        self.words
            .borrow_mut()
            .combine(&other.words.borrow(), operation);
        Ok(())
    }

    pub fn and_result(&self, other: Option<&Self>) -> Result<(), JavaException> {
        self.combine_result(other, BitSetLogicalOperation::And)
    }

    pub fn and_not_result(&self, other: Option<&Self>) -> Result<(), JavaException> {
        self.combine_result(other, BitSetLogicalOperation::AndNot)
    }

    pub fn or_result(&self, other: Option<&Self>) -> Result<(), JavaException> {
        self.combine_result(other, BitSetLogicalOperation::Or)
    }

    pub fn xor_result(&self, other: Option<&Self>) -> Result<(), JavaException> {
        self.combine_result(other, BitSetLogicalOperation::Xor)
    }

    pub fn next_set_bit_result(&self, from: i32) -> Result<i32, JavaException> {
        self.words
            .borrow()
            .next(from, true)
            .map_err(bit_set_exception)
    }

    pub fn next_clear_bit_result(&self, from: i32) -> Result<i32, JavaException> {
        self.words
            .borrow()
            .next(from, false)
            .map_err(bit_set_exception)
    }

    pub fn previous_set_bit_result(&self, from: i32) -> Result<i32, JavaException> {
        self.words
            .borrow()
            .previous(from, true)
            .map_err(bit_set_exception)
    }

    pub fn previous_clear_bit_result(&self, from: i32) -> Result<i32, JavaException> {
        self.words
            .borrow()
            .previous(from, false)
            .map_err(bit_set_exception)
    }

    pub fn to_string_java(&self) -> JavaString {
        self.to_string().into()
    }

    pub fn to_byte_array(&self) -> Vec<i8> {
        self.words.borrow().to_byte_array()
    }

    pub fn to_long_array(&self) -> Vec<i64> {
        self.words.borrow().to_long_array()
    }

    pub fn clone_java(&self) -> Self {
        Self::from_words(self.words.borrow_mut().clone_java())
    }

    pub fn java_object_hash_code(&self) -> i32 {
        self.words.borrow().hash_code()
    }
}

fn bit_set_exception(error: BitSetBounds) -> JavaException {
    let (class, message) = match error {
        BitSetBounds::NegativeCapacity(size) => {
            ("NegativeArraySizeException", format!("nbits < 0: {size}"))
        }
        BitSetBounds::BitIndex(index) => (
            "IndexOutOfBoundsException",
            format!("bitIndex < 0: {index}"),
        ),
        BitSetBounds::FromIndex(index) => (
            "IndexOutOfBoundsException",
            format!("fromIndex < 0: {index}"),
        ),
        BitSetBounds::ToIndex(index) => {
            ("IndexOutOfBoundsException", format!("toIndex < 0: {index}"))
        }
        BitSetBounds::ReversedRange(from, to) => (
            "IndexOutOfBoundsException",
            format!("fromIndex: {from} > toIndex: {to}"),
        ),
        BitSetBounds::PreviousFromIndex(index) => (
            "IndexOutOfBoundsException",
            format!("fromIndex < -1: {index}"),
        ),
    };
    JavaException::new(class, message)
}

fn bit_set_null_operand() -> JavaException {
    JavaException::from_open_cause_constructor("NullPointerException", None)
}

impl Default for BitSet {
    fn default() -> Self {
        Self::new_0()
    }
}

impl JavaReferenceIdentity for BitSet {
    fn java_reference_identity(&self) -> *const () {
        std::rc::Rc::as_ptr(&self.words).cast()
    }
}

impl PartialEq for BitSet {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.words, &other.words)
            || self.words.borrow().content_equals(&other.words.borrow())
    }
}
impl Eq for BitSet {}

impl std::hash::Hash for BitSet {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i32(self.java_object_hash_code());
    }
}

impl std::fmt::Display for BitSet {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let words = self.words.borrow();
        formatter.write_str("{")?;
        let mut next = words.next(0, true).expect("non-negative index");
        let mut separator = "";
        while next >= 0 {
            write!(formatter, "{separator}{next}")?;
            separator = ", ";
            next = next.checked_add(1).map_or(-1, |start| {
                words.next(start, true).expect("non-negative index")
            });
        }
        formatter.write_str("}")
    }
}
