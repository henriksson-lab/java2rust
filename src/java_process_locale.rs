// java2rust-runtime-bundle: java-text-case
// Internal retained process properties and Locale initialization state. No
// public System/Locale facade or launch-profile bootstrap is admitted here.
// In particular, absence in this selected-property map is not authority for
// arbitrary System.getProperty calls. Date and URL must share this owner rather
// than rediscovering defaults from independent environment snapshots.
use java_text_case_runtime::locale::Locale;
use java_text_case_runtime::locale_defaults::{Category, LocaleDefaults};
use std::{collections::BTreeMap, sync::{Arc, Mutex}};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JavaProcessBootError {
    UnsupportedPlatform,
    NativeDiscovery(&'static str),
    UnsupportedLocaleName(String),
    UnsupportedExtensions,
    UnsupportedLocaleProfile(Vec<u16>),
    ConflictingTimezoneFiles,
}

/// Trusted internal text headers, not a SOURCE callback interface. Root runtime
/// integration must implement this for its genuine JavaString header: cloning
/// retains it, and from_units performs a real fresh String allocation.
pub trait JavaProcessText: Clone + Send + Sync + 'static {
    fn units(&self) -> &[u16];
    fn from_units(units: Vec<u16>) -> Self;
}

/// Shared property owners for eventual selected System hooks. Keys use Java
/// UTF16 content; returned values clone their retained headers, never text-copy.
/// This does not implement System.getProperties or its mutable Map view.
#[derive(Clone)]
pub struct JavaProcessProperties<T: JavaProcessText> {
    values: Arc<Mutex<BTreeMap<Vec<u16>, T>>>,
    locale_iso_policy: Arc<std::sync::OnceLock<bool>>,
    defaults: Arc<std::sync::OnceLock<Result<Arc<LocaleDefaults>, JavaProcessBootError>>>,
}
impl<T: JavaProcessText> JavaProcessProperties<T> {
    pub fn new() -> Self {
        Self {
            values: Arc::new(Mutex::new(BTreeMap::new())),
            locale_iso_policy: Arc::new(std::sync::OnceLock::new()),
            defaults: Arc::new(std::sync::OnceLock::new()),
        }
    }
    /// Captures only GENERIC at the embedding's Locale initialization boundary.
    /// Cloned stores retain this cell, the property headers and ISO policy.
    /// Categories remain lazy. Native configuration failures remain capability
    /// failures; this does not manufacture a Java class-initialization exception.
    pub fn locale_defaults(&self) -> Result<Arc<LocaleDefaults>, JavaProcessBootError> {
        self.defaults.get_or_init(|| {
            self.generic_locale().map(|generic| Arc::new(LocaleDefaults::new(generic)))
        }).clone()
    }
    pub fn get(&self, key: &[u16]) -> Option<T> {
        self.values
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(key)
            .cloned()
    }
    pub fn set(&self, key: Vec<u16>, value: T) -> Option<T> {
        let old = self
            .values
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(key, value);
        old
    }
    pub fn clear(&self, key: &[u16]) -> Option<T> {
        let old = self
            .values
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(key);
        old
    }
    pub fn snapshot(&self) -> BTreeMap<Vec<u16>, T> {
        self.values
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
    /// SystemProps.fillI18nProps: an explicit base field skips native category
    /// fills for that field. Factories run before the map guard is acquired.
    pub fn initialize_native_properties(&self, native: &JavaNativeLocales) {
        for (name, display, format) in [
            (
                "language",
                &native.display.language,
                &native.format.language,
            ),
            ("script", &native.display.script, &native.format.script),
            ("country", &native.display.country, &native.format.country),
            ("variant", &native.display.variant, &native.format.variant),
        ] {
            let key = units(&format!("user.{name}"));
            let fkey = units(&format!("user.{name}.format"));
            let d = display.as_ref().map(|s| T::from_units(s.clone()));
            let f = format
                .as_ref()
                .filter(|s| Some(*s) != display.as_ref())
                .map(|s| T::from_units(s.clone()));
            let mut map = self.values.lock().unwrap_or_else(|p| p.into_inner());
            if map.contains_key(&key) {
                continue;
            }
            if let Some(d) = d {
                map.insert(key, d);
            }
            // The native display value became the base, so it adds no .display.
            if let Some(f) = f {
                map.entry(fkey).or_insert(f);
            }
        }
    }
    pub fn generic_locale(&self) -> Result<Locale, JavaProcessBootError> {
        let map = self.snapshot();
        let language = value(&map, "user.language").unwrap_or_else(|| units("en"));
        let (script, country, variant) = if let Some(region) = value(&map, "user.region") {
            let split = region.iter().position(|&u| u == 95);
            match split {
                Some(i) => (vec![], region[..i].to_vec(), region[i + 1..].to_vec()),
                None => (vec![], region, vec![]),
            }
        } else {
            (
                value(&map, "user.script").unwrap_or_default(),
                value(&map, "user.country").unwrap_or_default(),
                value(&map, "user.variant").unwrap_or_default(),
            )
        };
        let extensions = extensions(value(&map, "user.extensions").as_deref().unwrap_or(&[]))?;
        let old = *self.locale_iso_policy.get_or_init(|| old_iso(&map));
        resolved_locale(language, script, country, variant, extensions, old)
    }
    pub fn category_locale(
        &self,
        category: Category,
        generic: &Locale,
    ) -> Result<Locale, JavaProcessBootError> {
        let map = self.snapshot();
        let suffix = match category {
            Category::Display => "display",
            Category::Format => "format",
        };
        let get = |field: &str, fallback: &[u16]| {
            value(&map, &format!("user.{field}.{suffix}")).unwrap_or_else(|| fallback.to_vec())
        };
        let ext = extensions(
            value(&map, &format!("user.extensions.{suffix}"))
                .as_deref()
                .unwrap_or(&[]),
        )?
        .or_else(|| (!generic.extensions().is_empty()).then(|| generic.extensions().to_vec()));
        let old = *self.locale_iso_policy.get_or_init(|| old_iso(&map));
        resolved_locale(
            get("language", generic.language()),
            get("script", generic.script()),
            get("country", generic.country()),
            get("variant", generic.variant()),
            ext,
            old,
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct JavaNativeLocaleParts {
    pub language: Option<Vec<u16>>,
    pub script: Option<Vec<u16>>,
    pub country: Option<Vec<u16>>,
    pub variant: Option<Vec<u16>>,
}
#[derive(Clone, Debug)]
pub struct JavaNativeLocales {
    pub display: JavaNativeLocaleParts,
    pub format: JavaNativeLocaleParts,
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn value<T: JavaProcessText>(map: &BTreeMap<Vec<u16>, T>, key: &str) -> Option<Vec<u16>> {
    map.get(&units(key)).map(|v| v.units().to_vec())
}
fn old_iso<T: JavaProcessText>(map: &BTreeMap<Vec<u16>, T>) -> bool {
    value(map, "java.locale.useOldISOCodes")
        .is_some_and(|v| v.iter().copied().map(lower).eq(units("true")))
}
fn lower(u: u16) -> u16 {
    if (65..=90).contains(&u) { u + 32 } else { u }
}
fn upper(u: u16) -> u16 {
    if (97..=122).contains(&u) { u - 32 } else { u }
}
fn resolved_locale(
    mut language: Vec<u16>,
    mut script: Vec<u16>,
    country: Vec<u16>,
    variant: Vec<u16>,
    mut ext: Option<Vec<u16>>,
    old: bool,
) -> Result<Locale, JavaProcessBootError> {
    language.iter_mut().for_each(|u| *u = lower(*u));
    for (modern, legacy) in [("he", "iw"), ("yi", "ji"), ("id", "in")] {
        if language == units(modern) || language == units(legacy) {
            language = units(if old { legacy } else { modern });
            break;
        }
    }
    script
        .iter_mut()
        .enumerate()
        .for_each(|(i, u)| *u = if i == 0 { upper(*u) } else { lower(*u) });
    let country: Vec<_> = country.into_iter().map(upper).collect();
    if ext.is_none() && script.is_empty() {
        if language == units("ja") && country == units("JP") && variant == units("JP") {
            ext = Some(units("u-ca-japanese"));
        }
        if language == units("th") && country == units("TH") && variant == units("TH") {
            ext = Some(units("u-nu-thai"));
        }
    }
    Ok(Locale::factory_resolved_parts(
        &language,
        &script,
        &country,
        &variant,
        ext.as_deref().unwrap_or(&[]),
    ))
}

// Recognized well-formed canonical extension grammar. Clearly malformed input
// is ignored like getDefaultExtensions. Duplicates/unsupported separators are
// explicit support gaps rather than invented parser outcomes.
fn extensions(raw: &[u16]) -> Result<Option<Vec<u16>>, JavaProcessBootError> {
    if raw.is_empty() {
        return Ok(None);
    }
    if raw.iter().any(|&u| u > 127) {
        return Ok(None);
    }
    if raw.contains(&95) {
        return Err(JavaProcessBootError::UnsupportedExtensions);
    }
    let text = String::from_utf16(raw).unwrap().to_ascii_lowercase();
    let parts: Vec<_> = text.split('-').collect();
    let mut groups = BTreeMap::<char, Vec<String>>::new();
    let mut i = 0;
    while i < parts.len() {
        let head = parts[i];
        if head.len() != 1 || !head.as_bytes()[0].is_ascii_alphanumeric() {
            return Ok(None);
        }
        let key = head.chars().next().unwrap();
        i += 1;
        let start = i;
        while i < parts.len() && (key == 'x' || parts[i].len() != 1) {
            let p = parts[i];
            let minimum = if key == 'x' { 1 } else { 2 };
            if !(minimum..=8).contains(&p.len()) || !p.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Ok(None);
            }
            i += 1;
        }
        if i == start {
            return Ok(None);
        }
        if groups
            .insert(key, parts[start..i].iter().map(|p| p.to_string()).collect())
            .is_some()
        {
            return Err(JavaProcessBootError::UnsupportedExtensions);
        }
    }
    if let Some(u) = groups.get_mut(&'u') {
        let mut attrs = std::collections::BTreeSet::new();
        let mut keywords = BTreeMap::<String, Vec<String>>::new();
        let mut n = 0;
        while n < u.len() && u[n].len() >= 3 {
            if !attrs.insert(u[n].clone()) {
                return Err(JavaProcessBootError::UnsupportedExtensions);
            }
            n += 1;
        }
        while n < u.len() {
            if u[n].len() != 2 {
                return Ok(None);
            }
            let key = u[n].clone();
            n += 1;
            let start = n;
            while n < u.len() && u[n].len() >= 3 {
                n += 1;
            }
            if keywords.insert(key, u[start..n].to_vec()).is_some() {
                return Err(JavaProcessBootError::UnsupportedExtensions);
            }
        }
        *u = attrs
            .into_iter()
            .chain(
                keywords
                    .into_iter()
                    .flat_map(|(k, v)| std::iter::once(k).chain(v)),
            )
            .collect();
    }
    let private = groups.remove(&'x');
    let mut out = Vec::<String>::new();
    for (k, v) in groups {
        out.push(k.to_string());
        out.extend(v);
    }
    if let Some(v) = private {
        out.push("x".into());
        out.extend(v);
    }
    Ok(Some(units(&out.join("-"))))
}

