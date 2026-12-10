use translated::{JavaLocalCharSequence, JavaString, Murmur3};

mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{
        JavaCodeUnit, JavaException, JavaLocalCharSequence, JavaReferenceIdentity,
        JavaSequenceAccess, JavaString,
    };

    #[derive(Clone)]
    pub struct TracedSequence(Rc<State>);

    struct State {
        units: Vec<u16>,
        trace: RefCell<String>,
        failure: Option<JavaException>,
    }

    impl TracedSequence {
        pub fn new(units: Vec<u16>, failure: Option<JavaException>) -> Self {
            Self(Rc::new(State {
                units,
                trace: RefCell::new(String::new()),
                failure,
            }))
        }

        pub fn trace(&self) -> String {
            self.0.trace.borrow().clone()
        }
    }

    impl JavaReferenceIdentity for TracedSequence {
        fn java_reference_identity(&self) -> *const () {
            Rc::as_ptr(&self.0).cast()
        }
    }

    impl JavaSequenceAccess for TracedSequence {
        type Slice = JavaLocalCharSequence;

        fn java_sequence_length_result(&self) -> Result<i32, JavaException> {
            self.0.trace.borrow_mut().push_str("length;");
            Ok(self.0.units.len() as i32)
        }

        fn java_sequence_char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
            use std::fmt::Write;
            write!(self.0.trace.borrow_mut(), "{index};").unwrap();
            if let Some(failure) = self.0.failure.as_ref().filter(|_| index == 1) {
                return Err(failure.clone());
            }
            Ok(JavaCodeUnit(self.0.units[index as usize]))
        }

        fn java_sequence_sub_sequence_result(
            &self,
            _start: i32,
            _end: i32,
        ) -> Result<Option<Self::Slice>, JavaException> {
            panic!("hash must read code units directly")
        }

        fn java_sequence_text_result(&self) -> Result<Option<JavaString>, JavaException> {
            panic!("hash must use CharSequence dispatch")
        }

        fn java_sequence_original_reference(&self) -> Box<dyn std::any::Any> {
            Box::new(self.clone())
        }
    }
}

fn main() {
    let cases: &[&[u16]] = &[
        &[],
        &[97],
        &[97, 98],
        &[97, 98, 99],
        &[97, 98, 99, 100, 101, 102],
        &[97, 0, 0x80],
        &[0xd83d, 0xde00],
        &[0xd800, 97, 0xdc00],
        &[0xffff, 0x8000, 1],
    ];
    for seed in [0, 1, -1, i32::MIN, i32::MAX] {
        let hash = Murmur3::new(seed);
        for (index, units) in cases.iter().enumerate() {
            let input = JavaLocalCharSequence::from_native(JavaString::from_units(units.to_vec()));
            let result = hash.hash_unencoded_chars(Some(&input)).unwrap();
            println!("text={seed},{index},{result}");
        }
        let traced = probe::TracedSequence::new(vec![97, 0xd83d, 0xde00], None);
        let input = JavaLocalCharSequence::from_source(traced.clone());
        let result = hash.hash_unencoded_chars(Some(&input)).unwrap();
        println!("sequence={seed},{result},{}", traced.trace());
        for value in [0, -1, i32::MIN, 0x1020_3040] {
            println!("int={seed},{value},{}", hash.hash_int(value));
        }
        for value in [0, -1, i64::MIN, 0xfedc_ba98_7654_3210_u64 as i64] {
            println!("long={seed},{value},{}", hash.hash_long(value));
        }
    }
    let exception = translated::JavaException::new("IllegalStateException", "stop at charAt(1)");
    let traced = probe::TracedSequence::new(vec![97, 98, 99], Some(exception.clone()));
    let input = JavaLocalCharSequence::from_source(traced.clone());
    let error = Murmur3::new(0)
        .hash_unencoded_chars(Some(&input))
        .unwrap_err();
    println!(
        "failure={},{}",
        error.reference_identity() == exception.reference_identity(),
        traced.trace()
    );
    let null = Murmur3::new(0).hash_unencoded_chars(None).unwrap_err();
    println!("null={}", null.get_class().get_name());
}
