// Internal boot/property adapter. No Java System/Locale/TimeZone/SDF facade is
// admitted by this module. Linux discovery is explicitly GNU/64-bit and never
// changes process environment or calls global setlocale/tzset.
use super::java_date_environment::{
    JavaDateConfigurationError, JavaDateEnvironment, JavaDatePropertySource, JavaDateZoneSelection,
};
use java_date_runtime::format_profile::{FormatProfile, FormatProfileData};
use java_date_runtime::{DateData, LocaleProfile};
use java_text_case_runtime::locale::Locale;
use java_text_case_runtime::locale_defaults::Category;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JavaDateBootError {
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
pub trait JavaDateBootText: Clone + Send + Sync + 'static {
    fn units(&self) -> &[u16];
    fn from_units(units: Vec<u16>) -> Self;
}

/// Shared property owners for eventual selected System hooks. Keys use Java
/// UTF16 content; returned values clone their retained headers, never text-copy.
/// This does not implement System.getProperties or its mutable Map view.
#[derive(Clone)]
pub struct JavaDatePropertyStore<T: JavaDateBootText> {
    values: Arc<Mutex<BTreeMap<Vec<u16>, T>>>,
    locale_iso_policy: Arc<std::sync::OnceLock<bool>>,
}
impl<T: JavaDateBootText> JavaDatePropertyStore<T> {
    pub fn new() -> Self {
        Self {
            values: Arc::new(Mutex::new(BTreeMap::new())),
            locale_iso_policy: Arc::new(std::sync::OnceLock::new()),
        }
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
    pub fn initialize_native_properties(&self, native: &JavaDateNativeLocales) {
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
    pub fn generic_locale(&self) -> Result<Locale, JavaDateBootError> {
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
    ) -> Result<Locale, JavaDateBootError> {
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
pub struct JavaDateNativeLocaleParts {
    pub language: Option<Vec<u16>>,
    pub script: Option<Vec<u16>>,
    pub country: Option<Vec<u16>>,
    pub variant: Option<Vec<u16>>,
}
#[derive(Clone, Debug)]
pub struct JavaDateNativeLocales {
    pub display: JavaDateNativeLocaleParts,
    pub format: JavaDateNativeLocaleParts,
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn value<T: JavaDateBootText>(map: &BTreeMap<Vec<u16>, T>, key: &str) -> Option<Vec<u16>> {
    map.get(&units(key)).map(|v| v.units().to_vec())
}
fn old_iso<T: JavaDateBootText>(map: &BTreeMap<Vec<u16>, T>) -> bool {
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
) -> Result<Locale, JavaDateBootError> {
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
fn extensions(raw: &[u16]) -> Result<Option<Vec<u16>>, JavaDateBootError> {
    if raw.is_empty() {
        return Ok(None);
    }
    if raw.iter().any(|&u| u > 127) {
        return Ok(None);
    }
    if raw.contains(&95) {
        return Err(JavaDateBootError::UnsupportedExtensions);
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
            return Err(JavaDateBootError::UnsupportedExtensions);
        }
    }
    if let Some(u) = groups.get_mut(&'u') {
        let mut attrs = std::collections::BTreeSet::new();
        let mut keywords = BTreeMap::<String, Vec<String>>::new();
        let mut n = 0;
        while n < u.len() && u[n].len() >= 3 {
            if !attrs.insert(u[n].clone()) {
                return Err(JavaDateBootError::UnsupportedExtensions);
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
                return Err(JavaDateBootError::UnsupportedExtensions);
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

pub struct JavaDateExactProfiles {
    pub symbols: LocaleProfile<'static>,
    pub format: &'static FormatProfile,
}
pub fn java_date_exact_profiles(
    locale: &Locale,
) -> Result<JavaDateExactProfiles, JavaDateBootError> {
    let key = locale.to_string_units();
    let format = FormatProfileData::bundled()
        .by_java_key(&key)
        .ok_or_else(|| JavaDateBootError::UnsupportedLocaleProfile(key.clone()))?;
    let scalar = String::from_utf16(&key)
        .map_err(|_| JavaDateBootError::UnsupportedLocaleProfile(key.clone()))?;
    let symbols = DateData::bundled()
        .exact_java_locale_key(&scalar)
        .ok_or_else(|| JavaDateBootError::UnsupportedLocaleProfile(key))?;
    Ok(JavaDateExactProfiles { symbols, format })
}

/// Discovery is separate from property policy; fixture implementations can
/// supply original native inputs without changing this process's environment.
pub trait JavaDateNativeDiscovery: Send + Sync {
    fn locale_inputs(&self) -> Result<JavaDateNativeLocales, JavaDateBootError>;
    fn timezone_id(&self) -> Result<String, JavaDateBootError>;
    fn gmt_offset_fallback(&self) -> Result<(String, i32), JavaDateBootError>;
}
pub struct JavaDateBootSource<T: JavaDateBootText> {
    pub properties: JavaDatePropertyStore<T>,
    discovery: Arc<dyn JavaDateNativeDiscovery>,
}
impl<T: JavaDateBootText> JavaDateBootSource<T> {
    pub fn new(
        properties: JavaDatePropertyStore<T>,
        discovery: Arc<dyn JavaDateNativeDiscovery>,
    ) -> Self {
        Self {
            properties,
            discovery,
        }
    }
    pub fn initialize_environment(self) -> Result<JavaDateEnvironment, JavaDateBootError> {
        self.properties
            .initialize_native_properties(&self.discovery.locale_inputs()?);
        let generic = self.properties.generic_locale()?;
        Ok(JavaDateEnvironment::new(generic, Arc::new(self)))
    }
    pub fn resolve_timezone(&self) -> Result<JavaDateZoneSelection, JavaDateBootError> {
        let input = self.properties.get(&units("user.timezone"));
        let mut id = match input.as_ref().map(|v| v.units()) {
            Some(v) if !v.is_empty() => String::from_utf16(v)
                .map_err(|_| JavaDateBootError::NativeDiscovery("non-scalar timezone property"))?,
            _ => self.discovery.timezone_id()?,
        };
        let (zone, property_header) = if let Some(zone) = zone_id(&id) {
            let retained = input
                .filter(|v| !v.units().is_empty())
                .unwrap_or_else(|| T::from_units(units(&id)));
            (zone, retained)
        } else {
            let (fallback, raw) = self.discovery.gmt_offset_fallback()?;
            id = fallback.clone();
            (
                JavaDateZoneSelection::from_resolved_fixed_offset(fallback, raw),
                T::from_units(units(&id)),
            )
        };
        self.properties.set(units("user.timezone"), property_header);
        Ok(zone)
    }
}
impl<T: JavaDateBootText> JavaDatePropertySource for JavaDateBootSource<T> {
    fn format_locale_candidate(
        &self,
        generic: &Locale,
    ) -> Result<Locale, JavaDateConfigurationError> {
        self.properties
            .category_locale(Category::Format, generic)
            .map_err(|_| {
                JavaDateConfigurationError::UnsupportedProfile(
                    "unresolved FORMAT property configuration",
                )
            })
    }
    fn timezone_candidate(&self) -> Result<JavaDateZoneSelection, JavaDateConfigurationError> {
        self.resolve_timezone().map_err(|_| {
            JavaDateConfigurationError::UnsupportedProfile(
                "unresolved native timezone configuration",
            )
        })
    }
}
fn zone_id(id: &str) -> Option<JavaDateZoneSelection> {
    if let Ok(zone) = JavaDateZoneSelection::exact_id(id) {
        return Some(zone);
    }
    let rest = id.strip_prefix("GMT")?;
    let sign = match rest.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = &rest[1..];
    if !digits.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return None;
    }
    let (h, m) = if let Some((h, m)) = digits.split_once(':') {
        if h.is_empty() || h.len() > 2 || m.len() != 2 {
            return None;
        }
        (h.parse::<i32>().ok()?, m.parse::<i32>().ok()?)
    } else {
        if digits.is_empty() || digits.len() > 4 {
            return None;
        }
        let n = digits.parse::<i32>().ok()?;
        if digits.len() <= 2 {
            (n, 0)
        } else {
            (n / 100, n % 100)
        }
    };
    if h > 23 || m > 59 {
        return None;
    }
    Some(JavaDateZoneSelection::from_resolved_fixed_offset(
        format!("GMT{}{:02}:{:02}", if sign > 0 { '+' } else { '-' }, h, m),
        sign * (h * 60 + m) * 60_000,
    ))
}

pub struct JavaDateLinuxDiscovery;
impl JavaDateNativeDiscovery for JavaDateLinuxDiscovery {
    fn locale_inputs(&self) -> Result<JavaDateNativeLocales, JavaDateBootError> {
        Ok(JavaDateNativeLocales {
            display: linux::locale(5)?,
            format: linux::locale(0)?,
        })
    }
    fn timezone_id(&self) -> Result<String, JavaDateBootError> {
        if let Some(tz) = std::env::var_os("TZ") {
            let tz = tz
                .into_string()
                .map_err(|_| JavaDateBootError::NativeDiscovery("non-UTF8 TZ"))?;
            if !tz.is_empty() {
                return Ok(tz.strip_prefix(':').unwrap_or(&tz).to_owned());
            }
        }
        // The controlled current-host oracle proves this agreeing metadata
        // case. Conflicts/regular copied localtime need their own native proof.
        let text = std::fs::read_to_string("/etc/timezone")
            .map_err(|_| JavaDateBootError::NativeDiscovery("/etc/timezone unavailable"))?;
        let id = text.trim();
        let path = std::fs::canonicalize("/etc/localtime")
            .map_err(|_| JavaDateBootError::NativeDiscovery("/etc/localtime unavailable"))?;
        let relative = path
            .strip_prefix("/usr/share/zoneinfo")
            .map_err(|_| JavaDateBootError::ConflictingTimezoneFiles)?;
        if relative.to_str() != Some(id) || id.is_empty() {
            return Err(JavaDateBootError::ConflictingTimezoneFiles);
        }
        Ok(id.to_owned())
    }
    fn gmt_offset_fallback(&self) -> Result<(String, i32), JavaDateBootError> {
        linux::current_gmt_offset()
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
mod linux {
    use super::*;
    use std::ffi::{CStr, CString, c_char, c_int, c_long, c_void};
    unsafe extern "C" {
        fn newlocale(mask: c_int, name: *const c_char, base: *mut c_void) -> *mut c_void;
        fn freelocale(locale: *mut c_void);
        fn nl_langinfo_l(item: c_int, locale: *mut c_void) -> *mut c_char;
        fn localtime_r(timer: *const i64, out: *mut NativeTm) -> *mut NativeTm;
    }
    struct LocaleGuard(*mut c_void);
    impl Drop for LocaleGuard {
        fn drop(&mut self) {
            unsafe { freelocale(self.0) }
        }
    }
    pub fn locale(category: i32) -> Result<JavaDateNativeLocaleParts, JavaDateBootError> {
        let selected = std::env::var_os("LC_ALL")
            .filter(|v| !v.is_empty())
            .or_else(|| {
                std::env::var_os(if category == 0 {
                    "LC_CTYPE"
                } else {
                    "LC_MESSAGES"
                })
                .filter(|v| !v.is_empty())
            })
            .or_else(|| std::env::var_os("LANG").filter(|v| !v.is_empty()))
            .unwrap_or_else(|| "C".into());
        use std::os::unix::ffi::OsStrExt;
        let selected = CString::new(selected.as_os_str().as_bytes())
            .map_err(|_| JavaDateBootError::NativeDiscovery("NUL locale name"))?;
        // GNU category constants/mask and _NL_LOCALE_NAME are checked against
        // this target's locale.h/langinfo.h. Each object is private and freed.
        let pointer = unsafe { newlocale(1 << category, selected.as_ptr(), std::ptr::null_mut()) };
        if pointer.is_null() {
            if std::io::Error::last_os_error().raw_os_error() == Some(2) {
                return parse_name("C");
            }
            return Err(JavaDateBootError::NativeDiscovery("newlocale failed"));
        }
        let locale = LocaleGuard(pointer);
        let name = unsafe { nl_langinfo_l((category << 16) | 0xffff, locale.0) };
        if name.is_null() {
            return Err(JavaDateBootError::NativeDiscovery(
                "locale name unavailable",
            ));
        }
        let name = unsafe { CStr::from_ptr(name) }
            .to_str()
            .map_err(|_| JavaDateBootError::NativeDiscovery("non-UTF8 locale name"))?;
        parse_name(name)
    }
    fn parse_name(name: &str) -> Result<JavaDateNativeLocaleParts, JavaDateBootError> {
        let parts = if name == "C" || name == "POSIX" {
            ("en", Some("US"))
        } else if matches!(name, "C.UTF-8" | "C.utf8") {
            ("en", None)
        } else {
            if name.contains('@') {
                return Err(JavaDateBootError::UnsupportedLocaleName(name.into()));
            }
            let base = name.split('.').next().unwrap();
            let mut fields = base.split('_');
            let language = fields.next().unwrap();
            let country = fields.next();
            if fields.next().is_some()
                || !(2..=3).contains(&language.len())
                || !language.bytes().all(|b| b.is_ascii_alphabetic())
                || country.is_some_and(|c| {
                    !((c.len() == 2 && c.bytes().all(|b| b.is_ascii_alphabetic()))
                        || (c.len() == 3 && c.bytes().all(|b| b.is_ascii_digit())))
                })
            {
                return Err(JavaDateBootError::UnsupportedLocaleName(name.into()));
            }
            (language, country)
        };
        Ok(JavaDateNativeLocaleParts {
            language: Some(units(parts.0)),
            country: parts.1.map(units),
            ..Default::default()
        })
    }
    #[repr(C)]
    struct NativeTm {
        sec: c_int,
        min: c_int,
        hour: c_int,
        mday: c_int,
        mon: c_int,
        year: c_int,
        wday: c_int,
        yday: c_int,
        isdst: c_int,
        gmtoff: c_long,
        zone: *const c_char,
    }
    pub fn current_gmt_offset() -> Result<(String, i32), JavaDateBootError> {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| JavaDateBootError::NativeDiscovery("pre-epoch boot clock"))?
            .as_secs();
        let seconds = i64::try_from(seconds)
            .map_err(|_| JavaDateBootError::NativeDiscovery("boot clock overflow"))?;
        let mut tm = std::mem::MaybeUninit::<NativeTm>::uninit();
        if unsafe { localtime_r(&seconds, tm.as_mut_ptr()) }.is_null() {
            return Err(JavaDateBootError::NativeDiscovery("localtime_r failed"));
        }
        let offset = unsafe { tm.assume_init() }.gmtoff;
        let absolute = offset
            .checked_abs()
            .ok_or(JavaDateBootError::NativeDiscovery("native offset overflow"))?;
        if absolute >= 24 * 3600 {
            return Err(JavaDateBootError::NativeDiscovery(
                "native GMT offset beyond Java limit",
            ));
        }
        // JDK native GMT IDs have minute precision; seconds are truncated.
        let minutes = absolute / 60;
        let raw = i32::try_from(minutes * 60_000).unwrap() * if offset < 0 { -1 } else { 1 };
        let id = if minutes == 0 {
            "GMT".into()
        } else {
            format!(
                "GMT{}{:02}:{:02}",
                if offset < 0 { '-' } else { '+' },
                minutes / 60,
                minutes % 60
            )
        };
        Ok((id, raw))
    }
}
#[cfg(not(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64")))]
mod linux {
    use super::*;
    pub fn locale(_: i32) -> Result<JavaDateNativeLocaleParts, JavaDateBootError> {
        Err(JavaDateBootError::UnsupportedPlatform)
    }
    pub fn current_gmt_offset() -> Result<(String, i32), JavaDateBootError> {
        Err(JavaDateBootError::UnsupportedPlatform)
    }
}
