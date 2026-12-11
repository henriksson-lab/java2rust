mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{CheckedOrderedTable as Table, Comparator, JavaReferenceIdentity, JavaString};

    fn string(value: &str) -> Option<JavaString> {
        Some(JavaString::fresh(value))
    }

    fn text(value: &Option<JavaString>) -> String {
        match value {
            Some(value) => String::from_utf16(value.units()).unwrap(),
            None => "null".to_owned(),
        }
    }

    fn code_units(value: &Option<JavaString>) -> i32 {
        value.as_ref().map_or(-1, |value| value.units().len() as i32)
    }

    fn same(left: Option<JavaString>, right: &Option<JavaString>) -> bool {
        match (left, right) {
            (Some(left), Some(right)) => left.java_reference_identity() == right.java_reference_identity(),
            (None, None) => true,
            _ => false,
        }
    }

    pub fn run() {
        let trace = Rc::new(RefCell::new(Vec::new()));
        let lengths = Comparator::from_shared_fn({
            let trace = trace.clone();
            move |left: Option<JavaString>, right: Option<JavaString>| {
                trace.borrow_mut().push(format!("{}:{}", text(&left), text(&right)));
                code_units(&left).cmp(&code_units(&right)) as i32
            }
        });
        let take = || format!("[{}]", std::mem::take(&mut *trace.borrow_mut()).join(", "));
        let mut original = Table::new_comparator(Some(lengths.clone())).unwrap();
        let first = string("first");
        let second = string("second");
        original.put(string("a"), first.clone()).unwrap();
        println!("first={}", take());
        println!("replace={}|{}|{}",
            same(original.put(string("b"), second.clone()).unwrap(), &first),
            same(original.get(string("a")).unwrap(), &second),
            original.size());
        take();
        original.put(string("cc"), string("2")).unwrap();
        original.put(string("ddd"), string("3")).unwrap();
        original.put(string("aaaa"), string("4")).unwrap();
        take();
        let mut copy = Table::new_checked_ordered_table(original.clone());
        println!("copy={}|{}", take(), copy.comparator().is_some_and(|view| view == lengths));
        original.get(string("zzzz")).unwrap();
        let original_path = take();
        copy.get(string("zzzz")).unwrap();
        println!("path={original_path}|{}", take());
        copy.put(None, first.clone()).unwrap();
        println!("owners={}|{}|{}", same(copy.get(None).unwrap(), &first), copy.size(), original.has(None).unwrap());
        let error = Table::new().get(None).err().unwrap();
        println!("naturalNull={}", error.class_name().rsplit('.').next().unwrap());
    }
}

fn main() {
    probe::run();
}
