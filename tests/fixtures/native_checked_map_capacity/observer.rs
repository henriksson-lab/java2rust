mod probe {
    use translated::{JavaBoxedInteger, JavaCheckedHashMap};

    type Map = JavaCheckedHashMap<JavaBoxedInteger, JavaBoxedInteger>;

    fn create(capacity: i32, load: f32) {
        match Map::with_capacity_and_load_result(capacity, load) {
            Ok(map) => println!("empty={}", map.is_empty()),
            Err(error) => {
                assert!(error.is_instance(&["IllegalArgumentException"]));
                println!("{}", String::from_utf16_lossy(error.message().units()));
            }
        }
    }

    fn order(capacity: i32, load: f32) {
        let map = Map::with_capacity_and_load_result(capacity, load).unwrap();
        for key in [5, 1, 21, 17, 13] {
            let key = JavaBoxedInteger::value_of(key);
            map.put_result(key.clone(), key).unwrap();
            let keys = map
                .entry_pairs_for_immediate_read()
                .map(|pair| pair.unwrap().0.primitive_value())
                .collect::<Vec<_>>();
            println!("{keys:?}");
        }
    }

    pub fn run() {
        create(-1, 1.0);
        create(0, -0.0);
        create(0, f32::NAN);
        create(i32::MAX, f32::INFINITY);
        order(0, 1.0);
        order(2, 0.25);
    }
}

fn main() {
    probe::run();
}
