type JavaFilePathString = __JAVA_FILE_STRING__;

__JAVA_FILE_REFERENCE_ADAPTER__

// Pinned Unix File semantics. The Java path is authoritative; the native path
// is only a pure filename-encoding cache and may contain NUL.
#[derive(Clone, Debug, Default)]
pub struct File {
    original: Option<std::sync::Arc<JavaFileState>>,
}

#[derive(Debug)]
struct JavaFileState {
    path: __JAVA_FILE_STRING__,
    native_path: std::path::PathBuf,
    nio_path: std::sync::OnceLock<Path>,
}

fn java_file_units(value: &__JAVA_FILE_STRING__) -> Vec<u16> {
    __JAVA_FILE_UNITS__
}

fn java_file_string(units: Vec<u16>) -> __JAVA_FILE_STRING__ {
    __JAVA_FILE_FROM_UNITS__
}

fn java_file_native_encoding(units: &[u16]) -> String {
    // The pinned Unix native filename charset is UTF-8. Its encoder replaces
    // malformed UTF-16 with '?' rather than changing the stored Java string.
    std::char::decode_utf16(units.iter().copied())
        .map(|unit| unit.unwrap_or('?'))
        .collect()
}

fn java_file_user_directory() -> &'static __JAVA_FILE_STRING__ {
    static DIRECTORY: std::sync::OnceLock<__JAVA_FILE_STRING__> = std::sync::OnceLock::new();
    DIRECTORY.get_or_init(|| {
        let directory = std::env::current_dir().expect("Unix File user directory");
        let text = directory.to_str().expect("unsupported non-UTF8 File user directory");
        java_file_string(text.encode_utf16().collect())
    })
}

impl File {
    fn state(&self) -> &JavaFileState {
        self.original.as_deref().expect("unsupported default File without original allocation")
    }

    fn from_path_header(path: __JAVA_FILE_STRING__) -> Self {
        let input = java_file_units(&path);
        let mut normalized = Vec::with_capacity(input.len());
        for &unit in &input {
            if unit != 47 || normalized.last() != Some(&47) {
                normalized.push(unit);
            }
        }
        if normalized.len() > 1 && normalized.last() == Some(&47) {
            normalized.pop();
        }
        let path = if normalized == input { path } else { java_file_string(normalized.clone()) };
        let native_path = std::path::PathBuf::from(java_file_native_encoding(&normalized));
        Self { original: Some(std::sync::Arc::new(JavaFileState { path, native_path, nio_path: std::sync::OnceLock::new() })) }
    }

    pub fn from_java_string_result(value: Option<__JAVA_FILE_STRING__>) -> Result<Self, JavaException> {
        let path = value.ok_or_else(|| JavaException::from_constructor("NullPointerException", None, None))?;
        Ok(Self::from_path_header(path))
    }

    pub fn new<P: JavaPathArg>(value: P) -> Self {
        let path = value.into_java_file_string_result().unwrap_or_else(|error| std::panic::panic_any(error));
        Self::from_path_header(path)
    }

    pub fn new_1<P: JavaPathArg>(value: P) -> File { Self::new(value) }

    pub fn new_2<P: JavaPathArg, C: JavaPathArg>(parent: P, child: C) -> File {
        let parent = parent.into_java_file_parent_result().unwrap_or_else(|error| std::panic::panic_any(error));
        let child = child.into_java_file_string_result().unwrap_or_else(|error| std::panic::panic_any(error));
        let Some(parent) = parent else { return Self::from_path_header(child); };
        let parent = Self::from_path_header(parent);
        let child = Self::from_path_header(child);
        let mut units = java_file_units(&parent.get_path());
        let child_units = java_file_units(&child.get_path());
        if units.is_empty() { units.push(47); }
        if !child_units.is_empty() {
            if units.last() != Some(&47) { units.push(47); }
            units.extend(child_units);
        }
        Self::from_path_header(java_file_string(units))
    }

    pub fn get_path(&self) -> __JAVA_FILE_STRING__ { self.state().path.clone() }
    pub fn to_string(&self) -> __JAVA_FILE_STRING__ { self.get_path() }
    pub fn java_object_to_string(&self) -> __JAVA_FILE_STRING__ { self.get_path() }

    pub fn get_absolute_path(&self) -> __JAVA_FILE_STRING__ {
        if self.is_absolute() { return self.get_path(); }
        let directory = java_file_user_directory();
        let path = java_file_units(&self.state().path);
        if path.is_empty() { return directory.clone(); }
        let mut result = java_file_units(directory);
        if result.last() != Some(&47) { result.push(47); }
        result.extend(path);
        java_file_string(result)
    }

    pub fn get_absolute_file(&self) -> Self { Self::from_path_header(self.get_absolute_path()) }
    pub fn is_absolute(&self) -> bool { java_file_units(&self.state().path).first() == Some(&47) }

    fn name_header(&self) -> __JAVA_FILE_STRING__ {
        let units = java_file_units(&self.state().path);
        let start = units.iter().rposition(|&unit| unit == 47).map_or(0, |index| index + 1);
        java_file_string(units[start..].to_vec())
    }

    pub fn get_name(&self)->String {java_file_native_encoding(&java_file_units(&self.name_header()))}

    pub fn parent_path(&self) -> Option<__JAVA_FILE_STRING__> {
        let units = java_file_units(&self.state().path);
        let end = units.iter().rposition(|&unit| unit == 47)?;
        if units.len() == 1 { return None; }
        Some(java_file_string(units[..end.max(1)].to_vec()))
    }

    // Compatibility ABI: the legacy String-valued getParent contract cannot
    // express Java null; selected nullable callers must use parent_path.
    pub fn get_parent(&self) -> String { self.parent_path().map(|path| java_file_native_encoding(&java_file_units(&path))).unwrap_or_default() }
    pub fn get_parent_file(&self) -> Option<Self> { self.parent_path().map(Self::from_path_header) }

    pub fn to_path_result(&self) -> Result<Path, JavaException> {
        let state = self.state();
        if let Some(path) = state.nio_path.get() { return Ok(path.clone()); }
        // Cache successes on the original File allocation. Concurrent calls
        // return the winning header, never a second Java Path reference.
        let path = Path::from_java_string_result(Some(state.path.clone()))?;
        let _ = state.nio_path.set(path);
        Ok(state.nio_path.get().expect("initialized File.toPath cache").clone())
    }
    pub fn to_path(&self) -> Path { self.to_path_result().unwrap_or_else(|error| std::panic::panic_any(error)) }

    fn java_file_path_value_result(&self)->Result<String,JavaException> {
        let units=java_file_units(&self.state().path);
        if units.contains(&0) {return Err(JavaException::new("FileNotFoundException","Invalid file path"));}
        Ok(java_file_native_encoding(&units))
    }

    pub fn exists(&self) -> bool { self.state().native_path.exists() }
    pub fn is_directory(&self) -> bool { self.state().native_path.is_dir() }
    pub fn is_file(&self) -> bool { self.state().native_path.is_file() }
    pub fn can_read(&self) -> bool { std::fs::File::open(&self.state().native_path).is_ok() }
    pub fn length(&self) -> i64 { std::fs::metadata(&self.state().native_path).map(|metadata| metadata.len() as i64).unwrap_or(0) }
    pub fn mkdir(&self) -> bool { std::fs::create_dir(&self.state().native_path).is_ok() }

    // The following retain the old filesystem facade scope; native owner
    // publication does not attest canonicalization/list/delete-on-exit parity.
    pub fn get_canonical_path(&self) -> Result<String, JavaException> {
        std::fs::canonicalize(&self.state().native_path)
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| JavaException::new("IOException", error.to_string()))
    }
    pub fn delete_on_exit(&self) {}
    pub fn list(&self) -> Vec<Option<String>> {
        std::fs::read_dir(&self.state().native_path)
            .map(|entries| entries.filter_map(|entry| entry.ok().and_then(|entry| entry.file_name().into_string().ok())).map(Some).collect())
            .unwrap_or_default()
    }

    pub fn java_original_reference(&self) -> Self { self.state(); self.clone() }
    pub fn java_sync_original_reference(&self) -> Self { self.java_original_reference() }
    pub fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(self.original.as_ref().expect("unsupported default File without original allocation")).cast()
    }
    pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
        self.state();
        other.is_some_and(|other| java_file_units(&self.state().path) == java_file_units(&other.state().path))
    }
    pub fn java_object_hash_code(&self) -> i32 {
        java_file_units(&self.state().path).iter().fold(0i32, |hash, &unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit))) ^ 1234321
    }
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> { java_file_units(&self.state().path) }
    pub fn java_original_class_name(&self) -> &'static str { self.state(); "java.io.File" }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        self.state(); &["java.lang.Object", "java.io.Serializable", "java.lang.Comparable"]
    }
}

impl PartialEq for File {
    fn eq(&self, other: &Self) -> bool {
        match (&self.original, &other.original) {
            (Some(_), Some(_)) => self.java_object_equals(Some(other)),
            (None, None) => true,
            _ => false,
        }
    }
}
impl Eq for File {}
impl std::hash::Hash for File {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.original.as_ref().map(|_| self.java_object_hash_code()), state)
    }
}
impl std::fmt::Display for File {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Display is a Rust scalar compatibility boundary, never the Java
        // String-valued toString implementation or the path source of truth.
        write!(f, "{}", String::from_utf16_lossy(&java_file_units(&self.state().path)))
    }
}
impl AsRef<std::path::Path> for File {
    fn as_ref(&self) -> &std::path::Path { self.state().native_path.as_path() }
}
impl From<File> for std::path::PathBuf {
    fn from(file: File) -> Self { file.state().native_path.clone() }
}
impl From<&File> for std::path::PathBuf {
    fn from(file: &File) -> Self { file.state().native_path.clone() }
}
