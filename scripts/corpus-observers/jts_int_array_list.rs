mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{IntArrayList, JavaException};

    type List = Rc<RefCell<IntArrayList>>;

    fn display(list: &List) -> String {
        let value = IntArrayList::to_string_with_outer(list.clone()).unwrap();
        String::from_utf16(value.units()).unwrap()
    }

    fn print_snapshot(label: &str, list: &List, index: i32) {
        println!(
            "{label}={}|{}|{}",
            IntArrayList::size_with_outer(list.clone()),
            display(list),
            IntArrayList::get_with_outer(list.clone(), index).unwrap()
        );
    }

    fn show_exception<T>(label: &str, value: Result<T, JavaException>) {
        match value {
            Ok(_) => println!("{label}=returned"),
            Err(error) => println!("{label}={}", error.get_class().get_name()),
        }
    }

    pub fn run() {
        let list = Rc::new(RefCell::new(IntArrayList::new_int(2).unwrap()));
        print_snapshot("empty", &list, 1);
        show_exception(
            "initial-bounds",
            IntArrayList::get_with_outer(list.clone(), 2),
        );
        IntArrayList::add_with_outer(list.clone(), -7).unwrap();
        IntArrayList::add_all_with_outer(list.clone(), None).unwrap();
        IntArrayList::add_all_with_outer(list.clone(), Some(Vec::new())).unwrap();
        print_snapshot("skip", &list, 1);
        IntArrayList::add_with_outer(list.clone(), 4).unwrap();
        IntArrayList::add_all_with_outer(list.clone(), Some(vec![0, i32::MAX, i32::MIN])).unwrap();
        print_snapshot("grow", &list, 3);
        IntArrayList::ensure_capacity_with_outer(list.clone(), 7).unwrap();
        println!(
            "reserve={}|{}",
            IntArrayList::get_with_outer(list.clone(), 6).unwrap(),
            IntArrayList::size_with_outer(list.clone())
        );
        let detached = IntArrayList::to_array_with_outer(list.clone()).unwrap();
        detached.borrow_mut()[0] = 99;
        IntArrayList::add_with_outer(list.clone(), 31).unwrap();
        println!("detach={:?}|{}", detached.borrow(), display(&list));
        show_exception("negative-index", IntArrayList::get_with_outer(list, -1));
        show_exception("negative-capacity", IntArrayList::new_int(-1));

        let zero = Rc::new(RefCell::new(IntArrayList::new_int(0).unwrap()));
        show_exception(
            "zero-capacity",
            IntArrayList::get_with_outer(zero.clone(), 0),
        );
        IntArrayList::add_all_with_outer(zero.clone(), Some(vec![8, 9])).unwrap();
        println!(
            "zero-growth={:?}",
            IntArrayList::to_array_with_outer(zero).unwrap().borrow()
        );
        let standard = Rc::new(RefCell::new(IntArrayList::new().unwrap()));
        println!(
            "default-capacity={}",
            IntArrayList::get_with_outer(standard, 9).unwrap()
        );
    }
}

fn main() {
    probe::run();
}
