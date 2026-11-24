//! Internal resolved-parts construction, not admission of BCP47 parsing APIs.
use java_text_case_runtime::locale::Locale;

mod probe {
    use super::Locale;
    pub fn units(s: &str) -> Vec<u16> { s.encode_utf16().collect() }
    pub fn resolved(p: [&str; 5]) -> Locale {
        Locale::factory_resolved_parts(&units(p[0]), &units(p[1]), &units(p[2]), &units(p[3]), &units(p[4]))
    }
}

#[test]
fn resolved_builder_and_legacy_observations_preserve_fields_format_and_hash() {
    // Actual original JDK19.0.2 Builder/constructor observations, oldISO=false;
    // oracle receipt: .tmp/a878-locale-resolved-parts/original-r2/RESULT.json.
    // This API receives these already resolved fields; it does not parse them.
    let cases = [
        (["en", "Latn", "US", "", ""], "en_US_#Latn", -1929371928),
        (["en", "Latn", "US", "POSIX", "u-ca-japanese-nu-thai-x-owner-test"], "en_US_POSIX_#Latn_u-ca-japanese-nu-thai-x-owner-test", 317429498),
        (["", "Latn", "", "", ""], "", -2026008817),
        (["", "Cyrl", "RS", "", ""], "_RS_#Cyrl", 2033480495),
        (["he", "Hebr", "IL", "", ""], "he_IL_#Hebr", -2038236147),
        (["ja", "", "JP", "JP", "u-ca-japanese"], "ja_JP_JP_#u-ca-japanese", 1703425729),
        (["th", "", "TH", "TH", "u-nu-thai"], "th_TH_TH_#u-nu-thai", -1917599994),
        (["en", "", "US", "", ""], "en_US", 96636889),
    ];
    for (parts, text, hash) in cases {
        let l = probe::resolved(parts);
        assert_eq!([l.language(), l.script(), l.country(), l.variant(), l.extensions()], parts.map(probe::units).each_ref().map(Vec::as_slice));
        assert_eq!(l.to_string_units(), probe::units(text));
        assert_eq!(l.java_hash_code(), hash);
    }
}

#[test]
fn shared_cache_keys_all_five_fields_and_retains_actual_header() {
    let parts = ["en", "Latn", "US", "POSIX", "u-ca-japanese"];
    let a = probe::resolved(parts);
    let b = probe::resolved(parts);
    assert!(a.java_identity_eq(&b));
    assert!(a.java_identity_eq(&a.clone()));
    assert!(!a.java_identity_eq(&a.java_clone()));
    assert_eq!(a, a.java_clone());
    for changed in [
        ["fr", "Latn", "US", "POSIX", "u-ca-japanese"],
        ["en", "Cyrl", "US", "POSIX", "u-ca-japanese"],
        ["en", "Latn", "GB", "POSIX", "u-ca-japanese"],
        ["en", "Latn", "US", "REVISED", "u-ca-japanese"],
        ["en", "Latn", "US", "POSIX", "u-ca-gregory"],
    ] {
        let other = probe::resolved(changed);
        assert_ne!(a, other);
        assert!(!a.java_identity_eq(&other));
    }
    let worker = std::thread::spawn(move || probe::resolved(parts)).join().unwrap();
    assert!(a.java_identity_eq(&worker));
    assert!(probe::resolved(["en", "", "US", "", ""]).java_identity_eq(&Locale::US));
    assert!(probe::resolved(["", "", "", "", ""]).java_identity_eq(&Locale::ROOT));
    let tr = probe::resolved(["tr", "", "", "", ""]);
    assert!(tr.java_identity_eq(&Locale::factory_legacy_parts(&probe::units("TR"), &[], &[], false)));
    assert!(!tr.java_identity_eq(&Locale::from_legacy_parts(&probe::units("TR"), &[], &[], false)));
}

#[test]
fn resolved_parts_are_lossless_and_do_not_repeat_legacy_normalization() {
    let language = [0xd800, 0x0041];
    let script = [0x004c, 0x0061, 0x0074, 0x006e];
    let country = [0xdc00];
    let variant = [0xd801, 0x0000, 0xdc02];
    let extensions = [0x0078, 0x002d, 0xd802];
    let l = Locale::factory_resolved_parts(&language, &script, &country, &variant, &extensions);
    assert_eq!(l.language(), language); assert_eq!(l.script(), script);
    assert_eq!(l.country(), country); assert_eq!(l.variant(), variant); assert_eq!(l.extensions(), extensions);
    let retained = Locale::factory_resolved_parts(&language, &script, &country, &variant, &extensions);
    assert!(l.java_identity_eq(&retained));
    // These deliberately caller-owned raw units demonstrate no implicit
    // parser/normalizer. No Java Builder acceptance of malformed units is claimed.
    assert_eq!(probe::resolved(["IW", "", "il", "", ""]).language(), probe::units("IW"));
    let missing_extension = probe::resolved(["ja", "", "JP", "JP", ""]);
    assert!(missing_extension.extensions().is_empty());
    let legacy = Locale::factory_legacy_parts(&probe::units("ja"), &probe::units("JP"), &probe::units("JP"), false);
    assert_eq!(legacy.extensions(), probe::units("u-ca-japanese"));
    assert!(!missing_extension.java_identity_eq(&legacy));
    assert!(probe::resolved(["ja", "", "JP", "JP", "u-ca-japanese"]).java_identity_eq(&legacy));
    assert_eq!(Locale::from_legacy_parts(&probe::units("he"), &[], &[], true).language(), probe::units("iw"));
    assert_eq!(Locale::from_legacy_parts(&probe::units("iw"), &[], &[], false).language(), probe::units("he"));
}
