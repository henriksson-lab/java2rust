struct JavaCheckedTreeCollectionOperations<T> {
    size: Box<dyn Fn() -> i32>,
    iterator: Box<dyn Fn() -> JavaIterator<T>>,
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
    ) -> Self {
        Self {
            operations: std::rc::Rc::new(JavaCheckedTreeCollectionOperations {
                size: Box::new(size),
                iterator: Box::new(iterator),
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
}

impl<K: Clone + 'static, V: Clone + 'static> JavaCheckedTreeMap<K, V> {
    fn collection<T: 'static>(
        &self,
        id: usize,
        cursor: fn(&Self) -> JavaIterator<T>,
    ) -> JavaCheckedTreeCollection<T> {
        let identity = self.state.borrow().collection_identities[id]
            .get_or_init(|| std::rc::Rc::new(()))
            .clone();
        let size_map = self.clone();
        let cursor_map = self.clone();
        JavaCheckedTreeCollection::new(
            &identity,
            move || size_map.len(),
            move || cursor(&cursor_map),
        )
    }

    pub fn keys_collection(&self) -> JavaCheckedTreeCollection<Option<K>> {
        self.collection(0, Self::keys_iterator)
    }

    pub fn values_collection(&self) -> JavaCheckedTreeCollection<V> {
        self.collection(1, Self::values_iterator)
    }
}
