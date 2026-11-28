//! Portable runtime files embedded in the translation producer.
//!
//! Exporting a bundle never reads the current repository. A frozen producer
//! supplies its own source and codebooks, including relative source dependencies.
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeBundle {
    JavaCharset,
    JavaTextCase,
    JavaDate,
    JavaNetUrl,
}

#[derive(Clone, Copy, Debug)]
pub struct RuntimeAsset {
    pub(crate) path: &'static str,
    pub(crate) bytes: &'static [u8],
}

impl RuntimeAsset {
    pub fn relative_path(self) -> &'static str {
        self.path
    }

    pub fn bytes(self) -> &'static [u8] {
        self.bytes
    }
}

impl RuntimeBundle {
    /// Dependencies declared by emitted runtime support. The marker is an
    /// artifact protocol; callers must export/link each returned bundle.
    pub fn required_by_rust(rust: &str) -> impl Iterator<Item = Self> + '_ {
        let marked = move |bundle: Self| {
            rust.lines().any(|line| {
                line.strip_prefix("// java2rust-runtime-bundle: ") == Some(bundle.name())
            })
        };
        [
            Self::JavaCharset,
            Self::JavaTextCase,
            Self::JavaDate,
            Self::JavaNetUrl,
        ]
        .into_iter()
        .filter(move |&bundle| {
            marked(bundle) || bundle == Self::JavaTextCase && marked(Self::JavaNetUrl)
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::JavaCharset => "java-charset",
            Self::JavaTextCase => "java-text-case",
            Self::JavaDate => "java-date",
            Self::JavaNetUrl => "java-net-url",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "java-charset" => Some(Self::JavaCharset),
            "java-text-case" => Some(Self::JavaTextCase),
            "java-date" => Some(Self::JavaDate),
            "java-net-url" => Some(Self::JavaNetUrl),
            _ => None,
        }
    }

    pub fn cargo_package_name(self) -> &'static str {
        match self {
            Self::JavaCharset => "java-charset-runtime",
            Self::JavaTextCase => "java-text-case-runtime",
            Self::JavaDate => "java-date-runtime",
            Self::JavaNetUrl => "java-net-url-runtime",
        }
    }

    /// Cargo path relative to the directory passed to `write_to`.
    pub fn cargo_relative_path(self) -> &'static str {
        match self {
            Self::JavaCharset => "runtime/java-charset",
            Self::JavaTextCase => "runtime/java-text-case",
            Self::JavaDate => "runtime/java-date",
            Self::JavaNetUrl => "runtime/java-net-url",
        }
    }

    pub fn files(self) -> &'static [RuntimeAsset] {
        match self {
            Self::JavaCharset => crate::java_charset_assets::FILES,
            Self::JavaTextCase => crate::java_text_case_assets::FILES,
            Self::JavaDate => crate::java_date_assets::FILES,
            Self::JavaNetUrl => crate::java_net_url_assets::FILES,
        }
    }

    /// Owner of this bundle's files within a required runtime set. URL exports
    /// its production text-case dependency at the manifest's sibling path.
    /// Assemblers must export each distinct owner once and resolve each direct
    /// dependency beneath that owner's destination, preventing duplicate Cargo
    /// packages at different paths. A standalone text-case export is unchanged.
    pub fn export_owner(self, required: &[Self]) -> Self {
        if self == Self::JavaTextCase && required.contains(&Self::JavaNetUrl) {
            Self::JavaNetUrl
        } else {
            self
        }
    }

    /// Export into a fresh directory. Existing destinations are refused so an
    /// assembler cannot silently mix assets from different frozen producers.
    /// On IO failure, partial output remains available for diagnosis.
    pub fn write_to(self, destination: &Path) -> io::Result<()> {
        std::fs::create_dir(destination)?;
        for asset in self.files() {
            let path = destination.join(asset.path);
            std::fs::create_dir_all(path.parent().expect("bundle asset parent"))?;
            std::fs::write(path, asset.bytes)?;
        }
        Ok(())
    }

    pub fn cargo_path_at(self, destination: &Path) -> PathBuf {
        destination.join(self.cargo_relative_path())
    }
}
