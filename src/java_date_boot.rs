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
use std::sync::Arc;

pub use super::java_process_locale::{
    JavaProcessBootError as JavaDateBootError, JavaProcessText as JavaDateBootText,
    JavaProcessProperties as JavaDatePropertyStore,
    JavaNativeLocaleParts as JavaDateNativeLocaleParts, JavaNativeLocales as JavaDateNativeLocales,
};
fn units(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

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
        let defaults = self.properties.locale_defaults()?;
        let source = Arc::new(self);
        let timezone = super::java_date_environment::JavaDateTimezoneDefaults::new(source.clone());
        Ok(JavaDateEnvironment::new_with_shared_defaults(defaults, source, timezone))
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
