mod probe {
    use translated::{JavaBoxedInteger as Boxed, JavaCheckedHashMap};

    type Map = JavaCheckedHashMap<Boxed, Option<Boxed>>;

    fn boxed(value: i32) -> Boxed {
        Boxed::value_of(value)
    }

    fn keys(map: &Map) -> Vec<i32> {
        map.entry_pairs_for_immediate_read()
            .map(|pair| pair.unwrap().0.primitive_value())
            .collect()
    }

    fn values(map: &Map) -> String {
        let values = map
            .entry_pairs_for_immediate_read()
            .map(|pair| {
                pair.unwrap()
                    .1
                    .map_or_else(|| "null".to_owned(), |value| value.java_numeric_text())
            })
            .collect::<Vec<_>>();
        format!("[{}]", values.join(", "))
    }

    pub fn run(access_order: bool) {
        let map = Map::with_linked_order_result(2, 1.0, access_order).unwrap();
        map.put_result(boxed(5), None).unwrap();
        map.put_result(boxed(1), Some(boxed(10))).unwrap();
        map.put_result(boxed(3), Some(boxed(30))).unwrap();
        let mut cursor = map.entry_pairs_for_immediate_read();
        let null_hit = map
            .get_or_default_result(&boxed(5), Some(boxed(-1)))
            .unwrap()
            .is_none();
        let next = cursor.next().expect("nonempty pending cursor");
        println!("hit={null_hit}|{:?}|true", keys(&map));
        match next {
            Ok((key, _)) => println!("cursor={}", key.primitive_value()),
            Err(error) => {
                assert!(error.is_instance(&["ConcurrentModificationException"]));
                println!("cursor=invalidated");
            }
        }

        let mut cursor = map.entry_pairs_for_immediate_read();
        assert!(map.contains_key_result(&boxed(1)).unwrap());
        assert!(
            map.get_result(&boxed(5))
                .unwrap()
                .is_some_and(|value| value.is_none())
        );
        println!(
            "stable={}|{:?}",
            cursor.next().unwrap().unwrap().0.primitive_value(),
            keys(&map)
        );
        map.put_result(boxed(1), Some(boxed(11))).unwrap();
        println!("replace={:?}", keys(&map));
        map.remove_result(&boxed(3)).unwrap();
        map.put_result(boxed(7), Some(boxed(70))).unwrap();
        map.put_result(boxed(3), Some(boxed(31))).unwrap();
        println!("reuse={:?}|{}", keys(&map), values(&map));
    }
}

fn main() {
    probe::run(true);
    probe::run(false);
}
