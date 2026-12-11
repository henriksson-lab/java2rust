mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{Interval, java_double_to_string};

    type Reference = Rc<RefCell<Interval>>;

    fn display(interval: &Reference) -> String {
        String::from_utf16(Interval::to_string_with_outer(interval.clone()).units()).unwrap()
    }

    fn width(interval: &Reference) -> String {
        java_double_to_string(Interval::get_width_with_outer(interval.clone()))
    }

    pub fn run() {
        let empty = Interval::new();
        println!(
            "empty={}|{}|{}",
            display(&empty),
            width(&empty),
            Interval::contains_double_with_outer(empty, 0.0)
        );
        let normalized = Interval::new_double_double(5.5, -2.0);
        println!(
            "normalized={}|{}|{}",
            display(&normalized),
            java_double_to_string(Interval::get_min_with_outer(normalized.clone())),
            java_double_to_string(Interval::get_max_with_outer(normalized.clone()))
        );
        let snapshot = Interval::new_interval(normalized.clone());
        Interval::expand_to_include_with_outer(
            normalized.clone(),
            Interval::new_double_double(14.0, 7.0),
        );
        println!(
            "expanded={}|{}|{}",
            display(&normalized),
            width(&normalized),
            display(&snapshot)
        );
        println!(
            "object-overlap={}|{}",
            Interval::overlaps_interval_with_outer(normalized.clone(), snapshot.clone()),
            Interval::overlaps_interval_with_outer(
                normalized.clone(),
                Interval::new_double_double(15.0, 16.0)
            )
        );
        println!(
            "touch={}|{}",
            Interval::overlaps_double_double_with_outer(normalized.clone(), 14.0, 14.0),
            Interval::overlaps_double_double_with_outer(normalized.clone(), 14.25, 16.0)
        );
        println!(
            "contains={}|{}|{}|{}",
            Interval::contains_interval_with_outer(normalized.clone(), snapshot.clone()),
            Interval::contains_interval_with_outer(snapshot, normalized.clone()),
            Interval::contains_double_double_with_outer(normalized.clone(), -2.0, 14.0),
            Interval::contains_double_with_outer(normalized.clone(), 15.0)
        );
        Interval::init_with_outer(normalized.clone(), 3.0, -9.0);
        println!(
            "reinit={}|{}",
            display(&normalized),
            Interval::overlaps_double_double_with_outer(normalized.clone(), -11.0, -9.0)
        );
        Interval::expand_to_include_with_outer(normalized.clone(), normalized.clone());
        println!(
            "self={}|{}|{}",
            display(&normalized),
            Interval::overlaps_interval_with_outer(normalized.clone(), normalized.clone()),
            Interval::contains_interval_with_outer(normalized.clone(), normalized)
        );
        let signed = Interval::new_double_double(-0.0, 0.0);
        println!("signed-zero={}|{}", display(&signed), width(&signed));
    }
}

fn main() {
    probe::run();
}
