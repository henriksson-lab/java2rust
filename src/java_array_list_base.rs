type JavaArrayListEmptyArray = std::sync::Arc<[Option<()>]>;

struct JavaArrayListBaseStatics {
    _empty: JavaArrayListEmptyArray,
    default_capacity_empty: JavaArrayListEmptyArray,
}

fn java_array_list_base_statics() -> &'static JavaArrayListBaseStatics {
    // Both private zero-length Object arrays have their own allocation. Their
    // element type has no runtime use because neither array can hold an item.
    static STATICS: std::sync::OnceLock<JavaArrayListBaseStatics> = std::sync::OnceLock::new();
    STATICS.get_or_init(|| JavaArrayListBaseStatics {
        _empty: std::sync::Arc::from([]),
        default_capacity_empty: std::sync::Arc::from([]),
    })
}

pub fn java_array_list_base_ensure_initialized() -> Result<(), JavaException> {
    java_array_list_base_statics();
    Ok(())
}

enum JavaArrayListBaseCapacity {
    Empty(&'static JavaArrayListEmptyArray),
    Allocated(usize),
}

struct JavaArrayListBaseState<T> {
    list: JavaNativeCollection<T>,
    capacity: JavaArrayListBaseCapacity,
}

/// A retained no-argument Java ArrayList base for a compiled source subclass.
pub struct JavaArrayListBase<T>(std::rc::Rc<std::cell::RefCell<JavaArrayListBaseState<T>>>);

impl<T> Clone for JavaArrayListBase<T> {
    fn clone(&self) -> Self {
        Self(std::rc::Rc::clone(&self.0))
    }
}

impl<T> PartialEq for JavaArrayListBase<T> {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Eq for JavaArrayListBase<T> {}

impl<T> JavaArrayListBase<T> {
    pub fn new() -> Self {
        let sentinel = &java_array_list_base_statics().default_capacity_empty;
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            JavaArrayListBaseState {
                list: JavaNativeCollection::list(Vec::new(), true),
                capacity: JavaArrayListBaseCapacity::Empty(sentinel),
            },
        )))
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().list.is_empty()
    }

    pub fn add_result(&self, value: T) -> Result<bool, JavaException> {
        let mut state = self.0.borrow_mut();
        let len = state.list.len();
        let capacity = match &state.capacity {
            JavaArrayListBaseCapacity::Empty(sentinel) => {
                if std::sync::Arc::ptr_eq(
                    sentinel,
                    &java_array_list_base_statics().default_capacity_empty,
                ) {
                    10
                } else {
                    1
                }
            }
            JavaArrayListBaseCapacity::Allocated(capacity) if len < *capacity => {
                return state.list.list_add_result(value);
            }
            JavaArrayListBaseCapacity::Allocated(capacity) => {
                (*capacity + (*capacity / 2).max(1)).min(i32::MAX as usize)
            }
        };
        if capacity <= len {
            return Err(JavaException::new(
                "OutOfMemoryError",
                "Required array length too large",
            ));
        }
        state
            .list
            .items
            .try_reserve_exact(capacity - len)
            .map_err(|_| JavaException::new("OutOfMemoryError", "Java heap space"))?;
        state.capacity = JavaArrayListBaseCapacity::Allocated(capacity);
        state.list.list_add_result(value)
    }

    pub fn get_result(&self, index: i32) -> Result<T, JavaException>
    where
        T: Clone,
    {
        let state = self.0.borrow();
        // The element carrier's Clone copies its Java reference header.
        usize::try_from(index)
            .ok()
            .and_then(|index| state.list.get_cloned(index))
            .ok_or_else(|| {
                JavaException::new(
                    "IndexOutOfBoundsException",
                    format!(
                        "Index {index} out of bounds for length {}",
                        state.list.len()
                    ),
                )
            })
    }

    pub fn clear_result(&self) -> Result<(), JavaException> {
        self.0.borrow_mut().list.clear_result()
    }
}
