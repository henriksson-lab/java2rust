// Native ByteBuffer views retain one canonical backing array. Reference copies
// share cursor state; new views share bytes but own their position and limit.
#[derive(Clone, Debug)]
pub struct JavaNioByteBuffer {
    state: std::sync::Arc<std::sync::Mutex<JavaByteBufferState>>,
}
#[derive(Clone, Debug)]
struct JavaByteBufferState {
    bytes: std::sync::Arc<std::sync::Mutex<Vec<i8>>>,
    offset: usize,
    position: usize,
    capacity: usize,
    limit: usize,
    read_only: bool,
    direct: bool,
}
impl JavaNioByteBuffer {
    fn from_state(state: JavaByteBufferState) -> Self {
        Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(state)),
        }
    }
    fn allocate_kind(capacity: i32, direct: bool) -> Result<Self, JavaException> {
        if capacity < 0 {
            return Err(JavaException::new(
                "IllegalArgumentException",
                format!("capacity < 0: ({} < 0)", capacity),
            ));
        }
        let bytes = java_register_sync_array_class(
            std::sync::Arc::new(std::sync::Mutex::new(vec![0i8; capacity as usize])),
            "[B",
        );
        Ok(Self::from_state(JavaByteBufferState {
            bytes,
            offset: 0,
            position: 0,
            capacity: capacity as usize,
            limit: capacity as usize,
            read_only: false,
            direct,
        }))
    }
    pub fn allocate(capacity: i32) -> Result<Self, JavaException> {
        Self::allocate_kind(capacity, false)
    }
    pub fn allocate_direct(capacity: i32) -> Result<Self, JavaException> {
        Self::allocate_kind(capacity, true)
    }
    pub fn wrap(
        array: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
    ) -> Result<Self, JavaException> {
        let array = array.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot read the array length because \"array\" is null".to_string(),
            )
        })?;
        let capacity = array.lock().expect("Java byte array mutex poisoned").len();
        Self::wrap_range(Some(array), 0, capacity as i32)
    }
    pub fn wrap_range(
        array: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
        offset: i32,
        length: i32,
    ) -> Result<Self, JavaException> {
        let array = array.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot read the array length because \"buf\" is null".to_string(),
            )
        })?;
        let capacity = array.lock().expect("Java byte array mutex poisoned").len();
        if offset < 0
            || length < 0
            || offset as usize > capacity
            || length as usize > capacity - offset as usize
        {
            return Err(JavaException::from_constructor(
                "IndexOutOfBoundsException",
                None,
                None,
            ));
        }
        Ok(Self::from_state(JavaByteBufferState {
            bytes: java_register_sync_array_class(std::sync::Arc::clone(array), "[B"),
            offset: 0,
            position: offset as usize,
            capacity,
            limit: offset as usize + length as usize,
            read_only: false,
            direct: false,
        }))
    }
    fn put_octets(&self, bytes: &[u8]) -> Result<Self, JavaException> {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        if state.read_only {
            return Err(JavaException::from_constructor(
                "java.nio.ReadOnlyBufferException",
                None,
                None,
            ));
        }
        let end = state
            .position
            .checked_add(bytes.len())
            .filter(|end| *end <= state.limit)
            .ok_or_else(|| {
                JavaException::from_constructor("java.nio.BufferOverflowException", None, None)
            })?;
        {
            let mut array = state.bytes.lock().expect("Java byte array mutex poisoned");
            for (target, byte) in array[state.offset + state.position..state.offset + end]
                .iter_mut()
                .zip(bytes)
            {
                *target = *byte as i8;
            }
        }
        state.position = end;
        Ok(self.clone())
    }
    pub fn put_int(&self, value: i32) -> Result<Self, JavaException> {
        self.put_octets(&value.to_be_bytes())
    }
    pub fn put_long(&self, value: i64) -> Result<Self, JavaException> {
        self.put_octets(&value.to_be_bytes())
    }
    pub fn has_array(&self) -> bool {
        let state = self.state.lock().expect("Java byte buffer mutex poisoned");
        !state.direct && !state.read_only
    }
    fn check_array_access(state: &JavaByteBufferState) -> Result<(), JavaException> {
        if state.direct {
            Err(JavaException::from_constructor(
                "UnsupportedOperationException",
                None,
                None,
            ))
        } else if state.read_only {
            Err(JavaException::from_constructor(
                "java.nio.ReadOnlyBufferException",
                None,
                None,
            ))
        } else {
            Ok(())
        }
    }
    pub fn array(&self) -> Result<std::sync::Arc<std::sync::Mutex<Vec<i8>>>, JavaException> {
        let state = self.state.lock().expect("Java byte buffer mutex poisoned");
        Self::check_array_access(&state)?;
        Ok(std::sync::Arc::clone(&state.bytes))
    }
    pub fn array_offset(&self) -> Result<i32, JavaException> {
        let state = self.state.lock().expect("Java byte buffer mutex poisoned");
        Self::check_array_access(&state)?;
        Ok(state.offset as i32)
    }
    pub fn get_array(
        &self,
        target: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
    ) -> Result<Self, JavaException> {
        // Java get(dst) evaluates dst.length before entering get(dst,0,length).
        let target = target.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot read the array length because \"dst\" is null".to_string(),
            )
        })?;
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        let length = target.lock().expect("Java byte array mutex poisoned").len();
        if length > state.limit - state.position {
            return Err(JavaException::from_constructor(
                "java.nio.BufferUnderflowException",
                None,
                None,
            ));
        }
        let start = state.offset + state.position;
        if std::sync::Arc::ptr_eq(&state.bytes, target) {
            // Bulk transfer is memmove even when dst is this buffer's array.
            let mut array = target.lock().expect("Java byte array mutex poisoned");
            array.copy_within(start..start + length, 0);
        } else {
            // Do not hold two array mutexes together: distinct buffers may
            // perform reversed transfers, and a Java reference can alias dst.
            let bytes = state.bytes.lock().expect("Java byte array mutex poisoned")
                [start..start + length]
                .to_vec();
            target
                .lock()
                .expect("Java byte array mutex poisoned")
                .copy_from_slice(&bytes);
        }
        state.position += length;
        Ok(self.clone())
    }
    pub fn set_position(&self, position: i32) -> Result<Self, JavaException> {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        if position < 0 {
            return Err(JavaException::new(
                "IllegalArgumentException",
                format!("newPosition < 0: ({} < 0)", position),
            ));
        }
        if position as usize > state.limit {
            return Err(JavaException::new(
                "IllegalArgumentException",
                format!("newPosition > limit: ({} > {})", position, state.limit),
            ));
        }
        state.position = position as usize;
        Ok(self.clone())
    }
    pub fn set_limit(&self, limit: i32) -> Result<Self, JavaException> {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        if limit < 0 {
            return Err(JavaException::new(
                "IllegalArgumentException",
                format!("newLimit < 0: ({} < 0)", limit),
            ));
        }
        if limit as usize > state.capacity {
            return Err(JavaException::new(
                "IllegalArgumentException",
                format!("newLimit > capacity: ({} > {})", limit, state.capacity),
            ));
        }
        state.limit = limit as usize;
        state.position = state.position.min(state.limit);
        Ok(self.clone())
    }
    pub fn slice(&self) -> Self {
        let mut view = self
            .state
            .lock()
            .expect("Java byte buffer mutex poisoned")
            .clone();
        view.offset += view.position;
        view.capacity = view.limit - view.position;
        view.position = 0;
        view.limit = view.capacity;
        Self::from_state(view)
    }
    pub fn duplicate(&self) -> Self {
        Self::from_state(
            self.state
                .lock()
                .expect("Java byte buffer mutex poisoned")
                .clone(),
        )
    }
    pub fn as_read_only_buffer(&self) -> Self {
        let mut view = self
            .state
            .lock()
            .expect("Java byte buffer mutex poisoned")
            .clone();
        view.read_only = true;
        Self::from_state(view)
    }
    pub fn is_read_only(&self) -> bool {
        self.state
            .lock()
            .expect("Java byte buffer mutex poisoned")
            .read_only
    }
    pub fn is_direct(&self) -> bool {
        self.state
            .lock()
            .expect("Java byte buffer mutex poisoned")
            .direct
    }
    pub fn capacity(&self) -> i32 {
        self.state
            .lock()
            .expect("Java byte buffer mutex poisoned")
            .capacity as i32
    }
    pub fn position(&self) -> i32 {
        self.state
            .lock()
            .expect("Java byte buffer mutex poisoned")
            .position as i32
    }
    pub fn remaining(&self) -> i32 {
        let state = self.state.lock().expect("Java byte buffer mutex poisoned");
        (state.limit - state.position) as i32
    }
    pub fn limit(&self) -> i32 {
        self.state
            .lock()
            .expect("Java byte buffer mutex poisoned")
            .limit as i32
    }
    pub fn has_remaining(&self) -> bool {
        self.remaining() != 0
    }
    pub fn runtime_class_name(&self) -> &'static str {
        let state = self.state.lock().expect("Java byte buffer mutex poisoned");
        match (state.direct, state.read_only) {
            (false, false) => "java.nio.HeapByteBuffer",
            (false, true) => "java.nio.HeapByteBufferR",
            (true, false) => "java.nio.DirectByteBuffer",
            (true, true) => "java.nio.DirectByteBufferR",
        }
    }
}
impl std::fmt::Display for JavaNioByteBuffer {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let class = self.runtime_class_name();
        let state = self.state.lock().expect("Java byte buffer mutex poisoned");
        write!(
            out,
            "{}[pos={} lim={} cap={}]",
            class, state.position, state.limit, state.capacity
        )
    }
}
pub type ByteBuffer = JavaNioByteBuffer;
impl JavaReferenceIdentity for JavaNioByteBuffer {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.state) as *const ()
    }
}
