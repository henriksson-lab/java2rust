// Native scalar CharBuffer operations retain the existing cursor and backing.
#[derive(Clone, Debug)]
pub struct CharBuffer {
    state: std::sync::Arc<std::sync::Mutex<JavaCharBufferState>>,
}

#[derive(Debug)]
struct JavaCharBufferState {
    value: std::sync::Arc<std::sync::Mutex<Vec<JavaCodeUnit>>>,
    position: usize,
    limit: usize,
    read_only: bool,
}

impl PartialEq for CharBuffer {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.state, &other.state)
            || self.readable_string() == other.readable_string()
    }
}
impl Eq for CharBuffer {}
impl std::hash::Hash for CharBuffer {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.readable_string(), state);
    }
}

impl Default for CharBuffer {
    fn default() -> Self { Self::allocate(0).expect("zero CharBuffer capacity") }
}

impl CharBuffer {
    pub fn allocate(capacity: i32) -> Result<Self, JavaException> {
        if capacity < 0 {
            return Err(JavaException::new("IllegalArgumentException", "capacity < 0".to_string()));
        }
        let capacity = capacity as usize;
        Ok(Self { state: std::sync::Arc::new(std::sync::Mutex::new(JavaCharBufferState {
            value: std::sync::Arc::new(std::sync::Mutex::new(vec![JavaCodeUnit(0); capacity])), position: 0, limit: capacity, read_only: false,
        })) })
    }

    pub fn wrap(
        array: Option<&std::sync::Arc<std::sync::Mutex<Vec<JavaCodeUnit>>>>,
    ) -> Result<Self, JavaException> {
        let array = array.ok_or_else(|| JavaException::new(
            "NullPointerException",
            "Cannot read the array length because \"array\" is null".to_string(),
        ))?;
        let capacity = array.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).len();
        Self::wrap_range(Some(array), 0, capacity as i32)
    }

    pub fn wrap_range(
        array: Option<&std::sync::Arc<std::sync::Mutex<Vec<JavaCodeUnit>>>>,
        offset: i32,
        length: i32,
    ) -> Result<Self, JavaException> {
        let array = array.ok_or_else(|| JavaException::new(
            "NullPointerException",
            "Cannot read the array length because \"buf\" is null".to_string(),
        ))?;
        let capacity = array.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).len();
        if offset < 0 || length < 0 || offset as usize > capacity
            || length as usize > capacity - offset as usize
        {
            return Err(JavaException::from_constructor("java.lang.IndexOutOfBoundsException", None, None));
        }
        let value = java_register_sync_array_class(std::sync::Arc::clone(array), "[C");
        Ok(Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(JavaCharBufferState {
                value,
                position: offset as usize,
                limit: offset as usize + length as usize,
                read_only: false,
            })),
        })
    }

    pub fn flip(&self) -> Self {
        {
            let mut state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            state.limit = state.position;
            state.position = 0;
        }
        self.clone()
    }

    pub fn position(&self) -> i32 {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).position as i32
    }

    pub fn capacity(&self) -> i32 {
        let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let length = state.value.lock().unwrap_or_else(|p| p.into_inner()).len();
        length as i32
    }

    pub fn limit(&self) -> i32 {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).limit as i32
    }

    pub fn set_limit(&self, limit: i32) -> Result<Self, JavaException> {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let capacity = state.value.lock().unwrap_or_else(|p| p.into_inner()).len();
        if limit < 0 {
            return Err(JavaException::new("IllegalArgumentException", format!("newLimit < 0: ({} < 0)", limit)));
        }
        if limit as usize > capacity {
            return Err(JavaException::new("IllegalArgumentException", format!("newLimit > capacity: ({} > {})", limit, capacity)));
        }
        state.limit = limit as usize;
        state.position = state.position.min(state.limit);
        Ok(self.clone())
    }

    pub fn clear(&self) -> Self {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let capacity = state.value.lock().unwrap_or_else(|p| p.into_inner()).len();
        state.position = 0;
        state.limit = capacity;
        self.clone()
    }

    pub fn is_read_only(&self) -> bool {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).read_only
    }

    fn copy_view(&self, read_only: bool) -> Self {
        let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        Self { state: std::sync::Arc::new(std::sync::Mutex::new(JavaCharBufferState {
            value: state.value.clone(), position: state.position, limit: state.limit,
            read_only: read_only || state.read_only,
        })) }
    }

    pub fn duplicate(&self) -> Self { self.copy_view(false) }
    pub fn as_read_only_buffer(&self) -> Self { self.copy_view(true) }

    pub fn set_position(&self, position: i32) -> Result<Self, JavaException> {
        let mut state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if position < 0 {
            return Err(JavaException::new("IllegalArgumentException",
                format!("newPosition < 0: ({} < 0)", position)));
        }
        if position as usize > state.limit {
            return Err(JavaException::new("IllegalArgumentException",
                format!("newPosition > limit: ({} > {})", position, state.limit)));
        }
        state.position = position as usize;
        Ok(self.clone())
    }

    /// Relative reads advance only after the available unit has been read.
    pub fn get(&self) -> Result<JavaCodeUnit, JavaException> {
        let mut state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.position >= state.limit {
            return Err(JavaException::from_constructor("java.nio.BufferUnderflowException", None, None));
        }
        let value = {
            let data = state.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            data[state.position]
        };
        state.position += 1;
        Ok(value)
    }

    /// Buffer.get(index) is absolute; CharSequence.charAt remains relative.
    pub fn get_index(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
        let state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if index < 0 || index as usize >= state.limit {
            return Err(JavaException::new("IndexOutOfBoundsException",
                format!("Index {} out of bounds for length {}", index, state.limit)));
        }
        let data = state.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(data[index as usize])
    }

    pub fn put_char(&self, value: JavaCodeUnit) -> Result<Self, JavaException> {
        let mut state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.read_only {
            return Err(JavaException::from_constructor("java.nio.ReadOnlyBufferException", None, None));
        }
        if state.position >= state.limit {
            return Err(JavaException::from_constructor("java.nio.BufferOverflowException", None, None));
        }
        {
            let mut data = state.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            data[state.position] = value;
        }
        state.position += 1;
        Ok(self.clone())
    }

    pub fn remaining(&self) -> i32 {
        let state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        state.limit.saturating_sub(state.position) as i32
    }

    pub fn has_remaining(&self) -> bool { self.remaining() > 0 }

    pub fn length(&self) -> i32 { self.remaining() }
    pub fn to_string(&self) -> JavaString { JavaString::from_payload(self.readable_string()) }
    pub fn char_at(&self, index: i32) -> JavaCodeUnit {
        self.char_at_result(index).unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn char_at_result(&self, index: i32) -> Result<JavaCodeUnit, JavaException> {
        let state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if index < 0 || index as usize >= state.limit - state.position {
            return Err(JavaException::new("IndexOutOfBoundsException", "CharBuffer index out of bounds".to_string()));
        }
        let data = state.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(data[state.position + index as usize])
    }
    pub fn sub_sequence(&self, start: i32, end: i32) -> Self {
        self.sub_sequence_result(start, end).unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn sub_sequence_result(&self, start: i32, end: i32) -> Result<Self, JavaException> {
        let state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if start < 0 || end < start || end as usize > state.limit - state.position {
            return Err(JavaException::new("IndexOutOfBoundsException", "CharBuffer sequence range out of bounds".to_string()));
        }
        // A subsequence is a new buffer object/cursor over the original data.
        Ok(Self { state: std::sync::Arc::new(std::sync::Mutex::new(JavaCharBufferState {
            value: state.value.clone(), position: state.position + start as usize, limit: state.position + end as usize,
            read_only: state.read_only,
        })) })
    }

    fn readable_string(&self) -> JavaUtf16 {
        let state = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let data = state.value.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        JavaUtf16::from_units(data[state.position..state.limit].iter().map(|unit| unit.0).collect())
    }
}

impl JavaReferenceIdentity for CharBuffer {
    fn java_reference_identity(&self) -> *const () { std::sync::Arc::as_ptr(&self.state) as *const () }
}
impl JavaTextView for CharBuffer {
    fn java_text_view(&self) -> std::borrow::Cow<'_, JavaUtf16> { std::borrow::Cow::Owned(self.readable_string()) }
    fn java_text_length(&self) -> i32 { self.remaining() }
}

impl JavaAppendValue for CharBuffer {
fn into_java_append_string(self) -> JavaUtf16 { self.readable_string() }
}

impl JavaAppendValue for &CharBuffer {
fn into_java_append_string(self) -> JavaUtf16 { self.readable_string() }
}

impl JavaAppendValue for &mut CharBuffer {
fn into_java_append_string(self) -> JavaUtf16 { self.readable_string() }
}

