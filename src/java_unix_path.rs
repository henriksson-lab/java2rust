//! Immutable default Unix path core. Native selection and Java wrappers own
//! platform/provider admission; this module supplies no general Path provider.
use std::sync::{Arc, OnceLock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JavaUnixPathInvalidInput {
    pub input: Vec<u16>,
    pub reason: &'static str,
    pub index: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JavaUnixPathError {
    NullFirst,
    NullMoreArray,
    NullSegment { index: usize },
    InvalidPath(JavaUnixPathInvalidInput),
    InvalidNameIndex { index: usize, count: usize },
    InvalidSubpath { begin: usize, end: usize, count: usize },
    DifferentFileSystem,
    InvalidDefaultDirectory,
}

#[derive(Debug, Default)]
struct JavaUnixPathIdentity {
    text: OnceLock<Arc<[u16]>>,
}

#[derive(Debug)]
struct JavaUnixFileSystemState {
    default_directory: Arc<[u8]>,
    root_identity: Arc<JavaUnixPathIdentity>,
}

/// A selected default-filesystem context. The wrapper publishes one context
/// for its actual default Unix filesystem, rather than creating one per path.
#[derive(Clone, Debug)]
pub struct JavaUnixFileSystem {
    state: Arc<JavaUnixFileSystemState>,
}

impl JavaUnixFileSystem {
    /// The caller supplies its captured native default directory. This is
    /// lexical normalization only; it performs no IO or canonicalization.
    pub fn new_default(default_directory: &[u8]) -> Result<Self, JavaUnixPathError> {
        if !default_directory.starts_with(b"/") || default_directory.contains(&0)
            || std::str::from_utf8(default_directory).is_err()
        { return Err(JavaUnixPathError::InvalidDefaultDirectory); }
        Ok(Self { state: Arc::new(JavaUnixFileSystemState {
            default_directory: normalize_slashes(default_directory).into(),
            root_identity: Arc::new(JavaUnixPathIdentity::default()),
        }) })
    }

    pub fn identity(&self) -> *const () { Arc::as_ptr(&self.state).cast() }
    pub fn same_reference(&self, other: &Self) -> bool { Arc::ptr_eq(&self.state, &other.state) }
    pub fn default_directory(&self) -> &[u8] { &self.state.default_directory }

    /// All root views share the filesystem's original root identity. Keeping
    /// its identity/text separately avoids a filesystem-to-path Arc cycle.
    pub fn root(&self) -> JavaUnixPath {
        JavaUnixPath {
            file_system: self.clone(), bytes: Arc::from(&b"/"[..]),
            original: self.state.root_identity.clone(),
        }
    }
}

/// Clone retains the original Java path reference; equality remains a value
/// comparison of normalized path bytes in the same selected filesystem.
#[derive(Clone, Debug)]
pub struct JavaUnixPath {
    file_system: JavaUnixFileSystem,
    bytes: Arc<[u8]>,
    original: Arc<JavaUnixPathIdentity>,
}

impl JavaUnixPath {
    fn fresh(file_system: &JavaUnixFileSystem, bytes: Vec<u8>) -> Self {
        debug_assert!(std::str::from_utf8(&bytes).is_ok());
        Self { file_system: file_system.clone(), bytes: bytes.into(),
            original: Arc::new(JavaUnixPathIdentity::default()) }
    }

    pub fn from_utf16(file_system: &JavaUnixFileSystem, first: &[u16], more: &[Vec<u16>])
        -> Result<Self, JavaUnixPathError>
    {
        let more = more.iter().cloned().map(Some).collect::<Vec<_>>();
        Self::from_nullable_utf16(file_system, Some(first), Some(&more))
    }

    /// Null checks occur before path validation. In particular a null trailing
    /// array/segment precedes an invalid nonnull first segment's NUL/encoding.
    pub fn from_nullable_utf16(file_system: &JavaUnixFileSystem, first: Option<&[u16]>,
        more: Option<&[Option<Vec<u16>>]>) -> Result<Self, JavaUnixPathError>
    {
        let first = first.ok_or(JavaUnixPathError::NullFirst)?;
        let more = more.ok_or(JavaUnixPathError::NullMoreArray)?;
        let mut joined = first.to_vec();
        for (index, segment) in more.iter().enumerate() {
            let segment = segment.as_ref().ok_or(JavaUnixPathError::NullSegment { index })?;
            if !segment.is_empty() {
                if !joined.is_empty() { joined.push(b'/' as u16); }
                joined.extend_from_slice(segment);
            }
        }
        if joined.contains(&0) {
            return Err(JavaUnixPathError::InvalidPath(JavaUnixPathInvalidInput {
                input: joined, reason: "Nul character not allowed", index: -1,
            }));
        }
        let normalized = normalize_slashes(&joined);
        let text = String::from_utf16(&normalized).map_err(|_| {
            JavaUnixPathError::InvalidPath(JavaUnixPathInvalidInput {
                input: normalized.clone(),
                reason: "Malformed input or input contains unmappable characters", index: -1,
            })
        })?;
        Ok(Self::fresh(file_system, text.into_bytes()))
    }

    pub fn identity(&self) -> *const () { Arc::as_ptr(&self.original).cast() }
    pub fn same_reference(&self, other: &Self) -> bool { Arc::ptr_eq(&self.original, &other.original) }
    pub fn file_system(&self) -> &JavaUnixFileSystem { &self.file_system }
    pub fn bytes(&self) -> &[u8] { &self.bytes }
    pub fn native_text(&self) -> &str {
        std::str::from_utf8(&self.bytes).expect("validated native Unix path encoding")
    }
    /// Stable owning UTF16 payload cache. A Java String wrapper must retain
    /// its own original header, not recreate a header on every payload read.
    pub fn text_units(&self) -> Arc<[u16]> {
        self.original.text.get_or_init(|| self.native_text().encode_utf16()
            .collect::<Vec<_>>().into()).clone()
    }
    pub fn is_absolute(&self) -> bool { self.bytes.starts_with(b"/") }

    fn names(&self) -> Vec<(usize, usize)> {
        if self.bytes.is_empty() { return vec![(0, 0)]; }
        let mut names = Vec::new();
        let mut start = usize::from(self.is_absolute());
        for end in start..=self.bytes.len() {
            if end == self.bytes.len() || self.bytes[end] == b'/' {
                if end > start { names.push((start, end)); }
                start = end + 1;
            }
        }
        names
    }
    pub fn name_count(&self) -> usize { self.names().len() }
    pub fn root(&self) -> Option<Self> { self.is_absolute().then(|| self.file_system.root()) }
    pub fn file_name(&self) -> Option<Self> {
        let names = self.names();
        let &(start, end) = names.last()?;
        if !self.is_absolute() && names.len() == 1 && !self.bytes.is_empty() {
            Some(self.clone())
        } else { Some(Self::fresh(&self.file_system, self.bytes[start..end].to_vec())) }
    }
    pub fn parent(&self) -> Option<Self> {
        let names = self.names();
        if names.len() <= 1 {
            return (self.is_absolute() && !names.is_empty()).then(|| self.file_system.root());
        }
        let end = names[names.len() - 1].0 - 1;
        Some(Self::fresh(&self.file_system, self.bytes[..end].to_vec()))
    }
    pub fn name(&self, index: usize) -> Result<Self, JavaUnixPathError> {
        let names = self.names();
        let &(start, end) = names.get(index).ok_or(JavaUnixPathError::InvalidNameIndex {
            index, count: names.len(),
        })?;
        Ok(Self::fresh(&self.file_system, self.bytes[start..end].to_vec()))
    }
    pub fn subpath(&self, begin: usize, end: usize) -> Result<Self, JavaUnixPathError> {
        let names = self.names();
        if begin >= end || end > names.len() {
            return Err(JavaUnixPathError::InvalidSubpath { begin, end, count: names.len() });
        }
        Ok(Self::fresh(&self.file_system, self.bytes[names[begin].0..names[end - 1].1].to_vec()))
    }
    pub fn iter(&self) -> impl Iterator<Item = Self> + '_ {
        self.names().into_iter().map(|(start, end)|
            Self::fresh(&self.file_system, self.bytes[start..end].to_vec()))
    }

    pub fn normalize(&self) -> Self {
        let mut kept: Vec<&[u8]> = Vec::new();
        for (start, end) in self.names() {
            let name = &self.bytes[start..end];
            if name == b"." || name.is_empty() { continue; }
            if name == b".." {
                if kept.last().is_some_and(|name| *name != b"..") { kept.pop(); }
                else if !self.is_absolute() { kept.push(name); }
            } else { kept.push(name); }
        }
        let mut bytes = Vec::new();
        if self.is_absolute() { bytes.push(b'/'); }
        for name in kept {
            if !bytes.is_empty() && bytes.last() != Some(&b'/') { bytes.push(b'/'); }
            bytes.extend_from_slice(name);
        }
        if bytes.as_slice() == self.bytes() { self.clone() }
        else if self.is_absolute() && bytes == b"/" { self.file_system.root() }
        else { Self::fresh(&self.file_system, bytes) }
    }

    fn require_same_file_system(&self, other: &Self) -> Result<(), JavaUnixPathError> {
        if self.file_system.same_reference(&other.file_system) { Ok(()) }
        else { Err(JavaUnixPathError::DifferentFileSystem) }
    }
    pub fn resolve(&self, other: &Self) -> Result<Self, JavaUnixPathError> {
        self.require_same_file_system(other)?;
        if other.is_absolute() { return Ok(other.clone()); }
        let mut bytes = self.bytes.to_vec();
        if !bytes.is_empty() && bytes.last() != Some(&b'/') { bytes.push(b'/'); }
        bytes.extend_from_slice(other.bytes());
        Ok(Self::fresh(&self.file_system, normalize_slashes(&bytes)))
    }
    pub fn resolve_sibling(&self, other: &Self) -> Result<Self, JavaUnixPathError> {
        self.require_same_file_system(other)?;
        match self.parent() {
            Some(parent) => parent.resolve(other),
            None => Ok(other.clone()),
        }
    }
    pub fn to_absolute_path(&self) -> Self {
        if self.is_absolute() { return self.clone(); }
        let mut bytes = self.file_system.default_directory().to_vec();
        if bytes.last() != Some(&b'/') { bytes.push(b'/'); }
        bytes.extend_from_slice(self.bytes());
        Self::fresh(&self.file_system, normalize_slashes(&bytes))
    }
    pub fn compare_to(&self, other: &Self) -> Result<i32, JavaUnixPathError> {
        self.require_same_file_system(other)?;
        for (left, right) in self.bytes.iter().zip(other.bytes.iter()) {
            if left != right { return Ok(i32::from(*left) - i32::from(*right)); }
        }
        Ok((self.bytes.len() as i32).wrapping_sub(other.bytes.len() as i32))
    }
    pub fn java_hash_code(&self) -> i32 {
        self.bytes.iter().fold(0i32, |hash, byte| hash.wrapping_mul(31).wrapping_add(i32::from(*byte)))
    }
}

impl PartialEq for JavaUnixPath {
    fn eq(&self, other: &Self) -> bool {
        self.file_system.same_reference(&other.file_system) && self.bytes == other.bytes
    }
}
impl Eq for JavaUnixPath {}
impl std::hash::Hash for JavaUnixPath {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.file_system.identity(), state);
        std::hash::Hash::hash(&self.bytes, state);
    }
}

fn normalize_slashes<T: Copy + PartialEq + From<u8>>(input: &[T]) -> Vec<T> {
    let slash = T::from(b'/');
    let mut output = Vec::with_capacity(input.len());
    for &unit in input {
        if unit != slash || output.last() != Some(&slash) { output.push(unit); }
    }
    if output.len() > 1 && output.last() == Some(&slash) { output.pop(); }
    output
}
