// The public interface uses the same byte[] header as ByteBuffer.array().
pub type JavaChecksumByteArray = std::sync::Arc<std::sync::Mutex<Vec<i8>>>;

pub trait JavaChecksumAccess: JavaReferenceIdentity {
    fn update_int_result(&self, value: i32) -> Result<(), JavaException>;
    fn update_range_result(
        &self,
        bytes: Option<JavaChecksumByteArray>,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException>;
    fn get_value_result(&self) -> Result<i64, JavaException>;
    fn reset_result(&self) -> Result<(), JavaException>;

    fn update_array_result(
        &self,
        bytes: Option<JavaChecksumByteArray>,
    ) -> Result<(), JavaException> {
        java_checksum_default_update_array(self, bytes)
    }

    fn update_buffer_result(
        &self,
        buffer: Option<&JavaNioByteBuffer>,
    ) -> Result<(), JavaException> {
        java_checksum_default_update_buffer(self, buffer)
    }
}

/// A retained interface view of a compiled source or linked Native provider.
#[derive(Clone)]
pub struct JavaChecksum {
    provider: std::rc::Rc<dyn JavaChecksumAccess>,
}

impl JavaChecksum {
    /// The provider owns the original instance and its class initialization.
    pub fn from_provider<P: JavaChecksumAccess + 'static>(provider: P) -> Self {
        Self {
            provider: std::rc::Rc::new(provider),
        }
    }

    pub fn update_int_result(&self, value: i32) -> Result<(), JavaException> {
        self.provider.update_int_result(value)
    }

    pub fn update_range_result(
        &self,
        bytes: Option<JavaChecksumByteArray>,
        offset: i32,
        length: i32,
    ) -> Result<(), JavaException> {
        self.provider.update_range_result(bytes, offset, length)
    }

    pub fn update_array_result(
        &self,
        bytes: Option<JavaChecksumByteArray>,
    ) -> Result<(), JavaException> {
        self.provider.update_array_result(bytes)
    }

    pub fn update_buffer_result(
        &self,
        buffer: Option<&JavaNioByteBuffer>,
    ) -> Result<(), JavaException> {
        self.provider.update_buffer_result(buffer)
    }

    pub fn get_value_result(&self) -> Result<i64, JavaException> {
        self.provider.get_value_result()
    }

    pub fn reset_result(&self) -> Result<(), JavaException> {
        self.provider.reset_result()
    }

    pub fn default_update_array_result(
        &self,
        bytes: Option<JavaChecksumByteArray>,
    ) -> Result<(), JavaException> {
        java_checksum_default_update_array(self.provider.as_ref(), bytes)
    }

    pub fn default_update_buffer_result(
        &self,
        buffer: Option<&JavaNioByteBuffer>,
    ) -> Result<(), JavaException> {
        java_checksum_default_update_buffer(self.provider.as_ref(), buffer)
    }
}

impl JavaReferenceIdentity for JavaChecksum {
    fn java_reference_identity(&self) -> *const () {
        self.provider.as_ref().java_reference_identity()
    }
}

/// Execute the original array default while keeping its bulk call virtual.
pub fn java_checksum_default_update_array<C: JavaChecksumAccess + ?Sized>(
    receiver: &C,
    bytes: Option<JavaChecksumByteArray>,
) -> Result<(), JavaException> {
    let bytes = bytes.ok_or_else(|| {
        JavaException::new(
            "NullPointerException",
            "Cannot read the array length because \"b\" is null",
        )
    })?;
    let length = bytes.lock().expect("Java byte array mutex poisoned").len() as i32;
    receiver.update_range_result(Some(bytes), 0, length)
}

/// Execute the original buffer default while keeping its bulk calls virtual.
pub fn java_checksum_default_update_buffer<C: JavaChecksumAccess + ?Sized>(
    receiver: &C,
    buffer: Option<&JavaNioByteBuffer>,
) -> Result<(), JavaException> {
    let buffer = buffer.ok_or_else(|| {
        JavaException::new(
            "NullPointerException",
            "Cannot invoke \"java.nio.ByteBuffer.position()\" because \"buffer\" is null",
        )
    })?;
    let position = buffer.position();
    let limit = buffer.limit();
    let assertions_disabled = *JAVA_CHECKSUM_ASSERTIONS_DISABLED
        .get()
        .expect("native Checksum prerequisite was not initialized");
    if !assertions_disabled && position > limit {
        return Err(JavaException::from_constructor(
            "java.lang.AssertionError",
            None,
            None,
        ));
    }
    let remaining = limit.wrapping_sub(position);
    if remaining <= 0 {
        return Ok(());
    }

    if buffer.has_array() {
        let bytes = buffer.array()?;
        let offset = position.wrapping_add(buffer.array_offset()?);
        receiver.update_range_result(Some(bytes), offset, remaining)?;
    } else {
        let scratch_length = buffer.remaining().min(4096);
        let scratch = java_register_sync_array_class(
            std::sync::Arc::new(std::sync::Mutex::new(vec![0; scratch_length as usize])),
            "[B",
        );
        while buffer.has_remaining() {
            let length = buffer.remaining().min(scratch_length);
            buffer.get_array_range(Some(&scratch), 0, length)?;
            receiver.update_range_result(Some(scratch.clone()), 0, length)?;
        }
    }
    buffer.set_position(limit)?;
    Ok(())
}
