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
    mark: Option<usize>,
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
            mark: None,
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
            mark: None,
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
    /// Relative scalar reads and writes advance the original buffer cursor only
    /// after a successful backing access. Clones remain aliases of that cursor.
    pub fn get(&self) -> Result<i8, JavaException> {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        if state.position == state.limit {
            return Err(JavaException::from_constructor("java.nio.BufferUnderflowException", None, None));
        }
        let value = state.bytes.lock().expect("Java byte array mutex poisoned")
            [state.offset + state.position];
        state.position += 1;
        Ok(value)
    }
    pub fn get_at(&self, index: i32) -> Result<i8, JavaException> {
        let state = self.state.lock().expect("Java byte buffer mutex poisoned");
        if index < 0 || index as usize >= state.limit {
            return Err(JavaException::new("IndexOutOfBoundsException",
                format!("Index {} out of bounds for length {}",index,state.limit)));
        }
        let value = state.bytes.lock().expect("Java byte array mutex poisoned")
            [state.offset + index as usize];
        Ok(value)
    }
    pub fn put(&self, value: i8) -> Result<Self, JavaException> {
        self.put_octets(&[value as u8])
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
        self.get_array_into(target, None)
    }

    pub fn get_array_range(
        &self,
        target: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
        offset: i32,
        length: i32,
    ) -> Result<Self, JavaException> {
        self.get_array_into(target, Some((offset, length)))
    }

    fn get_array_into(
        &self,
        target: Option<&std::sync::Arc<std::sync::Mutex<Vec<i8>>>>,
        range: Option<(i32, i32)>,
    ) -> Result<Self, JavaException> {
        let target = target.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot read the array length because \"dst\" is null".to_string(),
            )
        })?;
        let array_length = target.lock().expect("Java byte array mutex poisoned").len();
        let (offset, length) = if let Some((offset, length)) = range {
            if offset < 0 || length < 0 || offset as usize > array_length
                || length as usize > array_length - offset as usize
            {
                return Err(JavaException::new(
                    "IndexOutOfBoundsException",
                    format!("Range [{offset}, {offset} + {length}) out of bounds for length {array_length}"),
                ));
            }
            (offset as usize, length as usize)
        } else {
            (0, array_length)
        };
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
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
            array.copy_within(start..start + length, offset);
        } else {
            // Do not hold two array mutexes together: distinct buffers may
            // perform reversed transfers, and a Java reference can alias dst.
            let bytes = state.bytes.lock().expect("Java byte array mutex poisoned")
                [start..start + length]
                .to_vec();
            target.lock().expect("Java byte array mutex poisoned")
                [offset..offset + length].copy_from_slice(&bytes);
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
        if state.mark.is_some_and(|mark| mark > state.position) {
            state.mark = None;
        }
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
        if state.mark.is_some_and(|mark| mark > state.limit) {
            state.mark = None;
        }
        Ok(self.clone())
    }
    pub fn mark(&self) -> Self {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        state.mark = Some(state.position);
        self.clone()
    }
    pub fn reset(&self) -> Result<Self, JavaException> {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        let Some(mark) = state.mark else {
            return Err(JavaException::from_constructor("java.nio.InvalidMarkException", None, None));
        };
        state.position = mark;
        Ok(self.clone())
    }
    pub fn clear(&self) -> Self {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        state.position = 0;
        state.limit = state.capacity;
        state.mark = None;
        self.clone()
    }
    pub fn rewind(&self) -> Self {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        state.position = 0;
        state.mark = None;
        self.clone()
    }
    pub fn flip(&self) -> Self {
        let mut state = self.state.lock().expect("Java byte buffer mutex poisoned");
        state.limit = state.position;
        state.position = 0;
        state.mark = None;
        self.clone()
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
        view.mark = None;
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
    fn original_state_snapshot(&self) -> JavaByteBufferState {
        self.state
            .lock()
            .expect("Java byte buffer mutex poisoned")
            .clone()
    }
    fn original_class_for_state(state: &JavaByteBufferState) -> &'static str {
        match (state.direct, state.read_only) {
            (false, false) => "java.nio.HeapByteBuffer",
            (false, true) => "java.nio.HeapByteBufferR",
            (true, false) => "java.nio.DirectByteBuffer",
            (true, true) => "java.nio.DirectByteBufferR",
        }
    }
    pub fn runtime_class_name(&self) -> &'static str {
        Self::original_class_for_state(&self.original_state_snapshot())
    }
    pub fn java_original_reference(&self) -> Self {
        self.clone()
    }
    pub fn java_sync_original_reference(&self) -> Self {
        self.java_original_reference()
    }
    // Never retain a cursor loan while acquiring the backing-array lock. A
    // duplicate/slice can share that array with either equality operand.
    fn original_remaining_bytes(&self) -> Vec<i8> {
        let state = self.original_state_snapshot();
        let bytes = state.bytes.lock().expect("Java byte array mutex poisoned");
        bytes[state.offset + state.position..state.offset + state.limit].to_vec()
    }
    pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
        let Some(other) = other else {
            return false;
        };
        if std::sync::Arc::ptr_eq(&self.state, &other.state) {
            return true;
        }
        // Finish each operand independently, including shared backing arrays.
        let left = self.original_remaining_bytes();
        let right = other.original_remaining_bytes();
        left == right
    }
    pub fn java_object_hash_code(&self) -> i32 {
        self.original_remaining_bytes()
            .into_iter()
            .rev()
            .fold(1i32, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(byte as i32)
            })
    }
    pub fn java_original_class_name(&self) -> &'static str {
        self.runtime_class_name()
    }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        // Complete finite JDK19 ancestry, independently recorded in the
        // BufferOriginEvidence preparation (not class loading authority).
        match self.runtime_class_name() {
            "java.nio.HeapByteBuffer" => &[
                "java.lang.Comparable",
                "java.lang.Object",
                "java.nio.Buffer",
                "java.nio.ByteBuffer",
            ],
            "java.nio.HeapByteBufferR" => &[
                "java.lang.Comparable",
                "java.lang.Object",
                "java.nio.Buffer",
                "java.nio.ByteBuffer",
                "java.nio.HeapByteBuffer",
            ],
            "java.nio.DirectByteBuffer" => &[
                "java.lang.Comparable",
                "java.lang.Object",
                "java.nio.Buffer",
                "java.nio.ByteBuffer",
                "java.nio.MappedByteBuffer",
                "sun.nio.ch.DirectBuffer",
            ],
            "java.nio.DirectByteBufferR" => &[
                "java.lang.Comparable",
                "java.lang.Object",
                "java.nio.Buffer",
                "java.nio.ByteBuffer",
                "java.nio.DirectByteBuffer",
                "java.nio.MappedByteBuffer",
                "sun.nio.ch.DirectBuffer",
            ],
            _ => unreachable!("native ByteBuffer has exactly four runtime kinds"),
        }
    }
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> {
        let state = self.original_state_snapshot();
        format!(
            "{}[pos={} lim={} cap={}]",
            Self::original_class_for_state(&state),
            state.position,
            state.limit,
            state.capacity
        )
        .encode_utf16()
        .collect()
    }
}
impl std::fmt::Display for JavaNioByteBuffer {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.original_state_snapshot();
        let class = Self::original_class_for_state(&state);
        write!(
            out,
            "{}[pos={} lim={} cap={}]",
            class, state.position, state.limit, state.capacity
        )
    }
}
impl JavaReferenceIdentity for JavaNioByteBuffer {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.state) as *const ()
    }
}

#[cfg(test)]
mod java_byte_buffer_scalar_contracts {
    use super::*;

    fn assert_invalid_mark(buffer: &JavaNioByteBuffer) {
        let before = buffer.original_state_snapshot();
        let error = buffer.reset().unwrap_err();
        assert!(error.is_instance(&["java.nio.InvalidMarkException"]));
        assert!(error.get_message().is_none());
        let after = buffer.original_state_snapshot();
        assert_eq!((after.position, after.limit, after.mark),
                   (before.position, before.limit, before.mark));
    }

    #[test]
    fn marks_share_alias_identity_and_setters_discard_only_after_valid_lowering() {
        let buffer = JavaNioByteBuffer::allocate(4).unwrap();
        assert_invalid_mark(&buffer);
        buffer.set_position(2).unwrap();
        let returned = buffer.mark();
        assert!(std::sync::Arc::ptr_eq(&buffer.state, &returned.state));
        let alias = buffer.clone();
        alias.set_position(3).unwrap();
        let returned = alias.reset().unwrap();
        assert!(std::sync::Arc::ptr_eq(&buffer.state, &returned.state));
        assert_eq!(buffer.position(), 2);
        buffer.reset().unwrap();
        buffer.set_position(2).unwrap();
        buffer.reset().unwrap();
        for (position, message) in [(-1, "newPosition < 0: (-1 < 0)"),
                                    (5, "newPosition > limit: (5 > 4)")] {
            let error = buffer.set_position(position).unwrap_err();
            assert!(error.is_instance(&["IllegalArgumentException"]));
            let expected = message.encode_utf16().collect::<Vec<_>>();
            assert_eq!(error.message().java_text_view().units(), expected.as_slice());
            assert_eq!((buffer.position(), buffer.limit()), (2, 4));
            buffer.reset().unwrap();
        }
        for (limit, message) in [(-1, "newLimit < 0: (-1 < 0)"),
                                 (5, "newLimit > capacity: (5 > 4)")] {
            let error = buffer.set_limit(limit).unwrap_err();
            let expected = message.encode_utf16().collect::<Vec<_>>();
            assert_eq!(error.message().java_text_view().units(), expected.as_slice());
            assert_eq!((buffer.position(), buffer.limit()), (2, 4));
            buffer.reset().unwrap();
        }
        buffer.set_position(3).unwrap();
        buffer.set_limit(2).unwrap();
        buffer.reset().unwrap(); // equal limit preserves the mark while clamping position
        buffer.set_limit(1).unwrap();
        assert_eq!(buffer.position(), 1);
        assert_invalid_mark(&buffer);
        buffer.set_limit(4).unwrap();
        buffer.set_position(2).unwrap().mark();
        buffer.set_position(1).unwrap();
        assert_invalid_mark(&buffer);
    }

    #[test]
    fn views_copy_marks_slices_start_unmarked_and_cursor_resets_keep_bytes() {
        let array = std::sync::Arc::new(std::sync::Mutex::new(vec![10i8, 20, 30, 40]));
        let buffer = JavaNioByteBuffer::wrap(Some(&array)).unwrap();
        buffer.set_position(1).unwrap().mark();
        buffer.set_position(2).unwrap();
        let duplicate = buffer.duplicate();
        let readonly = buffer.as_read_only_buffer();
        for view in [&duplicate, &readonly] {
            assert!(!std::sync::Arc::ptr_eq(&buffer.state, &view.state));
            view.reset().unwrap();
            assert_eq!(view.position(), 1);
            assert_eq!(buffer.position(), 2);
            view.set_position(0).unwrap();
            assert_invalid_mark(view);
        }
        let slice = buffer.slice();
        assert_invalid_mark(&slice);
        assert_eq!(slice.get_at(0).unwrap(), 30);
        slice.mark();
        slice.put(31).unwrap();
        slice.reset().unwrap();
        assert_eq!(buffer.get_at(2).unwrap(), 31);
        assert_eq!(buffer.position(), 2);

        buffer.set_limit(3).unwrap();
        let returned = buffer.rewind();
        assert!(std::sync::Arc::ptr_eq(&buffer.state, &returned.state));
        assert_eq!((buffer.position(), buffer.limit(), buffer.capacity()), (0, 3, 4));
        assert_invalid_mark(&buffer);
        buffer.mark();
        let returned = buffer.clear();
        assert!(std::sync::Arc::ptr_eq(&buffer.state, &returned.state));
        assert_eq!((buffer.position(), buffer.limit(), buffer.capacity()), (0, 4, 4));
        assert_invalid_mark(&buffer);
        buffer.set_position(2).unwrap().mark();
        buffer.flip();
        assert_eq!((buffer.position(), buffer.limit()), (0, 2));
        assert_invalid_mark(&buffer);
        assert_eq!(*array.lock().unwrap(), vec![10, 20, 31, 40]);
    }

    #[test]
    fn relative_bulk_and_failed_operations_preserve_marks_and_backing() {
        let array = std::sync::Arc::new(std::sync::Mutex::new(vec![10i8, 20, 30, 40]));
        let buffer = JavaNioByteBuffer::wrap_range(Some(&array), 1, 3).unwrap();
        assert_invalid_mark(&buffer);
        buffer.mark();
        assert_eq!(buffer.get().unwrap(), 20);
        assert_eq!(buffer.get_at(0).unwrap(), 10);
        buffer.put(31).unwrap();
        let target = std::sync::Arc::new(std::sync::Mutex::new(vec![0i8]));
        buffer.get_array(Some(&target)).unwrap();
        assert_eq!(*target.lock().unwrap(), vec![40]);
        assert_eq!(buffer.position(), 4);
        assert!(buffer.get().is_err());
        assert!(buffer.put(99).is_err());
        assert!(buffer.get_at(4).is_err());
        assert!(buffer.get_array(Some(&target)).is_err());
        assert!(buffer.get_array(None).is_err());
        assert_eq!(buffer.position(), 4);
        buffer.reset().unwrap();
        assert_eq!(buffer.position(), 1);
        let readonly = buffer.as_read_only_buffer();
        readonly.set_position(4).unwrap();
        assert!(readonly.put(99).unwrap_err().is_instance(&["java.nio.ReadOnlyBufferException"]));
        readonly.reset().unwrap();
        assert_eq!(readonly.position(), 1);
        assert_eq!(*array.lock().unwrap(), vec![10, 20, 31, 40]);

        // A bulk read whose target is its own backing array is a memmove and
        // does not invalidate a mark at zero.
        buffer.clear().mark();
        buffer.get_array(Some(&array)).unwrap();
        buffer.reset().unwrap();
        assert_eq!(buffer.position(), 0);
        let direct = JavaNioByteBuffer::allocate_direct(1).unwrap();
        assert_invalid_mark(&direct);
        direct.mark();
        direct.put(7).unwrap();
        assert!(direct.put(8).is_err());
        direct.reset().unwrap();
        assert_eq!(direct.get().unwrap(), 7);
    }

    #[test]
    fn relative_array_range_observes_bounds_before_underflow_and_handles_overlap() {
        let array = std::sync::Arc::new(std::sync::Mutex::new(vec![10i8, 20, 30, 40]));
        let buffer = JavaNioByteBuffer::wrap(Some(&array)).unwrap();
        buffer.mark();
        let result = buffer.get_array_range(Some(&array), 1, 3).unwrap();
        assert!(std::sync::Arc::ptr_eq(&buffer.state, &result.state));
        assert_eq!(*array.lock().unwrap(), vec![10, 10, 20, 30]);
        assert_eq!(buffer.position(), 3);

        let target = std::sync::Arc::new(std::sync::Mutex::new(vec![0i8; 4]));
        assert!(buffer.get_array_range(None, -1, 2).unwrap_err()
            .is_instance(&["NullPointerException"]));
        assert!(buffer.get_array_range(Some(&target), -1, 2).unwrap_err()
            .is_instance(&["IndexOutOfBoundsException"]));
        assert!(buffer.get_array_range(Some(&target), 0, 2).unwrap_err()
            .is_instance(&["java.nio.BufferUnderflowException"]));
        buffer.get_array_range(Some(&target), 4, 0).unwrap();
        assert_eq!(buffer.position(), 3);
        assert_eq!(*target.lock().unwrap(), vec![0; 4]);
        buffer.reset().unwrap();
        assert_eq!(buffer.position(), 0);

        let view = buffer.as_read_only_buffer();
        view.get_array_range(Some(&target), 2, 1).unwrap();
        assert_eq!(*target.lock().unwrap(), vec![0, 0, 10, 0]);
        assert_eq!(view.position(), 1);
    }

    #[test]
    fn scalar_access_preserves_backing_cursor_views_and_fluent_identity() {
        let array = std::sync::Arc::new(std::sync::Mutex::new(vec![10i8,20,30,40]));
        let owner = JavaNioByteBuffer::wrap_range(Some(&array),1,2).unwrap();
        let alias = owner.clone();
        let returned = owner.put(-7).unwrap();
        assert!(std::sync::Arc::ptr_eq(&owner.state,&returned.state));
        assert_eq!(alias.position(),2);
        assert_eq!(*array.lock().unwrap(),vec![10,-7,30,40]);
        assert_eq!(owner.get_at(0).unwrap(),10, "absolute index is not relative to position");
        assert_eq!(owner.position(),2);
        let slice = owner.slice();
        assert_eq!(slice.get_at(0).unwrap(),30, "slices retain their backing offset");
        assert_eq!(slice.get().unwrap(),30);
        assert_eq!(slice.position(),1);
        assert_eq!(owner.position(),2, "view cursors are distinct");
        assert_eq!(owner.get().unwrap(),30);
        assert_eq!(alias.position(),3);
    }

    #[test]
    fn scalar_failures_preserve_bytes_and_cursor_and_readonly_precedes_overflow() {
        let owner = JavaNioByteBuffer::allocate(1).unwrap();
        owner.put(7).unwrap();
        assert!(owner.put(8).unwrap_err().is_instance(&["java.nio.BufferOverflowException"]));
        assert!(owner.get().unwrap_err().is_instance(&["java.nio.BufferUnderflowException"]));
        for index in [-1,1] {
            let error = owner.get_at(index).unwrap_err();
            assert!(error.is_instance(&["IndexOutOfBoundsException"]));
            let expected = format!("Index {} out of bounds for length 1", index)
                .encode_utf16().collect::<Vec<_>>();
            assert_eq!(error.message().java_text_view().units(), expected.as_slice());
        }
        assert_eq!(owner.position(),1);
        assert_eq!(owner.get_at(0).unwrap(),7);
        let readonly = owner.as_read_only_buffer();
        assert!(readonly.put(9).unwrap_err().is_instance(&["java.nio.ReadOnlyBufferException"]));
        assert_eq!(readonly.position(),1);
        assert_eq!(owner.get_at(0).unwrap(),7);
        let direct = JavaNioByteBuffer::allocate_direct(1).unwrap();
        direct.put(-128).unwrap();
        direct.set_position(0).unwrap();
        assert_eq!(direct.get().unwrap(),-128);
    }
}
