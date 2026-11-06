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
        self.decode(&std::fs::read(path)?)
    }
}

use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn absolute(path: &Path) -> io::Result<PathBuf> {
    Ok(if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    })
}
fn canonical_file(path: &Path) -> io::Result<PathBuf> {
    let canonical = path.canonicalize()?;
    if !canonical.is_file() {
        return Err(invalid(format!("not a source file: {}", path.display())));
    }
    Ok(canonical)
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn utf16_digest(text: &str) -> String {
    let mut hash = Sha256::new();
    for unit in text.encode_utf16() {
        hash.update(unit.to_le_bytes());
    }
    format!("{:x}", hash.finalize())
}

impl SourceEncoding {
    /// Decode without replacement, normalization, BOM stripping or rewriting.
    pub fn decode(self, bytes: &[u8]) -> io::Result<String> {
        match self {
            Self::Utf8 => std::str::from_utf8(bytes)
                .map(str::to_owned)
                .map_err(|e| invalid(e.to_string())),
            Self::Iso8859_1 => Ok(bytes.iter().copied().map(char::from).collect()),
        }
    }
}

/// A decoding expectation, not an original-Java authority receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceInputSpec {
    path: PathBuf,
    encoding: SourceEncoding,
    expected_raw_sha256: Option<String>,
}
impl SourceInputSpec {
    pub fn new(
        path: PathBuf,
        encoding: SourceEncoding,
        expected_raw_sha256: Option<String>,
    ) -> io::Result<Self> {
        if let Some(hash) = &expected_raw_sha256 {
            if hash.len() != 64
                || !hash
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            {
                return Err(invalid(
                    "expected raw SHA256 must be 64 lowercase hexadecimal digits",
                ));
            }
        }
        Ok(Self {
            path,
            encoding,
            expected_raw_sha256,
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn encoding(&self) -> SourceEncoding {
        self.encoding
    }
    pub fn expected_raw_sha256(&self) -> Option<&str> {
        self.expected_raw_sha256.as_deref()
    }
}

/// Immutable original bytes and their declared decoding. This contains input
/// data only; semantic authority still requires a verified owned analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSourceUnit {
    canonical_path: PathBuf,
    encoding: SourceEncoding,
    raw: Arc<[u8]>,
    text: Arc<str>,
    raw_sha256: String,
    decoded_utf16le_sha256: String,
}
impl LoadedSourceUnit {
    pub fn canonical_path(&self) -> &Path {
        &self.canonical_path
    }
    pub fn encoding(&self) -> SourceEncoding {
        self.encoding
    }
    pub fn raw_bytes(&self) -> &[u8] {
        &self.raw
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn raw_sha256(&self) -> &str {
        &self.raw_sha256
    }
    pub fn decoded_utf16le_sha256(&self) -> &str {
        &self.decoded_utf16le_sha256
    }
    pub fn raw_snapshot(&self) -> Arc<[u8]> {
        self.raw.clone()
    }
    pub fn text_snapshot(&self) -> Arc<str> {
        self.text.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ManifestSnapshot {
    requested_path: PathBuf,
    canonical_path: PathBuf,
    bytes: Arc<[u8]>,
}

/// The complete discovery census, including candidates later excluded by a
/// package selector. Subsets refer to these snapshots and never decode again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSourcePlan {
    units: Vec<LoadedSourceUnit>,
    indices: BTreeMap<PathBuf, usize>,
    aliases: BTreeMap<PathBuf, PathBuf>,
    specs: Vec<SourceInputSpec>,
    manifest: Option<ManifestSnapshot>,
}
impl LoadedSourcePlan {
    pub fn load_uniform(candidates: &[PathBuf], encoding: SourceEncoding) -> io::Result<Self> {
        let specs = candidates
            .iter()
            .map(|path| SourceInputSpec::new(path.clone(), encoding, None))
            .collect::<io::Result<Vec<_>>>()?;
        Self::load_specs(candidates, &specs)
    }

    /// Schema: ["java2rust-source-encodings",2,[[path,codec,rawSHA256-or-null],...]].
    /// Relative paths are relative to the manifest's requested parent directory.
    /// The manifest supplies codecs; it cannot select or omit discovery files.
    pub fn load_manifest(path: impl AsRef<Path>, candidates: &[PathBuf]) -> io::Result<Self> {
        let requested_path = absolute(path.as_ref())?;
        let canonical_path = canonical_file(&requested_path)?;
        let bytes: Arc<[u8]> = std::fs::read(&canonical_path)?.into();
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|e| invalid(format!("invalid source encoding manifest: {e}")))?;
        let header = value
            .as_array()
            .ok_or_else(|| invalid("source encoding manifest must be an array"))?;
        if header.len() != 3
            || header[0].as_str() != Some("java2rust-source-encodings")
            || header[1].as_u64() != Some(2)
        {
            return Err(invalid(
                "unsupported source encoding manifest tag, version or arity",
            ));
        }
        let rows = header[2]
            .as_array()
            .ok_or_else(|| invalid("manifest rows must be an array"))?;
        let base = requested_path
            .parent()
            .ok_or_else(|| invalid("manifest has no parent directory"))?;
        let mut specs = Vec::with_capacity(rows.len());
        for value in rows {
            let row = value
                .as_array()
                .ok_or_else(|| invalid("manifest row must be an array"))?;
            if row.len() != 3 {
                return Err(invalid("manifest row must have exactly three elements"));
            }
            let path = row[0]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| invalid("manifest source path must be a nonempty string"))?;
            let encoding = match row[1].as_str() {
                Some("UTF-8") => SourceEncoding::Utf8,
                Some("ISO-8859-1") => SourceEncoding::Iso8859_1,
                _ => return Err(invalid("manifest codec must be UTF-8 or ISO-8859-1")),
            };
            let expected = if row[2].is_null() {
                None
            } else {
                Some(
                    row[2]
                        .as_str()
                        .ok_or_else(|| invalid("manifest expected SHA must be a string or null"))?
                        .to_owned(),
                )
            };
            specs.push(SourceInputSpec::new(base.join(path), encoding, expected)?);
        }
        let mut plan = Self::load_specs(candidates, &specs)?;
        plan.manifest = Some(ManifestSnapshot {
            requested_path,
            canonical_path,
            bytes,
        });
        plan.validate_unchanged()?;
        Ok(plan)
    }

    pub fn load_specs(candidates: &[PathBuf], specs: &[SourceInputSpec]) -> io::Result<Self> {
        let mut aliases = BTreeMap::new();
        let mut ordered = Vec::with_capacity(candidates.len());
        let mut candidate_set = BTreeSet::new();
        for path in candidates {
            let requested = absolute(path)?;
            let canonical = canonical_file(&requested)?;
            if !candidate_set.insert(canonical.clone()) {
                return Err(invalid(format!(
                    "duplicate canonical discovery candidate: {}",
                    canonical.display()
                )));
            }
            aliases.insert(requested, canonical.clone());
            ordered.push(canonical);
        }
        let mut selected = BTreeMap::new();
        for spec in specs {
            let requested = absolute(&spec.path)?;
            let canonical = canonical_file(&requested)?;
            if selected.insert(canonical.clone(), spec).is_some() {
                return Err(invalid(format!(
                    "duplicate canonical encoding descriptor: {}",
                    canonical.display()
                )));
            }
            aliases.insert(requested, canonical);
        }
        if selected.keys().cloned().collect::<BTreeSet<_>>() != candidate_set {
            return Err(invalid(
                "encoding descriptors must exactly match the complete discovery candidate census",
            ));
        }
        let mut units = Vec::with_capacity(ordered.len());
        let mut indices = BTreeMap::new();
        let mut canonical_specs = Vec::with_capacity(ordered.len());
        for canonical in ordered {
            let spec = selected[&canonical];
            let raw: Arc<[u8]> = std::fs::read(&canonical)?.into();
            let raw_sha256 = digest(&raw);
            if spec
                .expected_raw_sha256
                .as_ref()
                .is_some_and(|expected| expected != &raw_sha256)
            {
                return Err(invalid(format!(
                    "raw source SHA256 mismatch: {}",
                    canonical.display()
                )));
            }
            let text: Arc<str> = spec.encoding.decode(&raw)?.into();
            let decoded_utf16le_sha256 = utf16_digest(&text);
            canonical_specs.push(SourceInputSpec::new(
                canonical.clone(),
                spec.encoding,
                spec.expected_raw_sha256.clone(),
            )?);
            indices.insert(canonical.clone(), units.len());
            units.push(LoadedSourceUnit {
                canonical_path: canonical,
                encoding: spec.encoding,
                raw,
                text,
                raw_sha256,
                decoded_utf16le_sha256,
            });
        }
        let plan = Self {
            units,
            indices,
            aliases,
            specs: canonical_specs,
            manifest: None,
        };
        plan.validate_unchanged()?;
        Ok(plan)
    }
    pub fn units(&self) -> &[LoadedSourceUnit] {
        &self.units
    }
    pub fn unit(&self, path: impl AsRef<Path>) -> io::Result<&LoadedSourceUnit> {
        let path = path.as_ref();
        let key = absolute(path)?;
        let canonical = if self.indices.contains_key(&key) {
            key
        } else if let Some(known) = self.aliases.get(&key) {
            known.clone()
        } else {
            canonical_file(&key)?
        };
        self.indices
            .get(&canonical)
            .map(|index| &self.units[*index])
            .ok_or_else(|| {
                invalid(format!(
                    "source is outside loaded discovery census: {}",
                    path.display()
                ))
            })
    }
    pub fn select(&self, paths: &[PathBuf]) -> io::Result<Vec<&LoadedSourceUnit>> {
        let mut seen = BTreeSet::new();
        paths
            .iter()
            .map(|path| {
                let unit = self.unit(path)?;
                if !seen.insert(unit.canonical_path.clone()) {
                    return Err(invalid("duplicate canonical source in selected subset"));
                }
                Ok(unit)
            })
            .collect()
    }
    pub fn validate_subset(&self, paths: &[PathBuf]) -> io::Result<()> {
        self.select(paths).map(|_| ())
    }
    /// Revalidate every discovery candidate, not merely the compiled subset.
    /// Cached text is retained even when validation fails; never silently reload.
    pub fn validate_unchanged(&self) -> io::Result<()> {
        for (requested, expected) in &self.aliases {
            if canonical_file(requested)? != *expected {
                return Err(invalid("source path alias changed after loading"));
            }
        }
        for unit in &self.units {
            if std::fs::read(&unit.canonical_path)?.as_slice() != unit.raw_bytes() {
                return Err(invalid(format!(
                    "source bytes changed after loading: {}",
                    unit.canonical_path.display()
                )));
            }
        }
        if let Some(manifest) = &self.manifest {
            if canonical_file(&manifest.requested_path)? != manifest.canonical_path
                || std::fs::read(&manifest.canonical_path)?.as_slice() != manifest.bytes.as_ref()
            {
                return Err(invalid("source encoding manifest changed after loading"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod loaded_source_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    struct Files(PathBuf);
    impl Files {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "java2rust-source-plan-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let p = self.0.join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        }
        fn manifest(&self, rows: serde_json::Value) -> PathBuf {
            self.put(
                "inputs.json",
                &serde_json::to_vec(&serde_json::json!(["java2rust-source-encodings", 2, rows]))
                    .unwrap(),
            )
        }
    }
    impl Drop for Files {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn mixed_snapshots_preserve_bytes_utf16_and_excluded_candidate_bookends() {
        let f = Files::new();
        let latin = f.put("Latin.java", b"class Latin { String s=\"caf\xe9\x80\"; }");
        let utf8 = f.put(
            "Utf.java",
            "// 😀\nclass Utf { String s=\"é\"; }".as_bytes(),
        );
        let manifest = f.manifest(serde_json::json!([
            ["Utf.java", "UTF-8", null],
            [
                "Latin.java",
                "ISO-8859-1",
                digest(&std::fs::read(&latin).unwrap())
            ]
        ]));
        let plan =
            LoadedSourcePlan::load_manifest(&manifest, &[latin.clone(), utf8.clone()]).unwrap();
        assert_eq!(
            plan.units()[0].canonical_path(),
            latin.canonicalize().unwrap()
        );
        assert_eq!(
            plan.units()[0].text(),
            "class Latin { String s=\"café\u{80}\"; }"
        );
        assert_eq!(plan.units()[0].raw_bytes(), std::fs::read(&latin).unwrap());
        let units: Vec<u16> = plan.units()[1].text().encode_utf16().collect();
        let utf16: Vec<u8> = units.iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(plan.units()[1].decoded_utf16le_sha256(), digest(&utf16));
        assert_eq!(
            plan.select(&[utf8.clone()]).unwrap()[0].text(),
            plan.units()[1].text()
        );
        plan.validate_unchanged().unwrap();
        std::fs::write(&latin, b"changed excluded candidate").unwrap();
        assert!(plan.validate_unchanged().is_err());
        assert!(plan.units()[0].text().contains("café")); // immutable; no silent reload
    }

    #[test]
    fn closed_schema_exact_census_hash_and_codec_are_not_selection_permissions() {
        let f = Files::new();
        let a = f.put("A.java", b"class A {}");
        let b = f.put("B.java", b"class B {}");
        let candidates = [a.clone(), b.clone()];
        let good = serde_json::json!([["A.java", "UTF-8", null], ["B.java", "ISO-8859-1", null]]);
        let p = f.manifest(good.clone());
        let plan = LoadedSourcePlan::load_manifest(&p, &candidates).unwrap();
        assert!(plan.validate_subset(&[a.clone(), a.clone()]).is_err());
        let outsider = f.put("Other.java", b"class Other {}");
        assert!(plan.unit(&outsider).is_err());
        for rows in [
            serde_json::json!([["A.java", "UTF-8", null]]),
            serde_json::json!([
                ["A.java", "UTF-8", null],
                ["B.java", "UTF-8", null],
                ["Other.java", "UTF-8", null]
            ]),
            serde_json::json!([["A.java", "UTF-8", null], ["./A.java", "UTF-8", null]]),
            serde_json::json!([["A.java", "latin1", null], ["B.java", "UTF-8", null]]),
            serde_json::json!([
                ["A.java", "UTF-8", "0".repeat(64)],
                ["B.java", "UTF-8", null]
            ]),
        ] {
            assert!(LoadedSourcePlan::load_manifest(f.manifest(rows), &candidates).is_err());
        }
        assert!(
            LoadedSourcePlan::load_uniform(
                &[a.clone(), f.0.join("./A.java")],
                SourceEncoding::Utf8
            )
            .is_err()
        );
        f.put(
            "inputs.json",
            br#"{"tag":"java2rust-source-encodings","tag":"other"}"#,
        );
        assert!(LoadedSourcePlan::load_manifest(&p, &candidates).is_err());
        let utf = LoadedSourcePlan::load_uniform(&[a.clone()], SourceEncoding::Utf8).unwrap();
        let iso = LoadedSourcePlan::load_uniform(&[a], SourceEncoding::Iso8859_1).unwrap();
        assert_eq!(utf.units()[0].text(), iso.units()[0].text());
        assert_ne!(utf, iso);
    }

    #[test]
    fn strict_decode_and_manifest_reuse_do_not_replace_or_reinterpret_bytes() {
        let f = Files::new();
        let a = f.put("A.java", b"\xff");
        assert!(SourceEncoding::Utf8.read(&a).is_err());
        assert_eq!(SourceEncoding::Iso8859_1.read(&a).unwrap(), "ÿ");
        assert_eq!(
            SourceEncoding::Utf8.decode(b"\xef\xbb\xbfA").unwrap(),
            "\u{feff}A"
        );
        let p = f.manifest(serde_json::json!([["A.java", "UTF-8", null]]));
        assert!(LoadedSourcePlan::load_manifest(&p, &[a.clone()]).is_err());
        f.put("A.java", b"ASCII");
        let p = f.manifest(serde_json::json!([["A.java", "UTF-8", null]]));
        let plan = LoadedSourcePlan::load_manifest(&p, &[a.clone()]).unwrap();
        f.manifest(serde_json::json!([["A.java", "ISO-8859-1", null]]));
        assert!(plan.validate_unchanged().is_err()); // same source text, changed codec policy
        assert_eq!(plan.units()[0].encoding(), SourceEncoding::Utf8);
        #[cfg(unix)]
        {
            let alias = f.0.join("alias.java");
            std::os::unix::fs::symlink(&a, &alias).unwrap();
            let loaded =
                LoadedSourcePlan::load_uniform(&[alias.clone()], SourceEncoding::Utf8).unwrap();
            let other = f.put("Other.java", b"ASCII");
            std::fs::remove_file(&alias).unwrap();
            std::os::unix::fs::symlink(other, alias).unwrap();
            assert!(loaded.validate_unchanged().is_err());
        }
    }
}
