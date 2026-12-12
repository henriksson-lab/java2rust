/// A checked Java cursor whose original Native producer supplies operations
/// that can run on any caller thread. Aliases retain the same producer.
pub struct JavaSyncIterator<T> {
    operations: std::sync::Arc<JavaSyncIteratorOperations<T>>,
}

struct JavaSyncIteratorOperations<T> {
    has_next: Box<dyn Fn() -> Result<bool, JavaException> + ::std::marker::Send + ::std::marker::Sync>,
    next: Box<dyn Fn() -> Result<T, JavaException> + ::std::marker::Send + ::std::marker::Sync>,
    remove: Box<dyn Fn() -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync>,
}

impl<T> Clone for JavaSyncIterator<T> {
    fn clone(&self) -> Self {
        Self { operations: self.operations.clone() }
    }
}

impl<T> JavaSyncIterator<T> {
    pub fn from_operations(
        has_next: impl Fn() -> Result<bool, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
        next: impl Fn() -> Result<T, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
        remove: impl Fn() -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    ) -> Self {
        Self {
            operations: std::sync::Arc::new(JavaSyncIteratorOperations {
                has_next: Box::new(has_next),
                next: Box::new(next),
                remove: Box::new(remove),
            }),
        }
    }

    pub fn new(items: impl IntoIterator<Item = T>) -> Self
    where
        T: ::std::marker::Send + 'static,
    {
        let state = std::sync::Arc::new(std::sync::Mutex::new(
            items.into_iter().collect::<std::collections::VecDeque<T>>(),
        ));
        let read = state.clone();
        Self::from_operations(
            move || Ok(!read.lock().unwrap_or_else(|error| error.into_inner()).is_empty()),
            move || state.lock().unwrap_or_else(|error| error.into_inner())
                .pop_front().ok_or_else(|| JavaException::new(
                    "NoSuchElementException", "Java iterator exhausted",
                )),
            || Err(JavaException::new("UnsupportedOperationException", "Java snapshot iterator mutation is not supported")),
        )
    }

    pub fn has_next_result(&self) -> Result<bool, JavaException> {
        (self.operations.has_next)()
    }

    pub fn next_result(&self) -> Result<T, JavaException> {
        (self.operations.next)()
    }

    pub fn remove_result(&self) -> Result<(), JavaException> {
        (self.operations.remove)()
    }
}

impl<T> JavaReferenceIdentity for JavaSyncIterator<T> {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.operations).cast()
    }
}

pub struct JavaSyncCursorIterable<T> {
    iterator: std::sync::Arc<dyn Fn() -> Result<Option<JavaSyncIterator<T>>, JavaException> + ::std::marker::Send + ::std::marker::Sync>,
}

impl<T> Clone for JavaSyncCursorIterable<T> {
    fn clone(&self) -> Self {
        Self { iterator: self.iterator.clone() }
    }
}

impl<T> JavaSyncCursorIterable<T> {
    pub fn from_operations(
        iterator: impl Fn() -> Result<Option<JavaSyncIterator<T>>, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    ) -> Self {
        Self { iterator: std::sync::Arc::new(iterator) }
    }

    pub fn iterator_nullable_result(&self) -> Result<Option<JavaSyncIterator<T>>, JavaException> {
        (self.iterator)()
    }
}
