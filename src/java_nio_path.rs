// Owning wrapper for an explicitly selected default Unix Path runtime only.
// This is not a general java.nio.file.Path/FileSystem provider. Native TYPE,
// factory, interface and original-Class admission remain compiler contracts.
#[derive(Clone, Default)]
pub struct Path {
    original: Option<std::sync::Arc<JavaNioPathState>>,
}

struct JavaNioPathState {
    core: java_default_unix_path_core::JavaUnixPath,
    text: std::sync::OnceLock<JavaFilePathString>,
}

/// The actual selected default-filesystem context, separate from the logical
/// FileSystem interface and any old declaration-only FileSystem facade.
#[derive(Clone, Debug)]
pub struct JavaNioFileSystem {
    core: java_default_unix_path_core::JavaUnixFileSystem,
}

fn java_nio_default_file_system() -> &'static JavaNioFileSystem {
    static DEFAULT: std::sync::OnceLock<JavaNioFileSystem> = std::sync::OnceLock::new();
    DEFAULT.get_or_init(|| {
        let units = java_file_units(java_file_user_directory());
        let directory = String::from_utf16(&units)
            .expect("unsupported malformed UTF16 default Unix filesystem directory");
        let core = java_default_unix_path_core::JavaUnixFileSystem::new_default(directory.as_bytes())
            .expect("unsupported default Unix filesystem directory");
        JavaNioFileSystem { core }
    })
}

fn java_nio_root_path() -> &'static Path {
    static ROOT: std::sync::OnceLock<Path> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| Path::fresh(java_nio_default_file_system().core.root()))
}

impl JavaNioFileSystem {
    pub fn default_file_system() -> Self { java_nio_default_file_system().clone() }
    pub fn java_reference_identity(&self) -> *const () { self.core.identity() }
    pub fn same_reference(&self, other: &Self) -> bool { self.core.same_reference(&other.core) }
}

impl PartialEq for JavaNioFileSystem {
    fn eq(&self, other: &Self) -> bool { self.same_reference(other) }
}
impl Eq for JavaNioFileSystem {}
impl std::hash::Hash for JavaNioFileSystem {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.java_reference_identity(), state);
    }
}

impl Path {
    fn state(&self) -> &JavaNioPathState {
        self.original.as_deref().expect("unsupported unborn default Unix Path")
    }
    fn fresh(core: java_default_unix_path_core::JavaUnixPath) -> Self {
        Self { original: Some(std::sync::Arc::new(JavaNioPathState {
            core, text: std::sync::OnceLock::new(),
        })) }
    }
    fn retain_result(&self, core: java_default_unix_path_core::JavaUnixPath,
        other: Option<&Self>) -> Self
    {
        if core.same_reference(&self.state().core) { return self.clone(); }
        if let Some(other) = other {
            if core.same_reference(&other.state().core) { return other.clone(); }
        }
        // Only the filesystem's cached-root identity selects this wrapper;
        // a freshly constructed equal '/' still has a distinct owner/cache.
        if core.same_reference(&java_nio_default_file_system().core.root()) {
            return java_nio_root_path().clone();
        }
        Self::fresh(core)
    }

    pub fn from_java_strings_result(first: Option<JavaFilePathString>,
        more: Option<Vec<Option<JavaFilePathString>>>) -> Result<Self, JavaException>
    {
        // The zero-segment String overload lets the JDK validation failure
        // retain its unchanged input String. Even one empty segment performs
        // concatenation and therefore cannot export the first input header.
        let original_input = if more.as_ref().is_some_and(|segments|segments.is_empty()) {
            first.clone()
        } else {None};
        let first = first.as_ref().map(java_file_units);
        let more = more.as_ref().map(|segments| segments.iter()
            .map(|segment| segment.as_ref().map(java_file_units)).collect::<Vec<_>>());
        let core = java_default_unix_path_core::JavaUnixPath::from_nullable_utf16(
            &java_nio_default_file_system().core, first.as_deref(), more.as_deref(),
        ).map_err(|error|java_nio_path_error_with_original_input(error,original_input))?;
        Ok(Self::fresh(core))
    }
    pub fn from_java_string_result(first: Option<JavaFilePathString>) -> Result<Self, JavaException> {
        Self::from_java_strings_result(first, Some(Vec::new()))
    }

    /// Legacy generic filename consumers are not an authenticated Paths.get
    /// birth. In particular URI/File/opaque facade producers cannot acquire
    /// default Unix original-owner authority through JavaPathArg alone.
    pub fn new<P: JavaPathArg>(_value: P) -> Self {
        panic!("unsupported unauthenticated default Unix Path constructor")
    }

    pub fn java_reference_identity(&self) -> *const () { self.state().core.identity() }
    pub fn same_reference(&self, other: &Self) -> bool {
        self.state().core.same_reference(&other.state().core)
    }
    pub fn native_bytes(&self) -> &[u8] { self.state().core.bytes() }
    pub fn native_text(&self) -> &str { self.state().core.native_text() }
    /// The same original Java String header is returned for each read, even
    /// when the original input String already had these exact path units.
    pub fn to_string(&self) -> JavaFilePathString {
        let state = self.state();
        state.text.get_or_init(|| java_file_string(state.core.text_units().as_ref().to_vec())).clone()
    }
    pub fn java_original_reference(&self) -> Self { let _ = self.state(); self.clone() }
    pub fn java_sync_original_reference(&self) -> Self { self.java_original_reference() }
    pub fn java_original_class_name(&self) -> &'static str {
        let _ = self.state(); "sun.nio.fs.UnixPath"
    }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        let _ = self.state();
        &["java.lang.Object", "java.nio.file.Path", "java.lang.Comparable",
          "java.lang.Iterable", "java.nio.file.Watchable"]
    }
    pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
        let _ = self.state(); other.is_some_and(|other| self == other)
    }
    pub fn java_object_hash_code(&self) -> i32 { self.state().core.java_hash_code() }
    pub fn get_file_system(&self) -> JavaNioFileSystem {
        let _ = self.state();
        java_nio_default_file_system().clone()
    }
    pub fn is_absolute(&self) -> bool { self.state().core.is_absolute() }
    pub fn get_name_count(&self) -> i32 { self.state().core.name_count() as i32 }
    pub fn get_root(&self) -> Option<Self> {
        self.state().core.root().map(|core| self.retain_result(core, None))
    }
    pub fn get_file_name(&self) -> Option<Self> {
        self.state().core.file_name().map(|core| self.retain_result(core, None))
    }
    pub fn get_parent(&self) -> Option<Self> {
        self.state().core.parent().map(|core| self.retain_result(core, None))
    }
    pub fn get_name_result(&self, index: i32) -> Result<Self, JavaException> {
        self.state().core.name(index as usize).map(|core| self.retain_result(core, None))
            .map_err(java_nio_path_error)
    }
    pub fn get_name(&self, index: i32) -> Self {
        self.get_name_result(index).unwrap_or_else(|error| std::panic::panic_any(error))
    }
    pub fn subpath_result(&self, begin: i32, end: i32) -> Result<Self, JavaException> {
        self.state().core.subpath(begin as usize, end as usize)
            .map(|core| self.retain_result(core, None)).map_err(java_nio_path_error)
    }
    pub fn subpath(&self, begin: i32, end: i32) -> Self {
        self.subpath_result(begin, end).unwrap_or_else(|error| std::panic::panic_any(error))
    }
    pub fn iterator(&self) -> Vec<Self> {
        self.state().core.iter().map(|core| self.retain_result(core, None)).collect()
    }
    pub fn normalize(&self) -> Self { self.retain_result(self.state().core.normalize(), None) }
    pub fn to_absolute_path(&self) -> Self {
        self.retain_result(self.state().core.to_absolute_path(), None)
    }
    /// The selected Java Path overload owns any nullable-argument completion;
    /// this method accepts an already established nonnull native Path owner.
    pub fn resolve_path_result(&self, other: &Self) -> Result<Self, JavaException> {
        self.state().core.resolve(&other.state().core)
            .map(|core| self.retain_result(core, Some(other))).map_err(java_nio_path_error)
    }
    pub fn resolve_sibling_path_result(&self, other: &Self) -> Result<Self, JavaException> {
        self.state().core.resolve_sibling(&other.state().core)
            .map(|core| self.retain_result(core, Some(other))).map_err(java_nio_path_error)
    }
    pub fn resolve_string_result(&self, value: Option<JavaFilePathString>) -> Result<Self, JavaException> {
        self.resolve_path_result(&Self::from_java_string_result(value)?)
    }
    pub fn resolve_sibling_string_result(&self, value: Option<JavaFilePathString>) -> Result<Self, JavaException> {
        self.resolve_sibling_path_result(&Self::from_java_string_result(value)?)
    }
    pub fn resolve_sibling<P: JavaPathArg>(&self, value: P) -> Self {
        let text = value.into_java_file_string_result().unwrap_or_else(|error| std::panic::panic_any(error));
        self.resolve_sibling_string_result(Some(text)).unwrap_or_else(|error| std::panic::panic_any(error))
    }
    pub fn compare_to_result(&self, other: &Self) -> Result<i32, JavaException> {
        self.state().core.compare_to(&other.state().core).map_err(java_nio_path_error)
    }
    pub fn compare_to(&self, other: &Self) -> i32 {
        self.compare_to_result(other).unwrap_or_else(|error| std::panic::panic_any(error))
    }
    pub fn to_file(&self) -> File {
        File::from_java_string_result(Some(self.to_string())).unwrap_or_else(|error| std::panic::panic_any(error))
    }
    pub fn to_uri(&self) -> URI {
        let _ = self.state();
        panic!("unsupported default Unix Path.toUri: URI conversion contract is not implemented")
    }
}

impl std::fmt::Debug for Path {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.original {
            Some(state) => formatter.debug_struct("Path")
                .field("original", &state.core.identity()).field("native", &state.core.native_text()).finish(),
            None => formatter.write_str("Path(unborn)"),
        }
    }
}
impl std::fmt::Display for Path {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.native_text())
    }
}
impl PartialEq for Path {
    fn eq(&self, other: &Self) -> bool { self.state().core == other.state().core }
}
impl Eq for Path {}
impl std::hash::Hash for Path {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.state().core, state)
    }
}
impl AsRef<std::path::Path> for Path {
    fn as_ref(&self) -> &std::path::Path { std::path::Path::new(self.native_text()) }
}
impl From<Path> for std::path::PathBuf {
    fn from(value: Path) -> Self { std::path::PathBuf::from(value.native_text()) }
}
impl From<&Path> for std::path::PathBuf {
    fn from(value: &Path) -> Self { std::path::PathBuf::from(value.native_text()) }
}
