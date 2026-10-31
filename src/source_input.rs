//! Explicit decoding for Java source inputs. Fact files and emitted Rust keep
//! their separate UTF-8 contracts; original source bytes are never rewritten.
use std::io;
use std::path::Path;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SourceEncoding {
    #[default]
    Utf8,
    Iso8859_1,
}

impl SourceEncoding {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().replace(['-', '_'], "").as_str() {
            "utf8" => Some(Self::Utf8),
            "iso88591" | "latin1" => Some(Self::Iso8859_1),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Iso8859_1 => "ISO-8859-1",
        }
    }

    pub fn read(self, path: impl AsRef<Path>) -> io::Result<String> {
        match self {
            Self::Utf8 => std::fs::read_to_string(path),
            Self::Iso8859_1 => std::fs::read(path).map(|bytes| bytes.into_iter().map(char::from).collect()),
        }
    }
}
