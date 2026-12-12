mod probe {
    use std::{cell::Cell, rc::Rc};
    use translated::{
        JavaCanonicalObjectEqualsOperation, JavaCanonicalObjectHashOperation,
        JavaCheckedHashMap, JavaCheckedHashMapKey, JavaCheckedLinkedEntry,
        JavaErasedValue, JavaException, JavaListQueryReference, JavaReferenceIdentity,
    };

    #[derive(Clone)]
    struct Key(Rc<KeyState>);

    struct KeyState {
        id: i32,
        hash: i32,
        hashes: Cell<i32>,
        failure: Option<JavaException>,
        fail_hash: Cell<bool>,
    }

    impl Key {
        fn new(id: i32, hash: i32) -> Self {
            Self::with_failure(id, hash, None)
        }

        fn with_failure(id: i32, hash: i32, failure: Option<JavaException>) -> Self {
            Key(Rc::new(KeyState {
                id, hash, failure, hashes: Cell::new(0), fail_hash: Cell::new(false),
            }))
        }

        fn id(&self) -> i32 { self.0.id }
    }

    impl JavaListQueryReference for Key {
        fn into_list_query_header(self) -> Option<JavaErasedValue> {
            let hash_key = self.clone();
            let equals_id = self.id();
            Some(JavaErasedValue::from_unprojected_source_reference(self.0)
                .with_java_canonical_object_hash_projection(move || {
                    let key = hash_key.clone();
                    Box::new(JavaCanonicalObjectHashOperation::from_fn(move || {
                        key.0.hashes.set(key.0.hashes.get() + 1);
                        if key.0.fail_hash.get() {
                            return Err(key.0.failure.clone().unwrap());
                        }
                        Ok(key.0.hash)
                    }))
                })
                .with_java_canonical_object_equals_projection(move || {
                    Box::new(JavaCanonicalObjectEqualsOperation::from_fn(
                        move |other: Option<&JavaErasedValue>| {
                            Ok(other.and_then(|value| value.as_any().downcast_ref::<Rc<KeyState>>())
                                .is_some_and(|other| other.id == equals_id))
                        },
                    ))
                }))
        }
    }

    impl JavaCheckedHashMapKey for Key {
        fn java_map_comparable_result(&self, other: &Self) -> Result<Option<i32>, JavaException> {
            Ok(Some(self.id().cmp(&other.id()) as i32))
        }
    }

    type Map = JavaCheckedHashMap<Key, Option<i32>>;
    type Entry = JavaCheckedLinkedEntry<Key, Option<i32>>;

    fn keys(map: &Map) -> Vec<i32> {
        map.linked_entries().map(|entry| entry.unwrap().key().id()).collect()
    }

    fn find(map: &Map, key: &Key) -> Entry {
        map.linked_entries().map(Result::unwrap)
            .find(|entry| Rc::ptr_eq(&entry.key().0, &key.0)).unwrap()
    }

    fn same(left: &Entry, right: &Entry) -> bool {
        left.java_reference_identity() == right.java_reference_identity()
    }

    pub fn eviction() {
        let map = Map::with_linked_order_result(2, 1.0, true).unwrap();
        let hash_failure = JavaException::new("IllegalArgumentException", "hash");
        let hook_failure = JavaException::new("IllegalStateException", "hook");
        let one = Key::new(1, 1);
        let two = Key::with_failure(2, 2, Some(hash_failure.clone()));
        let three = Key::new(3, 3);
        let mut eldest = None;
        for (key, value) in [(one.clone(), None), (two.clone(), Some(20))] {
            map.put_linked_with_eldest_result(key, value, |entry| {
                eldest = Some(entry);
                Ok(false)
            }).unwrap();
        }
        let mut stale = map.linked_entries();
        let was_null = map.get_result(&one).unwrap().is_some_and(|value| value.is_none());
        let invalidated = stale.next().unwrap().err().unwrap().is_instance(&["ConcurrentModificationException"]);
        let mut valid = map.linked_entries();
        assert!(map.contains_key_result(&two).unwrap());
        map.get_result(&one).unwrap();
        let node = valid.next().unwrap().unwrap();
        node.set_value(Some(21));
        println!("access={was_null}|{invalidated}|{}|{}|{:?}",
            same(&node, eldest.as_ref().unwrap()), valid.next().unwrap().unwrap().key().id(), keys(&map));

        let error = map.put_linked_with_eldest_result(three.clone(), Some(30), |entry| {
            entry.set_value(Some(92));
            eldest = Some(entry);
            Err(hook_failure.clone())
        }).unwrap_err();
        println!("throwingHook={}|{}|{}|{}", error.reference_identity() == hook_failure.reference_identity(),
            same(&node, eldest.as_ref().unwrap()), node.value().unwrap(), map.len());
        let mut replaced_invoked_hook = false;
        map.put_linked_with_eldest_result(three, Some(31), |_| {
            replaced_invoked_hook = true;
            Ok(false)
        }).unwrap();
        println!("replace={}", !replaced_invoked_hook);

        two.0.fail_hash.set(true);
        let count = two.0.hashes.get();
        let error = map.put_linked_with_eldest_result(Key::new(4, 4), Some(40), |_| Ok(true))
            .unwrap_err();
        two.0.fail_hash.set(false);
        println!("rehash={}|{}|{}", error.reference_identity() == hash_failure.reference_identity(),
            two.0.hashes.get() - count, map.len());

        map.remove_result(&two).unwrap();
        map.put_linked_with_eldest_result(two.clone(), Some(200), |_| Ok(false)).unwrap();
        node.set_value(Some(-5));
        println!("detached={}|{}", node.value().unwrap(),
            map.get_result(&two).unwrap().flatten().unwrap());
    }

    pub fn generations() {
        let nested = Map::with_linked_order_result(16, 0.75, true).unwrap();
        let one = Key::new(1, 1);
        let two = Key::new(2, 2);
        let mut calls = 0;
        let mut retained = None;
        let mut hook = |entry: Entry| {
            calls += 1;
            retained = Some(entry.clone());
            if nested.len() > 1 {
                nested.put_linked_with_eldest_result(entry.key(), Some(77), |_| {
                    panic!("replacement invoked the hook");
                })?;
            }
            Ok(false)
        };
        nested.put_linked_with_eldest_result(one.clone(), Some(10), &mut hook).unwrap();
        let old = find(&nested, &one);
        nested.put_linked_with_eldest_result(two, Some(20), &mut hook).unwrap();
        println!("nested={}|{}|{}|{calls}", same(&old, retained.as_ref().unwrap()), old.value().unwrap(), keys(&nested)[0]);

        let compact = Map::with_linked_order_result(64, 1.0, false).unwrap();
        let colliding: Vec<Key> = (0..9).map(|id| Key::new(id, 0)).collect();
        compact.put_result(colliding[0].clone(), Some(10)).unwrap();
        let before_tree = find(&compact, &colliding[0]);
        for key in &colliding[1..] {
            compact.put_result(key.clone(), Some(key.id())).unwrap();
        }
        let after_tree = find(&compact, &colliding[0]);
        before_tree.set_value(Some(-10));
        println!("tree={}|{}|{}|{}", !same(&before_tree, &after_tree),
            before_tree.value().unwrap(), after_tree.value().unwrap(), keys(&compact)[0]);
        let mut removed = 0;
        for key in colliding[1..].iter().rev() {
            if !same(&after_tree, &find(&compact, &colliding[0])) { break; }
            compact.remove_result(key).unwrap();
            removed += 1;
        }
        let after_compact = find(&compact, &colliding[0]);
        after_tree.set_value(Some(-11));
        println!("untree={}|{removed}|{}|{}", !same(&after_tree, &after_compact),
            after_tree.value().unwrap(), after_compact.value().unwrap());

        let split = Map::with_linked_order_result(64, 1.0, false).unwrap();
        let lower = Key::new(100, 0);
        let higher = Key::new(107, 64);
        split.put_result(lower.clone(), Some(100)).unwrap();
        for i in 1..7 { split.put_result(Key::new(100 + i, 0), Some(100 + i)).unwrap(); }
        split.put_result(higher.clone(), Some(107)).unwrap();
        for i in 8..10 { split.put_result(Key::new(100 + i, 64), Some(100 + i)).unwrap(); }
        let old_lower = find(&split, &lower);
        let old_higher = find(&split, &higher);
        for i in 1.. {
            if split.len() > 64 { break; }
            split.put_result(Key::new(200 + i, i), Some(i)).unwrap();
        }
        let new_lower = find(&split, &lower);
        let new_higher = find(&split, &higher);
        println!("split={}|{}|{}|{}|{}", same(&old_lower, &new_lower), !same(&old_higher, &new_higher),
            new_lower.value().unwrap(), new_higher.value().unwrap(), split.len());
    }
    pub fn bound_eviction_and_clear() {
        let allocation = Map::with_linked_order_result(4, 0.75, true).unwrap();
        let identity = allocation.java_reference_identity();
        let failure = JavaException::new("IllegalStateException", "eviction");
        let hook_failure = failure.clone();
        let seen = Rc::new(Cell::new(0));
        let called = seen.clone();
        let map = allocation.with_linked_eviction(move |receiver, eldest| {
            assert_eq!(receiver.java_reference_identity(), identity);
            assert_eq!(eldest.key().id(), 1);
            called.set(called.get() + 1);
            if receiver.len() > 1 { Err(hook_failure.clone()) } else { Ok(false) }
        });
        let one = Key::new(1, 1);
        let two = Key::new(2, 2);
        let other_view = map.clone();
        map.put_result(one.clone(), None).unwrap();
        let detached = find(&map, &one);
        assert_eq!(other_view.put_result(one.clone(), Some(10)).unwrap(), Some(None));
        let error = other_view.put_result(two, None).unwrap_err();
        assert_eq!(error.reference_identity(), failure.reference_identity());
        assert_eq!(seen.get(), 2);
        assert_eq!(keys(&map), [1, 2]);
        let mut entries = map.linked_entries();
        other_view.clear();
        assert!(entries.next().unwrap().err().unwrap().is_instance(&["ConcurrentModificationException"]));
        assert!(map.is_empty());
        map.put_result(one.clone(), Some(20)).unwrap();
        assert_eq!(detached.value(), Some(10));
        assert!(!same(&detached, &find(&map, &one)));
    }
}

fn main() {
    probe::eviction();
    probe::generations();
    probe::bound_eviction_and_clear();
}
