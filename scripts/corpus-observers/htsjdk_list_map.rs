mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{
        JavaBoxedInteger as Integer, JavaCheckedHashMap, JavaListView, JavaNativeCollection,
        JavaReferenceIdentity, JavaString, ListMap,
    };

    type Items = JavaListView<Option<Integer>>;
    type Map = JavaCheckedHashMap<Option<JavaString>, Option<Items>>;

    fn key(value: &str) -> Option<JavaString> {
        Some(JavaString::from(value))
    }

    fn item(value: i32) -> Option<Integer> {
        Some(Integer::value_of(value))
    }

    fn read(map: &Map, key: Option<JavaString>) -> Items {
        map.get_result(&key).unwrap().flatten().unwrap()
    }

    fn text(items: &Items) -> String {
        let values = (0..items.size_result().unwrap())
            .map(|index| {
                items.get_result(index).unwrap()
                    .map_or_else(|| "null".to_owned(), |value| value.primitive_value().to_string())
            })
            .collect::<Vec<_>>();
        format!("[{}]", values.join(", "))
    }

    pub fn run() {
        let source = ListMap::<JavaString, Integer>::new();
        let view = Map::from(&source);
        assert_eq!(view.java_reference_identity(), Map::from(&source).java_reference_identity());
        let existing = Items::from_native_allocation(Rc::new(RefCell::new(
            JavaNativeCollection::list(vec![item(2)], true),
        ))).unwrap();
        view.put_result(key("existing"), Some(existing.clone())).unwrap();
        source.add(key("existing"), item(3)).unwrap();
        source.add(key("existing"), None).unwrap();
        println!("existing={}|{}", read(&view, key("existing")).same_allocation(&existing), text(&existing));

        view.put_result(key("empty"), None).unwrap();
        source.add(key("empty"), item(4)).unwrap();
        source.add(None, item(5)).unwrap();
        source.add(key("new"), item(1)).unwrap();
        source.add(key("new"), item(1)).unwrap();
        println!("values={}|{}|{}", text(&read(&view, key("empty"))),
            text(&read(&view, None)), text(&read(&view, key("new"))));

        let removed = view.remove_result(&key("existing")).unwrap().flatten().unwrap();
        println!("remove={}|{}", removed.same_allocation(&existing),
            view.contains_key_result(&key("existing")).unwrap());
        view.remove_result(&None).unwrap();
        let mut keys = view.keys_snapshot().into_iter()
            .map(|key| String::from_utf16(key.unwrap().units()).unwrap())
            .collect::<Vec<_>>();
        keys.sort();
        println!("keys=[{}]", keys.join(", "));

        source.add(key("existing"), item(9)).unwrap();
        let replacement = read(&view, key("existing"));
        println!("replacement={}|{}|{}", replacement.same_allocation(&existing),
            text(&replacement), text(&existing));
    }
}

fn main() {
    probe::run();
}
