//! Retained Locale headers and the exact UTF-16 legacy-constructor metadata.
//! Default/property state, BCP47 factories and provider inventories are separate
//! integration work; no zero-argument constructor or placeholder API is supplied.
use std::{borrow::Cow, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Metadata {
    language: Cow<'static, [u16]>,
    script: Cow<'static, [u16]>,
    country: Cow<'static, [u16]>,
    variant: Cow<'static, [u16]>,
    extensions: Cow<'static, [u16]>,
}

#[derive(Debug, Clone)]
enum Header {
    Constant(&'static Metadata),
    Allocated(Arc<Metadata>),
}

/// A clone retains the Java reference; `java_clone` creates a fresh header.
#[derive(Debug, Clone)]
pub struct Locale {
    header: Header,
}

const fn metadata(language: &'static [u16], country: &'static [u16]) -> Metadata {
    Metadata {
        language: Cow::Borrowed(language),
        script: Cow::Borrowed(&[]),
        country: Cow::Borrowed(country),
        variant: Cow::Borrowed(&[]),
        extensions: Cow::Borrowed(&[]),
    }
}
macro_rules! constants {
    ($( $name:ident : $language:expr, $country:expr; )*) => {
        $(static $name: Metadata = metadata($language,$country);)*
        impl Locale { $(pub const $name: Self = Self { header:Header::Constant(&$name) };)* }
    }
}
constants! {
    ROOT: &[], &[];
    ENGLISH: &[101,110], &[];
    FRENCH: &[102,114], &[];
    GERMAN: &[100,101], &[];
    ITALIAN: &[105,116], &[];
    JAPANESE: &[106,97], &[];
    KOREAN: &[107,111], &[];
    CHINESE: &[122,104], &[];
    SIMPLIFIED_CHINESE: &[122,104], &[67,78];
    TRADITIONAL_CHINESE: &[122,104], &[84,87];
    FRANCE: &[102,114], &[70,82];
    GERMANY: &[100,101], &[68,69];
    ITALY: &[105,116], &[73,84];
    JAPAN: &[106,97], &[74,80];
    KOREA: &[107,111], &[75,82];
    UK: &[101,110], &[71,66];
    US: &[101,110], &[85,83];
    CANADA: &[101,110], &[67,65];
    CANADA_FRENCH: &[102,114], &[67,65];
}

fn ascii_lower(unit: u16) -> u16 {
    if (65..=90).contains(&unit) {
        unit + 32
    } else {
        unit
    }
}
fn ascii_upper(unit: u16) -> u16 {
    if (97..=122).contains(&unit) {
        unit - 32
    } else {
        unit
    }
}
fn ascii_eq(units: &[u16], value: &str) -> bool {
    units
        .iter()
        .copied()
        .map(ascii_lower)
        .eq(value.bytes().map(u16::from))
}
fn string_hash(units: &[u16]) -> i32 {
    units.iter().fold(0i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(*unit as i32)
    })
}

impl Locale {
    pub const CHINA: Self = Self::SIMPLIFIED_CHINESE;
    pub const PRC: Self = Self::SIMPLIFIED_CHINESE;
    pub const TAIWAN: Self = Self::TRADITIONAL_CHINESE;

    /// Implements the one/two/three-argument Java legacy constructors, with
    /// omitted fields supplied as empty slices by the caller. The startup
    /// `java.locale.useOldISOCodes` policy must be captured by that caller.
    /// Null checking also belongs to the checked Java ABI boundary.
    pub fn from_legacy_parts(
        language: &[u16],
        country: &[u16],
        variant: &[u16],
        old_iso_codes: bool,
    ) -> Self {
        let mut normalized: Vec<_> = language.iter().copied().map(ascii_lower).collect();
        for (modern, old) in [("he", "iw"), ("yi", "ji"), ("id", "in")] {
            if ascii_eq(&normalized, modern) || ascii_eq(&normalized, old) {
                normalized = if old_iso_codes { old } else { modern }
                    .encode_utf16()
                    .collect();
                break;
            }
        }
        let extensions =
            if ascii_eq(language, "ja") && ascii_eq(country, "jp") && variant == [74, 80] {
                "u-ca-japanese"
            } else if ascii_eq(language, "th") && ascii_eq(country, "th") && variant == [84, 72] {
                "u-nu-thai"
            } else {
                ""
            };
        Self {
            header: Header::Allocated(Arc::new(Metadata {
                language: Cow::Owned(normalized),
                script: Cow::Borrowed(&[]),
                country: Cow::Owned(country.iter().copied().map(ascii_upper).collect()),
                variant: Cow::Owned(variant.to_vec()),
                extensions: Cow::Owned(extensions.encode_utf16().collect()),
            })),
        }
    }

    /// The cached legacy factory used by `Locale.of` and default initialization.
    /// Constructors deliberately bypass this cache and always allocate.
    pub fn factory_legacy_parts(
        language: &[u16],
        country: &[u16],
        variant: &[u16],
        old_iso_codes: bool,
    ) -> Self {
        Self::factory_metadata(Self::from_legacy_parts(language, country, variant, old_iso_codes))
    }

    /// Internal boot/provider factory for already resolved metadata, not a Java
    /// language-tag parser or Locale.Builder implementation. The caller owns
    /// validation, canonical casing, extension ordering and startup ISO policy.
    /// In particular, legacy variants may contain arbitrary UTF-16 units.
    ///
    /// No parsing, lossy text conversion, ISO alias replacement or ja/th legacy
    /// extension synthesis occurs here: every supplied unit is retained. All
    /// five fields participate in the shared factory cache, so unrelated
    /// scripts/extensions cannot acquire another Locale's owning header.
    pub fn factory_resolved_parts(
        language: &[u16],
        script: &[u16],
        country: &[u16],
        variant: &[u16],
        extensions: &[u16],
    ) -> Self {
        Self::factory_metadata(Self {
            header: Header::Allocated(Arc::new(Metadata {
                language: Cow::Owned(language.to_vec()),
                script: Cow::Owned(script.to_vec()),
                country: Cow::Owned(country.to_vec()),
                variant: Cow::Owned(variant.to_vec()),
                extensions: Cow::Owned(extensions.to_vec()),
            })),
        })
    }

    fn factory_metadata(candidate: Self) -> Self {
        use std::{
            collections::HashMap,
            sync::{Mutex, OnceLock, Weak},
        };
        for constant in [
            Self::ROOT,
            Self::ENGLISH,
            Self::FRENCH,
            Self::GERMAN,
            Self::ITALIAN,
            Self::JAPANESE,
            Self::KOREAN,
            Self::CHINESE,
            Self::SIMPLIFIED_CHINESE,
            Self::TRADITIONAL_CHINESE,
            Self::FRANCE,
            Self::GERMANY,
            Self::ITALY,
            Self::JAPAN,
            Self::KOREA,
            Self::UK,
            Self::US,
            Self::CANADA,
            Self::CANADA_FRENCH,
        ] {
            if candidate == constant {
                return constant;
            }
        }
        static CACHE: OnceLock<Mutex<HashMap<Metadata, Weak<Metadata>>>> = OnceLock::new();
        let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
        if let Some(retained) = cache.get(candidate.metadata()).and_then(Weak::upgrade) {
            return Self {
                header: Header::Allocated(retained),
            };
        }
        // Expired factory entries must not retain arbitrary user-supplied
        // language/variant keys forever. Live headers remain canonical.
        cache.retain(|_, value| value.strong_count() != 0);
        let Header::Allocated(value) = candidate.header else {
            unreachable!()
        };
        cache.insert((*value).clone(), Arc::downgrade(&value));
        Self {
            header: Header::Allocated(value),
        }
    }
    fn metadata(&self) -> &Metadata {
        match &self.header {
            Header::Constant(value) => value,
            Header::Allocated(value) => value,
        }
    }
    pub fn language(&self) -> &[u16] {
        &self.metadata().language
    }
    pub fn country(&self) -> &[u16] {
        &self.metadata().country
    }
    pub fn script(&self) -> &[u16] {
        &self.metadata().script
    }
    pub fn variant(&self) -> &[u16] {
        &self.metadata().variant
    }
    pub fn extensions(&self) -> &[u16] {
        &self.metadata().extensions
    }
    pub fn identity_ptr(&self) -> *const () {
        self.metadata() as *const Metadata as *const ()
    }
    pub fn java_identity_eq(&self, other: &Self) -> bool {
        self.identity_ptr() == other.identity_ptr()
    }
    pub fn java_clone(&self) -> Self {
        Self {
            header: Header::Allocated(Arc::new(self.metadata().clone())),
        }
    }
    pub fn java_hash_code(&self) -> i32 {
        // BaseLocale hashes language, script, region and variant in order;
        // Locale combines that result with its extension ID's String hash.
        let hash = string_hash(self.language())
            .wrapping_mul(31)
            .wrapping_add(string_hash(self.script()))
            .wrapping_mul(31)
            .wrapping_add(string_hash(self.country()))
            .wrapping_mul(31)
            .wrapping_add(string_hash(self.variant()));
        hash ^ string_hash(self.extensions())
    }
    pub fn to_string_units(&self) -> Vec<u16> {
        let language = self.language();
        let country = self.country();
        let script = self.script();
        let variant = self.variant();
        let extensions = self.extensions();
        let mut out = language.to_vec();
        if !country.is_empty()
            || (!language.is_empty()
                && (!variant.is_empty() || !script.is_empty() || !extensions.is_empty()))
        {
            out.push(95);
            out.extend_from_slice(country);
        }
        if !variant.is_empty() && (!language.is_empty() || !country.is_empty()) {
            out.push(95);
            out.extend_from_slice(variant);
        }
        if !script.is_empty() && (!language.is_empty() || !country.is_empty()) {
            out.extend_from_slice(&[95, 35]);
            out.extend_from_slice(script);
        }
        if !extensions.is_empty() && (!language.is_empty() || !country.is_empty()) {
            out.push(95);
            if script.is_empty() {
                out.push(35);
            }
            out.extend_from_slice(extensions);
        }
        out
    }
    /// Only these languages select special casing/word profiles. Other,
    /// possibly ill-formed UTF-16 language identifiers use ordinary ROOT rules.
    pub fn casing_language(&self) -> &'static str {
        match self.language() {
            [116, 114] => "tr",
            [97, 122] => "az",
            [108, 116] => "lt",
            [116, 104] => "th",
            _ => "",
        }
    }
}
impl PartialEq for Locale {
    fn eq(&self, other: &Self) -> bool {
        self.metadata() == other.metadata()
    }
}
impl Eq for Locale {}
impl std::hash::Hash for Locale {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.metadata().hash(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assignments_and_constant_aliases_retain_headers_but_java_clone_is_fresh() {
        let a = Locale::from_legacy_parts(&[69, 78], &[], &[], false);
        let b = Locale::from_legacy_parts(&[101, 110], &[], &[], false);
        assert_eq!(a, b);
        assert_eq!(a, Locale::ENGLISH);
        assert!(!a.java_identity_eq(&b));
        assert!(!a.java_identity_eq(&Locale::ENGLISH));
        assert!(a.java_identity_eq(&a.clone()));
        assert!(!a.java_identity_eq(&a.java_clone()));
        assert_eq!(a, a.java_clone());
        assert!(Locale::CHINA.java_identity_eq(&Locale::PRC));
        assert!(Locale::CHINA.java_identity_eq(&Locale::SIMPLIFIED_CHINESE));
        assert!(Locale::TAIWAN.java_identity_eq(&Locale::TRADITIONAL_CHINESE));
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Locale>();
    }
    #[test]
    fn factories_reuse_live_headers_and_constants_while_constructors_remain_fresh() {
        let factory = Locale::factory_legacy_parts(&[69, 78], &[], &[], false);
        assert!(factory.java_identity_eq(&Locale::ENGLISH));
        let a = Locale::factory_legacy_parts(&[116, 114], &[], &[], false);
        let b = Locale::factory_legacy_parts(&[84, 82], &[], &[], false);
        assert!(a.java_identity_eq(&b));
        let _different = Locale::factory_legacy_parts(&[97, 122], &[], &[], false);
        assert!(!a.java_identity_eq(&Locale::from_legacy_parts(&[116, 114], &[], &[], false)));
        let other =
            std::thread::spawn(|| Locale::factory_legacy_parts(&[116, 114], &[], &[], false))
                .join()
                .unwrap();
        assert!(a.java_identity_eq(&other));
    }
}
