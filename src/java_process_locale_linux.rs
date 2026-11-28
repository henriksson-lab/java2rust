// Native GNU/64-bit Locale discovery shared by process bootstrap and Date.
// No java-date assets, timezone discovery, process-wide setlocale or tzset.
use super::java_process_locale::{JavaNativeLocaleParts, JavaNativeLocales, JavaProcessBootError};

pub fn native_locale_inputs() -> Result<JavaNativeLocales, JavaProcessBootError> {
    Ok(JavaNativeLocales {
        display: linux::locale(5)?,
        format: linux::locale(0)?,
    })
}
fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
mod linux {
    use super::*;
    use std::ffi::{CStr, CString, c_char, c_int, c_void};
    unsafe extern "C" {
        fn newlocale(mask: c_int, name: *const c_char, base: *mut c_void) -> *mut c_void;
        fn freelocale(locale: *mut c_void);
        fn nl_langinfo_l(item: c_int, locale: *mut c_void) -> *mut c_char;
    }
    struct LocaleGuard(*mut c_void);
    impl Drop for LocaleGuard {
        fn drop(&mut self) {
            unsafe { freelocale(self.0) }
        }
    }
    pub(super) fn locale(category: i32) -> Result<JavaNativeLocaleParts, JavaProcessBootError> {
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
            .map_err(|_| JavaProcessBootError::NativeDiscovery("NUL locale name"))?;
        // GNU category constants/mask and _NL_LOCALE_NAME are checked against
        // this target's locale.h/langinfo.h. Each object is private and freed.
        let pointer = unsafe { newlocale(1 << category, selected.as_ptr(), std::ptr::null_mut()) };
        if pointer.is_null() {
            if std::io::Error::last_os_error().raw_os_error() == Some(2) {
                return parse_name("C");
            }
            return Err(JavaProcessBootError::NativeDiscovery("newlocale failed"));
        }
        let locale = LocaleGuard(pointer);
        let name = unsafe { nl_langinfo_l((category << 16) | 0xffff, locale.0) };
        if name.is_null() {
            return Err(JavaProcessBootError::NativeDiscovery(
                "locale name unavailable",
            ));
        }
        let name = unsafe { CStr::from_ptr(name) }
            .to_str()
            .map_err(|_| JavaProcessBootError::NativeDiscovery("non-UTF8 locale name"))?;
        parse_name(name)
    }
    fn parse_name(name: &str) -> Result<JavaNativeLocaleParts, JavaProcessBootError> {
        let parts = if name == "C" || name == "POSIX" {
            ("en", Some("US"))
        } else if matches!(name, "C.UTF-8" | "C.utf8") {
            ("en", None)
        } else {
            if name.contains('@') {
                return Err(JavaProcessBootError::UnsupportedLocaleName(name.into()));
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
                return Err(JavaProcessBootError::UnsupportedLocaleName(name.into()));
            }
            (language, country)
        };
        Ok(JavaNativeLocaleParts {
            language: Some(units(parts.0)),
            country: parts.1.map(units),
            ..Default::default()
        })
    }
}
#[cfg(not(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64")))]
mod linux {
    use super::*;
    pub(super) fn locale(_: i32) -> Result<JavaNativeLocaleParts, JavaProcessBootError> {
        Err(JavaProcessBootError::UnsupportedPlatform)
    }
}
