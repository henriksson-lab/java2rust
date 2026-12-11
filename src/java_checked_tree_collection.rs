type JavaCheckedTreeValueAction<'a, T> = dyn FnMut(T) -> Result<(), JavaException> + 'a;
type JavaCheckedTreeValueAdvance<T> = dyn FnMut(&mut JavaCheckedTreeValueAction<'_, T>) -> Result<bool, JavaException>;

/// The stock unsplit, forward TreeMap value spliterator used by a sequential
/// terminal. The cursor is still unbound when Collection.stream() completes.
pub struct JavaCheckedTreeValuesSpliterator<T> {
    advance: Box<JavaCheckedTreeValueAdvance<T>>,
}

impl<T: Clone> JavaCheckedTreeValuesSpliterator<T> {
    pub fn find_first_filter_result<U>(
        mut self,
        mut predicate: impl FnMut(T) -> Result<bool, JavaException>,
        selected: impl FnOnce(T) -> Result<U, JavaException>,
    ) -> Result<Option<U>, JavaException> {
        loop {
            let mut item = None;
            let advanced = (self.advance)(&mut |value| {
                // Clone copies the original Java reference header. The
                // predicate's argument and the find sink retain the same value.
                if predicate(value.clone())? {
                    item = Some(value);
                }
                Ok(())
            })?;
            if let Some(value) = item {
                // Creating Optional.of(value) rejects null only after the
                // spliterator has completed its post-callback modCount check.
                return selected(value).map(Some);
            }
            if !advanced {
                return Ok(None);
            }
        }
    }
}

struct JavaCheckedTreeCollectionOperations<T> {
    size: Box<dyn Fn() -> i32>,
    iterator: Box<dyn Fn() -> JavaIterator<T>>,
    key_headers: Option<Box<dyn Fn() -> Vec<Option<JavaErasedValue>>>>,
    contains_key: Option<Box<dyn Fn(&T) -> Result<bool, JavaException>>>,
    values_spliterator: Option<Box<dyn Fn() -> JavaCheckedTreeValuesSpliterator<T>>>,
}

/// Element-only checked view header. The owning tree's other type parameter
/// stays inside the operation table and is absent from public signatures.
pub struct JavaCheckedTreeCollection<T> {
    operations: std::rc::Rc<JavaCheckedTreeCollectionOperations<T>>,
    identity: std::rc::Rc<()>,
}

impl<T> Clone for JavaCheckedTreeCollection<T> {
    fn clone(&self) -> Self {
        Self {
            operations: self.operations.clone(),
            identity: self.identity.clone(),
        }
    }
}

impl<T> JavaReferenceIdentity for JavaCheckedTreeCollection<T> {
    fn java_reference_identity(&self) -> *const () {
        std::rc::Rc::as_ptr(&self.identity)
    }
}

impl<T> JavaCheckedTreeCollection<T> {
    fn new(
        identity: &std::rc::Rc<()>,
        size: impl Fn() -> i32 + 'static,
        iterator: impl Fn() -> JavaIterator<T> + 'static,
        key_headers: Option<Box<dyn Fn() -> Vec<Option<JavaErasedValue>>>>,
        contains_key: Option<Box<dyn Fn(&T) -> Result<bool, JavaException>>>,
        values_spliterator: Option<Box<dyn Fn() -> JavaCheckedTreeValuesSpliterator<T>>>,
    ) -> Self {
        Self {
            operations: std::rc::Rc::new(JavaCheckedTreeCollectionOperations {
                size: Box::new(size),
                iterator: Box::new(iterator),
                key_headers,
                contains_key,
                values_spliterator,
            }),
            identity: identity.clone(),
        }
    }

    pub fn size(&self) -> i32 {
        (self.operations.size)()
    }

    pub fn iterator(&self) -> JavaIterator<T> {
        (self.operations.iterator)()
    }

    pub fn sequential_values_spliterator(&self) -> JavaCheckedTreeValuesSpliterator<T> {
        self.operations.values_spliterator.as_ref()
            .expect("checked TreeMap values spliterator requires its proved values view")()
    }

    pub fn key_set_equals_result(&self, other: &Self) -> Result<bool, JavaException> {
        if std::rc::Rc::ptr_eq(&self.identity, &other.identity) {
            return Ok(true);
        }
        if self.size() != other.size() {
            return Ok(false);
        }
        let contains = self.operations.contains_key.as_ref()
            .expect("checked TreeMap equality requires a proved key set");
        let compare = || -> Result<bool, JavaException> {
            let mut cursor = other.iterator();
            while cursor.has_next_result()? {
                if !contains(&cursor.next_result()?)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        match compare() {
            Err(error) if error.is_instance(&["java.lang.ClassCastException", "java.lang.NullPointerException"]) => Ok(false),
            result => result,
        }
    }

    pub fn key_array_headers(&self) -> Vec<Option<JavaErasedValue>> {
        self.operations.key_headers.as_ref()
            .expect("checked TreeMap array snapshot requires its proved ascending key view")()
    }
}

impl<K: Clone + 'static, V: Clone + 'static> JavaCheckedTreeMap<K, V> {
    fn collection<T: 'static>(
        &self,
        id: usize,
        cursor: fn(&Self) -> JavaIterator<T>,
        value_cursor: Option<fn(&Self) -> JavaCheckedTreeValuesSpliterator<T>>,
        key_query: Option<fn(&Self, &T) -> Result<bool, JavaException>>,
    ) -> JavaCheckedTreeCollection<T> {
        let identity = self.state.borrow().collection_identities[id]
            .get_or_init(|| std::rc::Rc::new(()))
            .clone();
        let size_map = self.clone();
        let cursor_map = self.clone();
        let key_headers: Option<Box<dyn Fn() -> Vec<Option<JavaErasedValue>>>> = if id == 0 {
            let map = self.clone();
            let identity = std::rc::Rc::downgrade(&identity);
            Some(Box::new(move || map.key_array_headers(&identity)))
        } else {
            None
        };
        let values_spliterator = value_cursor.map(|factory| {
            let map = self.clone();
            Box::new(move || factory(&map)) as Box<dyn Fn() -> JavaCheckedTreeValuesSpliterator<T>>
        });
        let contains_key = key_query.map(|query| {
            let map = self.clone();
            Box::new(move |key: &T| query(&map, key)) as Box<dyn Fn(&T) -> Result<bool, JavaException>>
        });
        JavaCheckedTreeCollection::new(
            &identity,
            move || size_map.len(),
            move || cursor(&cursor_map),
            key_headers,
            contains_key,
            values_spliterator,
        )
    }

    fn key_array_headers(&self, table: &std::rc::Weak<()>) -> Vec<Option<JavaErasedValue>> {
        let (keys, header) = {
            let state = self.state.borrow();
            (state.snapshot_by(|entry| entry.0.clone()), state.key_header)
        };
        keys.into_iter().map(|key| key.map(|key| {
            let table = table.clone();
            header(&key).with_source_interface_projection(move || JavaCheckedTreeSnapshotKey {
                table: table.clone(),
                key: key.clone(),
            })
        })).collect()
    }

    fn sequential_values_spliterator(&self) -> JavaCheckedTreeValuesSpliterator<V> {
        let mut cursor = JavaCheckedTreeValueCursor::new(self.clone());
        JavaCheckedTreeValuesSpliterator {
            advance: Box::new(move |action| cursor.try_advance(action)),
        }
    }

    pub fn keys_collection(&self) -> JavaCheckedTreeCollection<Option<K>> {
        self.collection(0, Self::keys_iterator, None, Some(Self::contains_key_result))
    }

    pub fn values_collection(&self) -> JavaCheckedTreeCollection<V> {
        self.collection(1, Self::values_iterator, Some(Self::sequential_values_spliterator), None)
    }

    pub fn descending_keys_collection(&self) -> JavaCheckedTreeCollection<Option<K>> {
        self.collection(2, Self::descending_keys_iterator, None, Some(Self::contains_key_result))
    }
}
