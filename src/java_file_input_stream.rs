// The default FileInputStream owns a live descriptor. Every Java reference and
// InputStream operation view retains this one local, non-Send descriptor state.
#[derive(Clone, Debug)]
pub struct FileInputStream {
    stream: InputStream,
}

#[derive(Debug)]
struct JavaFileInputStreamDescriptor {
    file: std::rc::Rc<std::cell::RefCell<Option<std::fs::File>>>,
}

impl JavaFileInputStreamDescriptor {
    fn read_bytes(&self, buffer: &mut [u8]) -> Result<usize, JavaException> {
        use std::io::Read;
        let mut state = self.file.borrow_mut();
        let file = state.as_mut().ok_or_else(|| JavaException::new("IOException", "Stream Closed"))?;
        loop {
            match file.read(buffer) {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(JavaException::from_display("IOException", error)),
                Ok(count) => return Ok(count),
            }
        }
    }
}

impl JavaInputStreamDispatch for JavaFileInputStreamDescriptor {
    fn identity(&self) -> *const () {
        std::rc::Rc::as_ptr(&self.file).cast()
    }

    fn native_original_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn read_0(&self) -> Result<i32, JavaException> {
        let mut byte = [0u8; 1];
        Ok(if self.read_bytes(&mut byte)? == 0 { -1 } else { i32::from(byte[0]) })
    }

    fn read_3(&self, buffer: &mut [i8], offset: i32, length: i32) -> Result<i32, JavaException> {
        if offset < 0 || length < 0 || offset as usize > buffer.len()
            || length as usize > buffer.len() - offset as usize
        {
            return Err(JavaException::new("IndexOutOfBoundsException", "InputStream read range out of bounds"));
        }
        // Java checks the range before the zero-length fast path; no descriptor
        // access occurs for this successful empty read, even after close.
        if length == 0 { return Ok(0); }
        let mut bytes = vec![0u8; length as usize];
        let count = self.read_bytes(&mut bytes)?;
        if count == 0 { return Ok(-1); }
        for (destination, byte) in buffer[offset as usize..][..count].iter_mut().zip(bytes) {
            *destination = byte as i8;
        }
        Ok(count as i32)
    }

    fn close(&self) -> Result<(), JavaException> {
        // Taking the descriptor closes it once, shared across all aliases.
        self.file.borrow_mut().take();
        Ok(())
    }
}

// Keep the supplied normalized filename in constructor failures, matching
// Java's FileNotFoundException rather than Rust's diagnostic errno suffix.
fn java_file_input_stream_open_exception(path: &str, error: std::io::Error) -> JavaException {
    let detail = error.to_string();
    let suffix = error.raw_os_error().map(|code| format!(" (os error {code})"));
    let reason = suffix.as_ref().and_then(|suffix| detail.strip_suffix(suffix.as_str())).unwrap_or(&detail);
    JavaException::new("FileNotFoundException", format!("{path} ({reason})"))
}

impl FileInputStream {
    pub fn new<P: JavaPathArg>(path: P) -> Result<Self, JavaException> {
        // The JDK String overload first constructs a File. Normalize both
        // overloads through that same path contract, preserving null and NUL.
        let path = File::from_java_string_result(Some(path.into_java_file_string_result()?))?
            .java_file_path_value_result()?;
        let file = std::fs::File::open(&path)
            .map_err(|error| java_file_input_stream_open_exception(&path, error))?;
        let metadata = file.metadata()
            .map_err(|error| java_file_input_stream_open_exception(&path, error))?;
        if metadata.is_dir() {
            return Err(JavaException::new("FileNotFoundException", format!("{path} (Is a directory)")));
        }
        Ok(Self {
            stream: InputStream::from_source(JavaFileInputStreamDescriptor {
                file: std::rc::Rc::new(std::cell::RefCell::new(Some(file))),
            }),
        })
    }

    pub fn read_0(&self) -> Result<i32, JavaException> { self.stream.read_0() }
    pub fn read(&self, buffer: &mut [i8]) -> Result<i32, JavaException> { self.stream.read(buffer) }
    pub fn read_3(&self, buffer: &mut [i8], offset: i32, length: i32) -> Result<i32, JavaException> {
        self.stream.read_3(buffer, offset, length)
    }
    pub fn close(&self) -> Result<(), JavaException> { self.stream.close() }

    pub fn java_original_reference(&self) -> Self { self.clone() }
    pub fn java_reference_identity(&self) -> *const () {
        // This type has no Default or foreign payload constructor.
        self.stream.source.as_ref().expect("original descriptor-backed FileInputStream").identity()
    }
    pub fn java_identity_eq(&self, other: &Self) -> bool {
        self.java_reference_identity() == other.java_reference_identity()
    }
    pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
        other.is_some_and(|other| self.java_identity_eq(other))
    }
    pub fn java_object_hash_code(&self) -> i32 {
        self.java_reference_identity() as usize as i32
    }
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> {
        format!("java.io.FileInputStream@{:x}", self.java_object_hash_code() as u32).encode_utf16().collect()
    }
    pub fn java_original_class_name(&self) -> &'static str { "java.io.FileInputStream" }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        &["java.lang.Object", "java.io.InputStream", "java.io.Closeable", "java.lang.AutoCloseable"]
    }
}

impl InputStream {
    /// Only the finite default FIS dispatch can recover this original owner.
    /// Other InputStreams retain their own runtime provider and representation.
    pub fn java_file_input_stream_original(&self) -> Option<FileInputStream> {
        if !self.native_original_dispatch { return None; }
        self.source.as_ref()?.native_original_any()?
            .downcast_ref::<JavaFileInputStreamDescriptor>()?;
        Some(FileInputStream { stream: self.clone() })
    }
}

impl From<FileInputStream> for InputStream {
    fn from(value: FileInputStream) -> Self { value.stream }
}
impl PartialEq for FileInputStream {
    fn eq(&self, other: &Self) -> bool { self.java_identity_eq(other) }
}
impl Eq for FileInputStream {}
impl std::hash::Hash for FileInputStream {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.java_object_hash_code(), state)
    }
}
impl std::fmt::Display for FileInputStream {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "java.io.FileInputStream@{:x}", self.java_object_hash_code() as u32)
    }
}
