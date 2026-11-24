use super::java_date_boot::*;
use java_date_runtime::legacy_zone::OffsetMode;
use java_text_case_runtime::locale::Locale;
use java_text_case_runtime::locale_defaults::Category;
use std::sync::Arc;

#[derive(Clone)]
struct Header(Arc<[u16]>);
impl JavaDateBootText for Header {
    fn units(&self) -> &[u16] {
        &self.0
    }
    fn from_units(v: Vec<u16>) -> Self {
        Self(v.into())
    }
}
fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn put(p: &JavaDatePropertyStore<Header>, key: &str, value: &str) {
    p.set(u(key), Header::from_units(u(value)));
}
fn parts(language: &str, country: &str) -> JavaDateNativeLocaleParts {
    JavaDateNativeLocaleParts {
        language: Some(u(language)),
        country: (!country.is_empty()).then(|| u(country)),
        ..Default::default()
    }
}
fn native() -> JavaDateNativeLocales {
    JavaDateNativeLocales {
        display: parts("en", "US"),
        format: parts("sv", "SE"),
    }
}

#[test]
fn native_fill_is_per_field_and_retains_property_headers() {
    let p = JavaDatePropertyStore::new();
    let retained = Header::from_units(u("de"));
    p.set(u("user.language"), retained.clone());
    p.initialize_native_properties(&native());
    assert!(Arc::ptr_eq(
        &retained.0,
        &p.get(&u("user.language")).unwrap().0
    ));
    assert!(p.get(&u("user.language.format")).is_none());
    assert_eq!(p.get(&u("user.country")).unwrap().units(), u("US"));
    assert_eq!(p.get(&u("user.country.format")).unwrap().units(), u("SE"));
    assert!(p.get(&u("user.script")).is_none());
    let q = JavaDatePropertyStore::<Header>::new();
    q.initialize_native_properties(&native());
    assert_eq!(q.generic_locale().unwrap().to_string_units(), u("en_US"));
    assert_eq!(
        q.category_locale(Category::Format, &q.generic_locale().unwrap())
            .unwrap()
            .to_string_units(),
        u("sv_SE")
    );
}

#[test]
fn region_category_and_extension_policy_matches_original_boot_cases() {
    let p = JavaDatePropertyStore::<Header>::new();
    for (k, v) in [
        ("user.language", "en"),
        ("user.script", "Latn"),
        ("user.country", "DE"),
        ("user.variant", "WIN"),
        ("user.region", "GB_POSIX"),
    ] {
        put(&p, k, v);
    }
    assert_eq!(
        p.generic_locale().unwrap().to_string_units(),
        u("en_GB_POSIX")
    );
    p.clear(&u("user.region"));
    put(&p, "user.country", "US");
    put(&p, "user.variant", "");
    p.clear(&u("user.script"));
    put(&p, "user.extensions", "u-ca-japanese-nu-arab");
    let generic = p.generic_locale().unwrap();
    assert_eq!(generic.to_string_units(), u("en_US_#u-ca-japanese-nu-arab"));
    put(&p, "user.extensions.format", "");
    assert!(
        p.category_locale(Category::Format, &generic)
            .unwrap()
            .java_identity_eq(&generic)
    );
    put(&p, "user.extensions.format", "not-an-extension");
    assert!(
        p.category_locale(Category::Format, &generic)
            .unwrap()
            .java_identity_eq(&generic)
    );
    put(&p, "user.extensions.format", "u-nu-thai");
    assert_eq!(
        p.category_locale(Category::Format, &generic)
            .unwrap()
            .extensions(),
        u("u-nu-thai")
    );
    put(&p, "user.country.format", "GB");
    put(&p, "user.extensions.format", "");
    assert_eq!(
        p.category_locale(Category::Format, &generic)
            .unwrap()
            .country(),
        u("GB")
    );
}

struct Discovery;
impl JavaDateNativeDiscovery for Discovery {
    fn locale_inputs(&self) -> Result<JavaDateNativeLocales, JavaDateBootError> {
        Ok(native())
    }
    fn timezone_id(&self) -> Result<String, JavaDateBootError> {
        Ok("US/Eastern".into())
    }
    fn gmt_offset_fallback(&self) -> Result<(String, i32), JavaDateBootError> {
        Ok(("GMT-05:00".into(), -18_000_000))
    }
}
#[test]
fn environment_uses_live_shared_properties_but_keeps_initialized_locale() {
    let p = JavaDatePropertyStore::<Header>::new();
    put(&p, "user.language", "en");
    put(&p, "user.country", "US");
    let env = JavaDateBootSource::new(p.clone(), Arc::new(Discovery))
        .initialize_environment()
        .unwrap();
    put(&p, "user.language.format", "fr");
    put(&p, "user.country.format", "FR");
    let first = env.format_locale_snapshot().unwrap();
    assert_eq!(first.to_string_units(), u("fr_FR"));
    put(&p, "user.language.format", "sv");
    put(&p, "user.country.format", "SE");
    assert!(
        env.format_locale_snapshot()
            .unwrap()
            .java_identity_eq(&first)
    );
    assert_eq!(env.current_default_timezone().unwrap().id(), "US/Eastern");
    put(&p, "user.timezone", "GMT+5:30");
    env.clear_timezone_selection();
    let fixed = env.current_default_timezone().unwrap();
    assert_eq!(fixed.id(), "GMT+05:30");
    assert_eq!(fixed.offsets(0, OffsetMode::Utc).raw, 19_800_000);
    assert_eq!(p.get(&u("user.timezone")).unwrap().units(), u("GMT+5:30"));
    let retained = p.get(&u("user.timezone")).unwrap();
    env.clear_timezone_selection();
    env.current_default_timezone().unwrap();
    assert!(Arc::ptr_eq(
        &retained.0,
        &p.get(&u("user.timezone")).unwrap().0
    ));
    put(&p, "user.timezone", "NoSuch/Zone");
    env.clear_timezone_selection();
    assert_eq!(env.current_default_timezone().unwrap().id(), "GMT-05:00");
    assert_eq!(p.get(&u("user.timezone")).unwrap().units(), u("GMT-05:00"));
}

#[test]
fn exact_resource_profile_is_not_fabricated_locale_fallback() {
    let resolved = java_date_exact_profiles(&Locale::US).unwrap();
    assert_eq!(resolved.symbols.tag(), "en-US");
    assert_eq!(resolved.format.java_locale_key, u("en_US"));
    let unknown = Locale::factory_resolved_parts(&u("zz"), &[], &u("ZZ"), &[], &[]);
    assert!(matches!(
        java_date_exact_profiles(&unknown),
        Err(JavaDateBootError::UnsupportedLocaleProfile(_))
    ));
}

#[test]
fn iso_startup_policy_is_shared_and_not_reloaded_from_later_property_changes() {
    let p = JavaDatePropertyStore::<Header>::new();
    put(&p, "user.language", "he");
    put(&p, "java.locale.useOldISOCodes", "true");
    let generic = p.generic_locale().unwrap();
    assert_eq!(generic.language(), u("iw"));
    put(&p, "java.locale.useOldISOCodes", "false");
    assert_eq!(
        p.clone()
            .category_locale(Category::Format, &generic)
            .unwrap()
            .language(),
        u("iw")
    );
}

#[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
#[test]
fn private_native_locale_objects_do_not_mutate_global_c_locale() {
    unsafe extern "C" {
        fn setlocale(category: i32, name: *const std::ffi::c_char) -> *mut std::ffi::c_char;
    }
    fn name() -> Vec<u8> {
        unsafe {
            std::ffi::CStr::from_ptr(setlocale(0, std::ptr::null()))
                .to_bytes()
                .to_vec()
        }
    }
    let before = name();
    let discovered = JavaDateLinuxDiscovery.locale_inputs().unwrap();
    let after = name();
    assert_eq!(before, after);
    assert!(discovered.format.language.is_some());
}
