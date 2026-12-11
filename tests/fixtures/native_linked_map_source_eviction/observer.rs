mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{JavaBoxedInteger as Integer, JavaCheckedHashMap, JavaString, LinkedWindow};

    type Window = LinkedWindow<JavaString, Integer>;
    type Map = JavaCheckedHashMap<Option<JavaString>, Option<Integer>>;

    fn source(capacity: i32) -> Rc<RefCell<Window>> { Rc::new(RefCell::new(Window::new(capacity).unwrap())) }
    fn key(value: &str) -> Option<JavaString> { Some(JavaString::from(value)) }
    fn item(value: i32) -> Option<Integer> { Some(Integer::value_of(value)) }

    pub fn run() {
        let window = source(1);
        let view = Map::from(window.clone());
        view.put_result(key("first"), None).unwrap();
        view.put_result(key("second"), item(2)).unwrap();
        view.put_result(key("second"), item(22)).unwrap();
        let names = view.keys_snapshot().into_iter()
            .map(|name| String::from_utf16(name.unwrap().units()).unwrap())
            .collect::<Vec<_>>();
        let current = view.get_result(&key("second")).unwrap().flatten().unwrap();
        let window = window.borrow();
        println!("window={}|{}|[{}]|{}", window.callbacks, window.real_entry, names.join(", "), current.primitive_value());

        let empty = source(-1);
        let view = Map::from(empty.clone());
        view.put_result(key("removed"), item(3)).unwrap();
        let empty = empty.borrow();
        println!("negative={}|{}|{}", empty.callbacks, empty.real_entry, view.is_empty());

        let failure = Window::new(i32::MAX).err().unwrap();
        assert!(failure.is_instance(&["IllegalArgumentException"]));
        println!("overflow={}|{}", String::from_utf16(failure.get_message().unwrap().units()).unwrap(), Window::constructions());
    }
}

fn main() {
    probe::run();
}
