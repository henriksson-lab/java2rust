struct JavaCollectionOperations<T> {
    size: Box<dyn Fn() -> Result<i32, JavaException>>,
    iterator: Box<dyn Fn() -> Result<JavaIterator<T>, JavaException>>,
    to_array: Box<dyn Fn() -> Result<Vec<T>, JavaException>>,
    add: Box<dyn Fn(T) -> Result<bool, JavaException>>,
    add_all: Box<dyn Fn(Option<JavaCollectionView<T>>) -> Result<bool, JavaException>>,
}

/// Operation view over an original Java allocation. Providers supply separate
/// add and addAll operations because these methods are independently virtual.
pub struct JavaCollectionView<T> {
    operations: JavaLocalNativeRef<JavaCollectionOperations<T>>,
    display: Option<std::rc::Rc<dyn Fn() -> Result<JavaLogicalString, JavaException>>>,
}

impl<T> Clone for JavaCollectionView<T> {
    fn clone(&self) -> Self {
        Self {
            operations: self.operations.clone(),
            display: self.display.clone(),
        }
    }
}

impl<T> JavaReferenceIdentity for JavaCollectionView<T> {
    fn java_reference_identity(&self) -> *const () {
        self.operations.identity_ptr()
    }
}

impl<T> std::fmt::Debug for JavaCollectionView<T> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("JavaCollectionView")
            .finish_non_exhaustive()
    }
}

impl<T> JavaCollectionView<T> {
    pub fn from_fallible_operations<S: 'static>(
        source: std::rc::Rc<S>,
        size: impl Fn() -> Result<i32, JavaException> + 'static,
        iterator: impl Fn() -> Result<JavaIterator<T>, JavaException> + 'static,
        to_array: impl Fn() -> Result<Vec<T>, JavaException> + 'static,
        add: impl Fn(T) -> Result<bool, JavaException> + 'static,
        add_all: impl Fn(Option<Self>) -> Result<bool, JavaException> + 'static,
    ) -> Self {
        Self {
            operations: JavaLocalNativeRef::projected_from_rc(
                &source,
                JavaCollectionOperations {
                    size: Box::new(size),
                    iterator: Box::new(iterator),
                    to_array: Box::new(to_array),
                    add: Box::new(add),
                    add_all: Box::new(add_all),
                },
            ),
            display: None,
        }
    }

    pub fn size_result(&self) -> Result<i32, JavaException> {
        (self.operations.size)()
    }
    pub fn is_empty_result(&self) -> Result<bool, JavaException> {
        self.size_result().map(|size| size == 0)
    }
    pub fn iterator_result(&self) -> Result<JavaIterator<T>, JavaException> {
        (self.operations.iterator)()
    }
    pub fn to_array_result(&self) -> Result<Vec<T>, JavaException> {
        (self.operations.to_array)()
    }
    pub fn add_result(&self, value: T) -> Result<bool, JavaException> {
        (self.operations.add)(value)
    }
    pub fn add_all_result(&self, source: Option<Self>) -> Result<bool, JavaException> {
        (self.operations.add_all)(source)
    }

    pub fn with_display(
        mut self,
        display: impl Fn() -> Result<JavaLogicalString, JavaException> + 'static,
    ) -> Self {
        self.display = Some(std::rc::Rc::new(display));
        self
    }
}

impl<T: 'static> JavaCollectionView<T> {
    pub fn to_string_result_with(
        &self,
        display: impl FnMut(T) -> Result<JavaLogicalString, JavaException>,
    ) -> Result<JavaLogicalString, JavaException> {
        if let Some(display) = &self.display {
            return display();
        }
        java_cursor_to_string_result(self.iterator_result()?, display, "[", "]")
    }
}

impl<T: JavaObjectDisplay> JavaArraysDeepToStringElement for JavaCollectionView<T> {
    fn java_arrays_deep_to_string(&self) -> JavaLogicalString {
        JavaArraysDeepToStringElement::java_object_display_result(self)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }

    fn java_object_display_result(&self) -> Result<JavaLogicalString, JavaException> {
        self.to_string_result_with(|value| JavaObjectDisplay::java_object_display_result(&value))
    }
}

impl<T: Clone + 'static> JavaCollectionView<T> {
    pub fn from_native_list(
        source: std::rc::Rc<std::cell::RefCell<JavaNativeCollection<T>>>,
    ) -> Result<Self, JavaException> {
        source.borrow().require_list()?;
        let size = source.clone();
        let iterator = source.clone();
        let array = source.clone();
        let add = source.clone();
        let bulk = source.clone();
        Ok(Self::from_fallible_operations(
            source,
            move || Ok(size.borrow().len() as i32),
            move || java_native_collection_iterator_result(&iterator),
            move || Ok(array.borrow().cloned_items_with(T::clone)),
            move |value| add.borrow_mut().list_add_result(value),
            move |source| {
                bulk.borrow().preflight_add_all_result()?;
                let source = source.ok_or_else(|| {
                    JavaException::new(
                        "NullPointerException",
                        "Collection.addAll source is null".to_string(),
                    )
                })?;
                // The selected stock method reads its source array completely
                // before changing the destination, including for self-add.
                let elements = source.to_array_result()?;
                bulk.borrow_mut().add_all_result(elements)
            },
        ))
    }
}

impl<T> JavaCheckedCollectionQuery for JavaCollectionView<T> {
    fn java_is_empty_result(&self) -> Result<bool, JavaException> {
        self.is_empty_result()
    }
}

impl<T> JavaCheckedCollection for JavaCollectionView<T> {
    type Item = T;
}
